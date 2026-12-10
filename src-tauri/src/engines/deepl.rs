//! DeepL API. The free plan and the paid plan live on different hosts; a free key
//! ends in `:fx`.

use async_trait::async_trait;
use serde_json::json;

use super::http;
use super::{Engine, EngineConfig, EngineError, TranslateRequest};

pub struct DeepL;

/// Host to talk to for a key (free keys end in `:fx`).
pub fn host_for_key(key: &str) -> &'static str {
    if key.trim().ends_with(":fx") { "https://api-free.deepl.com" } else { "https://api.deepl.com" }
}

fn base(cfg: &EngineConfig, key: &str) -> String {
    cfg.base_url.clone().unwrap_or_else(|| host_for_key(key).to_string())
}

fn key(cfg: &EngineConfig) -> Result<&str, EngineError> {
    cfg.key.as_deref().filter(|k| !k.trim().is_empty()).ok_or(EngineError::BadKey)
}

#[async_trait]
impl Engine for DeepL {
    fn id(&self) -> &'static str {
        "deepl"
    }
    fn display_name(&self) -> &'static str {
        "DeepL"
    }
    fn needs_key(&self) -> bool {
        true
    }
    fn max_chars_per_request(&self) -> usize {
        30_000
    }

    async fn translate(&self, req: &TranslateRequest, cfg: &EngineConfig) -> Result<Vec<String>, EngineError> {
        let key = key(cfg)?;
        let body = json!({
            "text": req.paragraphs,
            "source_lang": req.source.deepl_code(),
            "target_lang": req.target.deepl_code(),
        });
        let rb = http::client()
            .post(http::join(&base(cfg, key), "v2/translate"))
            .header("Authorization", format!("DeepL-Auth-Key {}", key.trim()))
            .json(&body);
        let v = http::send_json(rb).await?;
        let arr = v
            .get("translations")
            .and_then(|t| t.as_array())
            .ok_or_else(|| EngineError::BadResponse("unexpected reply shape".into()))?;
        arr.iter()
            .map(|t| {
                t.get("text")
                    .and_then(|x| x.as_str())
                    .map(str::to_string)
                    .ok_or_else(|| EngineError::BadResponse("unexpected reply shape".into()))
            })
            .collect()
    }

    async fn test(&self, cfg: &EngineConfig) -> Result<(), EngineError> {
        let key = key(cfg)?;
        let rb = http::client()
            .get(http::join(&base(cfg, key), "v2/usage"))
            .header("Authorization", format!("DeepL-Auth-Key {}", key.trim()));
        http::send_text(rb).await.map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engines::langs::Lang;
    use wiremock::matchers::{body_json, header, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    fn cfg(server: &MockServer) -> EngineConfig {
        EngineConfig { key: Some("SECRET123".into()), base_url: Some(server.uri()), ..Default::default() }
    }

    fn req() -> TranslateRequest {
        TranslateRequest { source: Lang::Ja, target: Lang::En, paragraphs: vec!["a".into(), "b".into()] }
    }

    #[test]
    fn deepl_free_key_uses_free_host() {
        assert_eq!(host_for_key("abc:fx"), "https://api-free.deepl.com");
        assert_eq!(host_for_key("abc-def"), "https://api.deepl.com");
    }

    #[tokio::test]
    async fn deepl_request_and_parse() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v2/translate"))
            .and(header("Authorization", "DeepL-Auth-Key SECRET123"))
            .and(body_json(serde_json::json!({"text":["a","b"],"source_lang":"JA","target_lang":"EN-US"})))
            .respond_with(ResponseTemplate::new(200).set_body_json(
                serde_json::json!({"translations":[{"text":"A"},{"text":"B"}]}),
            ))
            .expect(1)
            .mount(&server)
            .await;
        assert_eq!(DeepL.translate(&req(), &cfg(&server)).await.unwrap(), vec!["A", "B"]);
    }

    #[tokio::test]
    async fn deepl_456_is_quota() {
        let server = MockServer::start().await;
        Mock::given(method("POST")).respond_with(ResponseTemplate::new(456)).mount(&server).await;
        assert_eq!(DeepL.translate(&req(), &cfg(&server)).await.unwrap_err(), EngineError::QuotaExceeded);
    }

    #[tokio::test]
    async fn deepl_403_is_bad_key_and_test_uses_usage() {
        let server = MockServer::start().await;
        Mock::given(method("GET")).and(path("/v2/usage")).respond_with(ResponseTemplate::new(403)).mount(&server).await;
        assert_eq!(DeepL.test(&cfg(&server)).await.unwrap_err(), EngineError::BadKey);
    }

    #[tokio::test]
    async fn deepl_test_ok() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/v2/usage"))
            .and(header("Authorization", "DeepL-Auth-Key SECRET123"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({"character_count":1})))
            .expect(1)
            .mount(&server)
            .await;
        DeepL.test(&cfg(&server)).await.unwrap();
    }
}
