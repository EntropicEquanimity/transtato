//! Filling a new WordPress post from a chapter (spec §5).
//!
//! `wp_create_post` opens `{site}/wp-admin/post-new.php` in a foreground tab and runs
//! `fill.js` there. The page reports back through `wp_fill_result`, the only command
//! remote pages may call here, and only while a fill is waiting. Nothing is ever saved
//! or published, and cookies are never read.

use std::sync::Mutex;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};

use crate::browser::tabs::{is_tab_label, tab_label, tab_new};
use crate::browser::BrowserState;
use crate::db::{settings, Db};
use crate::error::AppError;

const FILL_JS: &str = include_str!("fill.js");
const DEFAULT_SITE: &str = "https://secondlifetranslations.com";
const LOAD_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PostPlan {
    pub title: String,
    pub slug: Option<String>,
    pub category: Option<String>,
    pub tags: Vec<String>,
    pub chapter_type: String,
    pub chapter_number: i64,
    pub chapter_part: Option<i64>,
    pub content: String,
    pub notes: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FillResult {
    pub filled: Vec<String>,
    pub missing: Vec<String>,
    pub login_needed: bool,
}

#[derive(Default)]
pub struct WpState {
    /// True from the moment the fill script is sent until its result arrives.
    pending: Mutex<bool>,
}

/// The new-post address for a site setting; trailing slashes and blanks are tolerated.
pub fn post_new_url(site: &str) -> Result<url::Url, AppError> {
    let site = site.trim().trim_end_matches('/');
    let site = if site.is_empty() { DEFAULT_SITE } else { site };
    let site = if site.contains("://") {
        site.to_string()
    } else {
        format!("https://{site}")
    };
    let u: url::Url = format!("{site}/wp-admin/post-new.php")
        .parse()
        .map_err(|_| AppError::Invalid("The WordPress site address in Settings isn't valid.".into()))?;
    if u.scheme() != "https" {
        return Err(AppError::Invalid(
            "The WordPress site address must start with https://.".into(),
        ));
    }
    Ok(u)
}

/// The script evaluated in the editor page: the plan as a JSON literal, then `fill.js`.
pub fn build_script(plan: &PostPlan) -> Result<String, AppError> {
    let json = serde_json::to_string(plan).map_err(|e| AppError::Invalid(e.to_string()))?;
    // A JSON document is a valid JS expression; escape `<` so no text can look like markup.
    let json = json.replace('<', "\\u003c");
    Ok(format!("var __PLAN = {json};\n{FILL_JS}"))
}

fn site_setting(app: &AppHandle) -> String {
    app.state::<Db>()
        .with(|c| settings::get(c, "wpSite"))
        .ok()
        .flatten()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_else(|| DEFAULT_SITE.to_string())
}

/// Async on purpose: it creates a tab webview, which deadlocks on the main thread on
/// Windows (see browser::capabilities_test::webview_creating_commands_are_async).
#[tauri::command]
pub async fn wp_create_post(app: AppHandle, plan: PostPlan) -> Result<(), AppError> {
    let url = post_new_url(&site_setting(&app))?;
    let script = build_script(&plan)?;
    let mut loads = app.state::<BrowserState>().subscribe_loads();
    loads.borrow_and_update();
    let tab = tab_new(app.clone(), Some(url.to_string()), false).await?;
    // Carry on after the timeout too: fill.js waits for the editor itself.
    let _ = tokio::time::timeout(LOAD_TIMEOUT, loads.changed()).await;
    let view = app
        .get_webview(&tab_label(tab.id))
        .ok_or_else(|| AppError::Invalid("The new tab was closed.".into()))?;
    *app.state::<WpState>().pending.lock().unwrap() = true;
    if let Err(e) = view.eval(script) {
        *app.state::<WpState>().pending.lock().unwrap() = false;
        return Err(AppError::Invalid(e.to_string()));
    }
    Ok(())
}

/// Called by `fill.js` inside a browser tab.
#[tauri::command]
pub fn wp_fill_result(
    webview: tauri::Webview,
    app: AppHandle,
    state: tauri::State<'_, WpState>,
    result: FillResult,
) -> Result<(), AppError> {
    if !is_tab_label(webview.label()) {
        return Err(AppError::Invalid("Not allowed here".into()));
    }
    // Ignore pages that report without being asked.
    let mut pending = state.pending.lock().unwrap();
    if *pending {
        *pending = false;
        let _ = app.emit_to("main", "wp-fill-result", &result);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan(content: &str) -> PostPlan {
        PostPlan {
            title: "Chapter 5: \"Five\"".into(),
            slug: Some("tc-chapter-5".into()),
            category: Some("TC".into()),
            tags: vec!["a".into()],
            chapter_type: "Chapter".into(),
            chapter_number: 5,
            chapter_part: None,
            content: content.into(),
            notes: vec![],
        }
    }

    #[test]
    fn url_from_site_setting() {
        assert_eq!(
            post_new_url("https://example.test/").unwrap().as_str(),
            "https://example.test/wp-admin/post-new.php"
        );
        assert_eq!(
            post_new_url("").unwrap().as_str(),
            "https://secondlifetranslations.com/wp-admin/post-new.php"
        );
        assert_eq!(
            post_new_url("example.test").unwrap().as_str(),
            "https://example.test/wp-admin/post-new.php"
        );
        assert!(post_new_url("http://example.test").is_err());
    }

    #[test]
    fn script_embeds_plan_as_json_not_raw_text() {
        let nasty = "line\"; alert(1); //\n</script><b>\u{2028}";
        let s = build_script(&plan(nasty)).unwrap();
        assert!(s.starts_with("var __PLAN = {"));
        assert!(!s.contains("</script>"));
        // The plan survives a JSON round trip.
        let json = s.lines().next().unwrap();
        let json = json.trim_start_matches("var __PLAN = ").trim_end_matches(';');
        let back: PostPlan = serde_json::from_str(json).unwrap();
        assert_eq!(back.content, nasty);
        assert!(s.contains("wp_fill_result"));
    }

    #[test]
    fn fill_script_never_touches_cookies_or_saves() {
        assert!(!FILL_JS.contains("cookie"));
        assert!(!FILL_JS.contains("localStorage"));
        assert!(!FILL_JS.contains("savePost"));
        assert!(!FILL_JS.contains("status: 'publish'"));
    }

    #[test]
    fn fill_result_json_shape() {
        let r: FillResult =
            serde_json::from_str(r#"{"filled":["Title"],"missing":[],"loginNeeded":true}"#).unwrap();
        assert!(r.login_needed);
    }
}
