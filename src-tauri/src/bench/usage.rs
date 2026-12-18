//! Token counts and model names read from the engines' replies, per call.

use std::cell::RefCell;
use std::future::Future;

use serde_json::Value;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Usage {
    pub input: u64,
    pub output: u64,
    /// The model named by the last reply that named one.
    pub model: Option<String>,
}

tokio::task_local! {
    static USAGE: RefCell<Usage>;
}

/// Runs `f` and returns what its HTTP replies reported.
pub async fn collect<F: Future>(f: F) -> (F::Output, Usage) {
    USAGE
        .scope(RefCell::new(Usage::default()), async {
            let out = f.await;
            (out, USAGE.with(|u| u.borrow().clone()))
        })
        .await
}

/// Adds one reply's usage. Does nothing outside `collect`.
pub fn record(reply: &Value) {
    let _ = USAGE.try_with(|u| {
        let mut u = u.borrow_mut();
        let n = |pointer: &str| reply.pointer(pointer).and_then(Value::as_u64).unwrap_or(0);
        u.input += n("/usage/prompt_tokens") + n("/usage/input_tokens") + n("/usageMetadata/promptTokenCount");
        u.output += n("/usage/completion_tokens")
            + n("/usage/output_tokens")
            + n("/usageMetadata/candidatesTokenCount")
            + n("/usageMetadata/thoughtsTokenCount");
        if let Some(m) = reply.get("model").or_else(|| reply.get("modelVersion")).and_then(Value::as_str) {
            u.model = Some(m.to_string());
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[tokio::test]
    async fn adds_every_reply_shape() {
        record(&json!({"usage": {"prompt_tokens": 9}})); // outside collect: ignored
        let (_, u) = collect(async {
            record(&json!({"model": "a", "usage": {"prompt_tokens": 1, "completion_tokens": 2}}));
            record(&json!({"usage": {"input_tokens": 10, "output_tokens": 20}}));
            record(&json!({"modelVersion": "g", "usageMetadata":
                {"promptTokenCount": 100, "candidatesTokenCount": 200, "thoughtsTokenCount": 5}}));
        })
        .await;
        assert_eq!(u, Usage { input: 111, output: 227, model: Some("g".into()) });
    }
}
