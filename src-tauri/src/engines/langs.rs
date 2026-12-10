use serde::{Deserialize, Serialize};

/// Source or target language of a text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Lang {
    Zh,
    ZhHant,
    Ja,
    Ko,
    En,
}

impl Lang {
    /// Stable string stored in the database.
    pub fn as_str(self) -> &'static str {
        match self {
            Lang::Zh => "zh",
            Lang::ZhHant => "zhHant",
            Lang::Ja => "ja",
            Lang::Ko => "ko",
            Lang::En => "en",
        }
    }

    pub fn parse(s: &str) -> Option<Lang> {
        Some(match s {
            "zh" => Lang::Zh,
            "zhHant" => Lang::ZhHant,
            "ja" => Lang::Ja,
            "ko" => Lang::Ko,
            "en" => Lang::En,
            _ => return None,
        })
    }

    /// Code for Google Translate (free web and Cloud).
    pub fn google_code(self) -> &'static str {
        match self {
            Lang::Zh => "zh-CN",
            Lang::ZhHant => "zh-TW",
            Lang::Ja => "ja",
            Lang::Ko => "ko",
            Lang::En => "en",
        }
    }

    /// Code for DeepL. English as a target must be a regional variant.
    pub fn deepl_code(self) -> &'static str {
        match self {
            Lang::Zh | Lang::ZhHant => "ZH",
            Lang::Ja => "JA",
            Lang::Ko => "KO",
            Lang::En => "EN-US",
        }
    }

    /// Code for Azure Translator (also used by Bing's web translator).
    pub fn azure_code(self) -> &'static str {
        match self {
            Lang::Zh => "zh-Hans",
            Lang::ZhHant => "zh-Hant",
            Lang::Ja => "ja",
            Lang::Ko => "ko",
            Lang::En => "en",
        }
    }

    /// Plain English name, used in AI prompts.
    pub fn english_name(self) -> &'static str {
        match self {
            Lang::Zh => "Simplified Chinese",
            Lang::ZhHant => "Traditional Chinese",
            Lang::Ja => "Japanese",
            Lang::Ko => "Korean",
            Lang::En => "English",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lang_codes_table() {
        let rows = [
            (Lang::Zh, "zh-CN", "ZH", "zh-Hans"),
            (Lang::ZhHant, "zh-TW", "ZH", "zh-Hant"),
            (Lang::Ja, "ja", "JA", "ja"),
            (Lang::Ko, "ko", "KO", "ko"),
            (Lang::En, "en", "EN-US", "en"),
        ];
        for (lang, g, d, a) in rows {
            assert_eq!(lang.google_code(), g);
            assert_eq!(lang.deepl_code(), d);
            assert_eq!(lang.azure_code(), a);
        }
    }
}
