//! Detects scrambled chapter text (spec §8a). It only warns: nothing is ever decoded.

use std::collections::HashSet;
use std::sync::LazyLock;

use serde::Serialize;

use crate::engines::langs::Lang;

/// The 3,500 Level 1 characters of the General Standard Chinese Characters table (2013).
static COMMON_ZH: LazyLock<HashSet<char>> = LazyLock::new(|| {
    include_str!("common_zh.txt")
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect()
});

const PUA_LIMIT: f64 = 0.02;
const RARE_LIMIT: f64 = 0.30;
/// Below this many CJK characters the rare-character share says too little.
const RARE_MIN_CJK: usize = 20;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum GarbleVerdict {
    Ok,
    Garbled { reason: String },
}

fn is_pua(c: char) -> bool {
    let u = c as u32;
    (0xE000..=0xF8FF).contains(&u)
        || (0xF0000..=0xFFFFD).contains(&u)
        || (0x100000..=0x10FFFD).contains(&u)
}

pub fn is_cjk(c: char) -> bool {
    let u = c as u32;
    (0x4E00..=0x9FFF).contains(&u)
        || (0x3400..=0x4DBF).contains(&u)
        || (0xF900..=0xFAFF).contains(&u)
        || (0x20000..=0x3FFFF).contains(&u)
}

fn is_kana(c: char) -> bool {
    matches!(c as u32, 0x3040..=0x30FF | 0x31F0..=0x31FF | 0xFF66..=0xFF9D)
}

fn is_hangul(c: char) -> bool {
    matches!(c as u32, 0xAC00..=0xD7AF | 0x1100..=0x11FF | 0x3130..=0x318F)
}

pub fn check(paragraphs: &[String], lang: Lang) -> GarbleVerdict {
    let mut total = 0usize;
    let mut pua = 0usize;
    let mut replacement = false;
    let mut cjk = 0usize;
    let mut rare = 0usize;
    for c in paragraphs.iter().flat_map(|p| p.chars()) {
        if c.is_whitespace() {
            continue;
        }
        total += 1;
        if c == '\u{FFFD}' {
            replacement = true;
        } else if is_pua(c) {
            pua += 1;
        } else if is_cjk(c) {
            cjk += 1;
            if !COMMON_ZH.contains(&c) {
                rare += 1;
            }
        }
    }
    if replacement {
        return GarbleVerdict::Garbled {
            reason: "Some characters on this page are broken (shown as �).".into(),
        };
    }
    if total > 0 && pua as f64 / total as f64 > PUA_LIMIT {
        return GarbleVerdict::Garbled {
            reason:
                "This page hides its text with a special font, so the copied text is scrambled."
                    .into(),
        };
    }
    if lang == Lang::Zh && cjk >= RARE_MIN_CJK && rare as f64 / cjk as f64 > RARE_LIMIT {
        return GarbleVerdict::Garbled {
            reason: "Too many unusual characters: the site may have scrambled this chapter.".into(),
        };
    }
    GarbleVerdict::Ok
}

/// Best guess at the language of a page when the novel isn't known yet.
pub fn guess_lang(paragraphs: &[String]) -> Lang {
    let (mut kana, mut hangul, mut cjk) = (0usize, 0usize, 0usize);
    for c in paragraphs.iter().flat_map(|p| p.chars()) {
        if is_kana(c) {
            kana += 1;
        } else if is_hangul(c) {
            hangul += 1;
        } else if is_cjk(c) {
            cjk += 1;
        }
    }
    if hangul > kana + cjk {
        Lang::Ko
    } else if kana * 20 > kana + cjk && kana > 0 {
        Lang::Ja
    } else {
        Lang::Zh
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paras(s: &[&str]) -> Vec<String> {
        s.iter().map(|x| x.to_string()).collect()
    }

    // Invented text only.
    const PLAIN_ZH: &[&str] = &[
        "山门前的石阶上落满了雪，少年一步一步往上走。",
        "老人走在前头，始终没有回头看他一眼。",
        "到了山上，旧名便不必再提。",
    ];

    #[test]
    fn common_list_has_3500_characters() {
        assert_eq!(COMMON_ZH.len(), 3500);
        assert!(COMMON_ZH.iter().all(|c| is_cjk(*c)));
    }

    #[test]
    fn garble_ok_for_plain_chinese() {
        assert_eq!(check(&paras(PLAIN_ZH), Lang::Zh), GarbleVerdict::Ok);
    }

    #[test]
    fn garble_pua_over_2pct() {
        let mut p = paras(PLAIN_ZH);
        p.push("\u{E001}\u{E002}\u{E003}".into());
        assert!(matches!(check(&p, Lang::Zh), GarbleVerdict::Garbled { .. }));
        // One private-use character in a long text stays under 2%.
        let long: Vec<String> = (0..10)
            .flat_map(|_| paras(PLAIN_ZH))
            .chain(["\u{E001}".to_string()])
            .collect();
        assert_eq!(check(&long, Lang::Zh), GarbleVerdict::Ok);
    }

    #[test]
    fn garble_replacement_char() {
        let mut p = paras(PLAIN_ZH);
        p.push("他说\u{FFFD}了".into());
        assert!(matches!(check(&p, Lang::Ja), GarbleVerdict::Garbled { .. }));
    }

    #[test]
    fn garble_rare_chars_zh_only() {
        let rare = paras(&["龘靐齉爩麤鱻龗齾灪籱", "龘靐齉爩麤鱻龗齾灪籱", "山门前的雪"]);
        assert!(matches!(
            check(&rare, Lang::Zh),
            GarbleVerdict::Garbled { .. }
        ));
        assert_eq!(check(&rare, Lang::Ja), GarbleVerdict::Ok);
        assert_eq!(check(&rare, Lang::ZhHant), GarbleVerdict::Ok);
    }

    #[test]
    fn garble_ok_for_kana_and_hangul() {
        let ja = paras(&[
            "雪の積もった石段を、少年は一歩ずつ登っていった。",
            "老人は一度も振り返らなかった。",
        ]);
        let ko = paras(&[
            "눈 덮인 돌계단을 소년은 한 걸음씩 올라갔다.",
            "노인은 한 번도 뒤돌아보지 않았다.",
        ]);
        assert_eq!(check(&ja, Lang::Ja), GarbleVerdict::Ok);
        assert_eq!(check(&ko, Lang::Ko), GarbleVerdict::Ok);
    }

    #[test]
    fn guess_lang_picks_ja_ko_zh() {
        assert_eq!(
            guess_lang(&paras(&["雪の積もった石段を登っていった。"])),
            Lang::Ja
        );
        assert_eq!(
            guess_lang(&paras(&["눈 덮인 돌계단을 올라갔다."])),
            Lang::Ko
        );
        assert_eq!(guess_lang(&paras(PLAIN_ZH)), Lang::Zh);
    }

    #[test]
    fn verdict_serializes_with_kind() {
        let v = serde_json::to_value(GarbleVerdict::Garbled { reason: "x".into() }).unwrap();
        assert_eq!(v, serde_json::json!({"kind": "garbled", "reason": "x"}));
        assert_eq!(
            serde_json::to_value(GarbleVerdict::Ok).unwrap(),
            serde_json::json!({"kind": "ok"})
        );
    }
}
