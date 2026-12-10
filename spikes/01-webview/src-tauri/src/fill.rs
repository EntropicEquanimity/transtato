use std::time::Duration;
use tauri::AppHandle;
use tauri::Manager;

use crate::browser::{ensure_browser, BROWSER_LABEL};

const FILL_JS: &str = include_str!("../../grab/fill-patreon.js");

#[tauri::command]
pub async fn fill_post(app: AppHandle, title: String, body_html: String) -> Result<(), String> {
    ensure_browser(&app, "https://www.patreon.com/posts/new").await?;
    let t = serde_json::to_string(&title).map_err(|e| e.to_string())?;
    let b = serde_json::to_string(&body_html).map_err(|e| e.to_string())?;
    // Navigation (and Patreon's redirect to a fresh draft) replaces the document, which kills any
    // script injected too early. Re-inject every second for 20 s; the guard runs it once per page.
    let script = format!(
        "{FILL_JS}
;if (location.hostname.endsWith('patreon.com') && location.pathname.indexOf('/posts/') !== -1 && !window.__ttFill) {{ window.__ttFill = 1; fillPatreon({t}, {b}); }}"
    );
    for _ in 0..20 {
        tokio_sleep(Duration::from_millis(1000)).await;
        let view = app
            .get_webview(BROWSER_LABEL)
            .ok_or_else(|| "Browser closed".to_string())?;
        view.eval(script.clone()).map_err(|e| e.to_string())?;
    }
    Ok(())
}

async fn tokio_sleep(d: Duration) {
    let _ = tauri::async_runtime::spawn_blocking(move || std::thread::sleep(d)).await;
}
