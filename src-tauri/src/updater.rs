//! Self-updater: background checks, install, go-back and the restore-on-launch safety net.
//!
//! Flow: the plugin's updater is built per check with an endpoint chosen here
//! (stable `latest.json`, or the newest release's `latest.json` when beta is on).
//! `Auto` mode installs during the startup check (i.e. on the next launch after an
//! update was published); later 6-hourly checks only show the banner.
//! The updater public key lives in `tauri.conf.json` (`plugins.updater.pubkey`).

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::UpdaterExt;
use url::Url;

use crate::db::{self, Db, migrations::SCHEMA_VERSION, settings};
use crate::error::{AppError, AppResult};

pub const STABLE_ENDPOINT: &str =
    "https://github.com/EntropicEquanimity/transtato/releases/latest/download/latest.json";
// per_page matters: without it GitHub answers this Accept header with 502 (seen 2026-12-10).
const RELEASES_API: &str = "https://api.github.com/repos/EntropicEquanimity/transtato/releases?per_page=30";
const MARKER_FILE: &str = "restore-on-launch.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum UpdateMode {
    #[default]
    Tell,
    Auto,
    Off,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GhAsset {
    pub name: String,
    pub browser_download_url: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GhRelease {
    pub tag_name: String,
    #[serde(default)]
    pub prerelease: bool,
    #[serde(default)]
    pub draft: bool,
    #[serde(default)]
    #[allow(dead_code)]
    pub body: Option<String>,
    #[serde(default)]
    pub assets: Vec<GhAsset>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UpdateInfo {
    pub version: String,
    pub current: String,
    pub notes: String,
}

fn parse_version(s: &str) -> Option<semver::Version> {
    semver::Version::parse(s.trim().trim_start_matches('v')).ok()
}

/// Which `latest.json` to ask. Stable is the fixed "latest" URL; beta is the newest
/// non-draft release (prereleases included) that has a `latest.json` asset.
/// "Newest" is by version number: the GitHub API order is not newest first
/// (it listed beta.9 before beta.10).
pub fn choose_endpoint(beta: bool, releases: &[GhRelease]) -> Option<Url> {
    if !beta {
        // GitHub's /releases/latest skips pre-releases: with no stable release yet there is nothing to offer.
        let has_stable = releases.iter().any(|r| !r.draft && !r.prerelease);
        return if has_stable { Url::parse(STABLE_ENDPOINT).ok() } else { None };
    }
    releases
        .iter()
        .filter(|r| !r.draft)
        .filter_map(|r| {
            let v = parse_version(&r.tag_name)?;
            let asset = r.assets.iter().find(|a| a.name == "latest.json")?;
            Some((v, asset))
        })
        .max_by(|a, b| a.0.cmp(&b.0))
        .and_then(|(_, a)| Url::parse(&a.browser_download_url).ok())
}

pub fn is_skipped(version: &str, skipped: &[String]) -> bool {
    let v = version.trim_start_matches('v');
    skipped.iter().any(|s| s.trim_start_matches('v') == v)
}

/// The release to go back to: the newest non-draft release older than `current`
/// that has a Windows NSIS installer. Early versions are only considered when beta
/// is on or the current build is itself an early version.
pub fn previous_release<'a>(
    current: &str,
    beta: bool,
    releases: &'a [GhRelease],
) -> Option<(&'a GhRelease, &'a GhAsset)> {
    let cur = parse_version(current)?;
    let allow_pre = beta || !cur.pre.is_empty();
    releases
        .iter()
        .filter(|r| !r.draft && (allow_pre || !r.prerelease))
        .filter_map(|r| {
            let v = parse_version(&r.tag_name)?;
            if v >= cur {
                return None;
            }
            let asset = r.assets.iter().find(|a| a.name.ends_with("-setup.exe"))?;
            Some((v, r, asset))
        })
        .max_by(|a, b| a.0.cmp(&b.0))
        .map(|(_, r, a)| (r, a))
}

// ---------- restore on launch ----------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RestoreMarker {
    pub from_version: String,
    /// Schema version of the build that was left (what the database on disk may be at).
    pub schema_version: u32,
}

/// `pre-update-v{schema}-{timestamp}.sqlite` -> (schema, timestamp)
fn parse_backup_name(name: &str) -> Option<(u32, String)> {
    let rest = name.strip_prefix("pre-update-v")?.strip_suffix(".sqlite")?;
    let (schema, ts) = rest.split_once('-')?;
    Some((schema.parse().ok()?, ts.to_string()))
}

/// Which backup to restore, if any. We restore when the build now running has an older
/// schema than the build that was left (it cannot open that database), using the newest
/// pre-update backup whose schema the running build understands.
pub fn pick_restore(marker: &RestoreMarker, running_schema: u32, backup_names: &[String]) -> Option<String> {
    if running_schema >= marker.schema_version {
        return None;
    }
    backup_names
        .iter()
        .filter_map(|n| parse_backup_name(n).map(|(s, ts)| (s, ts, n)))
        .filter(|(s, _, _)| *s <= running_schema)
        .max_by(|a, b| a.1.cmp(&b.1))
        .map(|(_, _, n)| n.clone())
}

/// Runs before the database is opened. Returns the backup that was restored, if any.
/// The marker is always consumed. The replaced database is kept as `transtato.sqlite.before-restore`.
pub fn restore_on_launch(data_dir: &Path, running_schema: u32) -> AppResult<Option<PathBuf>> {
    let marker_path = data_dir.join(MARKER_FILE);
    let Ok(text) = std::fs::read_to_string(&marker_path) else {
        return Ok(None);
    };
    let _ = std::fs::remove_file(&marker_path);
    let Ok(marker) = serde_json::from_str::<RestoreMarker>(&text) else {
        return Ok(None);
    };
    let backups_dir = data_dir.join("backups");
    let names: Vec<String> = std::fs::read_dir(&backups_dir)
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .filter_map(|e| e.file_name().into_string().ok())
                .collect()
        })
        .unwrap_or_default();
    let Some(name) = pick_restore(&marker, running_schema, &names) else {
        return Ok(None);
    };
    let src = backups_dir.join(&name);
    let db_path = data_dir.join("transtato.sqlite");
    if db_path.exists() {
        std::fs::rename(&db_path, data_dir.join("transtato.sqlite.before-restore"))?;
    }
    for ext in ["sqlite-wal", "sqlite-shm"] {
        let _ = std::fs::remove_file(data_dir.join(format!("transtato.{ext}")));
    }
    std::fs::copy(&src, &db_path)?;
    Ok(Some(src))
}

fn write_marker(data_dir: &Path, from_version: &str) -> AppResult<()> {
    let m = RestoreMarker { from_version: from_version.to_string(), schema_version: SCHEMA_VERSION };
    std::fs::write(
        data_dir.join(MARKER_FILE),
        serde_json::to_string(&m).map_err(|e| AppError::Invalid(e.to_string()))?,
    )?;
    Ok(())
}

// ---------- settings ----------

fn read_mode(db: &Db) -> UpdateMode {
    db.with(|c| settings::get(c, "updateMode"))
        .ok()
        .flatten()
        .and_then(|v| serde_json::from_value(v).ok())
        .unwrap_or_default()
}

fn read_beta(db: &Db) -> bool {
    db.with(|c| settings::get(c, "betaUpdates"))
        .ok()
        .flatten()
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
}

fn read_skipped(db: &Db) -> Vec<String> {
    db.with(|c| settings::get(c, "skippedVersions"))
        .ok()
        .flatten()
        .and_then(|v| serde_json::from_value(v).ok())
        .unwrap_or_default()
}

fn add_skipped(db: &Db, version: &str) -> AppResult<()> {
    let mut list = read_skipped(db);
    if !is_skipped(version, &list) {
        list.push(version.trim_start_matches('v').to_string());
    }
    db.with(|c| settings::set(c, "skippedVersions", &serde_json::json!(list)))
}

// ---------- network ----------

fn net_err(e: impl std::fmt::Display) -> AppError {
    AppError::Invalid(format!("Couldn't reach the update server. Check your internet connection. ({e})"))
}

async fn fetch_releases() -> AppResult<Vec<GhRelease>> {
    let client = reqwest::Client::builder().user_agent("Transtato-updater").build().map_err(net_err)?;
    client
        .get(RELEASES_API)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(net_err)?
        .error_for_status()
        .map_err(net_err)?
        .json::<Vec<GhRelease>>()
        .await
        .map_err(net_err)
}

async fn find_update(app: &AppHandle) -> AppResult<Option<tauri_plugin_updater::Update>> {
    // A beta build follows betas even with the switch off, or it could never update.
    let beta = read_beta(&app.state::<Db>()) || app.package_info().version.to_string().contains('-');
    let releases = fetch_releases().await?;
    let Some(endpoint) = choose_endpoint(beta, &releases) else {
        return Ok(None);
    };
    let updater = app
        .updater_builder()
        .endpoints(vec![endpoint])
        .map_err(net_err)?
        .build()
        .map_err(net_err)?;
    updater.check().await.map_err(net_err)
}

fn info_of(u: &tauri_plugin_updater::Update) -> UpdateInfo {
    UpdateInfo {
        version: u.version.clone(),
        current: u.current_version.clone(),
        notes: u.body.clone().unwrap_or_default(),
    }
}

/// Check, honouring skipped versions unless `force`.
async fn check(app: &AppHandle, force: bool) -> AppResult<Option<(tauri_plugin_updater::Update, UpdateInfo)>> {
    let Some(update) = find_update(app).await? else {
        return Ok(None);
    };
    if !force && is_skipped(&update.version, &read_skipped(&app.state::<Db>())) {
        return Ok(None);
    }
    let info = info_of(&update);
    Ok(Some((update, info)))
}

async fn install(app: &AppHandle, update: tauri_plugin_updater::Update) -> AppResult<()> {
    let dir = app.path().app_data_dir().map_err(|e| AppError::Io(e.to_string()))?;
    app.state::<Db>().with(|conn| {
        db::backup::pre_update(conn, &dir.join("backups"), SCHEMA_VERSION, chrono::Local::now().naive_local())
            .map(|_| ())
    })?;
    update
        .download_and_install(|_, _| {}, || {})
        .await
        .map_err(|e| AppError::Invalid(format!("The update couldn't be installed. ({e})")))?;
    app.restart()
}

// ---------- commands ----------

#[tauri::command]
pub async fn check_update(app: AppHandle, force: bool) -> Result<Option<UpdateInfo>, AppError> {
    Ok(check(&app, force).await?.map(|(_, info)| info))
}

#[tauri::command]
pub async fn install_update(app: AppHandle) -> Result<(), AppError> {
    match check(&app, true).await? {
        Some((update, _)) => install(&app, update).await,
        None => Err(AppError::NotFound("An update".into())),
    }
}

/// Downloads the previous release's installer and runs it. The next launch restores the
/// pre-update backup if this build's database is newer than the old build understands.
#[tauri::command]
pub async fn go_back(app: AppHandle) -> Result<String, AppError> {
    if !cfg!(windows) {
        return Err(AppError::Invalid("Going back to an older version is only available on Windows.".into()));
    }
    let current = app.package_info().version.to_string();
    let beta = read_beta(&app.state::<Db>());
    let releases = fetch_releases().await?;
    let (release, asset) = previous_release(&current, beta, &releases)
        .ok_or_else(|| AppError::NotFound("An older version".into()))?;
    let bytes = reqwest::Client::builder()
        .user_agent("Transtato-updater")
        .build()
        .map_err(net_err)?
        .get(&asset.browser_download_url)
        .send()
        .await
        .map_err(net_err)?
        .error_for_status()
        .map_err(net_err)?
        .bytes()
        .await
        .map_err(net_err)?;
    let tmp = std::env::temp_dir().join(&asset.name);
    std::fs::write(&tmp, &bytes)?;

    let dir = app.path().app_data_dir().map_err(|e| AppError::Io(e.to_string()))?;
    write_marker(&dir, &current)?;
    add_skipped(&app.state::<Db>(), &current)?;
    // Same flags the updater uses: passive (progress bar, no clicks), update mode (never
    // uninstalls or touches app data), and relaunch the app when done.
    std::process::Command::new(&tmp)
        .args(["/P", "/UPDATE", "/R"])
        .spawn()
        .map_err(|e| AppError::Invalid(format!("Couldn't start the installer. ({e})")))?;
    let target = release.tag_name.trim_start_matches('v').to_string();
    app.exit(0);
    Ok(target)
}

// ---------- background ----------

#[derive(Serialize, Clone)]
struct UpdateReady {
    version: String,
    current: String,
    notes: String,
}

/// Checks at startup and every 6 hours. Never panics the app: failures are ignored.
pub fn spawn_background(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut tick = tokio::time::interval(Duration::from_secs(6 * 60 * 60));
        let mut first = true;
        loop {
            tick.tick().await;
            let mode = read_mode(&app.state::<Db>());
            if mode != UpdateMode::Off {
                if let Ok(Some((update, info))) = check(&app, false).await {
                    if mode == UpdateMode::Auto && first {
                        let _ = install(&app, update).await;
                    } else {
                        let _ = app.emit(
                            "update-ready",
                            UpdateReady { version: info.version, current: info.current, notes: info.notes },
                        );
                    }
                }
            }
            first = false;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rel(tag: &str, pre: bool, assets: &[&str]) -> GhRelease {
        GhRelease {
            tag_name: tag.into(),
            prerelease: pre,
            draft: false,
            body: None,
            assets: assets
                .iter()
                .map(|n| GhAsset { name: (*n).into(), browser_download_url: format!("https://example.test/{tag}/{n}") })
                .collect(),
        }
    }

    #[test]
    fn choose_endpoint_stable() {
        let betas = vec![rel("v0.2.0-beta.1", true, &["latest.json"])];
        assert_eq!(choose_endpoint(false, &betas), None, "no stable release yet");
        assert_eq!(choose_endpoint(false, &[]), None);
        let rels = vec![rel("v0.2.0-beta.1", true, &["latest.json"]), rel("v0.1.0", false, &["latest.json"])];
        assert_eq!(choose_endpoint(false, &rels).unwrap().as_str(), STABLE_ENDPOINT);
    }

    #[test]
    fn choose_endpoint_beta_picks_newest_prerelease() {
        let mut draft = rel("v0.3.0", false, &["latest.json"]);
        draft.draft = true;
        let rels = vec![
            draft,
            rel("v0.2.0-beta.2", true, &["latest.json", "x-setup.exe"]),
            rel("v0.2.0-beta.1", true, &["latest.json"]),
            rel("v0.1.0", false, &["latest.json"]),
        ];
        let url = choose_endpoint(true, &rels).unwrap();
        assert_eq!(url.as_str(), "https://example.test/v0.2.0-beta.2/latest.json");
        assert!(choose_endpoint(true, &[]).is_none());
    }

    #[test]
    fn choose_endpoint_beta_goes_by_version_not_list_order() {
        // GitHub listed beta.9 before beta.10.
        let rels = vec![
            rel("v0.1.0-beta.9", false, &["latest.json"]),
            rel("v0.1.0-beta.10", false, &["latest.json"]),
            rel("v0.1.0-beta.8", false, &["latest.json"]),
        ];
        let url = choose_endpoint(true, &rels).unwrap();
        assert_eq!(url.as_str(), "https://example.test/v0.1.0-beta.10/latest.json");
    }

    #[test]
    fn skipped_version_not_offered_unless_forced() {
        let skipped = vec!["0.2.0".to_string()];
        assert!(is_skipped("0.2.0", &skipped));
        assert!(is_skipped("v0.2.0", &skipped));
        assert!(!is_skipped("0.2.1", &skipped));
        // `check(force)` offers a skipped version only when forced:
        let offered = |version: &str, force: bool| force || !is_skipped(version, &skipped);
        assert!(!offered("0.2.0", false));
        assert!(offered("0.2.0", true));
    }

    #[test]
    fn pre_update_backup_named_with_schema() {
        let db = Db::open_in_memory().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let now = chrono::NaiveDate::from_ymd_opt(2026, 12, 10).unwrap().and_hms_opt(9, 8, 7).unwrap();
        let path = db.with(|c| db::backup::pre_update(c, dir.path(), SCHEMA_VERSION, now)).unwrap();
        assert_eq!(
            path.file_name().unwrap().to_str().unwrap(),
            format!("pre-update-v{SCHEMA_VERSION}-20261210-090807.sqlite")
        );
        assert!(path.exists());
    }

    #[test]
    fn previous_release_picks_newest_older_with_installer() {
        let rels = vec![
            rel("v0.2.0-beta.2", true, &["T_0.2.0-beta.2_x64-setup.exe"]),
            rel("v0.2.0-beta.1", true, &["T_0.2.0-beta.1_x64-setup.exe"]),
            rel("v0.1.0", false, &["T_0.1.0_x64-setup.exe"]),
        ];
        let (r, a) = previous_release("0.2.0-beta.2", false, &rels).unwrap();
        assert_eq!(r.tag_name, "v0.2.0-beta.1");
        assert!(a.name.ends_with("-setup.exe"));
        // Stable build without beta: prereleases are skipped.
        assert_eq!(previous_release("0.3.0", false, &rels).unwrap().0.tag_name, "v0.1.0");
        assert!(previous_release("0.1.0", false, &rels).is_none());
    }

    fn names(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn restore_decision() {
        let m = RestoreMarker { from_version: "0.2.0".into(), schema_version: 2 };
        let backups = names(&[
            "pre-update-v1-20261201-000000.sqlite",
            "pre-update-v1-20261205-000000.sqlite",
            "pre-update-v2-20261209-000000.sqlite",
            "daily-2026-12-09.sqlite",
        ]);
        // Running build has schema 1, DB was at 2: restore newest backup it understands.
        assert_eq!(pick_restore(&m, 1, &backups).unwrap(), "pre-update-v1-20261205-000000.sqlite");
        // Running build is as new as the one left: nothing to do.
        assert!(pick_restore(&m, 2, &backups).is_none());
        // No usable backup.
        assert!(pick_restore(&m, 1, &names(&["pre-update-v2-20261209-000000.sqlite"])).is_none());
    }

    #[test]
    fn restore_on_launch_swaps_database_and_consumes_marker() {
        let dir = tempfile::tempdir().unwrap();
        let backups = dir.path().join("backups");
        std::fs::create_dir_all(&backups).unwrap();
        std::fs::write(backups.join("pre-update-v1-20261205-000000.sqlite"), b"old").unwrap();
        std::fs::write(dir.path().join("transtato.sqlite"), b"new").unwrap();
        write_marker_with(dir.path(), 2);
        let restored = restore_on_launch(dir.path(), 1).unwrap();
        assert!(restored.is_some());
        assert_eq!(std::fs::read(dir.path().join("transtato.sqlite")).unwrap(), b"old");
        assert_eq!(std::fs::read(dir.path().join("transtato.sqlite.before-restore")).unwrap(), b"new");
        assert!(!dir.path().join(MARKER_FILE).exists());

        // No marker: nothing happens.
        assert!(restore_on_launch(dir.path(), 1).unwrap().is_none());
    }

    fn write_marker_with(dir: &Path, schema: u32) {
        let m = RestoreMarker { from_version: "0.2.0".into(), schema_version: schema };
        std::fs::write(dir.join(MARKER_FILE), serde_json::to_string(&m).unwrap()).unwrap();
    }
}
