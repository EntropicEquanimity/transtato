//! Google Translate's unofficial web endpoint. No key; Google may block heavy use.
//!
//! `translate_a/single?client=gtx&sl=..&tl=..&dt=t` answers with nested arrays; the
//! translated text is the concatenation of `[0][*][0]`. Paragraphs are grouped (up to
//! 4500 characters), joined with a blank line, translated in one call and split back
//! on the blank line. The text goes in a POST form body rather than the URL, because
//! 4500 CJK characters would percent-encode to far more than a URL can hold.

use async_trait::async_trait;

use super::http;
use super::{Engine, EngineConfig, EngineError, TranslateRequest};

const DEFAULT_BASE: &str = "https://translate.googleapis.com";
const GROUP_LIMIT: usize = 4500;

pub struct GoogleFree;

#[async_trait]
impl Engine for GoogleFree {
    fn id(&self) -> &'static str {
        "google_free"
    }
    fn display_name(&self) -> &'static str {
        "Google Translate"
    }
    fn needs_key(&self) -> bool {
        false
    }
    fn max_chars_per_request(&self) -> usize {
        GROUP_LIMIT
    }

    async fn translate(&self, req: &TranslateRequest, cfg: &EngineConfig) -> Result<Vec<String>, EngineError> {
        let base = cfg.base_url.as_deref().unwrap_or(DEFAULT_BASE);
        let mut out: Vec<String> = Vec::with_capacity(req.paragraphs.len());
        for group in group_paragraphs(&req.paragraphs, GROUP_LIMIT) {
            if group.len() == 1 {
                out.push(call(base, req, group[0]).await?.trim().to_string());
                continue;
            }
            let joined = group.join("\n\n");
            let text = call(base, req, &joined).await?;
            let parts: Vec<&str> = text.trim().split("\n\n").collect();
            if parts.len() == group.len() {
                out.extend(parts.into_iter().map(|p| p.trim().to_string()));
            } else {
                for p in group {
                    out.push(call(base, req, p).await?.trim().to_string());
                }
            }
        }
        Ok(out)
    }

    async fn test(&self, cfg: &EngineConfig) -> Result<(), EngineError> {
        let req = TranslateRequest {
            source: super::langs::Lang::Zh,
            target: super::langs::Lang::En,
            paragraphs: vec!["你好".to_string()],
        };
        self.translate(&req, cfg).await.map(|_| ())
    }
}

/// Packs paragraphs into groups whose joined length stays within `limit`
/// (a single longer paragraph gets a group of its own).
fn group_paragraphs(paras: &[String], limit: usize) -> Vec<Vec<&str>> {
    let mut groups: Vec<Vec<&str>> = Vec::new();
    let mut size = 0usize;
    for p in paras {
        let len = p.chars().count();
        match groups.last_mut() {
            Some(cur) if size + 2 + len <= limit => {
                cur.push(p);
                size += 2 + len;
            }
            _ => {
                groups.push(vec![p]);
                size = len;
            }
        }
    }
    groups
}

async fn call(base: &str, req: &TranslateRequest, text: &str) -> Result<String, EngineError> {
    let url = format!(
        "{}?client=gtx&sl={}&tl={}&dt=t",
        http::join(base, "translate_a/single"),
        req.source.google_code(),
        req.target.google_code()
    );
    let body = http::form_body(&[("q", text)]);
    let rb = http::client()
        .post(url)
        .header("content-type", "application/x-www-form-urlencoded;charset=UTF-8")
        .body(body);
    let (status, body) = http::send_raw(rb).await?;
    if status == 429 || status == 403 {
        return Err(EngineError::Blocked);
    }
    if let Some(e) = http::status_error(status, &body) {
        return Err(e);
    }
    // A captcha or "unusual traffic" page comes back as HTML with a 200.
    if !body.trim_start().starts_with('[') {
        return Err(EngineError::Blocked);
    }
    parse(&body)
}

fn parse(body: &str) -> Result<String, EngineError> {
    let v: serde_json::Value =
        serde_json::from_str(body).map_err(|_| EngineError::BadResponse("reply was not JSON".into()))?;
    let segs = v
        .get(0)
        .and_then(|x| x.as_array())
        .ok_or_else(|| EngineError::BadResponse("unexpected reply shape".into()))?;
    let mut out = String::new();
    for s in segs {
        if let Some(t) = s.get(0).and_then(|x| x.as_str()) {
            out.push_str(t);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engines::langs::Lang;
    use wiremock::matchers::{body_string_contains, method, path, query_param};
    use wiremock::{Mock, MockServer, Request, Respond, ResponseTemplate};

    fn cfg(server: &MockServer) -> EngineConfig {
        EngineConfig { base_url: Some(server.uri()), ..Default::default() }
    }

    fn req(paras: &[&str]) -> TranslateRequest {
        TranslateRequest {
            source: Lang::Zh,
            target: Lang::En,
            paragraphs: paras.iter().map(|s| s.to_string()).collect(),
        }
    }

    #[tokio::test]
    async fn google_free_request_and_parse() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/translate_a/single"))
            .and(query_param("client", "gtx"))
            .and(query_param("sl", "zh-CN"))
            .and(query_param("tl", "en"))
            .and(query_param("dt", "t"))
            .and(body_string_contains("q=%E4%B8%80%0A%0A%E4%BA%8C"))
            .respond_with(ResponseTemplate::new(200).set_body_string(
                r#"[[["One\n\n","一",null,null,1],["Two","二",null,null,1]],null,"zh-CN"]"#,
            ))
            .expect(1)
            .mount(&server)
            .await;
        let out = GoogleFree.translate(&req(&["一", "二"]), &cfg(&server)).await.unwrap();
        assert_eq!(out, vec!["One", "Two"]);
    }

    #[tokio::test]
    async fn google_free_429_is_blocked() {
        let server = MockServer::start().await;
        Mock::given(method("POST")).respond_with(ResponseTemplate::new(429)).mount(&server).await;
        let err = GoogleFree.translate(&req(&["一"]), &cfg(&server)).await.unwrap_err();
        assert_eq!(err, EngineError::Blocked);
    }

    #[tokio::test]
    async fn google_free_captcha_html_is_blocked() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(200).set_body_string("<html>unusual traffic</html>"))
            .mount(&server)
            .await;
        let err = GoogleFree.translate(&req(&["一"]), &cfg(&server)).await.unwrap_err();
        assert_eq!(err, EngineError::Blocked);
    }

    /// Echoes the `q` form field back as a one-segment reply.
    struct Echo;
    impl Respond for Echo {
        fn respond(&self, r: &Request) -> ResponseTemplate {
            let body = String::from_utf8_lossy(&r.body).to_string();
            let q = reqwest::Url::parse(&format!("http://x/?{body}"))
                .unwrap()
                .query_pairs()
                .find(|(k, _)| k == "q")
                .map(|(_, v)| v.to_string())
                .unwrap_or_default();
            ResponseTemplate::new(200).set_body_json(serde_json::json!([[[format!("T:{q}"), q]]]))
        }
    }

    #[tokio::test]
    async fn google_free_splits_over_4500_chars() {
        let server = MockServer::start().await;
        Mock::given(method("POST")).respond_with(Echo).expect(2).mount(&server).await;
        // 3 paragraphs of 2000 chars: two fit in one group (4002), the third is alone.
        let p = "a".repeat(2000);
        let out = GoogleFree.translate(&req(&[&p, &p, &p]), &cfg(&server)).await;
        // First group's echo is "T:aaa..\n\naaa.." which splits back into 2 parts; the
        // first part gains the "T:" prefix only.
        let out = out.unwrap();
        assert_eq!(out.len(), 3);
        assert_eq!(out[0], format!("T:{p}"));
        assert_eq!(out[1], p);
        assert_eq!(out[2], format!("T:{p}"));
    }

    #[test]
    fn grouping_respects_limit() {
        let p: Vec<String> = vec!["a".repeat(2000); 3];
        let g = group_paragraphs(&p, GROUP_LIMIT);
        assert_eq!(g.iter().map(|x| x.len()).collect::<Vec<_>>(), vec![2, 1]);
    }
}
