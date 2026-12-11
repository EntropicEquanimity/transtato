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
/// A fill nobody reported on is forgotten after this long.
const FILL_TIMEOUT: Duration = Duration::from_secs(40);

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

/// The fill that is waiting for its result: which tab runs it, and a token so a timeout
/// only clears the fill it was started for.
#[derive(Debug, Default)]
pub struct FillSlot {
    /// (token, tab webview label; empty until the tab exists)
    current: Option<(u64, String)>,
    next: u64,
}

impl FillSlot {
    /// Reserves the slot, refusing when a fill is already waiting.
    pub fn reserve(&mut self) -> Result<u64, AppError> {
        if self.current.is_some() {
            return Err(AppError::Invalid(
                "A post is already being filled in. Wait a moment and try again.".into(),
            ));
        }
        self.next += 1;
        self.current = Some((self.next, String::new()));
        Ok(self.next)
    }

    /// Ties the reservation to the tab that will run the script.
    pub fn bind(&mut self, token: u64, label: &str) -> bool {
        match &mut self.current {
            Some((t, l)) if *t == token => {
                *l = label.to_string();
                true
            }
            _ => false,
        }
    }

    /// Accepts a result from `label` (only the bound tab) and frees the slot.
    pub fn accept(&mut self, label: &str) -> bool {
        match &self.current {
            Some((_, l)) if !l.is_empty() && l == label => {
                self.current = None;
                true
            }
            _ => false,
        }
    }

    /// Frees the slot if it still belongs to `token` (timeout or failure).
    pub fn release(&mut self, token: u64) {
        if self.current.as_ref().is_some_and(|(t, _)| *t == token) {
            self.current = None;
        }
    }

    /// Frees the slot if its tab is `label` (the tab was closed).
    pub fn clear_label(&mut self, label: &str) {
        if self.current.as_ref().is_some_and(|(_, l)| l == label) {
            self.current = None;
        }
    }
}

#[derive(Default)]
pub struct WpState {
    slot: Mutex<FillSlot>,
}

/// A browser tab was closed: a fill waiting on it will never report.
pub fn tab_closed(app: &AppHandle, label: &str) {
    if let Some(state) = app.try_state::<WpState>() {
        state.slot.lock().unwrap().clear_label(label);
    }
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
    let token = app.state::<WpState>().slot.lock().unwrap().reserve()?;
    let release = |app: &AppHandle| app.state::<WpState>().slot.lock().unwrap().release(token);
    match start_fill(&app, url, script, token).await {
        Ok(()) => Ok(()),
        Err(e) => {
            release(&app);
            Err(e)
        }
    }
}

async fn start_fill(
    app: &AppHandle,
    url: url::Url,
    script: String,
    token: u64,
) -> Result<(), AppError> {
    let mut loads = app.state::<BrowserState>().subscribe_loads();
    loads.borrow_and_update();
    let tab = tab_new(app.clone(), Some(url.to_string()), false).await?;
    let label = tab_label(tab.id);
    // Carry on after the timeout too: fill.js waits for the editor itself.
    let _ = tokio::time::timeout(LOAD_TIMEOUT, loads.changed()).await;
    let view = app
        .get_webview(&label)
        .ok_or_else(|| AppError::Invalid("The new tab was closed.".into()))?;
    if !app.state::<WpState>().slot.lock().unwrap().bind(token, &label) {
        return Err(AppError::Invalid("The new tab was closed.".into()));
    }
    view.eval(script).map_err(|e| AppError::Invalid(e.to_string()))?;
    let timer = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(FILL_TIMEOUT).await;
        timer.state::<WpState>().slot.lock().unwrap().release(token);
    });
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
    // Ignore pages that report without being asked, or that aren't the tab being filled.
    if state.slot.lock().unwrap().accept(webview.label()) {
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
    fn fill_script_sets_chapter_details_by_acf_name() {
        for name in ["chapter_type", "chapter_number", "chapter_part"] {
            assert!(FILL_JS.contains(name), "{name}");
        }
        assert!(!FILL_JS.contains("TODO(recon)"));
        assert!(FILL_JS.contains("input[type=\"password\"]"));
    }

    #[test]
    fn fill_result_json_shape() {
        let r: FillResult =
            serde_json::from_str(r#"{"filled":["Title"],"missing":[],"loginNeeded":true}"#).unwrap();
        assert!(r.login_needed);
    }

    #[test]
    fn fill_slot_refuses_second_fill_and_binds_to_tab() {
        let mut s = FillSlot::default();
        let t = s.reserve().unwrap();
        let err = s.reserve().unwrap_err();
        assert!(err.to_string().contains("already being filled in"));
        // Unbound: nobody may report yet.
        assert!(!s.accept("browser-1"));
        assert!(s.bind(t, "browser-1"));
        assert!(!s.accept("browser-2"));
        assert!(s.accept("browser-1"));
        // Free again, and a second result is ignored.
        assert!(!s.accept("browser-1"));
        assert!(s.reserve().is_ok());
    }

    #[test]
    fn fill_slot_clears_on_tab_close_and_timeout() {
        let mut s = FillSlot::default();
        let t = s.reserve().unwrap();
        s.bind(t, "browser-3");
        s.clear_label("browser-4");
        assert!(s.reserve().is_err());
        s.clear_label("browser-3");
        let t2 = s.reserve().unwrap();
        s.bind(t2, "browser-5");
        // A stale timeout for the first fill doesn't free the second.
        s.release(t);
        assert!(s.reserve().is_err());
        s.release(t2);
        assert!(s.reserve().is_ok());
        // A late bind for a released fill fails.
        assert!(!s.bind(t2, "browser-9"));
    }
}
