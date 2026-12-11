//! The downloadable narration voices and the speech runtime. Pure data.
//!
//! Sizes and sha256 values come from the GitHub release asset `digest` fields
//! (checked 2026-12-11). URLs are the stable sherpa-onnx release links.

/// A sha256 that has not been pinned. Downloading an entry that still has it is refused.
pub const UNPINNED_SHA256: &str = "UNPINNED-no-checksum-published";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceKind {
    /// A Piper / VITS model: one `.onnx`, `tokens.txt`, optional `lexicon.txt`, rule FSTs.
    PiperVits,
    /// Supertonic 3: four onnx files plus `tts.json`, `unicode_indexer.bin`, `voice.bin`.
    Supertonic,
}

#[derive(Debug, Clone, Copy)]
pub struct Archive {
    pub url: &'static str,
    pub sha256: &'static str,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Copy)]
pub struct VoiceDef {
    pub id: &'static str,
    /// App language ids this voice can read (`zh`, `zhHant`, `ja`, `ko`).
    pub languages: &'static [&'static str],
    pub name: &'static str,
    pub kind: VoiceKind,
    pub archive: Archive,
    pub licence: &'static str,
    pub licence_note: &'static str,
}

pub const RUNTIME: Archive = Archive {
    url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/v2.0.4/sherpa-onnx-v2.0.4-win-x64-shared-MD-Release.tar.bz2",
    sha256: "5a1ad01f99cc4ccb4dfd2078d55bd96a3b22b369e9c55d293202f5851919a84a",
    size_bytes: 28_718_737,
};

/// The C API library in the runtime archive (`lib/`), loaded at runtime for in-process synthesis.
pub const RUNTIME_DLL: &str = "sherpa-onnx-c-api.dll";

pub const VOICES: &[VoiceDef] = &[
    VoiceDef {
        id: "piper-zh-chaowen",
        languages: &["zh", "zhHant"],
        name: "Mandarin (Chaowen, Piper)",
        kind: VoiceKind::PiperVits,
        archive: Archive {
            url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/vits-piper-zh_CN-chaowen-medium-int8.tar.bz2",
            sha256: "f5f7c8628427fbb259ea4b7ec1a9a822a0c04e3f267071f0abfa0610371d9e0c",
            size_bytes: 14_011_298,
        },
        licence: "CC0 voice data, MIT code",
        licence_note: "Free to use, including commercially. Traditional Chinese text is converted to Simplified before reading.",
    },
    VoiceDef {
        id: "supertonic-3",
        languages: &["ja", "ko"],
        name: "Japanese and Korean (Supertonic 3)",
        kind: VoiceKind::Supertonic,
        archive: Archive {
            url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/sherpa-onnx-supertonic-3-tts-int8-2026-05-11.tar.bz2",
            sha256: "82fa96f91c4ef8abaae3a14a3f4153facf88bed821d1f7331cec2700f432c427",
            size_bytes: 128_774_318,
        },
        licence: "OpenRAIL-M (model), MIT (code)",
        licence_note: "The model licence carries use restrictions: it may not be used to harm or deceive people, for example to impersonate someone or to mislead. See huggingface.co/Supertone/supertonic-3 for the full terms.",
    },
];

pub fn voice(id: &str) -> Option<&'static VoiceDef> {
    VOICES.iter().find(|v| v.id == id)
}

#[cfg(test)]
pub fn voices_for(lang: &str) -> Vec<&'static VoiceDef> {
    VOICES.iter().filter(|v| v.languages.contains(&lang)).collect()
}

pub fn is_pinned(sha256: &str) -> bool {
    sha256 != UNPINNED_SHA256 && sha256.len() == 64 && sha256.bytes().all(|b| b.is_ascii_hexdigit())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique_and_pinned() {
        for (i, v) in VOICES.iter().enumerate() {
            assert!(VOICES.iter().skip(i + 1).all(|o| o.id != v.id));
            assert!(is_pinned(v.archive.sha256), "{} is not pinned", v.id);
            assert!(v.archive.url.starts_with("https://github.com/k2-fsa/sherpa-onnx/"));
        }
        assert!(is_pinned(RUNTIME.sha256));
    }

    #[test]
    fn by_language() {
        assert_eq!(voices_for("zh")[0].id, "piper-zh-chaowen");
        assert_eq!(voices_for("zhHant")[0].id, "piper-zh-chaowen");
        assert_eq!(voices_for("ja")[0].id, "supertonic-3");
        assert_eq!(voices_for("ko")[0].id, "supertonic-3");
        assert!(voices_for("en").is_empty());
        assert!(voice("nope").is_none());
    }

    #[test]
    fn placeholder_is_not_pinned() {
        assert!(!is_pinned(UNPINNED_SHA256));
        assert!(!is_pinned("abc"));
    }
}
