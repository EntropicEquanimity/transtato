//! Azure AI Translator (v3).

use async_trait::async_trait;

use super::http;
use super::{Engine, EngineConfig, EngineError, TranslateRequest};

const DEFAULT_BASE: &str = "https://api.cognitive.microsofttranslator.com";

pub struct Azure;

#[async_trait]
impl Engine for Azure {
    fn id(&self) -> &'static str {
        "azure"
    }
    fn display_name(&self) -> &'static str {
        "Azure Translator"
    }
    fn color(&self) -> &'static str {
        "#4FC3F7"
    }
    fn free_note(&self) -> &'static str {
        "Free for the first 2 million characters each month."
    }
    fn needs_key(&self) -> bool {
        true
    }
    /// Azure allows 50,000 characters and 1,000 array elements per request; the
    /// element cap is enforced here by sending slices of at most 100 paragraphs.
    fn max_chars_per_request(&self) -> usize {
        10_000
    }

    async fn translate(&self, req: &TranslateRequest, cfg: &EngineConfig) -> Result<Vec<String>, EngineError> {
        let key = cfg.require_key()?;
        let url = format!(
            "{}?api-version=3.0&from={}&to={}",
            http::join(cfg.base_url.as_deref().unwrap_or(DEFAULT_BASE), "translate"),
            req.source.azure_code(),
            req.target.azure_code()
        );
        let mut out = Vec::with_capacity(req.paragraphs.len());
        for slice in req.paragraphs.chunks(100) {
            let body: Vec<serde_json::Value> = slice.iter().map(|p| serde_json::json!({ "Text": p })).collect();
            let mut rb = http::client()
                .post(&url)
                .header("Ocp-Apim-Subscription-Key", key)
                .json(&body);
            if let Some(region) = cfg.region.as_deref().filter(|r| !r.trim().is_empty()) {
                rb = rb.header("Ocp-Apim-Subscription-Region", region.trim());
            }
            let v = http::send_json(rb).await?;
            let arr = v.as_array().ok_or_else(http::bad_shape)?;
            for item in arr {
                let text = item
                    .pointer("/translations/0/text")
                    .and_then(|t| t.as_str())
                    .ok_or_else(http::bad_shape)?;
                out.push(text.to_string());
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engines::langs::Lang;
    use wiremock::matchers::{body_json, header, method, path, query_param};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    #[tokio::test]
    async fn azure_request_and_parse() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/translate"))
            .and(query_param("api-version", "3.0"))
            .and(query_param("from", "zh-Hans"))
            .and(query_param("to", "en"))
            .and(header("Ocp-Apim-Subscription-Key", "SECRET123"))
            .and(header("Ocp-Apim-Subscription-Region", "eastasia"))
            .and(body_json(serde_json::json!([{"Text":"一"},{"Text":"二"}])))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!([
                {"translations":[{"text":"One","to":"en"}]},
                {"translations":[{"text":"Two","to":"en"}]}
            ])))
            .expect(1)
            .mount(&server)
            .await;
        let cfg = EngineConfig {
            key: Some("SECRET123".into()),
            region: Some("eastasia".into()),
            base_url: Some(server.uri()),
            ..Default::default()
        };
        let req = TranslateRequest { source: Lang::Zh, target: Lang::En, paragraphs: vec!["一".into(), "二".into()], glossary: Vec::new() };
        assert_eq!(Azure.translate(&req, &cfg).await.unwrap(), vec!["One", "Two"]);
    }

    #[tokio::test]
    async fn azure_without_region_sends_no_region_header() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!([
                {"translations":[{"text":"Hi","to":"en"}]}
            ])))
            .mount(&server)
            .await;
        let cfg = EngineConfig { key: Some("k".into()), base_url: Some(server.uri()), ..Default::default() };
        let req = TranslateRequest { source: Lang::Ko, target: Lang::En, paragraphs: vec!["안녕".into()], glossary: Vec::new() };
        Azure.translate(&req, &cfg).await.unwrap();
        let reqs = server.received_requests().await.unwrap();
        assert!(reqs[0].headers.get("Ocp-Apim-Subscription-Region").is_none());
    }
}
