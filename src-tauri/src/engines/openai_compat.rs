//! OpenAI-style chat completions. One implementation, four presets:
//! OpenAI, DeepSeek, OpenRouter and a local server (Ollama, LM Studio, llama.cpp).

use std::time::Duration;

use async_trait::async_trait;
use serde_json::json;

use super::ai;
use super::http;
use super::{Engine, EngineConfig, EngineError, TranslateRequest};

pub struct OpenAiCompat {
    id: &'static str,
    name: &'static str,
    default_base: &'static str,
    needs_key: bool,
    color: &'static str,
    free_note: &'static str,
    timeout: Duration,
    max_chars: usize,
}

impl OpenAiCompat {
    pub fn openai() -> Self {
        Self { id: "openai", name: "OpenAI", default_base: "https://api.openai.com/v1", needs_key: true, color: "#E57AA8", free_note: "Paid. You pay for what you translate.", timeout: ai::AI_TIMEOUT, max_chars: ai::AI_CHARS_PER_REQUEST }
    }
    pub fn deepseek() -> Self {
        Self { id: "deepseek", name: "DeepSeek", default_base: "https://api.deepseek.com/v1", needs_key: true, color: "#8E9AFF", free_note: "Paid, and usually very cheap.", timeout: ai::AI_TIMEOUT, max_chars: ai::AI_CHARS_PER_REQUEST }
    }
    pub fn openrouter() -> Self {
        Self { id: "openrouter", name: "OpenRouter", default_base: "https://openrouter.ai/api/v1", needs_key: true, color: "#FF9E7A", free_note: "Pay as you go, with some free models.", timeout: ai::AI_TIMEOUT, max_chars: ai::AI_CHARS_PER_REQUEST }
    }
    /// Ollama's default address; LM Studio usually listens on `http://127.0.0.1:1234/v1`.
    pub fn local() -> Self {
        Self { id: "local", name: "Local model", default_base: "http://127.0.0.1:11434/v1", needs_key: false, color: "#B0BEC5", free_note: "Free. Runs on your own computer.", timeout: LOCAL_TIMEOUT, max_chars: LOCAL_CHARS_PER_REQUEST }
    }

    fn base<'a>(&'a self, cfg: &'a EngineConfig) -> &'a str {
        cfg.base_url.as_deref().filter(|b| !b.trim().is_empty()).unwrap_or(self.default_base)
    }

    fn auth(&self, rb: reqwest::RequestBuilder, cfg: &EngineConfig) -> reqwest::RequestBuilder {
        match cfg.key.as_deref().filter(|k| !k.trim().is_empty()) {
            Some(k) => rb.header("Authorization", format!("Bearer {}", k.trim())),
            None => rb,
        }
    }

    async fn model(&self, cfg: &EngineConfig) -> Result<String, EngineError> {
        if let Some(m) = cfg.model.as_deref().map(str::trim).filter(|m| !m.is_empty()) {
            return Ok(m.to_string());
        }
        if self.id != "local" {
            return Err(EngineError::NeedsSetup(format!("Choose a model for {} in Settings first.", self.name)));
        }
        let rb = self.auth(http::client().get(http::join(self.base(cfg), "models")), cfg);
        let v = http::send_json(rb).await?;
        v.pointer("/data/0/id")
            .and_then(|m| m.as_str())
            .map(str::to_string)
            .ok_or_else(|| {
                EngineError::NeedsSetup("No model is loaded in your local server. Load one, then try again.".into())
            })
    }
}

/// A local model may think before answering at under 20 tokens a second, so it gets
/// more time and less text per request than a hosted one.
const LOCAL_TIMEOUT: Duration = Duration::from_secs(600);
const LOCAL_CHARS_PER_REQUEST: usize = 2000;

#[async_trait]
impl Engine for OpenAiCompat {
    fn id(&self) -> &'static str {
        self.id
    }
    fn display_name(&self) -> &'static str {
        self.name
    }
    fn color(&self) -> &'static str {
        self.color
    }
    fn free_note(&self) -> &'static str {
        self.free_note
    }
    fn needs_key(&self) -> bool {
        self.needs_key
    }
    fn is_ai(&self) -> bool {
        true
    }
    fn max_chars_per_request(&self) -> usize {
        self.max_chars
    }

    async fn translate(&self, req: &TranslateRequest, cfg: &EngineConfig) -> Result<Vec<String>, EngineError> {
        if self.needs_key {
            cfg.require_key()?;
        }
        let model = self.model(cfg).await?;
        let url = http::join(self.base(cfg), "chat/completions");
        let system = ai::system_instruction(req);
        ai::run(req, |user| {
            let (url, system, model) = (url.clone(), system.clone(), model.clone());
            async move {
                let body = json!({
                    "model": model,
                    "messages": [
                        {"role": "system", "content": system},
                        {"role": "user", "content": user},
                    ],
                });
                let rb = http::client().post(url).timeout(self.timeout).json(&body);
                let v = http::send_json(self.auth(rb, cfg)).await?;
                let msg = v
                    .pointer("/choices/0/message")
                    .ok_or_else(http::bad_shape)?;
                if msg.get("refusal").map(|r| r.is_string()).unwrap_or(false) {
                    return Err(EngineError::BadResponse("the model declined".into()));
                }
                let text = msg.get("content").and_then(|c| c.as_str()).unwrap_or("");
                ai::non_empty(text.to_string())
            }
        })
        .await
    }

    async fn test(&self, cfg: &EngineConfig) -> Result<(), EngineError> {
        if self.id == "local" {
            // Reaching the server and finding a model is enough.
            return self.model(cfg).await.map(|_| ());
        }
        self.translate(&super::test_request(), cfg).await.map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engines::langs::Lang;
    use wiremock::matchers::{body_json, header, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    fn reply(text: &str) -> ResponseTemplate {
        ResponseTemplate::new(200).set_body_json(json!({"choices":[{"message":{"role":"assistant","content":text}}]}))
    }

    fn cfg(server: &MockServer, key: Option<&str>, model: Option<&str>) -> EngineConfig {
        EngineConfig {
            key: key.map(String::from),
            model: model.map(String::from),
            base_url: Some(server.uri()),
            ..Default::default()
        }
    }

    fn req(paras: &[&str]) -> TranslateRequest {
        TranslateRequest {
            source: Lang::Ko,
            target: Lang::En,
            paragraphs: paras.iter().map(|s| s.to_string()).collect(),
            glossary: Vec::new(),
        }
    }

    #[tokio::test]
    async fn numbered_reply_parsed() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/chat/completions"))
            .and(header("Authorization", "Bearer SECRET123"))
            .and(body_json(json!({
                "model": "gpt-x",
                "messages": [
                    {"role": "system", "content": ai::system_instruction(&crate::engines::bare_request(Lang::Ko))},
                    {"role": "user", "content": "[1] 가\n\n[2] 나"},
                ],
            })))
            .respond_with(reply("Here:\n\n[1] A\n\n[2] B"))
            .expect(1)
            .mount(&server)
            .await;
        let out = OpenAiCompat::openai()
            .translate(&req(&["가", "나"]), &cfg(&server, Some("SECRET123"), Some("gpt-x")))
            .await
            .unwrap();
        assert_eq!(out, vec!["A", "B"]);
    }

    #[tokio::test]
    async fn count_mismatch_returns_wrong_count_for_caller_to_split() {
        let server = MockServer::start().await;
        // The batch comes back missing [2]: one call, no per-paragraph retries here.
        Mock::given(method("POST")).respond_with(reply("[1] A only")).expect(1).mount(&server).await;
        let out = OpenAiCompat::deepseek()
            .translate(&req(&["가", "나"]), &cfg(&server, Some("k"), Some("m")))
            .await
            .unwrap();
        assert_ne!(out.len(), 2);
    }

    #[tokio::test]
    async fn refusal_or_empty_is_bad_response() {
        let server = MockServer::start().await;
        Mock::given(method("POST")).respond_with(reply("")).mount(&server).await;
        let e = OpenAiCompat::openai()
            .translate(&req(&["가"]), &cfg(&server, Some("k"), Some("m")))
            .await
            .unwrap_err();
        assert!(matches!(e, EngineError::BadResponse(_)));

        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(200).set_body_json(
                json!({"choices":[{"message":{"content":null,"refusal":"I can't help with that"}}]}),
            ))
            .mount(&server)
            .await;
        let e = OpenAiCompat::openai()
            .translate(&req(&["가"]), &cfg(&server, Some("k"), Some("m")))
            .await
            .unwrap_err();
        assert!(matches!(e, EngineError::BadResponse(_)));
    }

    #[tokio::test]
    async fn local_needs_no_key() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/models"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"data":[{"id":"qwen-local"},{"id":"other"}]})))
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path("/chat/completions"))
            .and(body_json(json!({
                "model": "qwen-local",
                "messages": [
                    {"role": "system", "content": ai::system_instruction(&crate::engines::bare_request(Lang::Ko))},
                    {"role": "user", "content": "[1] 가"},
                ],
            })))
            .respond_with(reply("[1] A"))
            .expect(1)
            .mount(&server)
            .await;
        let engine = OpenAiCompat::local();
        assert!(!engine.needs_key());
        assert_eq!(engine.translate(&req(&["가"]), &cfg(&server, None, None)).await.unwrap(), vec!["A"]);
        let reqs = server.received_requests().await.unwrap();
        assert!(reqs.iter().all(|r| r.headers.get("authorization").is_none()));
    }

    #[tokio::test]
    async fn slow_reply_is_a_timeout() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(reply("[1] A").set_delay(Duration::from_secs(5)))
            .mount(&server)
            .await;
        let mut engine = OpenAiCompat::local();
        engine.timeout = Duration::from_millis(100);
        let e = engine.translate(&req(&["가"]), &cfg(&server, None, Some("m"))).await.unwrap_err();
        assert_eq!(e, EngineError::Timeout);
    }

    #[test]
    fn local_gets_more_time_and_smaller_requests() {
        let local = OpenAiCompat::local();
        assert_eq!(local.timeout, Duration::from_secs(600));
        assert_eq!(local.max_chars_per_request(), 2000);
        let hosted = OpenAiCompat::openai();
        assert_eq!(hosted.timeout, ai::AI_TIMEOUT);
        assert_eq!(hosted.max_chars_per_request(), ai::AI_CHARS_PER_REQUEST);
    }

    #[tokio::test]
    async fn openrouter_sends_bearer() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(header("Authorization", "Bearer or-key"))
            .respond_with(reply("[1] A"))
            .expect(1)
            .mount(&server)
            .await;
        let out = OpenAiCompat::openrouter()
            .translate(&req(&["가"]), &cfg(&server, Some("or-key"), Some("some/model")))
            .await
            .unwrap();
        assert_eq!(out, vec!["A"]);
    }

    #[tokio::test]
    async fn model_required_for_hosted_presets() {
        let server = MockServer::start().await;
        let e = OpenAiCompat::openai().translate(&req(&["가"]), &cfg(&server, Some("k"), None)).await.unwrap_err();
        assert_eq!(e, EngineError::NeedsSetup("Choose a model for OpenAI in Settings first.".into()));
        assert_eq!(e.message(), "Choose a model for OpenAI in Settings first.");
    }
}
