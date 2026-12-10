use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tauri::webview::{NewWindowResponse, WebviewBuilder};
use tauri::{
    AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, Runtime, WebviewUrl,
    WebviewWindowBuilder,
};

pub const BROWSER_LABEL: &str = "browser";
pub const TOOLBAR_H: f64 = 52.0;

static POPUP_COUNTER: AtomicUsize = AtomicUsize::new(0);

pub fn browser_profile_dir<R: Runtime>(app: &AppHandle<R>) -> PathBuf {
    app.path()
        .app_data_dir()
        .unwrap_or_default()
        .join("browser-profile")
}

const AUTH_HOSTS: &[&str] = &["accounts.google.com", "appleid.apple.com", "login.microsoftonline.com"];

fn is_auth_host(url: &url::Url) -> bool {
    let host = url.host_str().unwrap_or("");
    let path = url.path();
    AUTH_HOSTS.contains(&host)
        || ((host == "www.facebook.com" || host == "m.facebook.com")
            && (path.starts_with("/dialog") || path.starts_with("/login")))
        || (host == "discord.com" && path.starts_with("/oauth2"))
        || (host == "github.com" && path.starts_with("/login"))
}

/// Sign-in popups need a real window (window.opener); other new-window requests
/// are plain links and should navigate the existing browser view.
pub fn is_signin_popup(url: &url::Url, has_size: bool) -> bool {
    has_size || is_auth_host(url)
}

fn close_later(app: &AppHandle, label: &str) {
    let app = app.clone();
    let label = label.to_string();
    tauri::async_runtime::spawn_blocking(move || {
        if let Some(w) = app.get_webview_window(&label) {
            let _ = w.destroy();
        }
    });
}

#[cfg(windows)]
fn close_on_window_close_requested(
    w: &tauri::webview::PlatformWebview,
    app: AppHandle,
    label: String,
) {
    use webview2_com::WindowCloseRequestedEventHandler;
    unsafe {
        if let Ok(core) = w.controller().CoreWebView2() {
            let handler = WindowCloseRequestedEventHandler::create(Box::new(move |_, _| {
                close_later(&app, &label);
                Ok(())
            }));
            let mut token: i64 = 0;
            if let Err(e) = core.add_WindowCloseRequested(&handler, &mut token) {
                eprintln!("[transtato] add_WindowCloseRequested failed: {e}");
            }
        }
    }
}

#[cfg(windows)]
fn mute_platform_webview(w: tauri::webview::PlatformWebview) {
    mute_inner(&w)
}

#[cfg(windows)]
fn mute_inner(w: &tauri::webview::PlatformWebview) {
    use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2_8;
    use windows::core::Interface;
    unsafe {
        match w.controller().CoreWebView2() {
            Ok(core) => match core.cast::<ICoreWebView2_8>() {
                Ok(core8) => {
                    if let Err(e) = core8.SetIsMuted(true) {
                        eprintln!("[transtato] SetIsMuted failed: {e}");
                    }
                }
                Err(e) => eprintln!("[transtato] ICoreWebView2_8 unavailable: {e}"),
            },
            Err(e) => eprintln!("[transtato] CoreWebView2 failed: {e}"),
        }
    }
}

/// Position and size the browser webview below the toolbar, filling the main window.
pub fn layout_browser(app: &AppHandle) {
    let (Some(win), Some(view)) = (app.get_window("main"), app.get_webview(BROWSER_LABEL)) else {
        return;
    };
    let (Ok(size), Ok(scale)) = (win.inner_size(), win.scale_factor()) else {
        return;
    };
    let w = size.width as f64 / scale;
    let h = size.height as f64 / scale;
    let _ = view.set_position(LogicalPosition::new(0.0, TOOLBAR_H));
    let _ = view.set_size(LogicalSize::new(w.max(1.0), (h - TOOLBAR_H).max(1.0)));
}

/// Create the embedded browser webview (or navigate the existing one) and show it.
pub async fn ensure_browser(app: &AppHandle, url: &str) -> Result<(), String> {
    let parsed: url::Url = url.parse().map_err(|e| format!("Invalid URL: {e}"))?;

    if let Some(view) = app.get_webview(BROWSER_LABEL) {
        view.navigate(parsed).map_err(|e| e.to_string())?;
        let _ = view.show();
        layout_browser(app);
        let _ = app.emit_to("main", "view-changed", "browse");
        return Ok(());
    }

    let main_window = app
        .get_window("main")
        .ok_or_else(|| "Main window missing".to_string())?;
    let size = main_window.inner_size().map_err(|e| e.to_string())?;
    let scale = main_window.scale_factor().map_err(|e| e.to_string())?;
    let w = size.width as f64 / scale;
    let h = size.height as f64 / scale;

    let nav_app = app.clone();
    let popup_app = app.clone();
    let builder = WebviewBuilder::new(BROWSER_LABEL, WebviewUrl::External(parsed))
        .data_directory(browser_profile_dir(app))
        .on_navigation(move |u| {
            let keep = crate::grab::handle_grab_navigation(&nav_app, u);
            eprintln!("[transtato] navigate {} keep={keep}", u.as_str().chars().take(200).collect::<String>());
            if keep {
                let _ = nav_app.emit_to("main", "browser-url", u.as_str());
            }
            keep
        })
        .on_new_window(move |url, features| {
            let signin = is_signin_popup(&url, features.size().is_some());
            eprintln!("[transtato] new-window {url} signin={signin}");
            if !signin {
                // Ordinary target=_blank link: stay in the single browser view. Navigate after
                // the NewWindowRequested handler has returned, not from inside it.
                let app3 = popup_app.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_millis(30));
                    if let Some(v) = app3.get_webview(BROWSER_LABEL) {
                        let _ = v.navigate(url);
                    }
                });
                return NewWindowResponse::Deny;
            }
            // OAuth sign-in needs window.opener, so allow a real popup window that
            // shares the browser's data directory (same cookies) and is muted.
            let n = POPUP_COUNTER.fetch_add(1, Ordering::Relaxed);
            let label = format!("popup-{n}");
            let seen_auth = Arc::new(AtomicBool::new(is_auth_host(&url)));
            let nav_seen = seen_auth.clone();
            let nav_app2 = popup_app.clone();
            let nav_label = label.clone();
            let built = WebviewWindowBuilder::new(
                &popup_app,
                &label,
                WebviewUrl::External("about:blank".parse().unwrap()),
            )
            .window_features(features)
            .data_directory(browser_profile_dir(&popup_app))
            .title(url.as_str())
            .on_document_title_changed(|w, title| {
                let _ = w.set_title(&title);
            })
            .on_navigation(move |u| {
                if is_auth_host(u) {
                    nav_seen.store(true, Ordering::Relaxed);
                } else if u.as_str() == "about:blank" && nav_seen.load(Ordering::Relaxed) {
                    close_later(&nav_app2, &nav_label);
                    return false;
                }
                true
            })
            .build();
            match built {
                Ok(window) => {
                    #[cfg(windows)]
                    {
                        let w2 = window.clone();
                        let app2 = popup_app.clone();
                        let lbl = label.clone();
                        tauri::async_runtime::spawn_blocking(move || {
                            let _ = w2.with_webview(move |pw| {
                                mute_inner(&pw);
                                close_on_window_close_requested(&pw, app2, lbl);
                            });
                        });
                    }
                    NewWindowResponse::Create { window }
                }
                Err(e) => {
                    eprintln!("[transtato] popup failed: {e}");
                    NewWindowResponse::Deny
                }
            }
        });

    let view = main_window
        .add_child(
            builder,
            LogicalPosition::new(0.0, TOOLBAR_H),
            LogicalSize::new(w.max(1.0), (h - TOOLBAR_H).max(1.0)),
        )
        .map_err(|e| e.to_string())?;

    #[cfg(windows)]
    {
        if let Err(e) = view.with_webview(mute_platform_webview) {
            eprintln!("[transtato] with_webview failed: {e}");
        }
    }
    let _ = view;
    let _ = app.emit_to("main", "view-changed", "browse");
    Ok(())
}

#[tauri::command]
pub async fn open_browser(app: AppHandle, url: String) -> Result<(), String> {
    ensure_browser(&app, &url).await
}

#[tauri::command]
pub async fn show_view(app: AppHandle, view: String) -> Result<(), String> {
    let browse = match view.as_str() {
        "browse" => true,
        "translate" => false,
        other => return Err(format!("Unknown view: {other}")),
    };
    if let Some(v) = app.get_webview(BROWSER_LABEL) {
        if browse {
            v.show().map_err(|e| e.to_string())?;
            layout_browser(&app);
        } else {
            v.hide().map_err(|e| e.to_string())?;
        }
    }
    let _ = app.emit_to("main", "view-changed", if browse { "browse" } else { "translate" });
    Ok(())
}

#[tauri::command]
pub async fn browser_nav(app: AppHandle, action: String) -> Result<(), String> {
    let js = match action.as_str() {
        "back" => "history.back()",
        "forward" => "history.forward()",
        "reload" => "location.reload()",
        other => return Err(format!("Unknown action: {other}")),
    };
    let v = app
        .get_webview(BROWSER_LABEL)
        .ok_or_else(|| "Open the browser first".to_string())?;
    v.eval(js).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn open_devtools(app: AppHandle) -> Result<(), String> {
    let v = app
        .get_webview(BROWSER_LABEL)
        .ok_or_else(|| "Open the browser first".to_string())?;
    #[cfg(debug_assertions)]
    v.open_devtools();
    #[cfg(not(debug_assertions))]
    let _ = v;
    Ok(())
}

#[tauri::command]
pub async fn forget_logins(app: AppHandle) -> Result<(), String> {
    if let Some(view) = app.get_webview(BROWSER_LABEL) {
        view.close().map_err(|e| e.to_string())?;
    }
    let _ = app.emit_to("main", "view-changed", "translate");
    let dir = browser_profile_dir(&app);
    tauri::async_runtime::spawn_blocking(move || {
        let mut last_err = None;
        for _ in 0..10 {
            std::thread::sleep(Duration::from_millis(500));
            match std::fs::remove_dir_all(&dir) {
                Ok(()) => return Ok(()),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
                Err(e) => last_err = Some(e),
            }
        }
        Err(format!(
            "Could not delete the browser profile at {}: {}",
            dir.display(),
            last_err.map(|e| e.to_string()).unwrap_or_default()
        ))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    fn u(s: &str) -> url::Url {
        s.parse().unwrap()
    }

    #[test]
    fn google_accounts_is_signin() {
        assert!(is_signin_popup(&u("https://accounts.google.com/o/oauth2/auth?x=1"), false));
    }

    #[test]
    fn facebook_dialog_is_signin_but_page_is_not() {
        assert!(is_signin_popup(&u("https://www.facebook.com/dialog/oauth"), false));
        assert!(!is_signin_popup(&u("https://www.facebook.com/somepage"), false));
    }

    #[test]
    fn qidian_chapter_without_size_is_not_signin() {
        assert!(!is_signin_popup(&u("https://www.qidian.com/chapter/123/456/"), false));
    }

    #[test]
    fn any_url_with_size_is_signin() {
        assert!(is_signin_popup(&u("https://www.qidian.com/x"), true));
    }

    #[test]
    fn profile_dir_is_under_app_data() {
        let app = tauri::test::mock_app();
        let handle = app.handle();
        let dir = browser_profile_dir(handle);
        let base = handle.path().app_data_dir().unwrap();
        assert!(dir.starts_with(&base));
        assert!(dir.ends_with("browser-profile"));
    }
}
