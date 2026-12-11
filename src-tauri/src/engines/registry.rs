use std::sync::Arc;

use super::Engine;

/// All engines the app knows about, in their default order.
pub struct Registry {
    engines: Vec<Arc<dyn Engine>>,
}

impl Registry {
    pub fn new(engines: Vec<Arc<dyn Engine>>) -> Self {
        Registry { engines }
    }

    /// The engines that ship with the app.
    pub fn default_engines() -> Vec<Arc<dyn Engine>> {
        use super::azure::Azure;
        use super::bing_free::BingFree;
        use super::claude::Claude;
        use super::deepl::DeepL;
        use super::gemini::Gemini;
        use super::google_cloud::GoogleCloud;
        use super::google_free::GoogleFree;
        use super::openai_compat::OpenAiCompat;
        vec![
            Arc::new(GoogleFree),
            Arc::new(BingFree),
            Arc::new(DeepL),
            Arc::new(Gemini),
            Arc::new(GoogleCloud),
            Arc::new(Azure),
            Arc::new(Claude),
            Arc::new(OpenAiCompat::openai()),
            Arc::new(OpenAiCompat::deepseek()),
            Arc::new(OpenAiCompat::openrouter()),
            Arc::new(OpenAiCompat::local()),
        ]
    }

    pub fn engines(&self) -> &[Arc<dyn Engine>] {
        &self.engines
    }

    pub fn get(&self, id: &str) -> Option<Arc<dyn Engine>> {
        self.engines.iter().find(|e| e.id() == id).cloned()
    }

    pub fn ids(&self) -> Vec<String> {
        self.engines.iter().map(|e| e.id().to_string()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_registry_order_and_ids() {
        let ids: Vec<&str> = Registry::default_engines().iter().map(|e| e.id()).collect();
        assert_eq!(
            ids,
            ["google_free", "bing_free", "deepl", "gemini", "google_cloud", "azure", "claude", "openai", "deepseek", "openrouter", "local"]
        );
    }

    #[test]
    fn key_requirements() {
        for e in Registry::default_engines() {
            let free = matches!(e.id(), "google_free" | "bing_free" | "local");
            assert_eq!(e.needs_key(), !free, "{}", e.id());
        }
    }
}
