use std::time::Duration;
use tauri::AppHandle;
use tauri::Manager;

use crate::browser::{ensure_browser, BROWSER_LABEL};

const FILL_JS: &str = include_str!("../../grab/fill-patreon.js");

#[tauri::command]
pub async fn fill_post(app: AppHandle, title: String, body_html: String) -> Result<(), String> {
    ensure_browser(&app, "https://www.patreon.com/posts/new").await?;
    // The script itself polls up to 15 s for the fields; this just lets navigation start.
    tokio_sleep(Duration::from_millis(1500)).await;
    let win = app
        .get_webview_window(BROWSER_LABEL)
        .ok_or_else(|| "Browser window closed".to_string())?;
    let t = serde_json::to_string(&title).map_err(|e| e.to_string())?;
    let b = serde_json::to_string(&body_html).map_err(|e| e.to_string())?;
    win.eval(format!("{FILL_JS}\n;fillPatreon({t}, {b});"))
        .map_err(|e| e.to_string())
}

async fn tokio_sleep(d: Duration) {
    let _ = tauri::async_runtime::spawn_blocking(move || std::thread::sleep(d)).await;
}
