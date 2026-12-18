//! What a call cost, from the listed prices in `bench/prices.json`.

use std::collections::HashMap;
use std::path::Path;

use serde::Deserialize;

use super::usage::Usage;

pub const FREE: &str = "free";
pub const BY_TOKENS: &str = "tokens x listed price";
pub const BY_CHARS: &str = "characters x listed price";
pub const NO_PRICE: &str = "no price listed";
pub const NO_USAGE: &str = "no usage reported";

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelPrice {
    pub input_per_mtok: f64,
    pub output_per_mtok: f64,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Prices {
    #[serde(rename = "as_of")]
    pub as_of: Option<String>,
    pub models: HashMap<String, ModelPrice>,
    pub per_million_chars: HashMap<String, f64>,
}

/// An absent file means nothing paid has a price.
pub fn load(root: &Path) -> Result<Prices, String> {
    match std::fs::read_to_string(root.join("bench").join("prices.json")) {
        Ok(text) => serde_json::from_str(text.trim_start_matches('\u{feff}'))
            .map_err(|e| format!("bench/prices.json is not valid: {e}")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Prices::default()),
        Err(e) => Err(format!("can't read bench/prices.json: {}", e.kind())),
    }
}

impl Prices {
    /// The price of the longest listed key that the model id starts with.
    fn model(&self, id: &str) -> Option<&ModelPrice> {
        self.models.iter().filter(|(k, _)| id.starts_with(k.as_str())).max_by_key(|(k, _)| k.len()).map(|(_, v)| v)
    }

    pub fn tokens(&self, model: &str, usage: &Usage) -> Option<f64> {
        let p = self.model(model)?;
        Some((usage.input as f64 * p.input_per_mtok + usage.output as f64 * p.output_per_mtok) / 1e6)
    }

    /// The cost of one translation call and how it was worked out. `chars` is the
    /// text actually sent; `answered` is true when the call returned translations.
    pub fn call(&self, engine: &str, model: &str, usage: &Usage, chars: usize, answered: bool) -> (Option<f64>, &'static str) {
        match engine {
            "google_free" | "bing_free" | "local" | "mock" => (Some(0.0), FREE),
            "deepl" | "google_cloud" | "azure" => match self.per_million_chars.get(engine) {
                Some(p) => (Some(chars as f64 * p / 1e6), BY_CHARS),
                None => (None, NO_PRICE),
            },
            _ if answered && usage.input + usage.output == 0 => (None, NO_USAGE),
            _ => match self.tokens(model, usage) {
                Some(c) => (Some(c), BY_TOKENS),
                None => (None, NO_PRICE),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn costs() {
        let p: Prices = serde_json::from_str(
            r#"{"as_of":"2026-01-01","sources":[],"models":{
                "m":{"inputPerMtok":1.0,"outputPerMtok":2.0},
                "m-lite":{"inputPerMtok":0.5,"outputPerMtok":0.5}},
                "perMillionChars":{"deepl":25.0}}"#,
        )
        .unwrap();
        let u = Usage { input: 1_000_000, output: 500_000, model: None };
        assert_eq!(p.call("gemini", "m-001", &u, 0, true), (Some(2.0), BY_TOKENS));
        assert_eq!(p.call("gemini", "m-lite-001", &u, 0, true), (Some(0.75), BY_TOKENS));
        assert_eq!(p.call("gemini", "other", &u, 0, true), (None, NO_PRICE));
        assert_eq!(p.call("gemini", "m", &Usage::default(), 0, true), (None, NO_USAGE));
        assert_eq!(p.call("deepl", "x", &u, 1000, true), (Some(0.025), BY_CHARS));
        assert_eq!(p.call("azure", "x", &u, 1000, true), (None, NO_PRICE));
        assert_eq!(p.call("google_free", "x", &u, 1000, true), (Some(0.0), FREE));
    }
}
