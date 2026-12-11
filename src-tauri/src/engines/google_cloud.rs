//! Google Cloud Translation (Basic, v2).

use async_trait::async_trait;
use serde_json::json;

use super::http;
use super::{Engine, EngineConfig, EngineError, TranslateRequest};

const DEFAULT_BASE: &str = "https://translation.googleapis.com";

pub struct GoogleCloud;

#[async_trait]
impl Engine for GoogleCloud {
    fn id(&self) -> &'static str {
        "google_cloud"
    }
    fn display_name(&self) -> &'static str {
        "Google Cloud"
    }
    fn color(&self) -> &'static str {
        "#F2C94C"
    }
    fn free_note(&self) -> &'static str {
        "Free for the first 500,000 characters each month."
    }
    fn needs_key(&self) -> bool {
        true
    }
    fn max_chars_per_request(&self) -> usize {
        30_000
    }

    async fn translate(&self, req: &TranslateRequest, cfg: &EngineConfig) -> Result<Vec<String>, EngineError> {
        let key = cfg.require_key()?;
        let url = http::url_with_key(
            cfg.base_url.as_deref().unwrap_or(DEFAULT_BASE),
            "language/translate/v2",
            key,
        )?;
        let body = json!({
            "q": req.paragraphs,
            "source": req.source.google_code(),
            "target": req.target.google_code(),
            "format": "text",
        });
        let v = http::send_json(http::client().post(url).json(&body)).await?;
        let arr = v
            .pointer("/data/translations")
            .and_then(|t| t.as_array())
            .ok_or_else(http::bad_shape)?;
        arr.iter()
            .map(|t| {
                t.get("translatedText")
                    .and_then(|x| x.as_str())
                    .map(str::to_string)
                    .ok_or_else(http::bad_shape)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engines::langs::Lang;
    use wiremock::matchers::{body_json, method, path, query_param};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    #[tokio::test]
    async fn google_cloud_request_and_parse() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/language/translate/v2"))
            .and(query_param("key", "SECRET123"))
            .and(body_json(serde_json::json!({"q":["一","二"],"source":"zh-TW","target":"en","format":"text"})))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!(
                {"data":{"translations":[{"translatedText":"One"},{"translatedText":"Two"}]}}
            )))
            .expect(1)
            .mount(&server)
            .await;
        let cfg = EngineConfig { key: Some("SECRET123".into()), base_url: Some(server.uri()), ..Default::default() };
        let req = TranslateRequest {
            source: Lang::ZhHant,
            target: Lang::En,
            paragraphs: vec!["一".into(), "二".into()],
            glossary: Vec::new(),
        };
        assert_eq!(GoogleCloud.translate(&req, &cfg).await.unwrap(), vec!["One", "Two"]);
    }

    #[tokio::test]
    async fn google_cloud_invalid_key_is_bad_key() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(400).set_body_string("API key not valid. Please pass a valid API key."))
            .mount(&server)
            .await;
        let cfg = EngineConfig { key: Some("x".into()), base_url: Some(server.uri()), ..Default::default() };
        assert_eq!(GoogleCloud.test(&cfg).await.unwrap_err(), EngineError::BadKey);
    }
}
