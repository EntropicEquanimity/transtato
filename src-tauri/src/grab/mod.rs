//! Grabbing chapters from the built-in browser (spec §6.3).
//!
//! `grab()` runs the extractor inside the browser webview. The page reports back through
//! `grab_result`, the only command remote pages may call, and only while a grab is waiting.
//! Cookies are never read, and scrambled text is detected, never decoded.

pub mod batch;
pub mod garble;

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use async_trait::async_trait;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::oneshot;

use crate::browser::tabs::{active_webview, is_tab_label};
use crate::browser::BrowserState;
use crate::db::Db;
use crate::db::library::{self, Chapter, Novel};
#[cfg(test)]
use crate::engines::langs::Lang;
use crate::error::{AppError, AppResult};
use batch::{BatchProgress, Grabber};
use garble::GarbleVerdict;

const READABILITY_JS: &str = include_str!("vendor/Readability.js");
const EXTRACT_JS: &str = include_str!("extract.js");
const PRELUDE_JS: &str = include_str!("sites/prelude.js");
const QIDIAN_JS: &str = include_str!("sites/qidian.js");
const JJWXC_JS: &str = include_str!("sites/jjwxc.js");

/// Per-site helpers: (host suffix, helper body). A host matches its suffix itself or any subdomain.
const SITES: &[(&str, &str)] = &[("qidian.com", QIDIAN_JS), ("jjwxc.net", JJWXC_JS)];

const EXTRACT_TIMEOUT: Duration = Duration::from_secs(20);
const LOAD_TIMEOUT: Duration = Duration::from_secs(15);
const POLITE_DELAY: Duration = Duration::from_secs(2);
const MAX_BATCH: u32 = 50;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GrabResult {
    pub url: String,
    pub title: String,
    pub paragraphs: Vec<String>,
    pub next_url: Option<String>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct GrabDone {
    pub result: GrabResult,
    pub verdict: GarbleVerdict,
    pub novel_id: Option<i64>,
    pub novel_title: Option<String>,
    /// Set when the chapter was saved (known novel, no garbled text, no split to ask about).
    pub chapter: Option<Chapter>,
    /// The chapter's length in characters.
    pub char_count: usize,
    /// How many parts the chapter would be split into, when it is longer than the split limit.
    /// A known novel's chapter is then not saved: the UI asks, then calls `save_grab`.
    pub split_parts: Option<usize>,
}

/// How many parts `paragraphs` would be split into at `limit` characters, if more than one.
pub fn split_parts_for(paragraphs: &[String], limit: usize) -> Option<usize> {
    let n = crate::db::split::split_paragraphs(paragraphs, limit).len();
    (n > 1).then_some(n)
}

fn total_chars(paragraphs: &[String]) -> usize {
    paragraphs.iter().map(|p| crate::db::split::char_count(p)).sum()
}

/// Per-site helper that overrides the generic extractor, chosen by the page's host.
fn site_helper(page_url: &str) -> Option<&'static str> {
    let host = url::Url::parse(page_url)
        .ok()?
        .host_str()?
        .to_ascii_lowercase();
    SITES
        .iter()
        .find(|(suffix, _)| host == *suffix || host.ends_with(&format!(".{suffix}")))
        .map(|(_, js)| *js)
}

/// The script evaluated in the browser webview for one grab.
pub fn build_script(page_url: &str) -> String {
    let site = site_helper(page_url).unwrap_or("return null;");
    format!(
        "(function () {{\n{READABILITY_JS}\n;\n{PRELUDE_JS}\n;\nvar __site = (function () {{\n{site}\n}})();\n{EXTRACT_JS}\n}})();"
    )
}

fn match_key(url: &str) -> String {
    let s = url.trim();
    let s = s.split_once("://").map(|(_, rest)| rest).unwrap_or(s);
    let s = s.strip_prefix("www.").unwrap_or(s);
    s.to_ascii_lowercase()
}

/// The novel whose `book_url_prefix` is the longest prefix of `url`.
pub fn match_novel(url: &str, novels: &[Novel]) -> Option<i64> {
    let key = match_key(url);
    novels
        .iter()
        .filter_map(|n| {
            let p = n.book_url_prefix.as_deref().map(match_key)?;
            (!p.is_empty() && key.starts_with(&p)).then_some((p.len(), n.id))
        })
        .max_by_key(|(len, _)| *len)
        .map(|(_, id)| id)
}

/// Saves a grab into a novel. A page grabbed before gets a new raw version (drafts kept);
/// a new page becomes the chapter after the novel's last. A chapter over the split limit is
/// split into parts when `split` is set, and kept whole otherwise.
pub fn save_grab_to(
    conn: &mut Connection,
    novel_id: i64,
    r: &GrabResult,
    split: bool,
) -> AppResult<Chapter> {
    let existing: Option<i32> = conn
        .query_row(
            "SELECT number FROM chapters WHERE novel_id = ?1 AND url = ?2 ORDER BY number LIMIT 1",
            params![novel_id, r.url],
            |row| row.get(0),
        )
        .optional()?;
    let number = match existing {
        Some(n) => n,
        None => library::next_chapter_number(conn, novel_id)?,
    };
    let limit = if split { library::commands::split_limit(conn)? } else { 0 };
    let parts = library::save_raw_chapter_parts(
        conn,
        novel_id,
        number,
        r.title.trim(),
        Some(&r.url),
        &r.paragraphs,
        limit,
    )?;
    parts
        .into_iter()
        .next()
        .ok_or_else(|| AppError::Invalid("Nothing to save.".into()))
}

/// The grab that is waiting for its page: who runs it and where it was asked.
struct PendingGrab {
    tx: oneshot::Sender<GrabResult>,
    /// The tab webview's label.
    label: String,
}

/// Whether a grab result may be accepted: it must come from the tab that was asked, and the
/// page's reported address must be on the same host as that tab's current address.
pub fn check_report(
    asked_label: &str,
    from_label: &str,
    tab_url: &str,
    reported_url: &str,
) -> Result<(), &'static str> {
    if asked_label != from_label {
        return Err("Not the tab being grabbed");
    }
    let host = |u: &str| {
        url::Url::parse(u)
            .ok()
            .and_then(|u| u.host_str().map(|h| h.to_ascii_lowercase()))
    };
    match (host(tab_url), host(reported_url)) {
        (Some(a), Some(b)) if a == b => Ok(()),
        _ => Err("The page address doesn't match the tab"),
    }
}

#[derive(Default)]
pub struct GrabState {
    pending: Mutex<Option<PendingGrab>>,
    busy: AtomicBool,
    stop: AtomicBool,
}

/// Clears the busy flag when a grab or batch ends, however it ends.
struct BusyGuard(AppHandle);

impl BusyGuard {
    fn take(app: &AppHandle) -> AppResult<Self> {
        let state = app.state::<GrabState>();
        if state.busy.swap(true, Ordering::SeqCst) {
            return Err(AppError::Invalid(
                "Already grabbing. Wait for it to finish or press Stop.".into(),
            ));
        }
        Ok(BusyGuard(app.clone()))
    }
}

impl Drop for BusyGuard {
    fn drop(&mut self) {
        self.0
            .state::<GrabState>()
            .busy
            .store(false, Ordering::SeqCst);
    }
}

fn browser_url(app: &AppHandle) -> Result<String, String> {
    let view = active_webview(app).ok_or("Open a chapter page first.")?;
    view.url().map(|u| u.to_string()).map_err(|e| e.to_string())
}

/// Runs the extractor in the browser webview and waits for the page to report back.
async fn extract_page(app: &AppHandle) -> Result<GrabResult, String> {
    let view = active_webview(app).ok_or("Open a chapter page first.")?;
    let url = view.url().map_err(|e| e.to_string())?;
    let (tx, rx) = oneshot::channel();
    *app.state::<GrabState>().pending.lock().unwrap() =
        Some(PendingGrab { tx, label: view.label().to_string() });
    if let Err(e) = view.eval(build_script(url.as_str())) {
        app.state::<GrabState>().pending.lock().unwrap().take();
        return Err(e.to_string());
    }
    match tokio::time::timeout(EXTRACT_TIMEOUT, rx).await {
        Ok(Ok(result)) => Ok(result),
        _ => {
            app.state::<GrabState>().pending.lock().unwrap().take();
            Err(
                "The page didn't answer. Wait until it has finished loading and try again. \
                 Only secure (https) pages can be grabbed."
                    .into(),
            )
        }
    }
}

fn novels(app: &AppHandle) -> AppResult<Vec<Novel>> {
    let db = app.state::<Db>();
    Ok(db
        .with(|c| library::list_novels(c))?
        .into_iter()
        .map(|s| s.novel)
        .collect())
}

/// Called by the extractor script inside the browser webview.
#[tauri::command]
pub fn grab_result(
    webview: tauri::Webview,
    state: tauri::State<'_, GrabState>,
    result: GrabResult,
) -> Result<(), AppError> {
    if !is_tab_label(webview.label()) {
        return Err(AppError::Invalid("Not allowed here".into()));
    }
    // Ignore pages that report without being asked; refuse any tab but the one grabbed.
    let tab_url = webview.url().map(|u| u.to_string()).unwrap_or_default();
    let mut pending = state.pending.lock().unwrap();
    if let Some(p) = pending.as_ref() {
        check_report(&p.label, webview.label(), &tab_url, &result.url)
            .map_err(|m| AppError::Invalid(m.into()))?;
        if let Some(p) = pending.take() {
            let _ = p.tx.send(result);
        }
    }
    Ok(())
}

/// Grabs the chapter open in the browser. Saves it when the novel is known and the text
/// is clean; otherwise the UI asks which novel it belongs to (then calls `save_grab`).
/// With `as_summary` nothing is saved here and the text is never split: the UI saves it
/// with `save_grab_summary` once the novel is known.
#[tauri::command]
pub async fn grab(app: AppHandle, as_summary: bool) -> Result<GrabDone, AppError> {
    let _busy = BusyGuard::take(&app)?;
    let result = extract_page(&app).await.map_err(AppError::Invalid)?;
    if result.paragraphs.is_empty() {
        return Err(AppError::Invalid(
            "Couldn't find any chapter text on this page.".into(),
        ));
    }
    let novels = novels(&app)?;
    let novel = match_novel(&result.url, &novels).and_then(|id| novels.iter().find(|n| n.id == id));
    let lang = novel
        .map(|n| n.source_lang)
        .unwrap_or_else(|| garble::guess_lang(&result.paragraphs));
    let verdict = garble::check(&result.paragraphs, lang);
    let limit = app.state::<Db>().with(|c| library::commands::split_limit(c))?;
    let split_parts = if as_summary { None } else { split_parts_for(&result.paragraphs, limit) };
    let chapter = match (novel, &verdict, split_parts) {
        (Some(n), GarbleVerdict::Ok, None) if !as_summary => Some(
            app.state::<Db>()
                .with(|c| save_grab_to(c, n.id, &result, true))?,
        ),
        _ => None,
    };
    let done = GrabDone {
        char_count: total_chars(&result.paragraphs),
        split_parts,
        result,
        verdict,
        novel_id: novel.map(|n| n.id),
        novel_title: novel.map(|n| {
            if n.title_en.is_empty() {
                n.title_src.clone()
            } else {
                n.title_en.clone()
            }
        }),
        chapter,
    };
    let _ = app.emit_to("main", "grab-done", &done);
    Ok(done)
}

/// Saves a grab after the user picked or created its novel. A `book_url_prefix` is stored on
/// the novel so later grabs from the same book find it without asking.
#[tauri::command]
pub fn save_grab(
    db: tauri::State<'_, Db>,
    novel_id: i64,
    result: GrabResult,
    book_url_prefix: Option<String>,
    split: bool,
) -> Result<Chapter, AppError> {
    db.with(|c| assign_and_save(c, novel_id, &result, book_url_prefix.as_deref(), split))
}

/// Saves a grab as the novel's summary page (replacing the text of an existing one).
#[tauri::command]
pub fn save_grab_summary(
    db: tauri::State<'_, Db>,
    novel_id: i64,
    result: GrabResult,
    book_url_prefix: Option<String>,
) -> Result<Chapter, AppError> {
    db.with(|c| {
        check_and_store_prefix(c, novel_id, &result, book_url_prefix.as_deref())?;
        library::save_summary(c, novel_id, result.title.trim(), &result.paragraphs)
    })
}

fn assign_and_save(
    conn: &mut Connection,
    novel_id: i64,
    result: &GrabResult,
    book_url_prefix: Option<&str>,
    split: bool,
) -> AppResult<Chapter> {
    check_and_store_prefix(conn, novel_id, result, book_url_prefix)?;
    save_grab_to(conn, novel_id, result, split)
}

fn check_and_store_prefix(
    conn: &mut Connection,
    novel_id: i64,
    result: &GrabResult,
    book_url_prefix: Option<&str>,
) -> AppResult<()> {
    let novel = library::get_novel(conn, novel_id)?;
    if let GarbleVerdict::Garbled { reason } = garble::check(&result.paragraphs, novel.source_lang)
    {
        return Err(AppError::Invalid(reason));
    }
    if let Some(prefix) = book_url_prefix.map(str::trim).filter(|p| !p.is_empty()) {
        conn.execute(
            "UPDATE novels SET book_url_prefix = ?1 WHERE id = ?2",
            params![prefix, novel_id],
        )?;
    }
    Ok(())
}

struct AppGrabber {
    app: AppHandle,
    novel_id: i64,
    split: bool,
}

#[async_trait]
impl Grabber for AppGrabber {
    async fn extract(&mut self) -> Result<GrabResult, String> {
        extract_page(&self.app).await
    }

    async fn save(&mut self, result: &GrabResult) -> Result<(), String> {
        self.app
            .state::<Db>()
            .with(|c| save_grab_to(c, self.novel_id, result, self.split))
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    async fn open(&mut self, url: &str) -> Result<(), String> {
        let parsed: url::Url = url
            .parse()
            .map_err(|_| "The next-chapter link is broken.".to_string())?;
        let mut loads = self.app.state::<BrowserState>().subscribe_loads();
        loads.borrow_and_update();
        let view = active_webview(&self.app).ok_or("The browser was closed.")?;
        view.navigate(parsed).map_err(|e| e.to_string())?;
        // Carry on after the timeout too: a slow page may still have its text.
        let _ = tokio::time::timeout(LOAD_TIMEOUT, loads.changed()).await;
        tokio::time::sleep(POLITE_DELAY).await;
        Ok(())
    }

    fn stop_requested(&self) -> bool {
        self.app.state::<GrabState>().stop.load(Ordering::SeqCst)
    }

    fn progress(&mut self, progress: &BatchProgress) {
        let _ = self.app.emit_to("main", "batch-progress", progress);
    }
}

/// Grabs the open chapter and the ones after it, `n` in all. Progress arrives as
/// `batch-progress` events; the last one has `finished: true`.
#[tauri::command]
pub async fn grab_next(app: AppHandle, n: u32, split: bool) -> Result<(), AppError> {
    if n == 0 || n > MAX_BATCH {
        return Err(AppError::Invalid(format!(
            "Pick between 1 and {MAX_BATCH} chapters."
        )));
    }
    let busy = BusyGuard::take(&app)?;
    let url = browser_url(&app).map_err(AppError::Invalid)?;
    let novels = novels(&app)?;
    let novel = match_novel(&url, &novels)
        .and_then(|id| novels.into_iter().find(|n| n.id == id))
        .ok_or_else(|| {
            AppError::Invalid(
                "Grab this chapter first so Transtato knows which novel it belongs to.".into(),
            )
        })?;
    app.state::<GrabState>().stop.store(false, Ordering::SeqCst);
    let app2 = app.clone();
    tauri::async_runtime::spawn(async move {
        let _busy = busy;
        let mut grabber = AppGrabber {
            app: app2,
            novel_id: novel.id,
            split,
        };
        batch::run_batch(&mut grabber, n, novel.source_lang).await;
    });
    Ok(())
}

#[tauri::command]
pub fn stop_grab(state: tauri::State<'_, GrabState>) {
    state.stop.store(true, Ordering::SeqCst);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn novel(id: i64, prefix: Option<&str>) -> Novel {
        Novel {
            id,
            title_src: format!("书{id}"),
            title_en: String::new(),
            source_lang: Lang::Zh,
            site: "example".into(),
            book_url_prefix: prefix.map(String::from),
            updated_at: "2026-12-10".into(),
            status: library::NovelStatus::InProgress,
            acronym: String::new(),
            wp_category: String::new(),
            wp_tags: Vec::new(),
            chapter_type: "Chapter".into(),
        }
    }

    #[test]
    fn match_novel_longest_prefix() {
        let novels = vec![
            novel(1, Some("https://www.example.test/book/")),
            novel(2, Some("https://www.example.test/book/2041/")),
            novel(3, None),
            novel(4, Some("https://other.test/book/2041/")),
        ];
        assert_eq!(
            match_novel("https://www.example.test/book/2041/13", &novels),
            Some(2)
        );
        assert_eq!(
            match_novel("https://www.example.test/book/77/1", &novels),
            Some(1)
        );
        assert_eq!(
            match_novel("https://elsewhere.test/book/2041/13", &novels),
            None
        );
        // Scheme and "www." don't matter.
        assert_eq!(
            match_novel("http://example.test/book/2041/13", &novels),
            Some(2)
        );
    }

    #[test]
    fn match_novel_ignores_empty_prefix() {
        assert_eq!(match_novel("https://a.test/x", &[novel(1, Some(""))]), None);
    }

    #[test]
    fn check_report_binds_to_tab_and_host() {
        let ok = |a: &str, f: &str, t: &str, r: &str| check_report(a, f, t, r).is_ok();
        assert!(ok("browser-1", "browser-1", "https://a.test/x", "https://A.test/y"));
        assert!(!ok("browser-1", "browser-2", "https://a.test/x", "https://a.test/x"));
        assert!(!ok("browser-1", "browser-1", "https://a.test/x", "https://evil.test/x"));
        assert!(!ok("browser-1", "browser-1", "https://a.test/x", "not a url"));
        assert!(!ok("browser-1", "browser-1", "", "https://a.test/x"));
    }

    #[test]
    fn script_includes_the_shared_prelude_before_site_helpers() {
        for url in ["https://www.jjwxc.net/onebook.php?novelid=1&chapterid=1", "https://www.example.test/1"] {
            let s = build_script(url);
            let p = s.find(PRELUDE_JS).expect("prelude in script");
            assert!(p < s.find("var __site").unwrap());
        }
    }

    #[test]
    fn script_uses_site_helper_only_on_its_site() {
        assert!(build_script("https://www.qidian.com/chapter/1/2/").contains(QIDIAN_JS));
        assert!(!build_script("https://www.example.test/1").contains(QIDIAN_JS));
        assert!(build_script("https://www.jjwxc.net/onebook.php?novelid=1&chapterid=1").contains(JJWXC_JS));
        assert!(!build_script("https://www.qidian.com/chapter/1/2/").contains(JJWXC_JS));
        assert!(build_script("https://www.example.test/1").contains("grab_result"));
    }

    #[test]
    fn extractor_never_touches_cookies() {
        for js in [EXTRACT_JS, QIDIAN_JS, JJWXC_JS] {
            assert!(!js.contains("cookie"));
            assert!(!js.contains("localStorage"));
        }
    }

    fn grabbed(url: &str, first: &str) -> GrabResult {
        GrabResult {
            url: url.into(),
            title: "第一章".into(),
            paragraphs: vec![first.into(), "雪落下。".into(), "他走了。".into()],
            next_url: None,
        }
    }

    #[test]
    fn save_grab_to_reuses_chapter_for_same_url() {
        let db = Db::open_in_memory().unwrap();
        db.with(|c| {
            let n = library::create_novel(
                c,
                &library::NewNovel {
                    title_src: "书".into(),
                    title_en: String::new(),
                    source_lang: Lang::Zh,
                    site: "example".into(),
                    book_url_prefix: Some("https://example.test/book/1/".into()),
                },
            )?;
            let a = save_grab_to(
                c,
                n.id,
                &grabbed("https://example.test/book/1/1", "山门前。"),
                true,
            )?;
            let b = save_grab_to(c, n.id, &grabbed("https://example.test/book/1/2", "老人。"), true)?;
            let again = save_grab_to(
                c,
                n.id,
                &grabbed("https://example.test/book/1/1", "山门前有雪。"),
                true,
            )?;
            assert_eq!(a.number, 1);
            assert_eq!(b.number, 2);
            assert_eq!(again.number, 1);
            assert_eq!(again.id, a.id);
            assert_eq!(again.raw_version, 2);
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn assign_and_save_stores_prefix_and_refuses_garbled() {
        let db = Db::open_in_memory().unwrap();
        db.with(|c| {
            let n = library::create_novel(
                c,
                &library::NewNovel {
                    title_src: "书".into(),
                    title_en: String::new(),
                    source_lang: Lang::Zh,
                    site: "example".into(),
                    book_url_prefix: None,
                },
            )?;
            let mut bad = grabbed(
                "https://example.test/book/9/1",
                "\u{E001}\u{E002}\u{E003}\u{E004}",
            );
            bad.paragraphs.truncate(1);
            assert!(assign_and_save(c, n.id, &bad, None, true).is_err());
            let ch = assign_and_save(
                c,
                n.id,
                &grabbed("https://example.test/book/9/1", "山门。"),
                Some("https://example.test/book/9/"),
                true,
            )?;
            assert_eq!(ch.number, 1);
            let novels: Vec<Novel> = library::list_novels(c)?
                .into_iter()
                .map(|s| s.novel)
                .collect();
            assert_eq!(
                match_novel("https://example.test/book/9/2", &novels),
                Some(n.id)
            );
            Ok(())
        })
        .unwrap();
    }

    fn long_grab(url: &str) -> GrabResult {
        GrabResult {
            url: url.into(),
            title: "长章".into(),
            paragraphs: (0..6).map(|i| format!("{i}{}", "雪".repeat(999))).collect(),
            next_url: None,
        }
    }

    #[test]
    fn split_parts_for_counts_parts_only_over_the_limit() {
        let r = long_grab("https://example.test/book/3/1");
        assert_eq!(total_chars(&r.paragraphs), 6000);
        assert_eq!(split_parts_for(&r.paragraphs, 4000), Some(2));
        assert_eq!(split_parts_for(&r.paragraphs, 6000), None);
        assert_eq!(split_parts_for(&r.paragraphs, 0), None);
        assert_eq!(split_parts_for(&grabbed("u", "山门。").paragraphs, 4000), None);
    }

    #[test]
    fn split_flag_decides_whether_a_long_chapter_is_split() {
        let db = Db::open_in_memory().unwrap();
        db.with(|c| {
            let n = library::create_novel(
                c,
                &library::NewNovel {
                    title_src: "书".into(),
                    title_en: String::new(),
                    source_lang: Lang::Zh,
                    site: "example".into(),
                    book_url_prefix: None,
                },
            )?;
            let limit = library::commands::split_limit(c)?;
            assert_eq!(limit, 4000);
            let whole = save_grab_to(c, n.id, &long_grab("https://example.test/book/3/1"), false)?;
            assert_eq!(whole.part, None);
            let count = |c: &Connection| -> i64 {
                c.query_row("SELECT COUNT(*) FROM chapters WHERE novel_id = ?1", [n.id], |r| r.get(0))
                    .unwrap()
            };
            assert_eq!(count(c), 1);
            let first = save_grab_to(c, n.id, &long_grab("https://example.test/book/3/2"), true)?;
            assert_eq!(first.part, Some(1));
            assert_eq!(count(c), 3);
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn grab_result_json_shape() {
        let json = serde_json::to_string(&grabbed("https://x.test/1", "a")).unwrap();
        assert!(json.contains("\"nextUrl\""));
    }
}
