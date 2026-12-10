//! The built-in browser: one child webview per tab (labelled `browser-<id>`, see `tabs`)
//! inside window `main`, shown in place of the app's pages below the Browse toolbar.

#[cfg(test)]
mod capabilities_test;
pub mod popup;
pub mod tabs;

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, LogicalPosition, LogicalSize, Manager};
use tokio::sync::watch;

use crate::error::{AppError, AppResult};

/// Setting key: wipe the browser profile when the app closes.
pub const FORGET_ON_CLOSE_KEY: &str = "forgetLoginsOnClose";
/// Left behind when the profile couldn't be deleted at exit; the next start deletes it.
const WIPE_MARKER: &str = "browser-profile.wipe";

/// Where the browser keeps cookies and sign-ins, inside the app's data folder.
pub fn browser_profile_dir(app_data: &Path) -> PathBuf {
    app_data.join("browser-profile")
}

pub(crate) fn profile_dir_for(app: &AppHandle) -> PathBuf {
    browser_profile_dir(&app.path().app_data_dir().unwrap_or_default())
}

/// Turns what the user typed in the address bar into a URL. A bare host gets `https://`.
pub fn normalize_url(input: &str) -> AppResult<url::Url> {
    let t = input.trim();
    if t.is_empty() {
        return Err(AppError::Invalid("Type a web address first.".into()));
    }
    let with_scheme = if t.contains("://") || t.starts_with("about:") {
        t.to_string()
    } else {
        format!("https://{t}")
    };
    let url: url::Url = with_scheme
        .parse()
        .map_err(|_| AppError::Invalid("That doesn't look like a web address.".into()))?;
    match url.scheme() {
        "https" | "http" | "about" => Ok(url),
        _ => Err(AppError::Invalid(
            "Only web pages (https) can be opened here.".into(),
        )),
    }
}

/// Where the browser sits inside the main window, in logical pixels.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Bounds {
    pub top: f64,
    pub left: f64,
    /// Space left free under the page (for a pop-up the page view would otherwise cover).
    pub bottom: f64,
}

pub struct BrowserState {
    bounds: Mutex<Bounds>,
    /// Bumped every time the active tab finishes loading a page.
    pub(crate) loads: watch::Sender<u64>,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CurrentPage {
    pub url: String,
    pub title: String,
}

impl Default for BrowserState {
    fn default() -> Self {
        Self {
            bounds: Mutex::new(Bounds {
                top: 52.0,
                left: 220.0,
                bottom: 0.0,
            }),
            loads: watch::channel(0).0,
        }
    }
}

impl BrowserState {
    pub fn subscribe_loads(&self) -> watch::Receiver<u64> {
        self.loads.subscribe()
    }
}

pub(crate) fn bounds(app: &AppHandle) -> Bounds {
    *app.state::<BrowserState>().bounds.lock().unwrap()
}

/// Position and size every tab's webview below the toolbar, filling the rest of the window.
pub fn layout_browser(app: &AppHandle) {
    let Some(win) = app.get_window("main") else {
        return;
    };
    let (Ok(size), Ok(scale)) = (win.inner_size(), win.scale_factor()) else {
        return;
    };
    let b = bounds(app);
    let w = size.width as f64 / scale;
    let h = size.height as f64 / scale;
    for id in tabs::all_tab_ids(app) {
        let Some(view) = app.get_webview(&tabs::tab_label(id)) else {
            continue;
        };
        let _ = view.set_position(LogicalPosition::new(b.left, b.top));
        let _ = view.set_size(LogicalSize::new(
            (w - b.left).max(1.0),
            (h - b.top - b.bottom).max(1.0),
        ));
    }
}

/// Opens Qidian's new-tab links in place (see docs/notes/qidian-left-click.md).
pub(crate) const SAME_TAB_JS: &str = include_str!("same_tab.js");

/// Async on purpose: a sync command runs on the main thread, and creating the webview
/// there deadlocks on Windows (see capabilities_test::webview_creating_commands_are_async).
/// Navigates the active tab (creating a tab if there are none).
#[tauri::command]
pub async fn open_url(app: AppHandle, url: String) -> Result<(), AppError> {
    let parsed = normalize_url(&url)?;
    tabs::navigate_active(&app, parsed)
}

/// Async: showing a tab may create its webview.
#[tauri::command]
pub async fn show_view(app: AppHandle, view: String) -> Result<(), AppError> {
    let browse = match view.as_str() {
        "browse" => true,
        "app" => false,
        other => return Err(AppError::Invalid(format!("Unknown view: {other}"))),
    };
    tabs::set_browsing(&app, browse)?;
    let _ = app.emit_to(
        "main",
        "view-changed",
        if browse { "browse" } else { "app" },
    );
    Ok(())
}

/// The active tab's page, if there is a tab.
#[tauri::command]
pub fn browser_current(app: AppHandle) -> Option<CurrentPage> {
    tabs::active_page(&app)
}

/// The UI reports where the browser should start: below the real toolbar height (`top`)
/// and right of the sidebar (`left`), in CSS pixels. `bottom` leaves that much room under
/// the page (0 when left out).
#[tauri::command]
pub fn set_browser_top(
    app: AppHandle,
    state: tauri::State<'_, BrowserState>,
    top: f64,
    left: Option<f64>,
    bottom: Option<f64>,
) -> Result<(), AppError> {
    if !top.is_finite() || top < 0.0 {
        return Err(AppError::Invalid("Bad toolbar height".into()));
    }
    {
        let mut b = state.bounds.lock().unwrap();
        b.top = top;
        if let Some(l) = left.filter(|l| l.is_finite() && *l >= 0.0) {
            b.left = l;
        }
        b.bottom = bottom.filter(|v| v.is_finite() && *v >= 0.0).unwrap_or(0.0);
    }
    layout_browser(&app);
    Ok(())
}

#[tauri::command]
pub async fn browser_nav(app: AppHandle, action: String) -> Result<(), AppError> {
    let js = match action.as_str() {
        "back" => "history.back()",
        "forward" => "history.forward()",
        "reload" => "location.reload()",
        other => return Err(AppError::Invalid(format!("Unknown action: {other}"))),
    };
    let v = tabs::active_webview(&app)
        .ok_or_else(|| AppError::Invalid("Open a page first.".into()))?;
    v.eval(js).map_err(|e| AppError::Invalid(e.to_string()))
}

/// Opens the browser's developer tools. Does nothing in release builds.
#[tauri::command]
pub fn open_devtools(app: AppHandle) -> Result<(), AppError> {
    let v = tabs::active_webview(&app)
        .ok_or_else(|| AppError::Invalid("Open a page first.".into()))?;
    #[cfg(debug_assertions)]
    v.open_devtools();
    #[cfg(not(debug_assertions))]
    let _ = v;
    Ok(())
}

fn remove_profile_with_retries(dir: &Path, tries: u32, wait: Duration) -> std::io::Result<()> {
    let mut last = None;
    for _ in 0..tries {
        std::thread::sleep(wait);
        match std::fs::remove_dir_all(dir) {
            Ok(()) => return Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(e) => last = Some(e),
        }
    }
    Err(last.unwrap_or_else(|| std::io::Error::other("not deleted")))
}

/// Signs out of every site: closes the browser and deletes its profile folder.
#[tauri::command]
pub async fn forget_logins(app: AppHandle) -> Result<(), AppError> {
    tabs::close_all_webviews(&app);
    let _ = app.emit_to("main", "view-changed", "app");
    let dir = profile_dir_for(&app);
    tauri::async_runtime::spawn_blocking(move || {
        remove_profile_with_retries(&dir, 10, Duration::from_millis(500))
            .map_err(|e| AppError::Io(format!("Couldn't clear the browser's sign-ins: {e}")))
    })
    .await
    .map_err(|e| AppError::Invalid(e.to_string()))?
}

/// At startup: finish a wipe that couldn't complete when the app last closed.
pub fn on_startup(app_data: &Path) {
    let marker = app_data.join(WIPE_MARKER);
    if marker.exists() {
        let dir = browser_profile_dir(app_data);
        if remove_profile_with_retries(&dir, 1, Duration::ZERO).is_ok() {
            let _ = std::fs::remove_file(marker);
        }
    }
}

/// At exit: wipe the profile if the user asked to forget logins on close.
pub fn on_exit(app: &AppHandle) {
    let forget = app
        .try_state::<crate::db::Db>()
        .and_then(|db| {
            db.with(|c| crate::db::settings::get(c, FORGET_ON_CLOSE_KEY))
                .ok()
                .flatten()
        })
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    if !forget {
        return;
    }
    tabs::close_all_webviews(app);
    let Ok(app_data) = app.path().app_data_dir() else {
        return;
    };
    let dir = browser_profile_dir(&app_data);
    if remove_profile_with_retries(&dir, 4, Duration::from_millis(250)).is_err() {
        // The browser process may still hold files; finish on the next start.
        let _ = std::fs::write(app_data.join(WIPE_MARKER), b"");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn browser_profile_dir_under_app_data() {
        let base =
            Path::new("C:/Users/someone/AppData/Roaming/io.github.entropicequanimity.transtato");
        let dir = browser_profile_dir(base);
        assert!(dir.starts_with(base));
        assert!(dir.ends_with("browser-profile"));
    }

    #[test]
    fn normalize_url_adds_https_to_bare_host() {
        assert_eq!(
            normalize_url("www.qidian.com").unwrap().as_str(),
            "https://www.qidian.com/"
        );
        assert_eq!(
            normalize_url(" https://a.b/c ").unwrap().as_str(),
            "https://a.b/c"
        );
    }

    #[test]
    fn normalize_url_refuses_other_schemes_and_empty() {
        assert!(normalize_url("").is_err());
        assert!(normalize_url("file:///C:/x.txt").is_err());
        assert!(normalize_url("javascript:alert(1)").is_err());
    }

    #[test]
    fn startup_finishes_a_pending_wipe() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = browser_profile_dir(tmp.path());
        std::fs::create_dir_all(dir.join("Default")).unwrap();
        std::fs::write(tmp.path().join(WIPE_MARKER), b"").unwrap();
        on_startup(tmp.path());
        assert!(!dir.exists());
        assert!(!tmp.path().join(WIPE_MARKER).exists());
    }
}
