//! Per-novel glossary: a Google Sheet (read-only master copy) plus local terms,
//! and the helpers `translate.rs` uses to apply it to every engine.

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::db::Db;
use crate::engines::GlossEntry;
use crate::error::{AppError, AppResult};

const NOT_SHARED: &str = "Transtato couldn't read the sheet. In Google Sheets, click Share and set General access to \"Anyone with the link\" (Viewer).";
const NOT_A_SHEET: &str = "That isn't a Google Sheets link.";
const SHEET_TERM: &str = "Edit this term in the Google Sheet.";

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GlossaryTerm {
    pub id: i64,
    pub novel_id: i64,
    pub source: String,
    pub target: String,
    pub notes: String,
    pub category: String,
    pub gender: String,
    /// "sheet" or "local".
    pub origin: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GlossaryInfo {
    pub novel_id: i64,
    pub sheet_url: String,
    pub synced_at: Option<String>,
    pub columns: Vec<String>,
    pub terms: Vec<GlossaryTerm>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewTerm {
    pub source: String,
    pub target: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub gender: String,
}

/// Which sheet column (0-based) holds each field.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ColumnMap {
    pub source: usize,
    pub target: usize,
    pub notes: Option<usize>,
    pub category: Option<usize>,
    pub gender: Option<usize>,
}

/// What a sync stores in `glossary_sources.columns`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StoredColumns {
    pub map: ColumnMap,
    pub labels: Vec<String>,
}

/// One row read from the sheet.
#[derive(Debug, Clone, PartialEq)]
pub struct ParsedTerm {
    pub source: String,
    pub target: String,
    pub notes: String,
    pub category: String,
    pub gender: String,
}

// ---------- CSV ----------

/// RFC 4180: quoted fields, `""` escapes, CRLF or LF, newlines inside quotes.
pub fn parse_csv(text: &str) -> Vec<Vec<String>> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut chars = text.chars().peekable();
    let mut any = false; // something has been read for the current row
    while let Some(c) = chars.next() {
        any = true;
        if in_quotes {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    field.push('"');
                } else {
                    in_quotes = false;
                }
            } else {
                field.push(c);
            }
            continue;
        }
        match c {
            '"' if field.is_empty() => in_quotes = true,
            ',' => row.push(std::mem::take(&mut field)),
            '\r' => {}
            '\n' => {
                row.push(std::mem::take(&mut field));
                rows.push(std::mem::take(&mut row));
                any = false;
            }
            _ => field.push(c),
        }
    }
    if any {
        row.push(field);
        rows.push(row);
    }
    rows
}

fn is_cjk(c: char) -> bool {
    matches!(c, '\u{3400}'..='\u{4dbf}' | '\u{4e00}'..='\u{9fff}' | '\u{3040}'..='\u{30ff}' | '\u{ac00}'..='\u{d7af}' | '\u{f900}'..='\u{faff}')
}

const SOURCE_HEADERS: &[&str] =
    &["中文", "raw", "original", "source", "chinese", "japanese", "korean", "term", "原文", "原名"];
const TARGET_HEADERS: &[&str] = &["english", "translation", "en", "译名", "tl", "name"];
const NOTES_HEADERS: &[&str] = &["notes", "note", "comment", "comments", "备注"];
const CATEGORY_HEADERS: &[&str] = &["category", "type", "类别", "分类"];
const GENDER_HEADERS: &[&str] = &["gender", "sex", "性别"];

/// First column (not in `taken`) whose header is one of `names` (trimmed, any case);
/// failing that, the first whose header contains one of them as a word ("Chinese Name").
fn find_header(header: &[String], names: &[&str], taken: &[usize]) -> Option<usize> {
    let norm: Vec<String> = header.iter().map(|h| h.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}').to_lowercase()).collect();
    let free = |i: &usize| !taken.contains(i);
    let exact = (0..norm.len()).filter(free).find(|&i| names.contains(&norm[i].as_str()));
    exact.or_else(|| {
        (0..norm.len()).filter(free).find(|&i| {
            let h = &norm[i];
            names.iter().any(|n| {
                if n.is_ascii() {
                    h.split(|c: char| !c.is_alphanumeric()).any(|w| w == *n)
                } else {
                    h.contains(n)
                }
            })
        })
    })
}

fn cell(row: &[String], i: usize) -> &str {
    row.get(i).map(|s| s.trim()).unwrap_or("")
}

/// Works out which columns hold what. Returns the map, the human labels and the
/// index of the first data row (1 when the first row is a header, else 0).
pub fn detect_columns(rows: &[Vec<String>]) -> Option<(ColumnMap, Vec<String>, usize)> {
    let first = rows.first()?;
    let header = find_header(first, SOURCE_HEADERS, &[])
        .and_then(|source| find_header(first, TARGET_HEADERS, &[source]).map(|target| (source, target)));
    if let Some((source, target)) = header {
        let mut taken = vec![source, target];
        let notes = find_header(first, NOTES_HEADERS, &taken);
        taken.extend(notes);
        let category = find_header(first, CATEGORY_HEADERS, &taken);
        taken.extend(category);
        let gender = find_header(first, GENDER_HEADERS, &taken);
        let label = |name: &str, i: usize| format!("{name}: {}", first[i].trim());
        let mut labels = vec![label("Source", source), label("English", target)];
        labels.extend(notes.map(|i| label("Notes", i)));
        labels.extend(category.map(|i| label("Category", i)));
        labels.extend(gender.map(|i| label("Gender", i)));
        return Some((ColumnMap { source, target, notes, category, gender }, labels, 1));
    }
    // No header: first column with CJK text is the source, the next one with text is English.
    let sample = &rows[..rows.len().min(20)];
    let width = sample.iter().map(|r| r.len()).max()?;
    let source = (0..width).find(|&c| sample.iter().any(|r| cell(r, c).chars().any(is_cjk)))?;
    let target = (source + 1..width).find(|&c| sample.iter().any(|r| !cell(r, c).is_empty()))?;
    let labels = vec![format!("Source: column {}", source + 1), format!("English: column {}", target + 1)];
    Some((ColumnMap { source, target, notes: None, category: None, gender: None }, labels, 0))
}

/// Rows with a source and an English; the first row for a repeated source wins.
pub fn rows_to_terms(rows: &[Vec<String>], map: &ColumnMap, start: usize) -> Vec<ParsedTerm> {
    let opt = |row: &[String], i: Option<usize>| i.map(|i| cell(row, i).to_string()).unwrap_or_default();
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for row in rows.iter().skip(start) {
        let (source, target) = (cell(row, map.source), cell(row, map.target));
        if source.is_empty() || target.is_empty() || !seen.insert(source.to_string()) {
            continue;
        }
        out.push(ParsedTerm {
            source: source.to_string(),
            target: target.to_string(),
            notes: opt(row, map.notes),
            category: opt(row, map.category),
            gender: opt(row, map.gender),
        });
    }
    out
}

/// CSV text -> (terms, stored columns).
pub fn parse_sheet(csv: &str) -> AppResult<(Vec<ParsedTerm>, StoredColumns)> {
    let rows = parse_csv(csv);
    let (map, labels, start) = detect_columns(&rows).ok_or_else(|| {
        AppError::Invalid(
            "Transtato couldn't find the original and English columns in that sheet. Give them headers like \"中文\" and \"English\".".into(),
        )
    })?;
    let terms = rows_to_terms(&rows, &map, start);
    Ok((terms, StoredColumns { map, labels }))
}

// ---------- sheet URL ----------

/// (spreadsheet id, gid) from a Google Sheets link.
pub fn parse_sheet_url(url: &str) -> Option<(String, String)> {
    let url = url.trim();
    let rest = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://"))?;
    if !rest.starts_with("docs.google.com/") {
        return None;
    }
    let after = &rest[rest.find("/spreadsheets/d/")? + "/spreadsheets/d/".len()..];
    let id: String = after.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').collect();
    if id.is_empty() {
        return None;
    }
    let gid = url
        .find("gid=")
        .map(|i| url[i + 4..].chars().take_while(|c| c.is_ascii_digit()).collect::<String>())
        .filter(|g| !g.is_empty())
        .unwrap_or_else(|| "0".to_string());
    Some((id, gid))
}

fn export_url(id: &str, gid: &str) -> String {
    format!("https://docs.google.com/spreadsheets/d/{id}/export?format=csv&gid={gid}")
}

async fn fetch_csv(id: &str, gid: &str) -> AppResult<String> {
    let resp = crate::engines::http::client()
        .get(export_url(id, gid))
        .send()
        .await
        .map_err(|_| AppError::Invalid("Couldn't reach Google. Check your internet connection.".into()))?;
    let signed_out = resp.url().host_str().is_some_and(|h| h.contains("accounts.google.com"));
    let html = resp
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.to_lowercase().contains("text/html"));
    if signed_out || html || resp.status() != reqwest::StatusCode::OK {
        return Err(AppError::Invalid(NOT_SHARED.into()));
    }
    let body = resp.text().await.map_err(|_| AppError::Invalid(NOT_SHARED.into()))?;
    let head: String = body.trim_start().chars().take(15).collect::<String>().to_lowercase();
    if head.starts_with("<!doctype") || head.starts_with("<html") {
        return Err(AppError::Invalid(NOT_SHARED.into()));
    }
    Ok(body)
}

// ---------- storage ----------

fn row_to_term(r: &rusqlite::Row) -> rusqlite::Result<GlossaryTerm> {
    Ok(GlossaryTerm {
        id: r.get(0)?,
        novel_id: r.get(1)?,
        source: r.get(2)?,
        target: r.get(3)?,
        notes: r.get(4)?,
        category: r.get(5)?,
        gender: r.get(6)?,
        origin: r.get(7)?,
    })
}

const TERM_COLS: &str = "id, novel_id, source, target, notes, category, gender, origin";

fn get_term(conn: &Connection, id: i64) -> AppResult<GlossaryTerm> {
    conn.query_row(&format!("SELECT {TERM_COLS} FROM glossary_terms WHERE id = ?1"), [id], row_to_term)
        .optional()?
        .ok_or_else(|| AppError::NotFound("That term".into()))
}

fn stored_columns(conn: &Connection, novel_id: i64) -> Option<StoredColumns> {
    let json: String = conn
        .query_row("SELECT columns FROM glossary_sources WHERE novel_id = ?1", [novel_id], |r| r.get(0))
        .optional()
        .ok()??;
    serde_json::from_str(&json).ok()
}

pub fn get_info(conn: &Connection, novel_id: i64) -> AppResult<GlossaryInfo> {
    let (sheet_url, synced_at) = conn
        .query_row("SELECT sheet_url, synced_at FROM glossary_sources WHERE novel_id = ?1", [novel_id], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?))
        })
        .optional()?
        .unwrap_or_default();
    let columns = stored_columns(conn, novel_id).map(|c| c.labels).unwrap_or_default();
    let mut stmt =
        conn.prepare(&format!("SELECT {TERM_COLS} FROM glossary_terms WHERE novel_id = ?1 ORDER BY source, id"))?;
    let terms = stmt.query_map([novel_id], row_to_term)?.collect::<Result<Vec<_>, _>>()?;
    Ok(GlossaryInfo { novel_id, sheet_url, synced_at, columns, terms })
}

fn set_sheet(conn: &Connection, novel_id: i64, url: &str) -> AppResult<()> {
    let url = url.trim();
    if !url.is_empty() && parse_sheet_url(url).is_none() {
        return Err(AppError::Invalid(NOT_A_SHEET.into()));
    }
    // A new link means new columns and an unsynced state; old sheet terms stay until the next sync.
    conn.execute(
        "INSERT INTO glossary_sources (novel_id, sheet_url) VALUES (?1, ?2) \
         ON CONFLICT(novel_id) DO UPDATE SET sheet_url = ?2, synced_at = NULL, columns = '[]'",
        params![novel_id, url],
    )?;
    Ok(())
}

/// Replaces the novel's sheet terms with `terms`, keeps local terms (dropping any whose
/// source is now in the sheet), and records the sync time and detected columns.
pub fn apply_sync(conn: &mut Connection, novel_id: i64, terms: &[ParsedTerm], cols: &StoredColumns) -> AppResult<()> {
    let tx = conn.transaction()?;
    tx.execute("DELETE FROM glossary_terms WHERE novel_id = ?1 AND origin = 'sheet'", [novel_id])?;
    for t in terms {
        tx.execute(
            "INSERT INTO glossary_terms (novel_id, source, target, notes, category, gender, origin) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'sheet')",
            params![novel_id, t.source, t.target, t.notes, t.category, t.gender],
        )?;
    }
    tx.execute(
        "DELETE FROM glossary_terms WHERE novel_id = ?1 AND origin = 'local' \
         AND source IN (SELECT source FROM glossary_terms WHERE novel_id = ?1 AND origin = 'sheet')",
        [novel_id],
    )?;
    let json = serde_json::to_string(cols).map_err(|e| AppError::Invalid(e.to_string()))?;
    tx.execute(
        "UPDATE glossary_sources SET synced_at = datetime('now'), columns = ?2 WHERE novel_id = ?1",
        params![novel_id, json],
    )?;
    tx.commit()?;
    Ok(())
}

fn tsv_clean(s: &str) -> String {
    s.replace(['\t', '\r', '\n'], " ")
}

/// Local terms as tab-separated rows in the sheet's column order.
pub fn export_terms(conn: &Connection, novel_id: i64) -> AppResult<String> {
    let map = stored_columns(conn, novel_id).map(|c| c.map).unwrap_or(ColumnMap {
        source: 0,
        target: 1,
        notes: Some(2),
        category: Some(3),
        gender: Some(4),
    });
    let slots = [Some(map.source), Some(map.target), map.notes, map.category, map.gender];
    let width = slots.iter().flatten().max().map_or(0, |m| m + 1);
    let mut stmt = conn.prepare(&format!(
        "SELECT {TERM_COLS} FROM glossary_terms WHERE novel_id = ?1 AND origin = 'local' ORDER BY id"
    ))?;
    let terms = stmt.query_map([novel_id], row_to_term)?.collect::<Result<Vec<_>, _>>()?;
    let lines: Vec<String> = terms
        .iter()
        .map(|t| {
            let mut cells = vec![String::new(); width];
            let values = [&t.source, &t.target, &t.notes, &t.category, &t.gender];
            for (slot, v) in slots.iter().zip(values) {
                if let Some(i) = slot {
                    cells[*i] = tsv_clean(v);
                }
            }
            cells.join("\t")
        })
        .collect();
    Ok(lines.join("\n"))
}

fn clean_new(term: &NewTerm) -> AppResult<NewTerm> {
    let t = NewTerm {
        source: term.source.trim().to_string(),
        target: term.target.trim().to_string(),
        notes: term.notes.trim().to_string(),
        category: term.category.trim().to_string(),
        gender: term.gender.trim().to_string(),
    };
    if t.source.is_empty() || t.target.is_empty() {
        return Err(AppError::Invalid("Enter both the original text and its English translation.".into()));
    }
    Ok(t)
}

pub fn add_term(conn: &Connection, novel_id: i64, term: &NewTerm) -> AppResult<GlossaryTerm> {
    let t = clean_new(term)?;
    conn.execute(
        "INSERT INTO glossary_terms (novel_id, source, target, notes, category, gender, origin) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'local')",
        params![novel_id, t.source, t.target, t.notes, t.category, t.gender],
    )?;
    get_term(conn, conn.last_insert_rowid())
}

pub fn update_term(conn: &Connection, id: i64, term: &NewTerm) -> AppResult<GlossaryTerm> {
    if get_term(conn, id)?.origin != "local" {
        return Err(AppError::Invalid(SHEET_TERM.into()));
    }
    let t = clean_new(term)?;
    conn.execute(
        "UPDATE glossary_terms SET source = ?2, target = ?3, notes = ?4, category = ?5, gender = ?6, \
         updated_at = datetime('now') WHERE id = ?1",
        params![id, t.source, t.target, t.notes, t.category, t.gender],
    )?;
    get_term(conn, id)
}

pub fn delete_term(conn: &Connection, id: i64) -> AppResult<()> {
    if get_term(conn, id)?.origin != "local" {
        return Err(AppError::Invalid(SHEET_TERM.into()));
    }
    conn.execute("DELETE FROM glossary_terms WHERE id = ?1", [id])?;
    Ok(())
}

/// Every term of the novel, as the engines use them.
pub fn load_entries(conn: &Connection, novel_id: i64) -> AppResult<Vec<GlossEntry>> {
    let mut stmt = conn.prepare("SELECT source, target, notes, gender FROM glossary_terms WHERE novel_id = ?1")?;
    let rows = stmt
        .query_map([novel_id], |r| {
            Ok(GlossEntry { source: r.get(0)?, target: r.get(1)?, notes: r.get(2)?, gender: r.get(3)? })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

// ---------- applying terms to text ----------

fn longest_first(a: &GlossEntry, b: &GlossEntry) -> std::cmp::Ordering {
    b.source.chars().count().cmp(&a.source.chars().count()).then_with(|| a.source.cmp(&b.source))
}

/// Terms that a longest-first scan of `text` actually matches, longest source first.
/// A short term that only appears inside a longer one (青云 in 青云宗) isn't included.
pub fn relevant<'a>(terms: &'a [GlossEntry], text: &str) -> Vec<&'a GlossEntry> {
    let mut candidates: Vec<&GlossEntry> =
        terms.iter().filter(|t| !t.source.is_empty() && text.contains(t.source.as_str())).collect();
    candidates.sort_by(|a, b| longest_first(a, b));
    let mut used = vec![false; candidates.len()];
    let mut i = 0;
    while i < text.len() {
        let rest = &text[i..];
        match candidates.iter().position(|t| rest.starts_with(t.source.as_str())) {
            Some(k) => {
                used[k] = true;
                i += candidates[k].source.len();
            }
            None => i += rest.chars().next().map_or(1, char::len_utf8),
        }
    }
    candidates.into_iter().zip(used).filter(|(_, u)| *u).map(|(t, _)| t).collect()
}

/// Stable hash (FNV-1a 64, hex) of the relevant terms; "" when there are none.
pub fn gloss_hash(terms: &[&GlossEntry]) -> String {
    if terms.is_empty() {
        return String::new();
    }
    let mut lines: Vec<String> = terms
        .iter()
        .map(|t| format!("{}\u{1}{}\u{1}{}\u{1}{}\n", t.source, t.target, t.notes, t.gender))
        .collect();
    lines.sort();
    let mut h: u64 = 0xcbf29ce484222325;
    for b in lines.concat().bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}")
}

/// Replaces each term's source with its target in one left-to-right scan.
/// `terms` must be longest source first, so a longer term beats a shorter one inside it.
pub fn substitute(text: &str, terms: &[&GlossEntry]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < text.len() {
        let rest = &text[i..];
        match terms.iter().find(|t| !t.source.is_empty() && rest.starts_with(t.source.as_str())) {
            Some(t) => {
                out.push_str(&t.target);
                i += t.source.len();
            }
            None => {
                let c = rest.chars().next().expect("non-empty rest");
                out.push(c);
                i += c.len_utf8();
            }
        }
    }
    out
}

/// Sources of the relevant terms whose target (case-insensitive) is missing from `output`.
pub fn misses(output: &str, terms: &[&GlossEntry]) -> Vec<String> {
    if output.trim().is_empty() {
        return Vec::new();
    }
    let out = output.to_lowercase();
    terms.iter().filter(|t| !out.contains(&t.target.to_lowercase())).map(|t| t.source.clone()).collect()
}

/// The terms of a chunk's paragraphs, each source once, longest first.
pub fn union(lists: &[&Vec<&GlossEntry>]) -> Vec<GlossEntry> {
    let mut all: Vec<GlossEntry> = Vec::new();
    for t in lists.iter().copied().flatten() {
        if !all.iter().any(|a| a.source == t.source) {
            all.push((*t).clone());
        }
    }
    all.sort_by(longest_first);
    all
}

// ---------- commands ----------

#[tauri::command]
pub async fn get_glossary(db: tauri::State<'_, Db>, novel_id: i64) -> Result<GlossaryInfo, AppError> {
    db.with(|c| get_info(c, novel_id))
}

#[tauri::command]
pub async fn set_glossary_sheet(db: tauri::State<'_, Db>, novel_id: i64, url: String) -> Result<GlossaryInfo, AppError> {
    db.with(|c| {
        set_sheet(c, novel_id, &url)?;
        get_info(c, novel_id)
    })
}

async fn sync(db: &Db, novel_id: i64) -> AppResult<GlossaryInfo> {
    let url: String = db.with(|c| {
        Ok(c.query_row("SELECT sheet_url FROM glossary_sources WHERE novel_id = ?1", [novel_id], |r| r.get(0))
            .optional()?
            .unwrap_or_default())
    })?;
    let (id, gid) = parse_sheet_url(&url).ok_or_else(|| AppError::Invalid("Add the sheet's link first.".into()))?;
    let csv = fetch_csv(&id, &gid).await?;
    let (terms, cols) = parse_sheet(&csv)?;
    db.with(|c| {
        apply_sync(c, novel_id, &terms, &cols)?;
        get_info(c, novel_id)
    })
}

#[tauri::command]
pub async fn sync_glossary(db: tauri::State<'_, Db>, novel_id: i64) -> Result<GlossaryInfo, AppError> {
    sync(&db, novel_id).await
}

fn is_stale(conn: &Connection, novel_id: i64) -> AppResult<bool> {
    Ok(conn
        .query_row(
            "SELECT sheet_url <> '' AND (synced_at IS NULL OR synced_at < datetime('now', '-15 minutes')) \
             FROM glossary_sources WHERE novel_id = ?1",
            [novel_id],
            |r| r.get::<_, bool>(0),
        )
        .optional()?
        .unwrap_or(false))
}

#[tauri::command]
pub async fn sync_glossary_if_stale(db: tauri::State<'_, Db>, novel_id: i64) -> Result<(), AppError> {
    if db.with(|c| is_stale(c, novel_id)).unwrap_or(false) {
        let _ = sync(&db, novel_id).await;
    }
    Ok(())
}

#[tauri::command]
pub async fn add_glossary_term(db: tauri::State<'_, Db>, novel_id: i64, term: NewTerm) -> Result<GlossaryTerm, AppError> {
    db.with(|c| add_term(c, novel_id, &term))
}

#[tauri::command]
pub async fn update_glossary_term(db: tauri::State<'_, Db>, id: i64, term: NewTerm) -> Result<GlossaryTerm, AppError> {
    db.with(|c| update_term(c, id, &term))
}

#[tauri::command]
pub async fn delete_glossary_term(db: tauri::State<'_, Db>, id: i64) -> Result<(), AppError> {
    db.with(|c| delete_term(c, id))
}

#[tauri::command]
pub async fn export_new_terms(db: tauri::State<'_, Db>, novel_id: i64) -> Result<String, AppError> {
    db.with(|c| export_terms(c, novel_id))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn csv(s: &str) -> Vec<Vec<String>> {
        parse_csv(s)
    }

    fn entry(s: &str, t: &str) -> GlossEntry {
        GlossEntry { source: s.into(), target: t.into(), ..Default::default() }
    }

    #[test]
    fn csv_quotes_newlines_and_crlf() {
        let rows = csv("a,\"b,c\",\"say \"\"hi\"\"\"\r\n\"line1\nline2\",x,\r\n\r\nlast,1,2");
        assert_eq!(rows[0], vec!["a", "b,c", "say \"hi\""]);
        assert_eq!(rows[1], vec!["line1\nline2", "x", ""]);
        assert_eq!(rows[2], vec![""]);
        assert_eq!(rows[3], vec!["last", "1", "2"]);
        assert_eq!(rows.len(), 4);
        assert_eq!(csv("\u{feff}a,b\n"), vec![vec!["a", "b"]]);
    }

    #[test]
    fn header_detection_english_and_chinese() {
        let (m, labels, start) = detect_columns(&csv("Category,中文,English,Notes,Gender\nx,林凡,Lin Fan,hero,male")).unwrap();
        assert_eq!(m, ColumnMap { source: 1, target: 2, notes: Some(3), category: Some(0), gender: Some(4) });
        assert_eq!(start, 1);
        assert_eq!(labels[0], "Source: 中文");
        assert_eq!(labels[1], "English: English");
        assert_eq!(labels[2], "Notes: Notes");

        let (m, labels, _) = detect_columns(&csv(" 原文 ,译名,备注\n林凡,Lin Fan,x")).unwrap();
        assert_eq!(m, ColumnMap { source: 0, target: 1, notes: Some(2), category: None, gender: None });
        assert_eq!(labels[2], "Notes: 备注");
        let (m, _, _) = detect_columns(&csv("RAW,Translation\n林凡,Lin Fan")).unwrap();
        assert_eq!((m.source, m.target), (0, 1));
        let (m, _, _) = detect_columns(&csv("\u{feff}Chinese Name,Pinyin,English Name,Notes\n林凡,lin fan,Lin Fan,")).unwrap();
        assert_eq!((m.source, m.target, m.notes), (0, 2, Some(3)));
    }

    #[test]
    fn headerless_cjk_fallback() {
        let rows = csv("1,林凡,,Lin Fan\n2,魔教,,Demon Sect\n");
        let (m, _, start) = detect_columns(&rows).unwrap();
        assert_eq!((m.source, m.target, start), (1, 3, 0));
        let terms = rows_to_terms(&rows, &m, start);
        assert_eq!(terms.len(), 2);
        assert_eq!(terms[0].target, "Lin Fan");
        assert!(detect_columns(&csv("hello,world")).is_none());
    }

    #[test]
    fn rows_skip_empty_and_dedupe() {
        let (terms, cols) = parse_sheet("中文,English\n林凡,Lin Fan\n,Nobody\n魔教,\n林凡,Other\n 魔教 , Demon Sect \n").unwrap();
        assert_eq!(
            terms.iter().map(|t| (t.source.as_str(), t.target.as_str())).collect::<Vec<_>>(),
            vec![("林凡", "Lin Fan"), ("魔教", "Demon Sect")]
        );
        assert_eq!(cols.map.source, 0);
        assert!(parse_sheet("foo,bar\n1,2").is_err());
    }

    #[test]
    fn sheet_urls() {
        let id = "1AbC-d_E";
        let base = format!("https://docs.google.com/spreadsheets/d/{id}/edit");
        assert_eq!(parse_sheet_url(&base), Some((id.into(), "0".into())));
        assert_eq!(parse_sheet_url(&format!("{base}?gid=123&usp=sharing")), Some((id.into(), "123".into())));
        assert_eq!(parse_sheet_url(&format!("{base}#gid=456")), Some((id.into(), "456".into())));
        assert_eq!(parse_sheet_url("https://example.com/spreadsheets/d/abc/edit"), None);
        assert_eq!(parse_sheet_url("not a url"), None);
        assert_eq!(parse_sheet_url("https://docs.google.com/document/d/abc/edit"), None);
    }

    #[test]
    fn substitution_longest_first_no_rematch() {
        let ts = [entry("林凡", "Lin Fan"), entry("林", "Lin"), entry("Lin", "XX")];
        let all = vec![&ts[0], &ts[1], &ts[2]];
        assert_eq!(substitute("林凡说,林来了", &all), "Lin Fan说,Lin来了");
        // A replacement is never re-matched: "林" becomes "Lin", which is not turned into "XX".
        assert_eq!(substitute("林 Lin", &all), "Lin XX");
        assert_eq!(substitute("没有", &all), "没有");
    }

    #[test]
    fn relevance_hash_and_misses() {
        let ts = vec![entry("林", "Lin"), entry("林凡", "Lin Fan"), entry("魔教", "Demon Sect")];
        let rel = relevant(&ts, "林凡说");
        assert_eq!(rel.iter().map(|t| t.source.as_str()).collect::<Vec<_>>(), vec!["林凡"]);
        let both = relevant(&ts, "林凡对林说");
        assert_eq!(both.iter().map(|t| t.source.as_str()).collect::<Vec<_>>(), vec!["林凡", "林"]);
        assert_eq!(gloss_hash(&[]), "");
        let h = gloss_hash(&rel);
        assert_eq!(h.len(), 16);
        let rev: Vec<&GlossEntry> = rel.iter().rev().copied().collect();
        assert_eq!(gloss_hash(&rev), h);
        let mut changed = ts.clone();
        changed[1].target = "Lin Fen".into();
        assert_ne!(gloss_hash(&relevant(&changed, "林凡说")), h);
        // case-insensitive
        assert!(misses("lin fan said", &rel[..1]).is_empty());
        assert_eq!(misses("Lin Fen said", &rel[..1]), vec!["林凡"]);
        assert!(misses("", &rel).is_empty());
    }

    fn db_with_novel() -> Connection {
        let mut c = Connection::open_in_memory().unwrap();
        crate::db::migrations::run_migrations(&mut c).unwrap();
        c.execute("INSERT INTO novels (id, title_src, source_lang) VALUES (1, 'n', 'zh')", []).unwrap();
        c
    }

    fn pt(s: &str, t: &str) -> ParsedTerm {
        ParsedTerm { source: s.into(), target: t.into(), notes: String::new(), category: String::new(), gender: String::new() }
    }

    fn nt(s: &str, t: &str) -> NewTerm {
        NewTerm { source: s.into(), target: t.into(), ..Default::default() }
    }

    fn cols() -> StoredColumns {
        StoredColumns {
            map: ColumnMap { source: 0, target: 1, notes: None, category: None, gender: None },
            labels: vec!["Source: 中文".into()],
        }
    }

    #[test]
    fn sync_replaces_sheet_keeps_local_drops_duplicates() {
        let mut c = db_with_novel();
        set_sheet(&c, 1, "https://docs.google.com/spreadsheets/d/abc/edit").unwrap();
        apply_sync(&mut c, 1, &[pt("林凡", "Lin Fan"), pt("魔教", "Demon Sect")], &cols()).unwrap();
        add_term(&c, 1, &nt("天道", "Heaven")).unwrap();
        add_term(&c, 1, &nt("剑", "Sword")).unwrap();
        // Next sync: 魔教 gone, 剑 now in the sheet (the local copy is dropped), 林凡 changed.
        apply_sync(&mut c, 1, &[pt("林凡", "Lin Fan II"), pt("剑", "Blade")], &cols()).unwrap();
        let info = get_info(&c, 1).unwrap();
        let view: Vec<(&str, &str, &str)> =
            info.terms.iter().map(|t| (t.source.as_str(), t.target.as_str(), t.origin.as_str())).collect();
        assert_eq!(view.len(), 3);
        assert!(view.contains(&("林凡", "Lin Fan II", "sheet")));
        assert!(view.contains(&("剑", "Blade", "sheet")));
        assert!(view.contains(&("天道", "Heaven", "local")));
        assert!(info.synced_at.is_some());
        assert_eq!(info.columns, vec!["Source: 中文"]);
    }

    #[test]
    fn local_term_rules() {
        let mut c = db_with_novel();
        assert!(add_term(&c, 1, &nt(" ", "x")).is_err());
        assert!(add_term(&c, 1, &nt("x", "")).is_err());
        let t = add_term(&c, 1, &nt(" 剑 ", " Sword ")).unwrap();
        assert_eq!((t.source.as_str(), t.target.as_str(), t.origin.as_str()), ("剑", "Sword", "local"));
        let u = update_term(&c, t.id, &nt("剑", "Blade")).unwrap();
        assert_eq!(u.target, "Blade");
        set_sheet(&c, 1, "https://docs.google.com/spreadsheets/d/abc/edit").unwrap();
        apply_sync(&mut c, 1, &[pt("魔教", "Demon Sect")], &cols()).unwrap();
        let sheet_id = get_info(&c, 1).unwrap().terms.iter().find(|t| t.origin == "sheet").unwrap().id;
        assert!(update_term(&c, sheet_id, &nt("a", "b")).unwrap_err().to_string().contains("Google Sheet"));
        assert!(delete_term(&c, sheet_id).is_err());
        delete_term(&c, t.id).unwrap();
        assert!(delete_term(&c, t.id).is_err());
    }

    #[test]
    fn sheet_link_validation() {
        let c = db_with_novel();
        assert_eq!(set_sheet(&c, 1, "https://example.com").unwrap_err().to_string(), "That isn't a Google Sheets link.");
        set_sheet(&c, 1, "https://docs.google.com/spreadsheets/d/abc/edit#gid=5").unwrap();
        assert!(is_stale(&c, 1).unwrap());
        set_sheet(&c, 1, "").unwrap();
        assert!(!is_stale(&c, 1).unwrap());
        assert_eq!(get_info(&c, 1).unwrap().sheet_url, "");
    }

    #[test]
    fn export_follows_sheet_column_order() {
        let mut c = db_with_novel();
        let mut n = nt("林凡", "Lin Fan");
        n.notes = "hero".into();
        n.gender = "male".into();
        add_term(&c, 1, &n).unwrap();
        // Never synced: source, English, notes, category, gender.
        assert_eq!(export_terms(&c, 1).unwrap(), "林凡\tLin Fan\thero\t\tmale");
        set_sheet(&c, 1, "https://docs.google.com/spreadsheets/d/abc/edit").unwrap();
        let cols = StoredColumns {
            map: ColumnMap { source: 1, target: 3, notes: Some(0), category: None, gender: None },
            labels: vec![],
        };
        apply_sync(&mut c, 1, &[], &cols).unwrap();
        assert_eq!(export_terms(&c, 1).unwrap(), "hero\t林凡\t\tLin Fan");
    }
}
