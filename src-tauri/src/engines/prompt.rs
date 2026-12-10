use super::EngineError;

/// Formats paragraphs as `[1] text\n\n[2] text` for AI prompts.
pub fn numbered(paragraphs: &[String]) -> String {
    paragraphs
        .iter()
        .enumerate()
        .map(|(i, p)| format!("[{}] {}", i + 1, p.trim()))
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// Splits `[n] text` markers back into `n` paragraphs. Anything before `[1]`
/// is ignored. A missing, duplicate or out-of-range index is an error.
pub fn parse_numbered(text: &str, n: usize) -> Result<Vec<String>, EngineError> {
    let mut items: Vec<Option<String>> = vec![None; n];
    let mut current: Option<usize> = None;

    for line in text.lines() {
        if let Some((idx, rest)) = marker(line) {
            if idx == 0 || idx > n {
                return Err(EngineError::BadResponse(format!("unexpected marker [{idx}]")));
            }
            if items[idx - 1].is_some() {
                return Err(EngineError::BadResponse(format!("duplicate marker [{idx}]")));
            }
            items[idx - 1] = Some(rest.to_string());
            current = Some(idx - 1);
        } else if let Some(i) = current {
            let buf = items[i].as_mut().expect("current item exists");
            buf.push('\n');
            buf.push_str(line);
        }
    }

    items
        .into_iter()
        .enumerate()
        .map(|(i, item)| {
            item.map(|s| s.trim().to_string())
                .ok_or_else(|| EngineError::BadResponse(format!("missing marker [{}]", i + 1)))
        })
        .collect()
}

/// If `line` starts with `[digits]`, returns the number and the text after it.
fn marker(line: &str) -> Option<(usize, &str)> {
    let t = line.trim_start().strip_prefix('[')?;
    let end = t.find(']')?;
    let digits = &t[..end];
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let idx = digits.parse().ok()?;
    Some((idx, t[end + 1..].trim_start()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_numbered_ok() {
        let text = "Sure, here you go:\n\n[1] First line\ncontinued\n\n [2]   Second\n\n[3] Third\n";
        let got = parse_numbered(text, 3).unwrap();
        assert_eq!(got, vec!["First line\ncontinued", "Second", "Third"]);
    }

    #[test]
    fn parse_numbered_missing_index_errs() {
        let err = parse_numbered("[1] a\n\n[3] c", 3).unwrap_err();
        assert!(matches!(err, EngineError::BadResponse(_)));
    }

    #[test]
    fn parse_numbered_duplicate_errs() {
        assert!(parse_numbered("[1] a\n[1] b", 2).is_err());
    }

    #[test]
    fn numbered_round_trip() {
        let ps = vec!["a".to_string(), "b".to_string()];
        assert_eq!(numbered(&ps), "[1] a\n\n[2] b");
        assert_eq!(parse_numbered(&numbered(&ps), 2).unwrap(), ps);
    }
}
