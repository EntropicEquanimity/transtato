use percent_encoding::percent_decode_str;
use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager};
use url::Url;

use crate::browser::BROWSER_LABEL;

const READABILITY_JS: &str = include_str!("../../node_modules/@mozilla/readability/Readability.js");
const EXTRACT_JS: &str = include_str!("../../grab/extract.js");

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GrabResult {
    pub url: String,
    pub title: String,
    pub paragraphs: Vec<String>,
    pub next_url: Option<String>,
}

pub fn pua_ratio(text: &str) -> f64 {
    let mut total = 0usize;
    let mut pua = 0usize;
    for c in text.chars() {
        total += 1;
        let u = c as u32;
        if (0xE000..=0xF8FF).contains(&u)
            || (0xF0000..=0xFFFFD).contains(&u)
            || (0x100000..=0x10FFFD).contains(&u)
        {
            pua += 1;
        }
    }
    if total == 0 { 0.0 } else { pua as f64 / total as f64 }
}

#[tauri::command]
pub async fn grab(app: AppHandle) -> Result<(), String> {
    let win = app
        .get_webview_window(BROWSER_LABEL)
        .ok_or_else(|| "Open the browser first".to_string())?;
    let script = format!("{READABILITY_JS}\n;\n{EXTRACT_JS}");
    win.eval(script).map_err(|e| e.to_string())
}

fn save_and_emit(app: &AppHandle, result: &GrabResult) -> Result<(), String> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .ok_or("no spike root")?
        .to_path_buf();
    let dir = root.join("samples");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;

    let host: String = Url::parse(&result.url)
        .ok()
        .and_then(|u| u.host_str().map(|h| h.to_string()))
        .unwrap_or_else(|| "unknown".to_string())
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '-' { c } else { '_' })
        .collect();
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let path = dir.join(format!("{host}-{ts}.json"));
    let json = serde_json::to_string_pretty(result).map_err(|e| e.to_string())?;
    std::fs::write(&path, json).map_err(|e| e.to_string())?;

    let mut payload = serde_json::to_value(result).map_err(|e| e.to_string())?;
    payload["puaRatio"] = serde_json::json!(pua_ratio(&result.paragraphs.join("\n")));
    app.emit_to("main", "grab-done", payload).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn grab_result(app: AppHandle, result: GrabResult) -> Result<(), String> {
    save_and_emit(&app, &result)
}

/// on_navigation hook: intercepts `transtato-grab://<urlencoded json>` and cancels it.
pub fn handle_grab_navigation(app: &AppHandle, url: &Url) -> bool {
    if url.scheme() != "transtato-grab" {
        return true;
    }
    let rest = url.as_str().trim_start_matches("transtato-grab://");
    match percent_decode_str(rest).decode_utf8() {
        Ok(json) => match serde_json::from_str::<GrabResult>(&json) {
            Ok(result) => {
                if let Err(e) = save_and_emit(app, &result) {
                    eprintln!("[transtato] grab fallback save failed: {e}");
                }
            }
            Err(e) => eprintln!("[transtato] grab fallback parse failed: {e}"),
        },
        Err(e) => eprintln!("[transtato] grab fallback decode failed: {e}"),
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pua_ratio_plain() {
        assert_eq!(pua_ratio("abc"), 0.0);
    }

    #[test]
    fn pua_ratio_half() {
        assert_eq!(pua_ratio("\u{E000}a"), 0.5);
    }

    #[test]
    fn pua_ratio_empty() {
        assert_eq!(pua_ratio(""), 0.0);
    }

    #[test]
    fn grab_result_round_trip() {
        let r = GrabResult {
            url: "https://example.com/1".into(),
            title: "t".into(),
            paragraphs: vec!["a".into(), "b".into()],
            next_url: Some("https://example.com/2".into()),
        };
        let json = serde_json::to_string(&r).unwrap();
        assert!(json.contains("\"nextUrl\""));
        let back: GrabResult = serde_json::from_str(&json).unwrap();
        assert_eq!(back, r);
    }
}
