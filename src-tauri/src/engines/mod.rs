pub mod ai;
pub mod azure;
pub mod bing_free;
pub mod claude;
pub mod deepl;
pub mod gemini;
pub mod google_cloud;
pub mod google_free;
pub mod http;
pub mod langs;
pub mod manage;
pub mod openai_compat;
pub mod prompt;
pub mod registry;

use async_trait::async_trait;

use langs::Lang;

/// A batch of paragraphs to translate in one call.
#[derive(Debug, Clone)]
pub struct TranslateRequest {
    pub source: Lang,
    pub target: Lang,
    pub paragraphs: Vec<String>,
}

/// Per-engine settings handed to an engine. The key is never printed.
#[derive(Clone, Default)]
pub struct EngineConfig {
    pub key: Option<String>,
    pub base_url: Option<String>,
    pub model: Option<String>,
    pub region: Option<String>,
}

impl std::fmt::Debug for EngineConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EngineConfig")
            .field("key", &self.key.as_ref().map(|_| "<redacted>"))
            .field("base_url", &self.base_url)
            .field("model", &self.model)
            .field("region", &self.region)
            .finish()
    }
}

/// Why an engine call failed. Never carries key text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineError {
    BadKey,
    QuotaExceeded,
    RateLimited,
    Blocked,
    Network(String),
    BadResponse(String),
    /// The user has to finish setting this translator up (plain-language message).
    NeedsSetup(String),
}

impl EngineError {
    /// Stable identifier the UI switches on.
    pub fn kind(&self) -> &'static str {
        match self {
            EngineError::BadKey => "badKey",
            EngineError::QuotaExceeded => "quotaExceeded",
            EngineError::RateLimited => "rateLimited",
            EngineError::Blocked => "blocked",
            EngineError::Network(_) => "network",
            EngineError::BadResponse(_) => "badResponse",
            EngineError::NeedsSetup(_) => "needsSetup",
        }
    }

    /// Plain-language message for the user.
    pub fn message(&self) -> String {
        match self {
            EngineError::BadKey => {
                "The key for this translator wasn't accepted. Check that it was copied in full.".to_string()
            }
            EngineError::QuotaExceeded => {
                "This translator's free allowance or credit has run out.".to_string()
            }
            EngineError::RateLimited => {
                "This translator is busy right now. Wait a minute and try again.".to_string()
            }
            EngineError::Blocked => {
                "This translator has temporarily blocked requests from this computer.".to_string()
            }
            EngineError::Network(_) => {
                "Couldn't reach this translator. Check your internet connection.".to_string()
            }
            EngineError::BadResponse(_) => {
                "This translator sent back something Transtato couldn't understand.".to_string()
            }
            EngineError::NeedsSetup(msg) => msg.clone(),
        }
    }
}

impl std::fmt::Display for EngineError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message())
    }
}

impl std::error::Error for EngineError {}

#[async_trait]
pub trait Engine: Send + Sync {
    /// "google_free", "deepl", ...
    fn id(&self) -> &'static str;
    fn display_name(&self) -> &'static str;
    fn needs_key(&self) -> bool;
    fn max_chars_per_request(&self) -> usize;
    async fn translate(
        &self,
        req: &TranslateRequest,
        cfg: &EngineConfig,
    ) -> Result<Vec<String>, EngineError>;
    async fn test(&self, cfg: &EngineConfig) -> Result<(), EngineError>;
}

/// Plain display name for an engine id, used in exports and the UI.
pub fn display_name(engine_id: &str) -> String {
    match engine_id {
        "google_free" => "Google Translate",
        "bing_free" => "Bing Translator",
        "deepl" => "DeepL",
        "google_cloud" => "Google Cloud",
        "azure" => "Azure Translator",
        "gemini" => "Gemini",
        "claude" => "Claude",
        "openai" => "OpenAI",
        "deepseek" => "DeepSeek",
        "openrouter" => "OpenRouter",
        "local" => "Local model",
        other => return other.to_string(),
    }
    .to_string()
}
