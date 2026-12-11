//! Bing's free web translator. Best-effort and off by default.
//!
//! The flow (as used by Bing's own translator page; NOT verified live by the
//! builder, only against mocks, because it is an unofficial and changing page):
//!
//! 1. `GET https://www.bing.com/translator` returns HTML containing
//!    - `IG:"<hex>"` (page instance id),
//!    - `data-iid="translator.NNNN.N"` (page id),
//!    - `params_AbusePreventionHelper = [<key>,"<token>",<ttl ms>];`
//!      and sets a few cookies.
//! 2. `POST https://www.bing.com/ttranslatev3?isVertical=1&IG=<IG>&IID=<iid>.<n>`
//!    with `Content-Type: application/x-www-form-urlencoded`, the cookies from step 1,
//!    and form fields `fromLang`, `to`, `text`, `token`, `key`
//!    (`fromLang`/`to` use the Azure codes, e.g. `zh-Hans`, `en`).
//! 3. The reply is `[{"translations":[{"text":"...","to":"en"}]}]`. An error comes
//!    back as an object such as `{"statusCode":429,...}` (or HTTP 429), which means
//!    Bing blocked the request.
//!
//! The text limit is about 1000 characters per request, so each paragraph is sent on
//! its own. The scraped session is cached for 10 minutes; any failed request clears
//! it and (when the session was a cached one) retries once with a fresh session.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use async_trait::async_trait;

use super::http;
use super::langs::Lang;
use super::{Engine, EngineConfig, EngineError, TranslateRequest};

const DEFAULT_BASE: &str = "https://www.bing.com";

pub struct BingFree;

const SESSION_TTL: Duration = Duration::from_secs(600);

static SESSION: Mutex<Option<(Instant, Session)>> = Mutex::new(None);

#[derive(Clone)]
struct Session {
    /// The Bing address this session was scraped from.
    base: String,
    ig: String,
    iid: String,
    key: String,
    token: String,
    cookie: String,
}

#[async_trait]
impl Engine for BingFree {
    fn id(&self) -> &'static str {
        "bing_free"
    }
    fn display_name(&self) -> &'static str {
        "Bing Translator"
    }
    fn color(&self) -> &'static str {
        "#7BD389"
    }
    fn free_note(&self) -> &'static str {
        "Free, no sign-up. Bing may block it if you translate a lot."
    }
    fn needs_key(&self) -> bool {
        false
    }
    fn max_chars_per_request(&self) -> usize {
        1000
    }

    async fn translate(&self, req: &TranslateRequest, cfg: &EngineConfig) -> Result<Vec<String>, EngineError> {
        let base = cfg.base_url.as_deref().unwrap_or(DEFAULT_BASE);
        let (session, cached) = match cached_session(base) {
            Some(s) => (s, true),
            None => (open_session(base).await?, false),
        };
        match translate_all(base, &session, req).await {
            Ok(out) => {
                store_session(session);
                Ok(out)
            }
            Err(_) if cached => {
                // The cached session may have expired: start over with a fresh one.
                clear_session();
                let session = open_session(base).await?;
                match translate_all(base, &session, req).await {
                    Ok(out) => {
                        store_session(session);
                        Ok(out)
                    }
                    Err(e) => Err(e),
                }
            }
            Err(e) => {
                clear_session();
                Err(e)
            }
        }
    }
}

fn cached_session(base: &str) -> Option<Session> {
    let guard = SESSION.lock().ok()?;
    match guard.as_ref() {
        Some((at, s)) if s.base == base && at.elapsed() < SESSION_TTL => Some(s.clone()),
        _ => None,
    }
}

/// Keeps the session for reuse; a session already cached keeps its original timestamp.
fn store_session(session: Session) {
    if let Ok(mut guard) = SESSION.lock() {
        match guard.as_ref() {
            Some((at, s)) if s.base == session.base && at.elapsed() < SESSION_TTL => {}
            _ => *guard = Some((Instant::now(), session)),
        }
    }
}

fn clear_session() {
    if let Ok(mut guard) = SESSION.lock() {
        *guard = None;
    }
}

async fn translate_all(base: &str, session: &Session, req: &TranslateRequest) -> Result<Vec<String>, EngineError> {
    let mut out = Vec::with_capacity(req.paragraphs.len());
    for (i, p) in req.paragraphs.iter().enumerate() {
        if p.trim().is_empty() {
            out.push(String::new());
            continue;
        }
        out.push(translate_one(base, session, i + 1, req.source, req.target, p).await?);
    }
    Ok(out)
}

async fn open_session(base: &str) -> Result<Session, EngineError> {
    let rb = http::client().get(http::join(base, "translator"));
    let resp = rb
        .send()
        .await
        .map_err(|e| EngineError::Network(e.without_url().to_string()))?;
    let status = resp.status().as_u16();
    let cookie = resp
        .headers()
        .get_all(reqwest::header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .filter_map(|v| v.split(';').next())
        .collect::<Vec<_>>()
        .join("; ");
    let html = resp
        .text()
        .await
        .map_err(|e| EngineError::Network(e.without_url().to_string()))?;
    if status == 429 {
        return Err(EngineError::Blocked);
    }
    if let Some(e) = http::status_error(status, &html) {
        return Err(e);
    }
    parse_page(&html, cookie, base)
}

fn parse_page(html: &str, cookie: String, base: &str) -> Result<Session, EngineError> {
    let bad = || EngineError::BadResponse("Bing page layout changed".into());
    let ig = between(html, "IG:\"", "\"").ok_or_else(bad)?;
    let iid = between(html, "data-iid=\"", "\"").unwrap_or("translator.5028");
    let params = between(html, "params_AbusePreventionHelper = [", "]").ok_or_else(bad)?;
    let mut it = params.split(',');
    let key = it.next().ok_or_else(bad)?.trim().to_string();
    let token = it.next().ok_or_else(bad)?.trim().trim_matches('"').to_string();
    Ok(Session { base: base.to_string(), ig: ig.to_string(), iid: iid.to_string(), key, token, cookie })
}

fn between<'a>(s: &'a str, start: &str, end: &str) -> Option<&'a str> {
    let from = s.find(start)? + start.len();
    let len = s[from..].find(end)?;
    Some(&s[from..from + len])
}

async fn translate_one(
    base: &str,
    s: &Session,
    n: usize,
    source: Lang,
    target: Lang,
    text: &str,
) -> Result<String, EngineError> {
    let url = format!(
        "{}?isVertical=1&IG={}&IID={}.{}",
        http::join(base, "ttranslatev3"),
        s.ig,
        s.iid,
        n
    );
    let body = http::form_body(&[
        ("fromLang", source.azure_code()),
        ("to", target.azure_code()),
        ("text", text),
        ("token", &s.token),
        ("key", &s.key),
    ]);
    let mut rb = http::client()
        .post(url)
        .header("content-type", "application/x-www-form-urlencoded")
        .header("referer", http::join(base, "translator"))
        .body(body);
    if !s.cookie.is_empty() {
        rb = rb.header("cookie", s.cookie.clone());
    }
    let (status, body) = http::send_raw(rb).await?;
    if status == 429 {
        return Err(EngineError::Blocked);
    }
    if let Some(e) = http::status_error(status, &body) {
        return Err(e);
    }
    let v: serde_json::Value =
        serde_json::from_str(&body).map_err(|_| EngineError::Blocked)?; // HTML/captcha instead of JSON
    if let Some(code) = v.get("statusCode").and_then(|c| c.as_i64()) {
        return Err(if code == 429 { EngineError::Blocked } else { EngineError::BadResponse(format!("Bing status {code}")) });
    }
    v.get(0)
        .and_then(|x| x.get("translations"))
        .and_then(|t| t.get(0))
        .and_then(|t| t.get("text"))
        .and_then(|t| t.as_str())
        .map(|t| t.to_string())
        .ok_or_else(http::bad_shape)
}

#[cfg(test)]
mod tests {
    use super::*;
    use wiremock::matchers::{body_string_contains, header, method, path, query_param};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    const PAGE: &str = r#"<html><script>_G={IG:"ABC123"};</script><div data-iid="translator.5028.1"></div>
<script>var params_AbusePreventionHelper = [1700000000000,"tok-en",3600000];</script></html>"#;

    #[tokio::test]
    async fn bing_flow_request_and_parse() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/translator"))
            .respond_with(ResponseTemplate::new(200).insert_header("set-cookie", "MUID=xyz; path=/").set_body_string(PAGE))
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path("/ttranslatev3"))
            .and(query_param("IG", "ABC123"))
            .and(query_param("IID", "translator.5028.1.1"))
            .and(header("cookie", "MUID=xyz"))
            .and(body_string_contains("fromLang=zh-Hans"))
            .and(body_string_contains("to=en"))
            .and(body_string_contains("token=tok-en"))
            .and(body_string_contains("key=1700000000000"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_string(r#"[{"translations":[{"text":"Hello","to":"en"}]}]"#),
            )
            .expect(1)
            .mount(&server)
            .await;
        let cfg = EngineConfig { base_url: Some(server.uri()), ..Default::default() };
        let req = TranslateRequest { source: Lang::Zh, target: Lang::En, paragraphs: vec!["你好".into()], glossary: Vec::new() };
        assert_eq!(BingFree.translate(&req, &cfg).await.unwrap(), vec!["Hello"]);
    }

    #[tokio::test]
    async fn bing_429_is_blocked() {
        let server = MockServer::start().await;
        Mock::given(method("GET")).respond_with(ResponseTemplate::new(200).set_body_string(PAGE)).mount(&server).await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(200).set_body_string(r#"{"statusCode":429}"#))
            .mount(&server)
            .await;
        let cfg = EngineConfig { base_url: Some(server.uri()), ..Default::default() };
        let req = TranslateRequest { source: Lang::Ja, target: Lang::En, paragraphs: vec!["こんにちは".into()], glossary: Vec::new() };
        assert_eq!(BingFree.translate(&req, &cfg).await.unwrap_err(), EngineError::Blocked);
    }
}
