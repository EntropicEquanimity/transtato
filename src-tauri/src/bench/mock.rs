//! A translator that needs no network, for trying the runner.

use async_trait::async_trait;

use crate::engines::{Engine, EngineConfig, EngineError, TranslateRequest};

pub const ID: &str = "mock";

pub struct Mock;

#[async_trait]
impl Engine for Mock {
    fn id(&self) -> &'static str {
        ID
    }
    fn display_name(&self) -> &'static str {
        "Mock"
    }
    fn needs_key(&self) -> bool {
        false
    }
    fn max_chars_per_request(&self) -> usize {
        6000
    }
    async fn translate(&self, req: &TranslateRequest, _cfg: &EngineConfig) -> Result<Vec<String>, EngineError> {
        Ok(req.paragraphs.iter().map(|p| format!("mock: {p}")).collect())
    }
}
