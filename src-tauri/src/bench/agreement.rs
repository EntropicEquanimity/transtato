//! The blind rating sheet and how often the judge orders outputs as the human does.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::{hash, shuffled};
use crate::glossary::parse_delimited;

/// Outputs the sheet aims for.
const SHEET_SIZE: usize = 20;

pub struct SheetOutput {
    pub engine: String,
    pub translation: String,
    pub judge_score: f64,
}

pub struct SheetPassage {
    pub id: String,
    pub source: String,
    pub outputs: Vec<SheetOutput>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyEntry {
    pub engine: String,
    pub passage: String,
    pub judge_score: f64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Agreement {
    pub rated: usize,
    pub pairs: usize,
    pub agreed: usize,
    pub judge_ties: usize,
}

fn sheet_path(root: &Path, stem: &str) -> PathBuf {
    root.join("bench").join("rating").join(format!("{stem}-sheet.csv"))
}

fn key_path(root: &Path, stem: &str) -> PathBuf {
    root.join("bench").join("rating").join(format!("{stem}-key.json"))
}

/// The id and score columns of a sheet. Excel may save it without the BOM, or in a
/// local code page; both columns are plain ASCII either way.
fn read_sheet(bytes: &[u8]) -> Result<Vec<(String, String)>, String> {
    let rows = parse_delimited(&String::from_utf8_lossy(bytes), ',');
    let header = rows.first().ok_or("the rating sheet is empty")?;
    let column = |name: &str| {
        header
            .iter()
            .position(|c| c.trim().eq_ignore_ascii_case(name))
            .ok_or_else(|| format!("the rating sheet has no \"{name}\" column (save it as comma-separated CSV)"))
    };
    let (id, score) = (column("id")?, column("score")?);
    let cell = |row: &[String], i: usize| row.get(i).map(|c| c.trim().to_string()).unwrap_or_default();
    Ok(rows[1..].iter().map(|r| (cell(r, id), cell(r, score))).filter(|(id, _)| !id.is_empty()).collect())
}

/// True when the sheet holds someone's ratings, or can't be read to rule that out.
pub fn is_rated(root: &Path, stem: &str) -> bool {
    match std::fs::read(sheet_path(root, stem)) {
        Ok(bytes) => read_sheet(&bytes).map_or(true, |rows| rows.iter().any(|(_, s)| !s.is_empty())),
        Err(e) => e.kind() != std::io::ErrorKind::NotFound,
    }
}

fn quote(field: &str) -> String {
    // A leading =, +, - or @ would be run as a formula by a spreadsheet.
    let guard = if field.starts_with(['=', '+', '-', '@']) { " " } else { "" };
    format!("\"{guard}{}\"", field.replace('"', "\"\""))
}

/// Writes the sheet and its key, whole passages at a time. Returns false (writing
/// nothing) when fewer than two engines have outputs to compare, or the sheet is rated.
pub fn write_sheet(root: &Path, stem: &str, mut passages: Vec<SheetPassage>) -> Result<bool, String> {
    passages.retain(|p| p.outputs.len() >= 2);
    if passages.is_empty() || is_rated(root, stem) {
        return Ok(false);
    }
    passages.sort_by_key(|p| hash(&format!("{stem}|{}", p.id)));
    let mut csv = String::from("\u{feff}id,passage,source,translation,score\r\n");
    let mut key: BTreeMap<String, KeyEntry> = BTreeMap::new();
    let mut n = 0;
    for mut p in passages {
        if n >= SHEET_SIZE {
            break;
        }
        shuffled(&mut p.outputs, &format!("sheet|{stem}|{}", p.id));
        for o in p.outputs {
            n += 1;
            let id = format!("r{n:02}");
            csv.push_str(&format!("{id},{},{},{},\r\n", quote(&p.id), quote(&p.source), quote(&o.translation)));
            key.insert(id, KeyEntry { engine: o.engine, passage: p.id.clone(), judge_score: o.judge_score });
        }
    }
    let fail = |e: std::io::Error| format!("can't write the rating sheet: {}", e.kind());
    std::fs::create_dir_all(root.join("bench").join("rating")).map_err(fail)?;
    std::fs::write(sheet_path(root, stem), csv).map_err(fail)?;
    let json = serde_json::to_string_pretty(&key).map_err(|e| e.to_string())?;
    std::fs::write(key_path(root, stem), json + "\n").map_err(fail)?;
    Ok(true)
}

/// Compares the judge with the human over every pair of rated outputs of the same
/// passage that the human did not tie.
pub fn score(sheet: &[u8], key: &str) -> Result<Agreement, String> {
    let key: BTreeMap<String, KeyEntry> =
        serde_json::from_str(key).map_err(|e| format!("the rating key is not valid: {e}"))?;
    let mut by_passage: BTreeMap<&str, Vec<(u8, f64)>> = BTreeMap::new();
    let mut result = Agreement::default();
    for (id, value) in read_sheet(sheet)? {
        if value.is_empty() {
            continue;
        }
        // Half points are allowed; kept as whole half-steps so ties compare exactly.
        let human: u8 = value
            .parse::<f64>()
            .ok()
            .map(|s| s * 2.0)
            .filter(|h| h.fract() == 0.0 && (2.0..=10.0).contains(h))
            .map(|h| h as u8)
            .ok_or_else(|| format!("row {id}: the score must be 1 to 5, in steps of 0.5"))?;
        let entry = key.get(&id).ok_or_else(|| format!("row {id} is not in the rating key"))?;
        by_passage.entry(entry.passage.as_str()).or_default().push((human, entry.judge_score));
        result.rated += 1;
    }
    for rows in by_passage.values() {
        for (i, a) in rows.iter().enumerate() {
            for b in &rows[i + 1..] {
                if a.0 == b.0 {
                    continue;
                }
                result.pairs += 1;
                let judge = a.1 - b.1;
                if judge.abs() < 1e-9 {
                    result.judge_ties += 1;
                } else if (judge > 0.0) == (a.0 > b.0) {
                    result.agreed += 1;
                }
            }
        }
    }
    Ok(result)
}

pub fn score_files(root: &Path, stem: &str) -> Result<Agreement, String> {
    let sheet = std::fs::read(sheet_path(root, stem))
        .map_err(|e| format!("can't read bench/rating/{stem}-sheet.csv: {}", e.kind()))?;
    let key = std::fs::read_to_string(key_path(root, stem))
        .map_err(|e| format!("can't read bench/rating/{stem}-key.json: {}", e.kind()))?;
    score(&sheet, &key)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn passages(n: usize) -> Vec<SheetPassage> {
        (0..n)
            .map(|i| SheetPassage {
                id: format!("p{i}"),
                source: "他说，\"走\"".into(),
                outputs: ["a", "b", "c"]
                    .iter()
                    .map(|e| SheetOutput { engine: e.to_string(), translation: "one, \"two\"\nthree".into(), judge_score: 3.0 })
                    .collect(),
            })
            .collect()
    }

    #[test]
    fn sheet_has_whole_passages_and_blank_scores() {
        let dir = tempfile::tempdir().unwrap();
        assert!(write_sheet(dir.path(), "d", passages(10)).unwrap());
        let bytes = std::fs::read(sheet_path(dir.path(), "d")).unwrap();
        assert!(bytes.starts_with(b"\xEF\xBB\xBF"));
        let rows = read_sheet(&bytes).unwrap();
        assert_eq!(rows.len(), 21);
        assert!(rows.iter().all(|(_, s)| s.is_empty()));
        assert!(!is_rated(dir.path(), "d"));
        let parsed = parse_delimited(&String::from_utf8(bytes).unwrap(), ',');
        assert_eq!(parsed[1][3], "one, \"two\"\nthree");
        let a = score_files(dir.path(), "d").unwrap();
        assert_eq!(a, Agreement::default(), "blank scores are unrated, not zero");
    }

    #[test]
    fn a_rated_sheet_is_kept() {
        let dir = tempfile::tempdir().unwrap();
        write_sheet(dir.path(), "d", passages(2)).unwrap();
        let path = sheet_path(dir.path(), "d");
        let rated = std::fs::read_to_string(&path).unwrap() + "r99,p,s,t,4\r\n";
        std::fs::write(&path, &rated).unwrap();
        assert!(is_rated(dir.path(), "d"));
        assert!(!write_sheet(dir.path(), "d", passages(2)).unwrap());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), rated);
    }

    #[test]
    fn one_engine_writes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let mut one = passages(3);
        one.iter_mut().for_each(|p| p.outputs.truncate(1));
        assert!(!write_sheet(dir.path(), "d", one).unwrap());
        assert!(!sheet_path(dir.path(), "d").exists());
    }

    #[test]
    fn agreement_arithmetic() {
        let entry = |p: &str, s: f64| KeyEntry { engine: "e".into(), passage: p.into(), judge_score: s };
        let key: BTreeMap<String, KeyEntry> = [
            ("r1", entry("p", 5.0)),
            ("r2", entry("p", 3.0)),
            ("r3", entry("p", 3.0)),
            ("r4", entry("q", 1.0)),
            ("r5", entry("q", 2.0)),
            ("r6", entry("q", 4.0)),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect();
        let key = serde_json::to_string(&key).unwrap();
        // p: 5>4 agreed, 5>2 agreed, 4>2 but judge tie. q: human 5 over 3, judge the
        // other way round (1<2). r6 is unrated.
        let sheet = "id,score\nr1,5\nr2,4\nr3,2\nr4,5\nr5,3\nr6,\n";
        let a = score(sheet.as_bytes(), &key).unwrap();
        assert_eq!(a, Agreement { rated: 5, pairs: 4, agreed: 2, judge_ties: 1 });
        // A human tie is not a pair.
        assert_eq!(score(b"id,score\nr1,3\nr2,3\n", &key).unwrap().pairs, 0);
        // Half points order between whole ones.
        assert_eq!(score(b"id,score\nr4,4.5\nr5,4\n", &key).unwrap().agreed, 0);
        assert_eq!(score(b"id,score\nr4,3.5\nr5,4\n", &key).unwrap().agreed, 1);
        for bad in ["0", "6", "x", "3.3", "5.5", "0.5"] {
            assert!(score(format!("id,score\nr1,{bad}\n").as_bytes(), &key).is_err(), "{bad}");
        }
    }
}
