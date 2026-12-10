use std::path::PathBuf;
use std::time::Duration;
use tauri::{AppHandle, Manager, Runtime, WebviewUrl, WebviewWindowBuilder};

pub const BROWSER_LABEL: &str = "browser";

pub fn browser_profile_dir<R: Runtime>(app: &AppHandle<R>) -> PathBuf {
    app.path()
        .app_data_dir()
        .unwrap_or_default()
        .join("browser-profile")
}

/// Create the browser window (or reuse and navigate it) and focus it.
pub async fn ensure_browser(app: &AppHandle, url: &str) -> Result<(), String> {
    let parsed: url::Url = url.parse().map_err(|e| format!("Invalid URL: {e}"))?;

    if let Some(win) = app.get_webview_window(BROWSER_LABEL) {
        win.navigate(parsed).map_err(|e| e.to_string())?;
        let _ = win.set_focus();
        return Ok(());
    }

    let nav_app = app.clone();
    let win = WebviewWindowBuilder::new(app, BROWSER_LABEL, WebviewUrl::External(parsed))
        .title("Transtato browser")
        .inner_size(1200.0, 900.0)
        .data_directory(browser_profile_dir(app))
        .on_navigation(move |u| crate::grab::handle_grab_navigation(&nav_app, u))
        .build()
        .map_err(|e| e.to_string())?;

    #[cfg(windows)]
    {
        let r = win.with_webview(|w| {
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
        });
        if let Err(e) = r {
            eprintln!("[transtato] with_webview failed: {e}");
        }
    }
    let _ = win.set_focus();
    Ok(())
}

#[tauri::command]
pub async fn open_browser(app: AppHandle, url: String) -> Result<(), String> {
    ensure_browser(&app, &url).await
}

#[tauri::command]
pub async fn forget_logins(app: AppHandle) -> Result<(), String> {
    if let Some(win) = app.get_webview_window(BROWSER_LABEL) {
        win.destroy().map_err(|e| e.to_string())?;
    }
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
