//! Shared logic for the AI engines (Gemini, Claude, OpenAI-compatible).

use std::future::Future;
use std::time::Duration;

use super::prompt::{numbered, parse_numbered};
use super::{EngineError, GlossEntry, TranslateRequest};

/// Roughly how much text one AI request carries.
pub const AI_CHARS_PER_REQUEST: usize = 6000;

/// How long one AI request may take. A full request is a few thousand output tokens,
/// which outlasts the shared client's default.
pub const AI_TIMEOUT: Duration = Duration::from_secs(300);

pub fn system_instruction(req: &TranslateRequest) -> String {
    let mut out = format!(
        "Translate each numbered paragraph from {} to natural {} for a web novel.          Keep the numbering. Output only the numbered translations.",
        req.source.english_name(),
        req.target.english_name()
    );
    if !req.glossary.is_empty() {
        out.push_str("

Always use these translations for names and terms:");
        for g in &req.glossary {
            out.push('\n');
            out.push_str(&gloss_line(g));
        }
    }
    out
}

/// `源 (alias, alias) → English (also: X, Y) [gender] — notes`, leaving out empty parts.
fn gloss_line(g: &GlossEntry) -> String {
    let mut line = g.source.clone();
    if !g.aliases.is_empty() {
        line.push_str(&format!(" ({})", g.aliases.join(", ")));
    }
    line.push_str(&format!(" → {}", g.target));
    if !g.other_targets.is_empty() {
        line.push_str(&format!(" (also: {})", g.other_targets.join(", ")));
    }
    if !g.gender.is_empty() {
        line.push_str(&format!(" [{}]", g.gender));
    }
    if !g.notes.is_empty() {
        line.push_str(&format!(" — {}", g.notes));
    }
    line
}

/// The reply text, or a `BadResponse` when the model sent nothing.
pub fn non_empty(text: String) -> Result<String, EngineError> {
    if text.trim().is_empty() {
        Err(EngineError::BadResponse("empty reply".into()))
    } else {
        Ok(text)
    }
}

/// Sends the whole batch numbered. A multi-paragraph reply that doesn't parse back
/// to the right number of paragraphs comes back as an empty list (a count mismatch),
/// so the caller can split the batch and retry the halves.
/// `call` takes the user message and returns the model's reply text.
pub async fn run<F, Fut>(req: &TranslateRequest, call: F) -> Result<Vec<String>, EngineError>
where
    F: Fn(String) -> Fut,
    Fut: Future<Output = Result<String, EngineError>>,
{
    let n = req.paragraphs.len();
    if n == 0 {
        return Ok(Vec::new());
    }
    let reply = call(numbered(&req.paragraphs)).await?;
    match parse_numbered(&reply, n) {
        Err(_) if n > 1 => Ok(Vec::new()),
        r => r,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engines::langs::Lang;
    use crate::engines::GlossEntry;

    fn req(glossary: Vec<GlossEntry>) -> TranslateRequest {
        crate::engines::TranslateRequest { source: Lang::Zh, target: Lang::En, paragraphs: vec![], glossary }
    }

    #[test]
    fn instruction_without_glossary_has_no_block() {
        assert!(!system_instruction(&req(vec![])).contains("Always use"));
    }

    #[test]
    fn instruction_lists_glossary_lines() {
        let g = vec![
            GlossEntry {
                source: "林凡".into(),
                aliases: vec!["凡凡".into(), "小凡".into()],
                target: "Lin Fan".into(),
                other_targets: vec!["Fan".into(), "Lin".into()],
                notes: "hero".into(),
                gender: "male".into(),
                swap: true,
            },
            GlossEntry { source: "魔教".into(), target: "Demon Sect".into(), ..Default::default() },
        ];
        let s = system_instruction(&req(g));
        assert!(s.contains("Always use these translations for names and terms:
林凡 (凡凡, 小凡) → Lin Fan (also: Fan, Lin) [male] — hero
魔教 → Demon Sect"));
        assert!(s.ends_with("Demon Sect"));
    }
}
