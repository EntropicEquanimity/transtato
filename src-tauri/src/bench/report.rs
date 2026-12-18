//! The results file and the Markdown table.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::agreement::Agreement;
use super::judge::Scores;
use super::mock;

const START: &str = "<!-- bench:start -->";
const END: &str = "<!-- bench:end -->";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Results {
    pub date: String,
    pub app_version: String,
    pub passages: Sample,
    pub glossary_terms: usize,
    pub engines: Vec<EngineResult>,
    pub judge: Option<JudgeResult>,
    pub agreement: Option<Agreement>,
    pub outputs: Vec<Output>,
    pub prices_as_of: Option<String>,
    /// Why the run ended early, if it did.
    pub stopped: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Sample {
    pub count: usize,
    pub chars: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineResult {
    pub id: String,
    pub model: String,
    pub passages_ok: usize,
    pub passages_failed: usize,
    pub errors: Vec<PassageError>,
    pub adherence: Adherence,
    pub quality: Option<Quality>,
    pub latency_ms: Option<Latency>,
    pub tokens: Tokens,
    pub cost_usd: Option<f64>,
    pub cost_basis: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PassageError {
    pub passage: String,
    pub kind: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Adherence {
    pub kept: usize,
    pub total: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Quality {
    pub accuracy: f64,
    pub fluency: f64,
    pub consistency: f64,
    pub passages_judged: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Latency {
    pub median: u64,
    pub total: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Tokens {
    pub input: u64,
    pub output: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JudgeResult {
    pub kind: String,
    pub model: String,
    pub cost_usd: Option<f64>,
    pub unjudged_passages: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Output {
    pub passage: String,
    pub engine: String,
    pub paragraphs: Vec<String>,
    pub missed_terms: Vec<String>,
    pub scores: Option<Scores>,
}

impl Results {
    pub fn has_mock(&self) -> bool {
        self.engines.iter().any(|e| e.id == mock::ID)
    }
}

pub fn latency(mut ms: Vec<u64>) -> Option<Latency> {
    if ms.is_empty() {
        return None;
    }
    ms.sort_unstable();
    let mid = ms.len() / 2;
    let median = if ms.len() % 2 == 1 { ms[mid] } else { (ms[mid - 1] + ms[mid]).div_ceil(2) };
    Some(Latency { median, total: ms.iter().sum() })
}

pub fn quality(scores: &[Scores]) -> Option<Quality> {
    if scores.is_empty() {
        return None;
    }
    let mean = |f: fn(&Scores) -> u8| scores.iter().map(|s| f64::from(f(s))).sum::<f64>() / scores.len() as f64;
    Some(Quality {
        accuracy: mean(|s| s.accuracy),
        fluency: mean(|s| s.fluency),
        consistency: mean(|s| s.consistency),
        passages_judged: scores.len(),
    })
}

pub fn path(root: &Path, stem: &str) -> PathBuf {
    root.join("bench").join("results").join(format!("{stem}.json"))
}

pub fn save(root: &Path, stem: &str, results: &Results) -> Result<(), String> {
    let fail = |e: std::io::Error| format!("can't write bench/results/{stem}.json: {}", e.kind());
    std::fs::create_dir_all(root.join("bench").join("results")).map_err(fail)?;
    let json = serde_json::to_string_pretty(results).map_err(|e| e.to_string())?;
    std::fs::write(path(root, stem), json + "\n").map_err(fail)
}

pub fn load(root: &Path, stem: &str) -> Result<Results, String> {
    let text = std::fs::read_to_string(path(root, stem))
        .map_err(|e| format!("can't read bench/results/{stem}.json: {}", e.kind()))?;
    serde_json::from_str(&text).map_err(|e| format!("bench/results/{stem}.json is not valid: {e}"))
}

/// Two decimals under a second, where one would round a real time to nothing.
fn seconds(ms: u64) -> String {
    let digits = if ms < 1000 { 2 } else { 1 };
    format!("{:.digits$} s", ms as f64 / 1000.0)
}

pub fn markdown(r: &Results) -> String {
    let mut line = format!("Measured {}: {} passages ({} characters)", r.date, r.passages.count, r.passages.chars);
    match &r.judge {
        Some(j) => line.push_str(&format!(", judge {}", j.model)),
        None => line.push_str(", no judge"),
    }
    match &r.agreement {
        Some(a) if a.pairs > 0 => line.push_str(&format!(
            ", judge-human agreement {:.0}% ({}/{} pairs, {} judge ties)",
            a.agreed as f64 * 100.0 / a.pairs as f64,
            a.agreed,
            a.pairs,
            a.judge_ties
        )),
        Some(_) => line.push_str(", judge-human agreement n/a (no comparable pairs)"),
        None => {}
    }
    if r.stopped.is_some() {
        line.push_str(", partial run");
    }
    let mut out = line;
    out.push_str(
        ".\n\n| Engine | Model | Passages ok | Glossary kept | Accuracy | Fluency | Consistency | Median latency | Cost (USD) |\n\
         |---|---|---|---|---|---|---|---|---|\n",
    );
    let na = || "n/a".to_string();
    for e in &r.engines {
        let score = |f: fn(&Quality) -> f64| e.quality.as_ref().map(|q| format!("{:.2}", f(q))).unwrap_or_else(na);
        let kept = match &e.adherence {
            a if a.total > 0 => format!("{}/{} ({:.0}%)", a.kept, a.total, a.kept as f64 * 100.0 / a.total as f64),
            _ => na(),
        };
        let cells = [
            e.id.clone(),
            e.model.clone(),
            format!("{}/{}", e.passages_ok, r.passages.count),
            kept,
            score(|q| q.accuracy),
            score(|q| q.fluency),
            score(|q| q.consistency),
            e.latency_ms.as_ref().map(|l| seconds(l.median)).unwrap_or_else(na),
            e.cost_usd.map(|c| format!("{c:.4}")).unwrap_or_else(na),
        ];
        out.push_str(&format!("| {} |\n", cells.map(|c| c.replace('|', "\\|")).join(" | ")));
    }
    out
}

/// The README and the span between its two markers.
fn read_readme(root: &Path) -> Result<(String, usize, usize), String> {
    let text = std::fs::read_to_string(root.join("README.md")).map_err(|e| format!("can't read README.md: {}", e.kind()))?;
    let missing = || format!("README.md needs the lines {START} and {END}");
    let start = text.find(START).ok_or_else(missing)? + START.len();
    let end = start + text[start..].find(END).ok_or_else(missing)?;
    Ok((text, start, end))
}

/// Fails early when `--update-readme` could not work.
pub fn check_readme(root: &Path) -> Result<(), String> {
    read_readme(root).map(|_| ())
}

pub fn update_readme(root: &Path, r: &Results) -> Result<(), String> {
    if r.has_mock() {
        return Err("--update-readme is refused for a run that includes the mock engine".into());
    }
    let (mut text, start, end) = read_readme(root)?;
    text.replace_range(start..end, &format!("\n{}", markdown(r)));
    std::fs::write(root.join("README.md"), text).map_err(|e| format!("can't write README.md: {}", e.kind()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn results(engine: &str) -> Results {
        Results {
            date: "2026-01-02".into(),
            app_version: "0".into(),
            passages: Sample { count: 2, chars: 10 },
            glossary_terms: 1,
            engines: vec![EngineResult {
                id: engine.into(),
                model: "a|b".into(),
                passages_ok: 1,
                passages_failed: 1,
                errors: vec![],
                adherence: Adherence { kept: 1, total: 2 },
                quality: None,
                latency_ms: latency(vec![1000, 2000]),
                tokens: Tokens::default(),
                cost_usd: None,
                cost_basis: "no price listed".into(),
            }],
            judge: None,
            agreement: None,
            outputs: vec![],
            prices_as_of: None,
            stopped: None,
        }
    }

    #[test]
    fn table_and_readme_block() {
        let dir = tempfile::tempdir().unwrap();
        let readme = dir.path().join("README.md");
        std::fs::write(&readme, "top\n").unwrap();
        assert!(update_readme(dir.path(), &results("google_free")).is_err(), "markers missing");
        std::fs::write(&readme, format!("top\n{START}\nplaceholder\n{END}\nbottom\n")).unwrap();
        update_readme(dir.path(), &results("google_free")).unwrap();
        let text = std::fs::read_to_string(&readme).unwrap();
        assert!(text.starts_with("top\n") && text.ends_with("\nbottom\n") && !text.contains("placeholder"));
        assert!(text.contains("| google_free | a\\|b | 1/2 | 1/2 (50%) | n/a | n/a | n/a | 1.5 s | n/a |"), "{text}");
        assert!(update_readme(dir.path(), &results("mock")).is_err());
        assert_eq!(std::fs::read_to_string(&readme).unwrap(), text);
    }

    #[test]
    fn median() {
        assert_eq!(latency(vec![]), None);
        assert_eq!(latency(vec![3, 1, 2]), Some(Latency { median: 2, total: 6 }));
    }
}
