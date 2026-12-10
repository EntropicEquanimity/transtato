//! Google Gemini via the Generative Language API.

use async_trait::async_trait;
use serde_json::json;

use super::ai;
use super::http;
use super::{Engine, EngineConfig, EngineError, TranslateRequest};

const DEFAULT_BASE: &str = "https://generativelanguage.googleapis.com";
/// Default model. Google retires and renames models; check Google's current model
/// list (ai.google.dev/gemini-api/docs/models) before each release. Users can also
/// override it in Settings.
pub const DEFAULT_MODEL: &str = "gemini-2.5-flash";

pub struct Gemini;

#[async_trait]
impl Engine for Gemini {
    fn id(&self) -> &'static str {
        "gemini"
    }
    fn display_name(&self) -> &'static str {
        "Gemini"
    }
    fn needs_key(&self) -> bool {
        true
    }
    fn max_chars_per_request(&self) -> usize {
        ai::AI_CHARS_PER_REQUEST
    }

    async fn translate(&self, req: &TranslateRequest, cfg: &EngineConfig) -> Result<Vec<String>, EngineError> {
        let key = cfg.key.as_deref().filter(|k| !k.trim().is_empty()).ok_or(EngineError::BadKey)?;
        let model = cfg.model.as_deref().filter(|m| !m.trim().is_empty()).unwrap_or(DEFAULT_MODEL);
        let base = cfg.base_url.as_deref().unwrap_or(DEFAULT_BASE);
        let system = ai::system_instruction(req.source, req.target);
        ai::run(req, |user| {
            let system = system.clone();
            async move {
                let mut url = reqwest::Url::parse(&http::join(
                    base,
                    &format!("v1beta/models/{model}:generateContent"),
                ))
                .map_err(|_| EngineError::BadResponse("bad address".into()))?;
                url.query_pairs_mut().append_pair("key", key.trim());
                let body = json!({
                    "systemInstruction": {"parts": [{"text": system}]},
                    "contents": [{"role": "user", "parts": [{"text": user}]}],
                });
                let v = http::send_json(http::client().post(url).json(&body)).await?;
                let parts = v
                    .pointer("/candidates/0/content/parts")
                    .and_then(|p| p.as_array())
                    .ok_or_else(|| EngineError::BadResponse("empty or refused reply".into()))?;
                let text: String = parts.iter().filter_map(|p| p.get("text").and_then(|t| t.as_str())).collect();
                if text.trim().is_empty() {
                    return Err(EngineError::BadResponse("empty reply".into()));
                }
                Ok(text)
            }
        })
        .await
    }

    async fn test(&self, cfg: &EngineConfig) -> Result<(), EngineError> {
        self.translate(&ai::test_request(), cfg).await.map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engines::langs::Lang;
    use wiremock::matchers::{body_json, method, path, query_param};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    #[tokio::test]
    async fn gemini_request_and_parse() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path(format!("/v1beta/models/{DEFAULT_MODEL}:generateContent")))
            .and(query_param("key", "SECRET123"))
            .and(body_json(json!({
                "systemInstruction": {"parts": [{"text": ai::system_instruction(Lang::Zh, Lang::En)}]},
                "contents": [{"role": "user", "parts": [{"text": "[1] 一\n\n[2] 二"}]}],
            })))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "candidates": [{"content": {"parts": [{"text": "[1] One\n\n[2] Two"}]}}]
            })))
            .expect(1)
            .mount(&server)
            .await;
        let cfg = EngineConfig { key: Some("SECRET123".into()), base_url: Some(server.uri()), ..Default::default() };
        let req = TranslateRequest { source: Lang::Zh, target: Lang::En, paragraphs: vec!["一".into(), "二".into()] };
        assert_eq!(Gemini.translate(&req, &cfg).await.unwrap(), vec!["One", "Two"]);
    }

    #[tokio::test]
    async fn refusal_or_empty_is_bad_response() {
        let server = MockServer::start().await;
        // A safety block has no candidates content.
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "promptFeedback": {"blockReason": "SAFETY"}
            })))
            .mount(&server)
            .await;
        let cfg = EngineConfig { key: Some("k".into()), base_url: Some(server.uri()), ..Default::default() };
        let err = Gemini.translate(&ai::test_request(), &cfg).await.unwrap_err();
        assert!(matches!(err, EngineError::BadResponse(_)));
    }
}
