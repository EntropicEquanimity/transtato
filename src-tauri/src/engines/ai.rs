//! Shared logic for the AI engines (Gemini, Claude, OpenAI-compatible).

use std::future::Future;

use super::langs::Lang;
use super::prompt::{numbered, parse_numbered};
use super::{EngineError, TranslateRequest};

/// Roughly how much text one AI request carries.
pub const AI_CHARS_PER_REQUEST: usize = 6000;

pub fn system_instruction(source: Lang, target: Lang) -> String {
    format!(
        "Translate each numbered paragraph from {} to natural {} for a web novel. \
         Keep the numbering. Output only the numbered translations.",
        source.english_name(),
        target.english_name()
    )
}

/// Sends the whole batch numbered; if the reply doesn't parse back to the right
/// number of paragraphs, retries each paragraph on its own once.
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
        Ok(v) => Ok(v),
        Err(_) if n > 1 => {
            let mut out = Vec::with_capacity(n);
            for p in &req.paragraphs {
                let reply = call(numbered(std::slice::from_ref(p))).await?;
                out.extend(parse_numbered(&reply, 1)?);
            }
            Ok(out)
        }
        Err(e) => Err(e),
    }
}

/// The tiny request used by every AI engine's `test`.
pub fn test_request() -> TranslateRequest {
    TranslateRequest { source: Lang::Zh, target: Lang::En, paragraphs: vec!["你好".to_string()] }
}
