//! Pins the capability lock-down: the browser webview lives inside window `main`, so a
//! window-scoped capability would hand remote pages every permission of the main UI.

use serde_json::Value;
use std::path::PathBuf;

fn dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("capabilities")
}

fn load(name: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(dir().join(name)).unwrap()).unwrap()
}

#[test]
fn browser_capability_allows_grab_and_wp_fill_result_only() {
    let c = load("browser.json");
    assert_eq!(c["permissions"], serde_json::json!(["allow-grab-result", "allow-wp-fill-result"]));
    assert_eq!(c["webviews"], serde_json::json!(["browser-*"]));
    assert_eq!(c["remote"]["urls"], serde_json::json!(["https://*"]));
    assert!(c.get("windows").is_none());
}

/// The capability glob must match every tab webview label, and nothing the main UI uses.
#[test]
fn browser_capability_glob_matches_tab_labels_only() {
    let c = load("browser.json");
    let pat = glob::Pattern::new(c["webviews"][0].as_str().unwrap()).unwrap();
    assert!(pat.matches("browser-1"));
    assert!(pat.matches("browser-42"));
    assert!(!pat.matches("main"));
    assert!(!pat.matches("popup-0"));
    assert!(!pat.matches("browser"));
    assert!(crate::browser::tabs::is_tab_label("browser-1"));
}

/// The pop-up webview is app content (no `remote`), gets only the commands it uses, and its
/// label is neither a tab's nor covered by the browser capability.
#[test]
fn toast_capability_is_narrow() {
    let c = load("toast.json");
    assert_eq!(c["webviews"], serde_json::json!([crate::browser::toast::TOAST_LABEL]));
    assert!(c.get("remote").is_none());
    assert!(c.get("windows").is_none());
    assert_eq!(
        c["permissions"],
        serde_json::json!([
            "core:event:allow-listen",
            "core:event:allow-unlisten",
            "allow-toast-current",
            "allow-toast-resize",
            "allow-toast-action"
        ])
    );
    let browser = load("browser.json");
    let pat = glob::Pattern::new(browser["webviews"][0].as_str().unwrap()).unwrap();
    assert!(!pat.matches(crate::browser::toast::TOAST_LABEL));
    assert!(!crate::browser::tabs::is_tab_label(crate::browser::toast::TOAST_LABEL));
    assert_eq!(load("main.json")["webviews"], serde_json::json!(["main"]));
}

#[test]
fn main_ui_cannot_call_toast_webview_commands() {
    let set = std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("permissions")
            .join("main-ui.toml"),
    )
    .unwrap();
    assert!(set.contains("\"allow-toast-show\""));
    assert!(set.contains("\"allow-toast-hide\""));
    assert!(!set.contains("allow-toast-current"));
    assert!(!set.contains("allow-toast-resize"));
    assert!(!set.contains("allow-toast-action"));
}

#[test]
fn no_capability_uses_windows_key() {
    let mut seen = 0;
    for entry in std::fs::read_dir(dir()).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let c: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert!(
            c.get("windows").is_none(),
            "{} uses \"windows\"",
            path.display()
        );
        assert!(
            c.get("webviews").is_some(),
            "{} has no \"webviews\"",
            path.display()
        );
        seen += 1;
    }
    assert!(seen >= 3);
    assert_eq!(load("main.json")["webviews"], serde_json::json!(["main"]));
}

#[test]
fn main_ui_cannot_report_grab_results() {
    let set = std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("permissions")
            .join("main-ui.toml"),
    )
    .unwrap();
    assert!(set.contains("\"allow-grab\""));
    assert!(!set.contains("allow-grab-result"));
    assert!(!set.contains("allow-wp-fill-result"));
    assert!(set.contains("allow-wp-create-post"));
}

/// Tauri runs sync commands on the main thread. On Windows, creating a webview there
/// deadlocks: the half-made browser covers the content area and every later sync command
/// waits forever. Any command that creates a webview must be `async`.
#[test]
fn webview_creating_commands_are_async() {
    let src = std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/browser/mod.rs"),
    )
    .unwrap();
    assert!(
        src.contains("pub async fn open_url("),
        "open_url creates the browser webview, so it must be an async command"
    );
    for name in ["show_view", "browser_nav"] {
        assert!(
            src.contains(&format!("pub async fn {name}(")),
            "{name} shows or drives a webview, so it must be an async command"
        );
    }
    let tabs = std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/browser/tabs.rs"),
    )
    .unwrap();
    for name in [
        "tab_list",
        "tab_new",
        "tab_close",
        "tab_activate",
        "tab_move",
        "tab_reopen_closed",
    ] {
        assert!(
            tabs.contains(&format!("pub async fn {name}(")),
            "{name} must be an async command"
        );
    }
    let toast = std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/browser/toast.rs"),
    )
    .unwrap();
    for name in ["toast_show", "toast_hide"] {
        assert!(
            toast.contains(&format!("pub async fn {name}(")),
            "{name} may create the pop-up webview, so it must be an async command"
        );
    }
    let wp = std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/wordpress/mod.rs"),
    )
    .unwrap();
    assert!(
        wp.contains("pub async fn wp_create_post("),
        "wp_create_post creates a tab webview, so it must be an async command"
    );
}
