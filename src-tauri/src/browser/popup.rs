//! New-window policy for the built-in browser: sign-in popups get a small window that
//! shares the browser's profile; every other new-tab link opens in place.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use tauri::webview::{NewWindowFeatures, NewWindowResponse};
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

use super::BROWSER_LABEL;

static POPUP_COUNTER: AtomicUsize = AtomicUsize::new(0);

const AUTH_HOSTS: &[&str] = &[
    "accounts.google.com",
    "appleid.apple.com",
    "login.microsoftonline.com",
    "login.live.com",
];

pub fn is_auth_host(url: &url::Url) -> bool {
    let host = url.host_str().unwrap_or("");
    let path = url.path();
    AUTH_HOSTS.contains(&host)
        || ((host == "www.facebook.com" || host == "m.facebook.com")
            && (path.starts_with("/dialog") || path.starts_with("/login")))
        || (host == "discord.com" && path.starts_with("/oauth2"))
        || (host == "github.com" && path.starts_with("/login"))
}

/// Sign-in popups need a real window (they use `window.opener`); other new-window
/// requests are plain links and navigate the existing browser view instead.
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

/// Mute a WebView2 webview (ICoreWebView2_8::SetIsMuted). Windows only.
#[cfg(windows)]
pub fn mute(w: &tauri::webview::PlatformWebview) {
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

/// The browser webview's `on_new_window` handler.
pub fn handle_new_window(
    app: &AppHandle,
    url: url::Url,
    features: NewWindowFeatures,
) -> NewWindowResponse<tauri::Wry> {
    if !is_signin_popup(&url, features.size().is_some()) {
        // Ordinary target=_blank link: stay in the single browser view. Navigate after the
        // NewWindowRequested handler has returned, not from inside it.
        let app = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(30));
            if let Some(v) = app.get_webview(BROWSER_LABEL) {
                let _ = v.navigate(url);
            }
        });
        return NewWindowResponse::Deny;
    }

    // OAuth sign-in needs window.opener, so allow a real popup window that shares the
    // browser's profile (same cookies) and is muted.
    let n = POPUP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let label = format!("popup-{n}");
    let seen_auth = Arc::new(AtomicBool::new(is_auth_host(&url)));
    let nav_seen = seen_auth.clone();
    let nav_app = app.clone();
    let nav_label = label.clone();
    let profile = super::profile_dir_for(app);
    let built = WebviewWindowBuilder::new(
        app,
        &label,
        WebviewUrl::External("about:blank".parse().unwrap()),
    )
    .window_features(features)
    .data_directory(profile)
    .title(url.as_str())
    .on_document_title_changed(|w, title| {
        let _ = w.set_title(&title);
    })
    .on_navigation(move |u| {
        if is_auth_host(u) {
            nav_seen.store(true, Ordering::Relaxed);
        } else if u.as_str() == "about:blank" && nav_seen.load(Ordering::Relaxed) {
            close_later(&nav_app, &nav_label);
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
                let app2 = app.clone();
                let lbl = label.clone();
                tauri::async_runtime::spawn_blocking(move || {
                    let _ = w2.with_webview(move |pw| {
                        mute(&pw);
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
}

#[cfg(test)]
mod tests {
    use super::*;

    fn u(s: &str) -> url::Url {
        s.parse().unwrap()
    }

    #[test]
    fn is_signin_popup_google_accounts() {
        assert!(is_signin_popup(
            &u("https://accounts.google.com/o/oauth2/auth?x=1"),
            false
        ));
    }

    #[test]
    fn is_signin_popup_facebook_dialog_but_not_page() {
        assert!(is_signin_popup(
            &u("https://www.facebook.com/dialog/oauth"),
            false
        ));
        assert!(!is_signin_popup(
            &u("https://www.facebook.com/somepage"),
            false
        ));
    }

    #[test]
    fn is_signin_popup_qidian_chapter_without_size_is_not() {
        assert!(!is_signin_popup(
            &u("https://www.qidian.com/chapter/123/456/"),
            false
        ));
    }

    #[test]
    fn is_signin_popup_any_url_with_size() {
        assert!(is_signin_popup(&u("https://www.qidian.com/x"), true));
    }

    #[test]
    fn is_signin_popup_discord_and_github() {
        assert!(is_signin_popup(
            &u("https://discord.com/oauth2/authorize"),
            false
        ));
        assert!(is_signin_popup(&u("https://github.com/login/oauth"), false));
        assert!(!is_signin_popup(
            &u("https://github.com/someone/repo"),
            false
        ));
    }
}
