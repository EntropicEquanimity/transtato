mod browser;
mod fill;
mod grab;

#[cfg(test)]
mod capability_tests {
    use serde_json::Value;

    fn load(name: &str) -> Value {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("capabilities")
            .join(name);
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
    }

    #[test]
    fn browser_capability_is_locked_down() {
        let c = load("browser.json");
        assert_eq!(c["permissions"], serde_json::json!(["allow-grab-result"]));
        assert!(c.get("windows").is_none());
        assert_eq!(c["webviews"], serde_json::json!(["browser"]));
    }

    #[test]
    fn default_capability_does_not_use_windows() {
        let c = load("default.json");
        assert!(c.get("windows").is_none());
        assert_eq!(c["webviews"], serde_json::json!(["main"]));
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            use tauri::Manager;
            if let Some(w) = app.get_webview("main") {
                let _ = w.set_auto_resize(true);
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            use tauri::Manager;
            if window.label() == "main"
                && matches!(
                    event,
                    tauri::WindowEvent::Resized(_) | tauri::WindowEvent::ScaleFactorChanged { .. }
                )
            {
                browser::layout_browser(window.app_handle());
            }
        })
        .invoke_handler(tauri::generate_handler![
            browser::open_browser,
            browser::forget_logins,
            browser::show_view,
            browser::browser_nav,
            browser::open_devtools,
            grab::grab,
            grab::grab_result,
            fill::fill_post
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
