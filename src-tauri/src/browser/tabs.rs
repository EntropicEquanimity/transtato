//! Browser tabs: one child webview per tab (label `browser-<id>`), only the active one
//! visible. Tab records live in memory and in the `tabs` table; webviews are created
//! lazily (the active tab when Browse is first shown, the rest when first activated).
//!
//! Every command here that creates, closes, shows, hides or navigates a webview is
//! `async`: a sync command runs on the main thread, and creating a webview there
//! deadlocks on Windows (see capabilities_test::webview_creating_commands_are_async).
//! Never hold the state lock across a webview call: the webview's own handlers lock it.

use std::sync::Mutex;

use rusqlite::{params, Connection};
use serde::Serialize;
use tauri::webview::{PageLoadEvent, WebviewBuilder};
use tauri::{AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, Webview, WebviewUrl};

use super::{normalize_url, popup, profile_dir_for, BrowserState, CurrentPage};
use crate::db::Db;
use crate::error::{AppError, AppResult};

/// How many closed tabs "reopen closed tab" remembers.
const CLOSED_CAP: usize = 20;
const BLANK: &str = "about:blank";

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TabInfo {
    pub id: i64,
    pub url: String,
    pub title: String,
    pub active: bool,
    /// Whether the tab's webview exists yet.
    pub loaded: bool,
}

pub fn tab_label(id: i64) -> String {
    format!("browser-{id}")
}

/// True for `browser-<number>`: the labels of tab webviews.
pub fn is_tab_label(label: &str) -> bool {
    label
        .strip_prefix("browser-")
        .is_some_and(|r| r.parse::<i64>().is_ok())
}

/// The tab to show after closing `closing`: its right neighbour, else the left one.
pub fn next_active_after_close(tabs: &[TabInfo], closing: i64) -> Option<i64> {
    let i = tabs.iter().position(|t| t.id == closing)?;
    tabs.get(i + 1)
        .or_else(|| i.checked_sub(1).and_then(|l| tabs.get(l)))
        .map(|t| t.id)
}

/// Exactly one active tab: the first when none is, the first of several when many are.
pub fn normalize_restored(mut tabs: Vec<TabInfo>) -> Vec<TabInfo> {
    let keep = tabs.iter().position(|t| t.active).unwrap_or(0);
    for (i, t) in tabs.iter_mut().enumerate() {
        t.active = i == keep;
        t.loaded = false;
    }
    tabs
}

// ---- Persistence ----

pub fn load_tabs(conn: &Connection) -> AppResult<Vec<TabInfo>> {
    let mut stmt =
        conn.prepare("SELECT id, url, title, active FROM tabs ORDER BY position, id")?;
    let rows = stmt.query_map([], |r| {
        Ok(TabInfo {
            id: r.get(0)?,
            url: r.get(1)?,
            title: r.get(2)?,
            active: r.get::<_, i64>(3)? != 0,
            loaded: false,
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

/// Replaces the saved tabs with `tabs`, in order.
pub fn save_tabs(conn: &mut Connection, tabs: &[TabInfo]) -> AppResult<()> {
    let tx = conn.transaction()?;
    tx.execute("DELETE FROM tabs", [])?;
    for (i, t) in tabs.iter().enumerate() {
        tx.execute(
            "INSERT INTO tabs (id, url, title, position, active) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![t.id, t.url, t.title, i as i64, t.active as i64],
        )?;
    }
    Ok(tx.commit()?)
}

// ---- State ----

#[derive(Debug, Clone)]
struct ClosedTab {
    url: String,
    title: String,
    index: usize,
}

#[derive(Default)]
struct Inner {
    tabs: Vec<TabInfo>,
    next_id: i64,
    closed: Vec<ClosedTab>,
    /// Whether the Browse page is showing (so the active tab's webview should be visible).
    browsing: bool,
}

#[derive(Default)]
pub struct TabsState {
    inner: Mutex<Inner>,
}

fn with_inner<T>(app: &AppHandle, f: impl FnOnce(&mut Inner) -> T) -> T {
    let state = app.state::<TabsState>();
    let mut g = state.inner.lock().unwrap();
    f(&mut g)
}

/// The tabs as the UI sees them (`loaded` reflects which webviews exist right now).
pub fn snapshot(app: &AppHandle) -> Vec<TabInfo> {
    let mut tabs = with_inner(app, |i| i.tabs.clone());
    for t in &mut tabs {
        t.loaded = app.get_webview(&tab_label(t.id)).is_some();
    }
    tabs
}

fn persist(app: &AppHandle) {
    if let Some(db) = app.try_state::<Db>() {
        // Snapshot inside the db lock, so two concurrent saves can't land out of order.
        if let Err(e) = db.with(|c| {
            let tabs = with_inner(app, |i| i.tabs.clone());
            save_tabs(c, &tabs)
        }) {
            eprintln!("[transtato] couldn't save tabs: {e}");
        }
    }
}

fn emit_tabs(app: &AppHandle) {
    let _ = app.emit_to("main", "tabs-changed", snapshot(app));
}

fn changed(app: &AppHandle) {
    persist(app);
    emit_tabs(app);
}

pub fn active_id(app: &AppHandle) -> Option<i64> {
    with_inner(app, |i| i.tabs.iter().find(|t| t.active).map(|t| t.id))
}

/// The active tab's webview, if it has been created.
pub fn active_webview(app: &AppHandle) -> Option<Webview> {
    app.get_webview(&tab_label(active_id(app)?))
}

pub fn all_tab_ids(app: &AppHandle) -> Vec<i64> {
    with_inner(app, |i| i.tabs.iter().map(|t| t.id).collect())
}

pub fn active_page(app: &AppHandle) -> Option<CurrentPage> {
    with_inner(app, |i| {
        i.tabs.iter().find(|t| t.active).map(|t| CurrentPage {
            url: t.url.clone(),
            title: t.title.clone(),
        })
    })
}

/// At start-up, after the database is open: bring back the saved tabs (no webviews yet).
pub fn restore(app: &AppHandle) {
    let saved = app
        .try_state::<Db>()
        .and_then(|db| db.with(|c| load_tabs(c)).ok())
        .unwrap_or_default();
    let tabs = normalize_restored(saved);
    with_inner(app, |i| {
        i.next_id = tabs.iter().map(|t| t.id).max().unwrap_or(0) + 1;
        i.tabs = tabs;
    });
}

fn update_tab(app: &AppHandle, id: i64, f: impl FnOnce(&mut TabInfo)) -> bool {
    let active = with_inner(app, |i| {
        i.tabs.iter_mut().find(|t| t.id == id).map(|t| {
            f(t);
            t.active
        })
    });
    if active.is_some() {
        changed(app);
    }
    active.unwrap_or(false)
}

// ---- Webviews ----

/// Creates the tab's webview (hidden or not is the caller's business). No-op if it exists.
fn create_webview(app: &AppHandle, id: i64, url: url::Url) -> AppResult<()> {
    let label = tab_label(id);
    if app.get_webview(&label).is_some() {
        return Ok(());
    }
    let window = app
        .get_window("main")
        .ok_or_else(|| AppError::NotFound("The main window".into()))?;
    let size = window
        .inner_size()
        .map_err(|e| AppError::Invalid(e.to_string()))?;
    let scale = window
        .scale_factor()
        .map_err(|e| AppError::Invalid(e.to_string()))?;
    let b = super::bounds(app);
    let w = size.width as f64 / scale;
    let h = size.height as f64 / scale;

    let nav_app = app.clone();
    let title_app = app.clone();
    let load_app = app.clone();
    let popup_app = app.clone();
    let builder = WebviewBuilder::new(&label, WebviewUrl::External(url))
        .data_directory(profile_dir_for(app))
        .on_navigation(move |u| {
            let s = u.to_string();
            if update_tab(&nav_app, id, |t| t.url = s.clone()) {
                let _ = nav_app.emit_to("main", "browser-url", &s);
            }
            true
        })
        .on_document_title_changed(move |_, title| {
            if update_tab(&title_app, id, |t| t.title = title.clone()) {
                let _ = title_app.emit_to("main", "browser-title", title);
            }
        })
        .on_page_load(move |_, payload| {
            if payload.event() == PageLoadEvent::Finished {
                let u = payload.url().to_string();
                if update_tab(&load_app, id, |t| t.url = u.clone()) {
                    let _ = load_app.emit_to("main", "browser-url", &u);
                    let _ = load_app.emit_to("main", "browser-loaded", &u);
                    if let Some(state) = load_app.try_state::<BrowserState>() {
                        state.loads.send_modify(|n| *n += 1);
                    }
                }
            }
        })
        .on_new_window(move |url, features| popup::handle_new_window(&popup_app, url, features));

    let view = window
        .add_child(
            builder,
            LogicalPosition::new(b.left, b.top),
            LogicalSize::new((w - b.left).max(1.0), (h - b.top).max(1.0)),
        )
        .map_err(|e| AppError::Invalid(e.to_string()))?;

    #[cfg(windows)]
    {
        let shortcut_app = app.clone();
        if let Err(e) = view.with_webview(move |pw| {
            popup::mute(&pw);
            super::shortcuts::install(&pw, shortcut_app);
        }) {
            eprintln!("[transtato] with_webview failed: {e}");
        }
    }
    let _ = view;
    // A webview created later draws on top: put the pop-up back above this one.
    super::toast::raise(app);
    emit_tabs(app);
    Ok(())
}

fn tab_url(app: &AppHandle, id: i64) -> url::Url {
    let raw = with_inner(app, |i| {
        i.tabs.iter().find(|t| t.id == id).map(|t| t.url.clone())
    })
    .unwrap_or_default();
    normalize_url(&raw).unwrap_or_else(|_| BLANK.parse().unwrap())
}

/// Makes the screen match the state: every other tab hidden; while browsing, the active
/// tab's webview created if needed, shown and laid out.
fn show_active(app: &AppHandle) -> AppResult<()> {
    let (active, browsing, ids) = with_inner(app, |i| {
        (
            i.tabs.iter().find(|t| t.active).map(|t| t.id),
            i.browsing,
            i.tabs.iter().map(|t| t.id).collect::<Vec<_>>(),
        )
    });
    for id in ids.into_iter().filter(|id| Some(*id) != active) {
        if let Some(v) = app.get_webview(&tab_label(id)) {
            let _ = v.hide();
        }
    }
    if let (true, Some(id)) = (browsing, active) {
        create_webview(app, id, tab_url(app, id))?;
        if let Some(v) = app.get_webview(&tab_label(id)) {
            let _ = v.show();
        }
        super::layout_browser(app);
    }
    Ok(())
}

fn announce_active(app: &AppHandle) {
    if let Some(p) = active_page(app) {
        let _ = app.emit_to("main", "browser-url", &p.url);
        let _ = app.emit_to("main", "browser-title", &p.title);
    }
}

/// Whether the Browse page is showing.
pub fn is_browsing(app: &AppHandle) -> bool {
    with_inner(app, |i| i.browsing)
}

/// Tells the tabs whether Browse is showing, and shows or hides the active webview and
/// the pop-up over it.
pub fn set_browsing(app: &AppHandle, browsing: bool) -> AppResult<()> {
    with_inner(app, |i| i.browsing = browsing);
    if browsing {
        show_active(app)?;
    } else {
        for id in all_tab_ids(app) {
            if let Some(v) = app.get_webview(&tab_label(id)) {
                let _ = v.hide();
            }
        }
    }
    super::toast::sync(app)
}

fn parse_start(url: Option<String>) -> AppResult<url::Url> {
    match url {
        Some(u) if !u.trim().is_empty() => normalize_url(&u),
        _ => Ok(BLANK.parse().unwrap()),
    }
}

/// Adds a tab at `index` (the end when `None`). A foreground tab becomes active and the
/// Browse page is shown; a background one gets its webview (so it loads) but stays hidden.
fn add_tab(
    app: &AppHandle,
    url: url::Url,
    title: String,
    index: Option<usize>,
    background: bool,
) -> AppResult<TabInfo> {
    let info = with_inner(app, |i| {
        let id = i.next_id.max(1);
        i.next_id = id + 1;
        let make_active = !background || i.tabs.is_empty();
        if make_active {
            i.tabs.iter_mut().for_each(|t| t.active = false);
            i.browsing = true;
        }
        let tab = TabInfo {
            id,
            url: url.to_string(),
            title,
            active: make_active,
            loaded: false,
        };
        let at = index.unwrap_or(i.tabs.len()).min(i.tabs.len());
        i.tabs.insert(at, tab.clone());
        tab
    });
    persist(app);
    if info.active {
        show_active(app)?;
        announce_active(app);
        let _ = app.emit_to("main", "view-changed", "browse");
    } else {
        create_webview(app, info.id, url)?;
        if let Some(v) = app.get_webview(&tab_label(info.id)) {
            let _ = v.hide();
        }
    }
    emit_tabs(app);
    let mut out = info;
    out.loaded = app.get_webview(&tab_label(out.id)).is_some();
    Ok(out)
}

/// A link that wants a new tab (`target=_blank`, `window.open`): opens in the foreground.
/// WebView2's new-window request doesn't say which mouse button was used, so a middle-click
/// opens in the foreground too.
pub fn open_from_page(app: &AppHandle, url: url::Url) {
    let app = app.clone();
    // Not from inside the NewWindowRequested handler: let it return first.
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(30)).await;
        if let Err(e) = add_tab(&app, url, String::new(), None, false) {
            eprintln!("[transtato] couldn't open a new tab: {e}");
        }
    });
}

// ---- Commands ----

#[tauri::command]
pub async fn tab_list(app: AppHandle) -> Vec<TabInfo> {
    snapshot(&app)
}

#[tauri::command]
pub async fn tab_new(
    app: AppHandle,
    url: Option<String>,
    background: bool,
) -> Result<TabInfo, AppError> {
    add_tab(&app, parse_start(url)?, String::new(), None, background)
}

#[tauri::command]
pub async fn tab_close(app: AppHandle, id: i64) -> Result<Vec<TabInfo>, AppError> {
    let existed = with_inner(&app, |i| {
        let pos = i.tabs.iter().position(|t| t.id == id)?;
        let was_active = i.tabs[pos].active;
        let next = if was_active {
            next_active_after_close(&i.tabs, id)
        } else {
            None
        };
        let t = i.tabs.remove(pos);
        i.closed.push(ClosedTab {
            url: t.url,
            title: t.title,
            index: pos,
        });
        if i.closed.len() > CLOSED_CAP {
            i.closed.remove(0);
        }
        if let Some(n) = next {
            if let Some(t) = i.tabs.iter_mut().find(|t| t.id == n) {
                t.active = true;
            }
        }
        Some(was_active)
    });
    let Some(was_active) = existed else {
        return Ok(snapshot(&app));
    };
    if let Some(v) = app.get_webview(&tab_label(id)) {
        let _ = v.close();
    }
    crate::wordpress::tab_closed(&app, &tab_label(id));
    persist(&app);
    if was_active {
        show_active(&app)?;
        announce_active(&app);
    }
    emit_tabs(&app);
    Ok(snapshot(&app))
}

#[tauri::command]
pub async fn tab_activate(app: AppHandle, id: i64) -> Result<(), AppError> {
    let found = with_inner(&app, |i| {
        if !i.tabs.iter().any(|t| t.id == id) {
            return false;
        }
        i.tabs.iter_mut().for_each(|t| t.active = t.id == id);
        true
    });
    if !found {
        return Err(AppError::NotFound("That tab".into()));
    }
    persist(&app);
    show_active(&app)?;
    announce_active(&app);
    emit_tabs(&app);
    Ok(())
}

#[tauri::command]
pub async fn tab_move(app: AppHandle, id: i64, index: usize) -> Result<Vec<TabInfo>, AppError> {
    with_inner(&app, |i| {
        if let Some(pos) = i.tabs.iter().position(|t| t.id == id) {
            let t = i.tabs.remove(pos);
            let at = index.min(i.tabs.len());
            i.tabs.insert(at, t);
        }
    });
    changed(&app);
    Ok(snapshot(&app))
}

#[tauri::command]
pub async fn tab_reopen_closed(app: AppHandle) -> Result<Option<TabInfo>, AppError> {
    let Some(c) = with_inner(&app, |i| i.closed.pop()) else {
        return Ok(None);
    };
    let url = normalize_url(&c.url).unwrap_or_else(|_| BLANK.parse().unwrap());
    add_tab(&app, url, c.title, Some(c.index), false).map(Some)
}

/// Navigates the active tab to `url`, creating its webview if it has none yet.
pub fn navigate_active(app: &AppHandle, url: url::Url) -> AppResult<()> {
    let Some(id) = active_id(app) else {
        add_tab(app, url, String::new(), None, false)?;
        return Ok(());
    };
    update_tab(app, id, |t| t.url = url.to_string());
    with_inner(app, |i| i.browsing = true);
    match app.get_webview(&tab_label(id)) {
        Some(v) => {
            v.navigate(url)
                .map_err(|e| AppError::Invalid(e.to_string()))?;
            let _ = v.show();
            super::layout_browser(app);
        }
        None => show_active(app)?,
    }
    let _ = app.emit_to("main", "view-changed", "browse");
    Ok(())
}

/// Closes every tab's webview (the tab records stay and reload when shown again).
pub fn close_all_webviews(app: &AppHandle) {
    for id in all_tab_ids(app) {
        if let Some(v) = app.get_webview(&tab_label(id)) {
            let _ = v.close();
        }
        crate::wordpress::tab_closed(app, &tab_label(id));
    }
    emit_tabs(app);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tab(id: i64, active: bool) -> TabInfo {
        TabInfo {
            id,
            url: format!("https://e.com/{id}"),
            title: format!("t{id}"),
            active,
            loaded: false,
        }
    }

    #[test]
    fn next_active_after_close_prefers_right() {
        let tabs = vec![tab(1, false), tab(2, true), tab(3, false)];
        assert_eq!(next_active_after_close(&tabs, 2), Some(3));
    }

    #[test]
    fn next_active_after_close_falls_back_left() {
        let tabs = vec![tab(1, false), tab(2, false), tab(3, true)];
        assert_eq!(next_active_after_close(&tabs, 3), Some(2));
    }

    #[test]
    fn next_active_after_close_none_when_last() {
        assert_eq!(next_active_after_close(&[tab(1, true)], 1), None);
        assert_eq!(next_active_after_close(&[tab(1, true)], 9), None);
    }

    #[test]
    fn normalize_restored_picks_first_when_none_active() {
        let out = normalize_restored(vec![tab(5, false), tab(6, false)]);
        assert_eq!(out.iter().filter(|t| t.active).count(), 1);
        assert!(out[0].active);
    }

    #[test]
    fn normalize_restored_keeps_single_active() {
        let out = normalize_restored(vec![tab(5, false), tab(6, true), tab(7, false)]);
        assert_eq!(
            out.iter().map(|t| t.active).collect::<Vec<_>>(),
            vec![false, true, false]
        );
        assert!(normalize_restored(vec![]).is_empty());
    }

    #[test]
    fn normalize_restored_collapses_several_active() {
        let out = normalize_restored(vec![tab(1, true), tab(2, true)]);
        assert_eq!(out.iter().filter(|t| t.active).count(), 1);
    }

    #[test]
    fn tab_labels_round_trip() {
        assert_eq!(tab_label(7), "browser-7");
        assert!(is_tab_label("browser-7"));
        assert!(!is_tab_label("browser"));
        assert!(!is_tab_label("browser-x"));
        assert!(!is_tab_label("main"));
        assert!(!is_tab_label("popup-1"));
    }

    #[test]
    fn tabs_round_trip_through_db() {
        let db = Db::open_in_memory().unwrap();
        let tabs = vec![tab(4, false), tab(2, true), tab(9, false)];
        db.with(|c| save_tabs(c, &tabs)).unwrap();
        assert_eq!(db.with(|c| load_tabs(c)).unwrap(), tabs);
        // Saving again replaces, and order follows the list.
        let fewer = vec![tab(9, true), tab(4, false)];
        db.with(|c| save_tabs(c, &fewer)).unwrap();
        assert_eq!(db.with(|c| load_tabs(c)).unwrap(), fewer);
    }
}
