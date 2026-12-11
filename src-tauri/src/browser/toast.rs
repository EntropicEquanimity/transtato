//! The Browse pop-up ("Chapter 1 grabbed", WordPress results, errors) drawn over the page.
//!
//! The page is a native child webview, so nothing the main webview draws can sit on top of
//! it. The pop-up therefore lives in its own small child webview (label `toast`) that loads
//! the app's frontend with `?view=toast`, has a transparent background, and is sized to the
//! card and anchored to the bottom-right of the browser area.
//!
//! The main UI owns the pop-up's content: it sends it with `toast_show` / `toast_hide`.
//! The toast webview pulls it with `toast_current`, receives updates as `toast-state`,
//! reports its card size with `toast_resize`, and sends button presses back with
//! `toast_action` (re-emitted to the main webview as `toast-action`).
//!
//! The webview is created on the first pop-up and then kept, hidden while there is no
//! pop-up or Browse isn't showing. Webviews created later draw on top, so whenever a tab's
//! webview is created the toast is raised back to the top (`raise`).

use std::sync::Mutex;

use serde::Deserialize;
use serde_json::Value;
use tauri::webview::WebviewBuilder;
use tauri::{AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, WebviewUrl};

use crate::error::{AppError, AppResult};

pub const TOAST_LABEL: &str = "toast";
/// Gap between the card and the browser area's right and bottom edges, in logical px.
pub const MARGIN: f64 = 16.0;
/// Size used until the toast webview reports its card (the card is 360 px wide).
const DEFAULT_SIZE: Size = Size { w: 360.0, h: 140.0 };
/// The toast payload is a small JSON object; refuse anything silly.
const MAX_PAYLOAD_BYTES: usize = 16 * 1024;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Size {
    pub w: f64,
    pub h: f64,
}

/// A rectangle in logical px, relative to the window's client area.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// Where the toast webview goes: `margin` in from the browser area's bottom-right corner,
/// no bigger than the area allows (less the margin on both sides), never above or left of
/// the area, and at least 1x1.
pub fn toast_rect(area: Rect, card: Size, margin: f64) -> Rect {
    let w = card.w.min(area.w - 2.0 * margin).max(1.0);
    let h = card.h.min(area.h - 2.0 * margin).max(1.0);
    let x = (area.x + area.w - margin - w).max(area.x);
    let y = (area.y + area.h - margin - h).max(area.y);
    Rect { x, y, w, h }
}

/// The browser area for a window of `width` x `height` logical px, given where the page
/// view starts (`left`, `top`).
pub fn browser_area(width: f64, height: f64, left: f64, top: f64) -> Rect {
    Rect {
        x: left,
        y: top,
        w: (width - left).max(0.0),
        h: (height - top).max(0.0),
    }
}

#[derive(Default)]
struct Inner {
    payload: Option<Value>,
    card: Option<Size>,
}

#[derive(Default)]
pub struct ToastState {
    inner: Mutex<Inner>,
    /// Held while checking for and creating the webview, so two pop-ups can't race to
    /// create it twice.
    create: Mutex<()>,
}

fn with_inner<T>(app: &AppHandle, f: impl FnOnce(&mut Inner) -> T) -> T {
    let state = app.state::<ToastState>();
    let mut g = state.inner.lock().unwrap();
    f(&mut g)
}

fn current_rect(app: &AppHandle) -> Option<Rect> {
    let win = app.get_window("main")?;
    let size = win.inner_size().ok()?;
    let scale = win.scale_factor().ok()?;
    let b = super::bounds(app);
    let area = browser_area(
        size.width as f64 / scale,
        size.height as f64 / scale,
        b.left,
        b.top,
    );
    let card = with_inner(app, |i| i.card).unwrap_or(DEFAULT_SIZE);
    Some(toast_rect(area, card, MARGIN))
}

/// Moves and sizes the toast webview to match the window, the browser area and the card.
pub fn layout(app: &AppHandle) {
    let Some(view) = app.get_webview(TOAST_LABEL) else {
        return;
    };
    let Some(r) = current_rect(app) else {
        return;
    };
    let _ = view.set_position(LogicalPosition::new(r.x, r.y));
    let _ = view.set_size(LogicalSize::new(r.w, r.h));
}

fn create(app: &AppHandle) -> AppResult<()> {
    if app.get_webview(TOAST_LABEL).is_some() {
        return Ok(());
    }
    let window = app
        .get_window("main")
        .ok_or_else(|| AppError::NotFound("The main window".into()))?;
    let r = current_rect(app).ok_or_else(|| AppError::Invalid("No window size".into()))?;
    let builder = WebviewBuilder::new(TOAST_LABEL, WebviewUrl::App("index.html?view=toast".into()))
        // Transparent, so the card's rounded corners show the page behind them.
        .transparent(true)
        // Don't take keyboard focus from the page when the pop-up appears.
        .focused(false);
    window
        .add_child(
            builder,
            LogicalPosition::new(r.x, r.y),
            LogicalSize::new(r.w, r.h),
        )
        .map_err(|e| AppError::Invalid(e.to_string()))?;
    Ok(())
}

/// Makes the screen match the state: the toast webview shown (created if needed) while
/// there is a pop-up and Browse is showing, hidden otherwise. Creates a webview, so only
/// call it from async commands or background tasks, never from the main thread.
pub fn sync(app: &AppHandle) -> AppResult<()> {
    let want = with_inner(app, |i| i.payload.is_some()) && super::tabs::is_browsing(app);
    if !want {
        if let Some(v) = app.get_webview(TOAST_LABEL) {
            let _ = v.hide();
        }
        return Ok(());
    }
    {
        let state = app.state::<ToastState>();
        let _guard = state.create.lock().unwrap();
        create(app)?;
    }
    layout(app);
    if let Some(v) = app.get_webview(TOAST_LABEL) {
        let _ = v.show();
    }
    Ok(())
}

/// After another child webview is created: put the toast back on top of it.
pub fn raise(app: &AppHandle) {
    let Some(view) = app.get_webview(TOAST_LABEL) else {
        return;
    };
    #[cfg(windows)]
    {
        // Each child webview sits in its own container window (the controller's parent);
        // move that to the top of its siblings without activating or moving it.
        if let Err(e) = view.with_webview(|pw| unsafe {
            use windows::Win32::UI::WindowsAndMessaging::{
                SetWindowPos, HWND_TOP, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOSIZE,
            };
            let mut hwnd = windows::Win32::Foundation::HWND::default();
            match pw.controller().ParentWindow(&mut hwnd) {
                Ok(()) => {
                    if let Err(e) = SetWindowPos(
                        hwnd,
                        Some(HWND_TOP),
                        0,
                        0,
                        0,
                        0,
                        SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOOWNERZORDER,
                    ) {
                        eprintln!("[transtato] couldn't raise the pop-up: {e}");
                    }
                }
                Err(e) => eprintln!("[transtato] pop-up has no container window: {e}"),
            }
        }) {
            eprintln!("[transtato] with_webview failed: {e}");
        }
    }
    #[cfg(not(windows))]
    let _ = view;
}

fn emit_state(app: &AppHandle) {
    let payload = with_inner(app, |i| i.payload.clone());
    let _ = app.emit_to(TOAST_LABEL, "toast-state", payload);
}

// ---- Commands from the main UI ----

/// Shows (or replaces) the pop-up. `payload` is whatever the toast view renders (the
/// pop-up and the theme). Async: the first pop-up creates the toast webview.
#[tauri::command]
pub async fn toast_show(app: AppHandle, payload: Value) -> Result<(), AppError> {
    if !payload.is_object() || payload.to_string().len() > MAX_PAYLOAD_BYTES {
        return Err(AppError::Invalid("Bad pop-up".into()));
    }
    with_inner(&app, |i| i.payload = Some(payload));
    emit_state(&app);
    sync(&app)
}

/// Hides the pop-up.
#[tauri::command]
pub async fn toast_hide(app: AppHandle) -> Result<(), AppError> {
    with_inner(&app, |i| i.payload = None);
    emit_state(&app);
    sync(&app)
}

// ---- Commands from the toast webview ----

/// The pop-up to show right now (the toast view asks when it loads).
#[tauri::command]
pub fn toast_current(app: AppHandle) -> Option<Value> {
    with_inner(&app, |i| i.payload.clone())
}

/// The toast view reports its card's size in CSS px.
#[tauri::command]
pub fn toast_resize(app: AppHandle, width: f64, height: f64) -> Result<(), AppError> {
    if !(width.is_finite() && height.is_finite() && width > 0.0 && height > 0.0) {
        return Err(AppError::Invalid("Bad pop-up size".into()));
    }
    // Generous caps: a pop-up is never bigger than this.
    let card = Size {
        w: width.ceil().min(800.0),
        h: height.ceil().min(800.0),
    };
    with_inner(&app, |i| i.card = Some(card));
    layout(&app);
    Ok(())
}

/// A button in the pop-up was pressed.
#[derive(Debug, Clone, PartialEq, Deserialize, serde::Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ToastAction {
    Close,
    #[serde(rename_all = "camelCase")]
    Translate { chapter_id: i64 },
}

/// Passes a button press in the pop-up on to the main UI, which owns the pop-up.
#[tauri::command]
pub fn toast_action(app: AppHandle, action: ToastAction) -> Result<(), AppError> {
    app.emit_to("main", "toast-action", action)
        .map_err(|e| AppError::Invalid(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Rect = Rect { x: 220.0, y: 100.0, w: 1180.0, h: 800.0 };

    #[test]
    fn anchors_bottom_right_with_margin() {
        let r = toast_rect(AREA, Size { w: 360.0, h: 130.0 }, 16.0);
        assert_eq!(r, Rect { x: 220.0 + 1180.0 - 16.0 - 360.0, y: 100.0 + 800.0 - 16.0 - 130.0, w: 360.0, h: 130.0 });
    }

    #[test]
    fn shrinks_to_fit_a_small_area() {
        let area = Rect { x: 10.0, y: 20.0, w: 200.0, h: 100.0 };
        let r = toast_rect(area, Size { w: 360.0, h: 130.0 }, 16.0);
        assert_eq!(r, Rect { x: 26.0, y: 36.0, w: 168.0, h: 68.0 });
    }

    #[test]
    fn never_leaves_the_area_and_stays_at_least_one_px() {
        let area = Rect { x: 50.0, y: 60.0, w: 0.0, h: 0.0 }; // a minimised window
        let r = toast_rect(area, Size { w: 360.0, h: 130.0 }, 16.0);
        assert_eq!(r.w, 1.0);
        assert_eq!(r.h, 1.0);
        assert!(r.x >= area.x && r.y >= area.y);
    }

    #[test]
    fn browser_area_is_the_window_below_and_right_of_the_chrome() {
        assert_eq!(browser_area(1400.0, 900.0, 220.0, 100.0), AREA);
        assert_eq!(browser_area(100.0, 50.0, 220.0, 100.0).w, 0.0);
    }

    /// Physical window size and scale go in as logical px, as `current_rect` does.
    #[test]
    fn hi_dpi_window_uses_logical_px() {
        let scale = 1.5;
        let area = browser_area(2100.0 / scale, 1350.0 / scale, 220.0, 100.0);
        assert_eq!(area, AREA);
        let r = toast_rect(area, Size { w: 360.0, h: 130.0 }, MARGIN);
        assert_eq!(r.x + r.w, 1400.0 - MARGIN);
        assert_eq!(r.y + r.h, 900.0 - MARGIN);
    }

    #[test]
    fn actions_round_trip_as_tagged_json() {
        let a: ToastAction = serde_json::from_str(r#"{"kind":"translate","chapterId":77}"#).unwrap();
        assert_eq!(a, ToastAction::Translate { chapter_id: 77 });
        let c: ToastAction = serde_json::from_str(r#"{"kind":"close"}"#).unwrap();
        assert_eq!(c, ToastAction::Close);
        assert!(serde_json::from_str::<ToastAction>(r#"{"kind":"rm -rf"}"#).is_err());
        assert_eq!(
            serde_json::to_value(ToastAction::Translate { chapter_id: 5 }).unwrap(),
            serde_json::json!({"kind":"translate","chapterId":5})
        );
    }
}
