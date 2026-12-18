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
    /// Novel glossary terms relevant to this batch (only AI engines receive them).
    pub glossary: Vec<GlossEntry>,
}

/// One glossary term as given to an AI engine's prompt.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GlossEntry {
    /// The first spelling.
    pub source: String,
    /// The other spellings.
    pub aliases: Vec<String>,
    pub target: String,
    pub other_targets: Vec<String>,
    pub notes: String,
    pub gender: String,
    /// Resolved rule: swapped into the source for non-AI engines.
    pub swap: bool,
}

/// Per-engine settings handed to an engine. The key is never printed.
#[derive(Clone, Default)]
pub struct EngineConfig {
    pub key: Option<String>,
    pub base_url: Option<String>,
    pub model: Option<String>,
    pub region: Option<String>,
}

impl EngineConfig {
    /// The trimmed key, or `BadKey` when it is missing or blank.
    pub fn require_key(&self) -> Result<&str, EngineError> {
        self.key.as_deref().map(str::trim).filter(|k| !k.is_empty()).ok_or(EngineError::BadKey)
    }

    /// The chosen model, or `default` when none is set.
    pub fn model_or(&self, default: &'static str) -> &str {
        self.model.as_deref().filter(|m| !m.trim().is_empty()).unwrap_or(default)
    }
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
    /// The translator was reached but didn't answer in time.
    Timeout,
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
            EngineError::Timeout => "timeout",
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
            EngineError::Timeout => {
                "This translator took too long to answer. Try again, or use a faster model.".to_string()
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

/// The tiny request used by every engine's default `test`.
pub fn test_request() -> TranslateRequest {
    TranslateRequest { source: Lang::Zh, target: Lang::En, paragraphs: vec!["你好".to_string()], glossary: Vec::new() }
}

/// An empty request for tests that only need the language pair.
#[cfg(test)]
pub fn bare_request(source: Lang) -> TranslateRequest {
    TranslateRequest { source, target: Lang::En, paragraphs: Vec::new(), glossary: Vec::new() }
}

/// Greedy packing by length: items stay in order, `sep` is added between items in a
/// group, and a group never exceeds `limit` unless one item alone does (it then gets
/// a group of its own).
pub fn pack_by_len<'a, T>(
    items: &'a [T],
    len: impl Fn(&T) -> usize,
    sep: usize,
    limit: usize,
) -> Vec<Vec<&'a T>> {
    let mut groups: Vec<Vec<&T>> = Vec::new();
    let mut size = 0usize;
    for item in items {
        let l = len(item);
        match groups.last_mut() {
            Some(cur) if size + sep + l <= limit => {
                cur.push(item);
                size += sep + l;
            }
            _ => {
                groups.push(vec![item]);
                size = l;
            }
        }
    }
    groups
}

#[async_trait]
pub trait Engine: Send + Sync {
    /// "google_free", "deepl", ...
    fn id(&self) -> &'static str;
    /// Plain display name, used in exports and the UI.
    fn display_name(&self) -> &'static str;
    /// Colour shown for the engine in the UI.
    fn color(&self) -> &'static str {
        "#9AA4B2"
    }
    /// One plain sentence about cost, shown on the engine's card.
    fn free_note(&self) -> &'static str {
        ""
    }
    fn needs_key(&self) -> bool;
    /// True for engines that take instructions (they get the glossary in the prompt);
    /// other engines get glossary terms substituted into the source text.
    fn is_ai(&self) -> bool {
        false
    }
    fn max_chars_per_request(&self) -> usize;
    async fn translate(
        &self,
        req: &TranslateRequest,
        cfg: &EngineConfig,
    ) -> Result<Vec<String>, EngineError>;
    async fn test(&self, cfg: &EngineConfig) -> Result<(), EngineError> {
        self.translate(&test_request(), cfg).await.map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pack(lens: &[usize], sep: usize, limit: usize) -> Vec<Vec<usize>> {
        pack_by_len(lens, |l| *l, sep, limit).into_iter().map(|g| g.into_iter().copied().collect()).collect()
    }

    #[test]
    fn pack_fills_greedily() {
        assert_eq!(pack(&[60, 60, 60, 60, 60], 0, 130), vec![vec![60, 60], vec![60, 60], vec![60]]);
    }

    #[test]
    fn pack_counts_separators() {
        // 2000 + 2 + 2000 = 4002 fits; adding another 2002 does not.
        assert_eq!(pack(&[2000, 2000, 2000], 2, 4500), vec![vec![2000, 2000], vec![2000]]);
        assert_eq!(pack(&[10, 10], 2, 21), vec![vec![10], vec![10]]);
        assert_eq!(pack(&[10, 10], 2, 22), vec![vec![10, 10]]);
    }

    #[test]
    fn pack_gives_oversized_item_its_own_group() {
        assert_eq!(pack(&[10, 500, 10], 0, 100), vec![vec![10], vec![500], vec![10]]);
        assert!(pack(&[], 0, 100).is_empty());
    }

    #[test]
    fn config_helpers() {
        let c = EngineConfig { key: Some("  k  ".into()), model: Some(" ".into()), ..Default::default() };
        assert_eq!(c.require_key().unwrap(), "k");
        assert_eq!(c.model_or("d"), "d");
        assert_eq!(EngineConfig::default().require_key(), Err(EngineError::BadKey));
        let c = EngineConfig { key: Some(" ".into()), model: Some("m".into()), ..Default::default() };
        assert_eq!(c.require_key(), Err(EngineError::BadKey));
        assert_eq!(c.model_or("d"), "m");
    }
}
