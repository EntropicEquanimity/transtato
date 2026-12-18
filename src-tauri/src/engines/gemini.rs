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
    fn color(&self) -> &'static str {
        "#C59BFF"
    }
    fn free_note(&self) -> &'static str {
        "Has a free plan with daily limits."
    }
    fn needs_key(&self) -> bool {
        true
    }
    fn is_ai(&self) -> bool {
        true
    }
    fn max_chars_per_request(&self) -> usize {
        ai::AI_CHARS_PER_REQUEST
    }

    async fn translate(&self, req: &TranslateRequest, cfg: &EngineConfig) -> Result<Vec<String>, EngineError> {
        let key = cfg.require_key()?;
        let model = cfg.model_or(DEFAULT_MODEL);
        let base = cfg.base_url.as_deref().unwrap_or(DEFAULT_BASE);
        let system = ai::system_instruction(req);
        ai::run(req, |user| {
            let system = system.clone();
            async move {
                let url = http::url_with_key(base, &format!("v1beta/models/{model}:generateContent"), key)?;
                let body = json!({
                    "systemInstruction": {"parts": [{"text": system}]},
                    "contents": [{"role": "user", "parts": [{"text": user}]}],
                });
                let v = http::send_json(http::client().post(url).timeout(ai::AI_TIMEOUT).json(&body)).await?;
                let parts = v
                    .pointer("/candidates/0/content/parts")
                    .and_then(|p| p.as_array())
                    .ok_or_else(|| EngineError::BadResponse("empty or refused reply".into()))?;
                let text: String = parts.iter().filter_map(|p| p.get("text").and_then(|t| t.as_str())).collect();
                ai::non_empty(text)
            }
        })
        .await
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
                "systemInstruction": {"parts": [{"text": ai::system_instruction(&crate::engines::bare_request(Lang::Zh))}]},
                "contents": [{"role": "user", "parts": [{"text": "[1] 一\n\n[2] 二"}]}],
            })))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "candidates": [{"content": {"parts": [{"text": "[1] One\n\n[2] Two"}]}}]
            })))
            .expect(1)
            .mount(&server)
            .await;
        let cfg = EngineConfig { key: Some("SECRET123".into()), base_url: Some(server.uri()), ..Default::default() };
        let req = TranslateRequest { source: Lang::Zh, target: Lang::En, paragraphs: vec!["一".into(), "二".into()], glossary: Vec::new() };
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
        let err = Gemini.translate(&crate::engines::test_request(), &cfg).await.unwrap_err();
        assert!(matches!(err, EngineError::BadResponse(_)));
    }
}
