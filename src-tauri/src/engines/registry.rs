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

/// Colour shown for an engine in the UI.
pub fn color(id: &str) -> &'static str {
    match id {
        "google_free" => "#5CC8B8",
        "deepl" => "#6EA8FE",
        "gemini" => "#C59BFF",
        "claude" => "#F0A27A",
        "bing_free" => "#7BD389",
        "google_cloud" => "#F2C94C",
        "azure" => "#4FC3F7",
        "openai" => "#E57AA8",
        "deepseek" => "#8E9AFF",
        "openrouter" => "#FF9E7A",
        "local" => "#B0BEC5",
        _ => "#9AA4B2",
    }
}

/// One plain sentence about cost, shown on the engine's card.
pub fn free_note(id: &str) -> &'static str {
    match id {
        "google_free" => "Free, no sign-up. Google may block it if you translate a lot.",
        "bing_free" => "Free, no sign-up. Bing may block it if you translate a lot.",
        "deepl" => "Free for the first 500,000 characters each month.",
        "google_cloud" => "Free for the first 500,000 characters each month.",
        "azure" => "Free for the first 2 million characters each month.",
        "gemini" => "Has a free plan with daily limits.",
        "claude" => "Paid. You pay for what you translate.",
        "openai" => "Paid. You pay for what you translate.",
        "deepseek" => "Paid, and usually very cheap.",
        "openrouter" => "Pay as you go, with some free models.",
        "local" => "Free. Runs on your own computer.",
        _ => "",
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
