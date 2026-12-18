//! Filling a new WordPress post from a chapter (spec §5).
//!
//! `wp_create_post` opens `{site}/wp-admin/post-new.php` and runs `fill.js` there. The page
//! reports back through `wp_fill_result`, the only command remote pages may call here, and
//! only while a fill is waiting. Cookies are never read and nothing is ever published.
//!
//! The plan's `mode` says what happens after filling:
//! - `open`: the editor opens in a foreground tab and nothing is saved.
//! - `draft`: the editor loads in a hidden webview (label `browser-wpbg-<n>`, never a tab),
//!   saves the post as a draft, and the webview is closed.
//! - `draftOpen`: as `draft`, then the saved draft opens in a normal tab.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::webview::{NewWindowResponse, PageLoadEvent, WebviewBuilder};
use tauri::{AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, WebviewUrl};

use crate::browser::tabs::{is_tab_label, tab_label, tab_new};
use crate::browser::{profile_dir_for, BrowserState};
use crate::db::{settings, Db};
use crate::error::AppError;

const FILL_JS: &str = include_str!("fill.js");
const DEFAULT_SITE: &str = "https://secondlifetranslations.com";
const LOAD_TIMEOUT: Duration = Duration::from_secs(30);
/// A fill nobody reported on is forgotten after this long (only filling).
const FILL_TIMEOUT: Duration = Duration::from_secs(40);
/// The same when the fill also saves a draft: the save and the meta box save add time.
const SAVE_TIMEOUT: Duration = Duration::from_secs(90);
/// Labels of the hidden webviews that save drafts. Covered by the browser capability
/// (`browser-*`) so the page may call `wp_fill_result`, but never a tab label.
const BG_PREFIX: &str = "browser-wpbg-";
static BG_COUNTER: AtomicU64 = AtomicU64::new(1);

/// What happens once the post is filled in.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum PostMode {
    /// Open it in a tab; nothing is saved.
    #[default]
    Open,
    /// Save it as a draft in the background; no tab opens.
    Draft,
    /// Save it as a draft in the background, then open it in a tab.
    DraftOpen,
}

impl PostMode {
    /// Whether the fill runs in a hidden webview and saves a draft.
    pub fn saves(self) -> bool {
        self != PostMode::Open
    }

    /// How long the slot waits for this fill's result.
    pub fn fill_timeout(self) -> Duration {
        if self.saves() { SAVE_TIMEOUT } else { FILL_TIMEOUT }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PostPlan {
    pub title: String,
    pub slug: Option<String>,
    pub category: Option<String>,
    pub tags: Vec<String>,
    pub chapter_type: String,
    /// None for a summary, which has no chapter number.
    pub chapter_number: Option<i64>,
    pub chapter_part: Option<i64>,
    pub content: String,
    pub notes: Vec<String>,
    #[serde(default)]
    pub mode: PostMode,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct FillResult {
    pub filled: Vec<String>,
    pub missing: Vec<String>,
    pub login_needed: bool,
    /// The post was saved as a draft (draft modes only).
    #[serde(default)]
    pub saved: bool,
    #[serde(default)]
    pub post_id: Option<i64>,
    /// Set here, never by the page: the saved draft's editor address.
    #[serde(default)]
    pub edit_url: Option<String>,
    /// Set here, never by the page: where to log in after a hidden run hit a login page.
    #[serde(default)]
    pub login_url: Option<String>,
    /// Set here, never by the page.
    #[serde(default)]
    pub mode: PostMode,
}

/// The fill that is waiting for its result.
#[derive(Debug, Clone, PartialEq)]
pub struct Fill {
    /// So a timeout only clears the fill it was started for.
    pub token: u64,
    /// The webview running the script; empty until it exists.
    pub label: String,
    pub mode: PostMode,
    /// The site's post-new.php address, for building the draft's links.
    pub post_new: url::Url,
}

/// One fill at a time, bound to the webview that runs it.
#[derive(Debug, Default)]
pub struct FillSlot {
    current: Option<Fill>,
    next: u64,
}

impl FillSlot {
    /// Reserves the slot, refusing when a fill is already waiting.
    pub fn reserve(&mut self, mode: PostMode, post_new: url::Url) -> Result<u64, AppError> {
        if self.current.is_some() {
            return Err(AppError::Invalid(
                "A post is already being filled in. Wait a moment and try again.".into(),
            ));
        }
        self.next += 1;
        self.current = Some(Fill {
            token: self.next,
            label: String::new(),
            mode,
            post_new,
        });
        Ok(self.next)
    }

    /// Ties the reservation to the webview that will run the script.
    pub fn bind(&mut self, token: u64, label: &str) -> bool {
        match &mut self.current {
            Some(f) if f.token == token => {
                f.label = label.to_string();
                true
            }
            _ => false,
        }
    }

    /// Accepts a result from `label` (only the bound webview) and frees the slot.
    pub fn accept(&mut self, label: &str) -> Option<Fill> {
        match &self.current {
            Some(f) if !f.label.is_empty() && f.label == label => self.current.take(),
            _ => None,
        }
    }

    /// Frees the slot if it still belongs to `token` (timeout or failure).
    pub fn release(&mut self, token: u64) -> Option<Fill> {
        if self.current.as_ref().is_some_and(|f| f.token == token) {
            self.current.take()
        } else {
            None
        }
    }

    /// Frees the slot if its webview is `label` (the tab was closed).
    pub fn clear_label(&mut self, label: &str) {
        if self.current.as_ref().is_some_and(|f| f.label == label) {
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

pub fn bg_label(n: u64) -> String {
    format!("{BG_PREFIX}{n}")
}

/// True for `browser-wpbg-<number>`: a hidden draft-saving webview, never a tab.
pub fn is_bg_label(label: &str) -> bool {
    label
        .strip_prefix(BG_PREFIX)
        .is_some_and(|r| !r.is_empty() && r.bytes().all(|b| b.is_ascii_digit()))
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

/// `{site}/wp-admin/post.php?post=ID&action=edit`, next to post-new.php.
pub fn edit_url(post_new: &url::Url, post_id: i64) -> String {
    let mut u = post_new.join("post.php").expect("post.php is a valid relative URL");
    u.set_query(Some(&format!("post={post_id}&action=edit")));
    u.to_string()
}

/// `{site}/wp-admin/`: WordPress sends a logged-out visitor to its login page from here.
pub fn login_url(post_new: &url::Url) -> String {
    post_new.join("./").expect("./ is a valid relative URL").to_string()
}

/// The page's report, with the fields only this side may set filled in from the fill.
pub fn finish_result(mut r: FillResult, fill: &Fill) -> FillResult {
    r.mode = fill.mode;
    r.edit_url = None;
    r.login_url = None;
    r.post_id = r.post_id.filter(|id| *id > 0);
    if !fill.mode.saves() || r.login_needed {
        // An open fill never saves, whatever the page says.
        r.saved = false;
    }
    if r.saved {
        r.edit_url = r.post_id.map(|id| edit_url(&fill.post_new, id));
    }
    if r.login_needed && fill.mode.saves() {
        r.login_url = Some(login_url(&fill.post_new));
    }
    r
}

/// What the user hears when a draft-saving fill never reported.
pub fn timed_out_result(fill: &Fill) -> FillResult {
    FillResult {
        missing: vec!["WordPress didn't answer in time, so the draft may not be saved".into()],
        mode: fill.mode,
        ..Default::default()
    }
}

/// The script evaluated in the editor page: the plan as a JSON literal, then `fill.js`.
pub fn build_script(plan: &PostPlan) -> Result<String, AppError> {
    let mut value = serde_json::to_value(plan).map_err(|e| AppError::Invalid(e.to_string()))?;
    // The script never sees mode names, only whether to save a draft.
    value["saveDraft"] = plan.mode.saves().into();
    let json = serde_json::to_string(&value).map_err(|e| AppError::Invalid(e.to_string()))?;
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

/// Closes a hidden draft webview, after the command that may be running in it returns.
fn close_bg(app: &AppHandle, label: &str) {
    if !is_bg_label(label) {
        return;
    }
    let app = app.clone();
    let label = label.to_string();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_millis(50)).await;
        if let Some(v) = app.get_webview(&label) {
            let _ = v.close();
        }
    });
}

/// Async on purpose: it creates a webview, which deadlocks on the main thread on
/// Windows (see browser::capabilities_test::webview_creating_commands_are_async).
#[tauri::command]
pub async fn wp_create_post(app: AppHandle, plan: PostPlan) -> Result<(), AppError> {
    let url = post_new_url(&site_setting(&app))?;
    let script = build_script(&plan)?;
    let mode = plan.mode;
    let token = app
        .state::<WpState>()
        .slot
        .lock()
        .unwrap()
        .reserve(mode, url.clone())?;
    let started = if mode.saves() {
        start_hidden_fill(&app, url, script, token).await
    } else {
        start_fill(&app, url, script, token).await
    };
    if let Err(e) = started {
        let freed = app.state::<WpState>().slot.lock().unwrap().release(token);
        if let Some(f) = freed {
            close_bg(&app, &f.label);
        }
        return Err(e);
    }
    let timer = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(mode.fill_timeout()).await;
        let freed = timer.state::<WpState>().slot.lock().unwrap().release(token);
        if let Some(f) = freed.filter(|f| f.mode.saves()) {
            close_bg(&timer, &f.label);
            let _ = timer.emit_to("main", "wp-fill-result", timed_out_result(&f));
        }
    });
    Ok(())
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
    Ok(())
}

/// Loads the editor in a webview the user never sees: a child of the main window placed
/// far outside it (so it is clipped away, but still renders and runs timers normally),
/// sharing the browser tabs' profile so the WordPress login is the same. It is not a tab:
/// the tab list, tab strip and saved tabs never include it.
async fn start_hidden_fill(
    app: &AppHandle,
    url: url::Url,
    script: String,
    token: u64,
) -> Result<(), AppError> {
    let label = bg_label(BG_COUNTER.fetch_add(1, Ordering::Relaxed));
    if !app.state::<WpState>().slot.lock().unwrap().bind(token, &label) {
        return Err(AppError::Invalid("The post was cancelled.".into()));
    }
    let window = app
        .get_window("main")
        .ok_or_else(|| AppError::NotFound("The main window".into()))?;
    let (loaded_tx, mut loaded) = tokio::sync::watch::channel(0u64);
    let builder = WebviewBuilder::new(&label, WebviewUrl::External(url))
        .data_directory(profile_dir_for(app))
        .on_page_load(move |_, payload| {
            if payload.event() == PageLoadEvent::Finished {
                loaded_tx.send_modify(|n| *n += 1);
            }
        })
        // No pop-ups or new tabs from a page nobody is looking at.
        .on_new_window(|_, _| NewWindowResponse::Deny);
    let view = window
        .add_child(
            builder,
            LogicalPosition::new(-30000.0, -30000.0),
            LogicalSize::new(1280.0, 900.0),
        )
        .map_err(|e| AppError::Invalid(e.to_string()))?;
    #[cfg(windows)]
    {
        if let Err(e) = view.with_webview(|pw| crate::browser::popup::mute(&pw)) {
            eprintln!("[transtato] with_webview failed: {e}");
        }
    }
    let _ = view;
    // Carry on after the timeout too: fill.js waits for the editor itself.
    let _ = tokio::time::timeout(LOAD_TIMEOUT, loaded.changed()).await;
    let view = app
        .get_webview(&label)
        .ok_or_else(|| AppError::Invalid("The post was cancelled.".into()))?;
    view.eval(script).map_err(|e| AppError::Invalid(e.to_string()))?;
    Ok(())
}

/// Called by `fill.js` inside a browser tab or a hidden draft webview.
#[tauri::command]
pub fn wp_fill_result(
    webview: tauri::Webview,
    app: AppHandle,
    state: tauri::State<'_, WpState>,
    result: FillResult,
) -> Result<(), AppError> {
    let label = webview.label();
    if !is_tab_label(label) && !is_bg_label(label) {
        return Err(AppError::Invalid("Not allowed here".into()));
    }
    // Ignore pages that report without being asked, or that aren't the one being filled.
    let Some(fill) = state.slot.lock().unwrap().accept(label) else {
        return Ok(());
    };
    let result = finish_result(result, &fill);
    close_bg(&app, label);
    match (&result.edit_url, fill.mode) {
        (Some(url), PostMode::DraftOpen) => {
            let url = url.clone();
            tauri::async_runtime::spawn(async move {
                if let Err(e) = tab_new(app.clone(), Some(url), false).await {
                    eprintln!("[transtato] couldn't open the saved draft: {e}");
                }
                let _ = app.emit_to("main", "wp-fill-result", &result);
            });
        }
        _ => {
            let _ = app.emit_to("main", "wp-fill-result", &result);
        }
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
            chapter_number: Some(5),
            chapter_part: None,
            content: content.into(),
            notes: vec![],
            mode: PostMode::Open,
        }
    }

    fn site() -> url::Url {
        post_new_url("https://example.test").unwrap()
    }

    fn fill(mode: PostMode) -> Fill {
        Fill {
            token: 1,
            label: "browser-wpbg-1".into(),
            mode,
            post_new: site(),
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
    fn edit_and_login_urls_sit_next_to_post_new() {
        assert_eq!(
            edit_url(&site(), 42),
            "https://example.test/wp-admin/post.php?post=42&action=edit"
        );
        assert_eq!(
            edit_url(&post_new_url("https://example.test/blog/").unwrap(), 7),
            "https://example.test/blog/wp-admin/post.php?post=7&action=edit"
        );
        assert_eq!(login_url(&site()), "https://example.test/wp-admin/");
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
        assert!(s.contains("\"mode\":\"open\""));
        assert!(s.contains("\"saveDraft\":false"));
        let mut p = plan("x");
        p.mode = PostMode::DraftOpen;
        assert!(build_script(&p).unwrap().contains("\"saveDraft\":true"));
    }

    #[test]
    fn plan_accepts_a_null_chapter_number() {
        let s = r#"{"title":"Summary","slug":null,"category":null,"tags":[],"chapterType":"Chapter",
            "chapterNumber":null,"chapterPart":null,"content":"","notes":[]}"#;
        let p: PostPlan = serde_json::from_str(s).unwrap();
        assert_eq!(p.chapter_number, None);
        assert!(build_script(&p).unwrap().contains("\"chapterNumber\":null"));
    }

    #[test]
    fn plan_mode_defaults_to_open_and_uses_camel_case() {
        let old = r#"{"title":"T","slug":null,"category":null,"tags":[],"chapterType":"Chapter",
            "chapterNumber":1,"chapterPart":null,"content":"","notes":[]}"#;
        let p: PostPlan = serde_json::from_str(old).unwrap();
        assert_eq!(p.mode, PostMode::Open);
        for (text, mode) in [
            ("\"open\"", PostMode::Open),
            ("\"draft\"", PostMode::Draft),
            ("\"draftOpen\"", PostMode::DraftOpen),
        ] {
            assert_eq!(serde_json::from_str::<PostMode>(text).unwrap(), mode);
            assert_eq!(serde_json::to_string(&mode).unwrap(), text);
        }
        assert!(serde_json::from_str::<PostMode>("\"publish\"").is_err());
    }

    #[test]
    fn slot_timeout_is_longer_when_saving() {
        assert_eq!(PostMode::Open.fill_timeout(), Duration::from_secs(40));
        assert_eq!(PostMode::Draft.fill_timeout(), Duration::from_secs(90));
        assert_eq!(PostMode::DraftOpen.fill_timeout(), Duration::from_secs(90));
        assert!(!PostMode::Open.saves());
        assert!(PostMode::Draft.saves() && PostMode::DraftOpen.saves());
    }

    #[test]
    fn hidden_webview_label_is_never_a_tab() {
        assert_eq!(bg_label(3), "browser-wpbg-3");
        assert!(is_bg_label("browser-wpbg-3"));
        assert!(!is_tab_label("browser-wpbg-3"));
        assert!(!is_bg_label("browser-3"));
        assert!(!is_bg_label("browser-wpbg-"));
        assert!(!is_bg_label("browser-wpbg-x"));
        assert!(!is_bg_label("main"));
        // ...but the browser capability covers it, so its page may report a fill.
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("capabilities/browser.json");
        let cap: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let pat = glob::Pattern::new(cap["webviews"][0].as_str().unwrap()).unwrap();
        assert!(pat.matches(&bg_label(12)));
    }

    #[test]
    fn fill_script_never_touches_cookies_or_publishes() {
        assert!(!FILL_JS.contains("cookie"));
        assert!(!FILL_JS.contains("localStorage"));
        assert!(!FILL_JS.to_lowercase().contains("publish"));
        assert!(!FILL_JS.contains("autosave"));
        // The only status it ever sets is draft.
        let statuses: Vec<_> = FILL_JS.match_indices("status:").collect();
        assert_eq!(statuses.len(), 1, "one status edit");
        assert!(FILL_JS.contains("editPost({ status: 'draft' })"));
    }

    #[test]
    fn fill_script_saves_only_when_plan_says_draft() {
        // Git may check the script out with CRLF endings (Windows CI).
        let js = FILL_JS.replace("\r\n", "\n");
        assert_eq!(js.matches("savePost").count(), 1);
        // savePost lives in saveDraft()...
        let start = js.find("async function saveDraft()").expect("saveDraft");
        let end = start + js[start..].find("\n  }\n").expect("end of saveDraft");
        let at = js.find("savePost").unwrap();
        assert!(start < at && at < end, "savePost outside saveDraft");
        // ...which is called once, behind the mode check.
        assert_eq!(FILL_JS.matches("saveDraft(").count(), 2);
        assert!(FILL_JS.contains("if (plan.saveDraft) await saveDraft();"));
        assert!(!FILL_JS.contains("plan.mode"));
        // It refuses to save anything that isn't a draft.
        assert!(FILL_JS.contains("status !== 'draft' && status !== 'auto-draft'"));
        assert!(FILL_JS.contains("didPostSaveRequestSucceed"));
        assert!(FILL_JS.contains("isSavingMetaBoxes"));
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
        assert!(!r.saved);
        assert_eq!(r.post_id, None);
        assert_eq!(r.mode, PostMode::Open);
        let r: FillResult = serde_json::from_str(
            r#"{"filled":[],"missing":[],"loginNeeded":false,"saved":true,"postId":9}"#,
        )
        .unwrap();
        assert!(r.saved);
        assert_eq!(r.post_id, Some(9));
        let out = serde_json::to_value(finish_result(r, &fill(PostMode::Draft))).unwrap();
        assert_eq!(out["editUrl"], "https://example.test/wp-admin/post.php?post=9&action=edit");
        assert_eq!(out["mode"], "draft");
        assert_eq!(out["loginUrl"], serde_json::Value::Null);
    }

    #[test]
    fn finish_result_sets_links_only_from_trusted_fields() {
        let page = FillResult {
            saved: true,
            post_id: Some(5),
            edit_url: Some("https://evil.test/".into()),
            login_url: Some("https://evil.test/".into()),
            mode: PostMode::DraftOpen,
            ..Default::default()
        };
        // An open fill can't claim to have saved.
        let r = finish_result(page.clone(), &fill(PostMode::Open));
        assert!(!r.saved);
        assert_eq!(r.edit_url, None);
        assert_eq!(r.login_url, None);
        assert_eq!(r.mode, PostMode::Open);
        // A draft fill gets the editor link built from the site, not the page's.
        let r = finish_result(page.clone(), &fill(PostMode::Draft));
        assert_eq!(
            r.edit_url.as_deref(),
            Some("https://example.test/wp-admin/post.php?post=5&action=edit")
        );
        assert_eq!(r.mode, PostMode::Draft);
        // A bad post id gives no link.
        let r = finish_result(FillResult { post_id: Some(-1), ..page.clone() }, &fill(PostMode::Draft));
        assert_eq!(r.edit_url, None);
        // Login needed in a hidden run: a login link, never "saved".
        let login = FillResult { login_needed: true, ..page };
        let r = finish_result(login.clone(), &fill(PostMode::Draft));
        assert!(!r.saved);
        assert_eq!(r.login_url.as_deref(), Some("https://example.test/wp-admin/"));
        // In a tab the user logs in right there.
        assert_eq!(finish_result(login, &fill(PostMode::Open)).login_url, None);
        // A hidden run that never reported says so.
        let t = timed_out_result(&fill(PostMode::DraftOpen));
        assert!(!t.saved && !t.missing.is_empty());
        assert_eq!(t.mode, PostMode::DraftOpen);
    }

    #[test]
    fn fill_slot_refuses_second_fill_and_binds_to_tab() {
        let mut s = FillSlot::default();
        let t = s.reserve(PostMode::Open, site()).unwrap();
        let err = s.reserve(PostMode::Draft, site()).unwrap_err();
        assert!(err.to_string().contains("already being filled in"));
        // Unbound: nobody may report yet.
        assert!(s.accept("browser-1").is_none());
        assert!(s.bind(t, "browser-1"));
        assert!(s.accept("browser-2").is_none());
        let f = s.accept("browser-1").unwrap();
        assert_eq!(f.mode, PostMode::Open);
        // Free again, and a second result is ignored.
        assert!(s.accept("browser-1").is_none());
        assert!(s.reserve(PostMode::Open, site()).is_ok());
    }

    #[test]
    fn fill_slot_covers_the_hidden_webview() {
        let mut s = FillSlot::default();
        let t = s.reserve(PostMode::Draft, site()).unwrap();
        assert!(s.bind(t, &bg_label(1)));
        // Only one fill at a time, hidden or not.
        assert!(s.reserve(PostMode::Open, site()).is_err());
        // A tab can't report for the hidden fill.
        assert!(s.accept("browser-1").is_none());
        let f = s.accept(&bg_label(1)).unwrap();
        assert_eq!((f.mode, f.label.as_str()), (PostMode::Draft, "browser-wpbg-1"));
        // Timeout hands back the fill so its webview can be closed.
        let t2 = s.reserve(PostMode::DraftOpen, site()).unwrap();
        s.bind(t2, &bg_label(2));
        let f = s.release(t2).unwrap();
        assert_eq!(f.label, "browser-wpbg-2");
        assert!(s.release(t2).is_none());
    }

    #[test]
    fn fill_slot_clears_on_tab_close_and_timeout() {
        let mut s = FillSlot::default();
        let t = s.reserve(PostMode::Open, site()).unwrap();
        s.bind(t, "browser-3");
        s.clear_label("browser-4");
        assert!(s.reserve(PostMode::Open, site()).is_err());
        s.clear_label("browser-3");
        let t2 = s.reserve(PostMode::Open, site()).unwrap();
        s.bind(t2, "browser-5");
        // A stale timeout for the first fill doesn't free the second.
        assert!(s.release(t).is_none());
        assert!(s.reserve(PostMode::Open, site()).is_err());
        assert!(s.release(t2).is_some());
        assert!(s.reserve(PostMode::Open, site()).is_ok());
        // A late bind for a released fill fails.
        assert!(!s.bind(t2, "browser-9"));
    }
}
