//! Anthropic Claude via the Messages API.

use async_trait::async_trait;
use serde_json::json;

use super::ai;
use super::http;
use super::{Engine, EngineConfig, EngineError, TranslateRequest};

const DEFAULT_BASE: &str = "https://api.anthropic.com";
pub const DEFAULT_MODEL: &str = "claude-sonnet-5-5";
const MAX_TOKENS: u32 = 8192;

pub struct Claude;

#[async_trait]
impl Engine for Claude {
    fn id(&self) -> &'static str {
        "claude"
    }
    fn display_name(&self) -> &'static str {
        "Claude"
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
        let url = http::join(cfg.base_url.as_deref().unwrap_or(DEFAULT_BASE), "v1/messages");
        let system = ai::system_instruction(req.source, req.target);
        ai::run(req, |user| {
            let (url, system) = (url.clone(), system.clone());
            async move {
                let body = json!({
                    "model": model,
                    "max_tokens": MAX_TOKENS,
                    "system": system,
                    "messages": [{"role": "user", "content": user}],
                });
                let rb = http::client()
                    .post(url)
                    .header("x-api-key", key.trim())
                    .header("anthropic-version", "2023-06-01")
                    .json(&body);
                let v = http::send_json(rb).await?;
                if v.get("stop_reason").and_then(|s| s.as_str()) == Some("refusal") {
                    return Err(EngineError::BadResponse("the model declined".into()));
                }
                let blocks = v
                    .get("content")
                    .and_then(|c| c.as_array())
                    .ok_or_else(|| EngineError::BadResponse("unexpected reply shape".into()))?;
                let text: String = blocks
                    .iter()
                    .filter(|b| b.get("type").and_then(|t| t.as_str()) == Some("text"))
                    .filter_map(|b| b.get("text").and_then(|t| t.as_str()))
                    .collect();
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
    use wiremock::matchers::{body_json, header, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    #[tokio::test]
    async fn claude_request_and_parse() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/messages"))
            .and(header("x-api-key", "SECRET123"))
            .and(header("anthropic-version", "2023-06-01"))
            .and(body_json(json!({
                "model": "claude-sonnet-5-5",
                "max_tokens": 8192,
                "system": ai::system_instruction(Lang::Ja, Lang::En),
                "messages": [{"role": "user", "content": "[1] あ\n\n[2] い"}],
            })))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "content": [{"type": "text", "text": "[1] A\n\n[2] I"}], "stop_reason": "end_turn"
            })))
            .expect(1)
            .mount(&server)
            .await;
        let cfg = EngineConfig { key: Some("SECRET123".into()), base_url: Some(server.uri()), ..Default::default() };
        let req = TranslateRequest { source: Lang::Ja, target: Lang::En, paragraphs: vec!["あ".into(), "い".into()] };
        assert_eq!(Claude.translate(&req, &cfg).await.unwrap(), vec!["A", "I"]);
    }

    #[tokio::test]
    async fn refusal_or_empty_is_bad_response() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "content": [], "stop_reason": "refusal"
            })))
            .mount(&server)
            .await;
        let cfg = EngineConfig { key: Some("k".into()), base_url: Some(server.uri()), ..Default::default() };
        let err = Claude.translate(&ai::test_request(), &cfg).await.unwrap_err();
        assert!(matches!(err, EngineError::BadResponse(_)));
    }
}
