//! Glossaries: one global glossary plus one per novel. Each scope has a Google Sheet
//! (read-only master copy) and local terms. This module reads the sheets, stores the terms,
//! works out the checks and swap rules, and gives `translate.rs` the matching helpers.

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::db::Db;
use crate::engines::GlossEntry;
use crate::error::{AppError, AppResult};

const NOT_SHARED: &str = "Transtato couldn't read the sheet. In Google Sheets, click Share and set General access to \"Anyone with the link\" (Viewer).";
const NOT_A_SHEET: &str = "That isn't a Google Sheets link.";
const SHEET_TERM: &str = "Edit this term in the Google Sheet.";

/// Common words that are poor swap candidates (they are also ordinary forms of address).
const STOP_LIST: &[&str] = &[
    "妻子", "娘娘", "老爷", "老爺", "夫人", "公子", "姑娘", "大人", "少爷", "小姐", "师父", "师傅", "师兄", "师姐",
    "哥哥", "姐姐",
];

// ---------- IPC types ----------

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GlossaryTerm {
    pub id: i64,
    /// "global" or "novel".
    pub scope: String,
    pub novel_id: Option<i64>,
    pub category: String,
    /// The first spelling.
    pub source: String,
    /// The other spellings.
    pub aliases: Vec<String>,
    /// The main English.
    pub target: String,
    pub other_targets: Vec<String>,
    /// Every spelling plus its Simplified form, deduped, longest first.
    pub forms: Vec<String>,
    pub notes: String,
    pub details: String,
    pub chapters: String,
    pub gender: String,
    /// "sheet" or "local".
    pub origin: String,
    /// "auto", "on" or "off".
    pub swap: String,
    /// The resolved rule, including the global setting.
    pub swaps_now: bool,
    pub checks: Vec<String>,
    pub overrides_global: bool,
    pub overridden: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GlossaryInfo {
    pub novel_id: Option<i64>,
    pub sheet_url: String,
    pub synced_at: Option<String>,
    pub columns: Vec<String>,
    pub layout: Option<String>,
    pub terms: Vec<GlossaryTerm>,
    pub global_terms: Vec<GlossaryTerm>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewTerm {
    pub source: String,
    pub target: String,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub details: String,
    #[serde(default)]
    pub chapters: String,
    #[serde(default)]
    pub gender: String,
}

// ---------- Traditional -> Simplified ----------

fn t2s_map() -> &'static HashMap<char, char> {
    static MAP: OnceLock<HashMap<char, char>> = OnceLock::new();
    MAP.get_or_init(|| {
        let mut map = HashMap::new();
        let Ok(cc) = ferrous_opencc::OpenCC::from_config(ferrous_opencc::config::BuiltinConfig::T2s) else {
            return map;
        };
        let mut buf = [0u8; 4];
        for range in [0x3400u32..=0x4DBF, 0x4E00..=0x9FFF, 0xF900..=0xFAFF] {
            for u in range {
                let Some(c) = char::from_u32(u) else { continue };
                let out = cc.convert(c.encode_utf8(&mut buf));
                let mut it = out.chars();
                if let (Some(o), None) = (it.next(), it.next())
                    && o != c
                {
                    map.insert(c, o);
                }
            }
        }
        map
    })
}

fn simp(c: char) -> char {
    if c.is_ascii() { c } else { t2s_map().get(&c).copied().unwrap_or(c) }
}

/// Maps every character to its Simplified form (so positions line up with the original).
pub fn normalise(s: &str) -> String {
    s.chars().map(simp).collect()
}

fn stop_set() -> &'static HashSet<String> {
    static SET: OnceLock<HashSet<String>> = OnceLock::new();
    SET.get_or_init(|| STOP_LIST.iter().map(|w| normalise(w)).collect())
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

fn cell(row: &[String], i: usize) -> &str {
    row.get(i).map(|s| s.trim()).unwrap_or("")
}

// ---------- spellings and options ----------

/// Splits a source cell into spellings on ` / `, `／`, `、` and `, later becomes `.
pub fn split_spellings(s: &str) -> Vec<String> {
    const MARK: char = '\u{1}';
    let mut s = s.replace(" / ", "\u{1}").replace(['／', '、'], "\u{1}");
    const PHRASE: &str = "later becomes";
    while let Some(i) = s.to_ascii_lowercase().find(PHRASE) {
        let start = s[..i].trim_end_matches([' ', ',', '，']).len();
        s.replace_range(start..i + PHRASE.len(), &MARK.to_string());
    }
    let mut out: Vec<String> = Vec::new();
    for part in s.split(MARK).map(str::trim).filter(|p| !p.is_empty()) {
        if !out.iter().any(|o| o == part) {
            out.push(part.to_string());
        }
    }
    out
}

/// Splits an English cell on ` / `: the main target first, then the other options.
pub fn split_options(s: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for part in s.split(" / ").map(str::trim).filter(|p| !p.is_empty()) {
        if !out.iter().any(|o| o == part) {
            out.push(part.to_string());
        }
    }
    out
}

// ---------- sheet layouts ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Role {
    Source,
    English,
    Message,
    Other,
    Notes,
    Details,
    Chapters,
    Gender,
    Category,
    Swap,
    Ignore,
}

const SOURCE_HEADERS: &[&str] =
    &["中文", "raw", "original", "source", "chinese", "japanese", "korean", "term", "原文", "原名"];
const ENGLISH_HEADERS: &[&str] = &["english", "translation", "en", "译名", "tl", "name"];
const NOTES_HEADERS: &[&str] = &["notes", "note", "comment", "comments", "备注", "characteristics", "description"];
const CATEGORY_HEADERS: &[&str] = &["category", "type", "类别", "分类"];
const GENDER_HEADERS: &[&str] = &["gender", "sex", "性别"];
const CHAPTER_HEADERS: &[&str] = &["chapters", "chapter", "ch", "章节"];
const DETAIL_HEADERS: &[&str] = &["details", "detail"];

/// Does header text `h` (lower-cased) match one of `names`? Exact, else as a word of a short
/// header ("Chinese Name"), else (for CJK names) as a substring of a short header.
fn header_is(h: &str, words: &[&str], names: &[&str]) -> bool {
    names.iter().any(|n| {
        if h == *n {
            true
        } else if n.is_ascii() {
            words.len() <= 3 && words.contains(n)
        } else {
            h.chars().count() <= 8 && h.contains(n)
        }
    })
}

fn classify(cell: &str) -> Option<Role> {
    let h = cell.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}').to_lowercase();
    if h.is_empty() || h.chars().count() > 40 {
        return None;
    }
    let words: Vec<&str> = h.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let is = |names: &[&str]| header_is(&h, &words, names);
    if words.len() <= 3 && words.contains(&"other") || h.contains("其他") {
        Some(Role::Other)
    } else if is(SOURCE_HEADERS) {
        Some(Role::Source)
    } else if is(&["swap"]) {
        Some(Role::Swap)
    } else if is(GENDER_HEADERS) {
        Some(Role::Gender)
    } else if is(CATEGORY_HEADERS) {
        Some(Role::Category)
    } else if is(CHAPTER_HEADERS) {
        Some(Role::Chapters)
    } else if is(DETAIL_HEADERS) {
        Some(Role::Details)
    } else if is(NOTES_HEADERS) {
        Some(Role::Notes)
    } else if is(&["check", "pinyin"]) {
        Some(Role::Ignore)
    } else if is(ENGLISH_HEADERS) {
        Some(Role::English)
    } else if is(&["message"]) {
        Some(Role::Message)
    } else {
        None
    }
}

/// Which sheet column (0-based) holds each field (flat and standard layouts).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ColumnMap {
    pub source: usize,
    pub target: usize,
    #[serde(default)]
    pub other: Option<usize>,
    pub notes: Option<usize>,
    #[serde(default)]
    pub details: Option<usize>,
    #[serde(default)]
    pub chapters: Option<usize>,
    pub category: Option<usize>,
    pub gender: Option<usize>,
    #[serde(default)]
    pub swap: Option<usize>,
}

impl ColumnMap {
    /// Category, Original Term, English, Other English, Notes, Details, Chapters, Gender, Swap.
    fn standard() -> Self {
        ColumnMap {
            category: Some(0),
            source: 1,
            target: 2,
            other: Some(3),
            notes: Some(4),
            details: Some(5),
            chapters: Some(6),
            gender: Some(7),
            swap: Some(8),
        }
    }
}

/// What a sync stores in `glossary_sources.columns`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StoredColumns {
    /// The columns of a flat or standard sheet; none for sectioned or unknown layouts.
    pub map: Option<ColumnMap>,
    pub labels: Vec<String>,
    #[serde(default)]
    pub layout: Option<String>,
}

/// One row read from the sheet.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ParsedTerm {
    pub category: String,
    pub source: String,
    pub aliases: Vec<String>,
    pub target: String,
    pub other_targets: Vec<String>,
    pub notes: String,
    pub details: String,
    pub chapters: String,
    pub gender: String,
    /// "auto", "on" or "off".
    pub swap: String,
}

/// A header row: where each field is.
#[derive(Debug, Clone, Default)]
struct Header {
    source: usize,
    english: usize,
    other: Option<usize>,
    notes: Option<usize>,
    details: Option<usize>,
    chapters: Option<usize>,
    gender: Option<usize>,
    category: Option<usize>,
    swap: Option<usize>,
    /// Sectioned sheets: the header's first cell, which is the category of the rows below.
    section: Option<String>,
    /// Sectioned sheets with a "Message" column: the first column's value goes to notes.
    first_to_notes: bool,
}

/// A header row has a recognised source column and at least one other recognised column.
fn read_header(row: &[String]) -> Option<Header> {
    let mut found: HashMap<usize, Role> = HashMap::new();
    for (i, c) in row.iter().enumerate() {
        if let Some(r) = classify(c) {
            found.insert(i, r);
        }
    }
    let first = |role: Role| (0..row.len()).find(|i| found.get(i) == Some(&role));
    let source = first(Role::Source)?;
    if found.len() < 2 {
        return None;
    }
    let mut h = Header {
        source,
        english: 0,
        other: first(Role::Other),
        notes: first(Role::Notes),
        details: first(Role::Details),
        chapters: first(Role::Chapters),
        gender: first(Role::Gender),
        category: first(Role::Category),
        swap: first(Role::Swap),
        section: None,
        first_to_notes: false,
    };
    match first(Role::English) {
        Some(e) => h.english = e,
        None => {
            // Sectioned: the first column is the English and its title is the category.
            let title = cell(row, 0);
            if source == 0 || title.is_empty() || found.contains_key(&0) {
                return None;
            }
            h.section = Some(title.to_string());
            match first(Role::Message) {
                Some(m) => {
                    h.english = m;
                    h.first_to_notes = true;
                }
                None => h.english = 0,
            }
        }
    }
    Some(h)
}

fn canon_category(s: &str) -> String {
    match s.trim().to_lowercase().as_str() {
        "characters" | "character" => "Character".into(),
        "places" | "place" | "locations" | "location" => "Location".into(),
        "item" | "items" | "object" | "objects" => "Object".into(),
        "terms" | "term" | "concepts" | "concept" => "Concept".into(),
        "system messages" | "system message" | "system notifications" => "System Message".into(),
        "monsters" | "monster" => "Monster".into(),
        _ => s.trim().to_string(),
    }
}

fn parse_swap(s: &str) -> String {
    match s.trim().to_lowercase().as_str() {
        "yes" | "y" | "on" | "true" | "1" => "on",
        "no" | "n" | "off" | "false" | "0" => "off",
        _ => "auto",
    }
    .to_string()
}

fn term_from_row(row: &[String], h: &Header) -> ParsedTerm {
    let opt = |i: Option<usize>| i.map(|i| cell(row, i).to_string()).unwrap_or_default();
    let mut spellings = split_spellings(cell(row, h.source)).into_iter();
    let source = spellings.next().unwrap_or_default();
    let aliases: Vec<String> = spellings.collect();
    let mut options = split_options(cell(row, h.english)).into_iter();
    let target = options.next().unwrap_or_default();
    let mut other_targets: Vec<String> = options.collect();
    if let Some(o) = h.other {
        for extra in split_options(cell(row, o)) {
            if extra != target && !other_targets.contains(&extra) {
                other_targets.push(extra);
            }
        }
    }
    let mut notes = opt(h.notes);
    if h.first_to_notes {
        let first = cell(row, 0);
        if !first.is_empty() {
            notes = if notes.is_empty() { first.to_string() } else { format!("{first}. {notes}") };
        }
    }
    let category = match &h.section {
        Some(s) => canon_category(s),
        None => opt(h.category),
    };
    ParsedTerm {
        category,
        source,
        aliases,
        target,
        other_targets,
        notes,
        details: opt(h.details),
        chapters: opt(h.chapters),
        gender: opt(h.gender),
        swap: parse_swap(&opt(h.swap)),
    }
}

/// The columns' map for flat and standard layouts, from the first header.
fn map_of(h: &Header) -> ColumnMap {
    ColumnMap {
        source: h.source,
        target: h.english,
        other: h.other,
        notes: h.notes,
        details: h.details,
        chapters: h.chapters,
        category: h.category,
        gender: h.gender,
        swap: h.swap,
    }
}

fn header_labels(row: &[String], h: &Header) -> Vec<String> {
    let label = |name: &str, i: usize| format!("{name}: {}", cell(row, i));
    let mut labels = vec![label("Source", h.source), label("English", h.english)];
    for (name, col) in [
        ("Other English", h.other),
        ("Notes", h.notes),
        ("Details", h.details),
        ("Chapters", h.chapters),
        ("Category", h.category),
        ("Gender", h.gender),
        ("Swap", h.swap),
    ] {
        if let Some(i) = col {
            labels.push(if cell(row, i).is_empty() { format!("{name}: column {}", i + 1) } else { label(name, i) });
        }
    }
    labels
}

/// CSV text -> (terms, stored columns). Handles the standard, flat and sectioned layouts,
/// and a headerless sheet (the first CJK column is the source, the next filled one English).
pub fn parse_sheet(csv: &str) -> AppResult<(Vec<ParsedTerm>, StoredColumns)> {
    let rows = parse_csv(csv);
    let mut current: Option<Header> = None;
    let mut first: Option<(usize, Header)> = None;
    let mut standard_like = false;
    let mut sections: Vec<String> = Vec::new();
    let mut terms: Vec<ParsedTerm> = Vec::new();
    let mut seen: HashSet<(String, String)> = HashSet::new();
    for (n, row) in rows.iter().enumerate() {
        if let Some(h) = read_header(row) {
            if let Some(s) = &h.section {
                sections.push(s.clone());
            }
            if first.is_none() {
                let mut h = h.clone();
                standard_like = h.other.is_some() || h.details.is_some() || h.chapters.is_some() || h.swap.is_some();
                if h.section.is_none() && h.details.is_none() {
                    // An unnamed column after the known ones holds details.
                    let last = [Some(h.source), Some(h.english), h.other, h.notes, h.chapters, h.gender, h.category, h.swap]
                        .into_iter()
                        .flatten()
                        .max()
                        .unwrap_or(0);
                    h.details = (last + 1..row.len()).find(|&i| cell(row, i).is_empty());
                }
                first = Some((n, h.clone()));
                current = Some(h);
            } else {
                current = Some(h);
            }
            continue;
        }
        let Some(h) = &current else { continue };
        let t = term_from_row(row, h);
        if t.source.is_empty() && t.target.is_empty() {
            continue;
        }
        if seen.insert((t.source.clone(), t.target.clone())) {
            terms.push(t);
        }
    }
    if let Some((n, h)) = first {
        let sectioned = !sections.is_empty();
        let layout = if sectioned {
            "sectioned"
        } else if standard_like {
            "standard"
        } else {
            "flat"
        };
        let mut labels = header_labels(&rows[n], &h);
        if sectioned {
            labels[1] = "English: first column of each section".to_string();
            labels.push(format!("Sections: {}", sections.join(", ")));
        }
        let map = if sectioned { None } else { Some(map_of(&h)) };
        return Ok((terms, StoredColumns { map, labels, layout: Some(layout.into()) }));
    }
    // No header: first column with CJK text is the source, the next one with text is English.
    let sample = &rows[..rows.len().min(20)];
    let not_found = || {
        AppError::Invalid(
            "Transtato couldn't find the original and English columns in that sheet. Give them headers like \"中文\" and \"English\".".into(),
        )
    };
    let width = sample.iter().map(|r| r.len()).max().ok_or_else(not_found)?;
    let source = (0..width).find(|&c| sample.iter().any(|r| cell(r, c).chars().any(is_cjk))).ok_or_else(not_found)?;
    let target =
        (source + 1..width).find(|&c| sample.iter().any(|r| !cell(r, c).is_empty())).ok_or_else(not_found)?;
    let h = Header { source, english: target, ..Default::default() };
    for row in &rows {
        let t = term_from_row(row, &h);
        if (!t.source.is_empty() || !t.target.is_empty()) && seen.insert((t.source.clone(), t.target.clone())) {
            terms.push(t);
        }
    }
    let labels = vec![format!("Source: column {}", source + 1), format!("English: column {}", target + 1)];
    let map = ColumnMap { source, target, other: None, notes: None, details: None, chapters: None, category: None, gender: None, swap: None };
    Ok((terms, StoredColumns { map: Some(map), labels, layout: Some("flat".into()) }))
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

type Scope = Option<i64>;

fn scope_key(scope: Scope) -> i64 {
    scope.unwrap_or(0)
}

#[derive(Debug, Clone)]
struct Row {
    id: i64,
    novel_id: Option<i64>,
    category: String,
    source: String,
    aliases: Vec<String>,
    target: String,
    other_targets: Vec<String>,
    notes: String,
    details: String,
    chapters: String,
    gender: String,
    origin: String,
    swap: String,
}

impl Row {
    fn spellings(&self) -> Vec<&str> {
        std::iter::once(self.source.as_str())
            .chain(self.aliases.iter().map(String::as_str))
            .filter(|s| !s.is_empty())
            .collect()
    }
}

const ROW_COLS: &str =
    "id, novel_id, category, source, aliases, target, other_targets, notes, details, chapters, gender, origin, swap";

fn json_list(s: &str) -> Vec<String> {
    serde_json::from_str(s).unwrap_or_default()
}

fn to_json(list: &[String]) -> String {
    serde_json::to_string(list).unwrap_or_else(|_| "[]".into())
}

fn row_of(r: &rusqlite::Row) -> rusqlite::Result<Row> {
    Ok(Row {
        id: r.get(0)?,
        novel_id: r.get(1)?,
        category: r.get(2)?,
        source: r.get(3)?,
        aliases: json_list(&r.get::<_, String>(4)?),
        target: r.get(5)?,
        other_targets: json_list(&r.get::<_, String>(6)?),
        notes: r.get(7)?,
        details: r.get(8)?,
        chapters: r.get(9)?,
        gender: r.get(10)?,
        origin: r.get(11)?,
        swap: r.get(12)?,
    })
}

fn get_row(conn: &Connection, id: i64) -> AppResult<Row> {
    conn.query_row(&format!("SELECT {ROW_COLS} FROM glossary_terms WHERE id = ?1"), [id], row_of)
        .optional()?
        .ok_or_else(|| AppError::NotFound("That term".into()))
}

fn load_rows(conn: &Connection, scope: Scope) -> AppResult<Vec<Row>> {
    let mut stmt =
        conn.prepare(&format!("SELECT {ROW_COLS} FROM glossary_terms WHERE novel_id IS ?1 ORDER BY source, id"))?;
    Ok(stmt.query_map([scope], row_of)?.collect::<Result<Vec<_>, _>>()?)
}

fn stored_columns(conn: &Connection, scope: Scope) -> Option<StoredColumns> {
    let json: String = conn
        .query_row("SELECT columns FROM glossary_sources WHERE scope = ?1", [scope_key(scope)], |r| r.get(0))
        .optional()
        .ok()??;
    serde_json::from_str(&json).ok()
}

/// The setting `glossarySwap`: only a stored `false` (or "false") turns swapping off.
pub fn swap_enabled(conn: &Connection) -> bool {
    match crate::db::settings::get(conn, "glossarySwap") {
        Ok(Some(serde_json::Value::Bool(false))) => false,
        Ok(Some(serde_json::Value::String(s))) => s.trim() != "false",
        _ => true,
    }
}

fn swap_overrides(conn: &Connection, scope: Scope) -> AppResult<HashMap<String, String>> {
    let mut stmt = conn.prepare("SELECT source_norm, swap FROM glossary_swap WHERE scope = ?1")?;
    Ok(stmt.query_map([scope_key(scope)], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<HashMap<_, _>, _>>()?)
}

// ---------- analysis: checks, conflicts, swap rule ----------

struct Analysed {
    row: Row,
    norms: Vec<String>,
    conflicts: Vec<String>,
    common: bool,
    swap: String,
    swaps_now: bool,
}

fn analyse(rows: Vec<Row>, overrides: &HashMap<String, String>, enabled: bool) -> Vec<Analysed> {
    let norms: Vec<Vec<String>> = rows
        .iter()
        .map(|r| {
            let mut v: Vec<String> = Vec::new();
            for s in r.spellings() {
                let n = normalise(s);
                if !v.contains(&n) {
                    v.push(n);
                }
            }
            v
        })
        .collect();
    let mut by_form: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, ns) in norms.iter().enumerate() {
        if rows[i].target.is_empty() {
            continue;
        }
        for n in ns {
            by_form.entry(n.as_str()).or_default().push(i);
        }
    }
    let conflicts: Vec<Vec<String>> = (0..rows.len())
        .map(|i| {
            let mut out: Vec<String> = Vec::new();
            for n in &norms[i] {
                for &j in by_form.get(n.as_str()).into_iter().flatten() {
                    let other = &rows[j].target;
                    if j != i
                        && !rows[i].target.is_empty()
                        && other.to_lowercase() != rows[i].target.to_lowercase()
                        && !out.contains(other)
                    {
                        out.push(other.clone());
                    }
                }
            }
            out
        })
        .collect();
    rows.into_iter()
        .zip(norms)
        .zip(conflicts)
        .map(|((row, norms), conflicts)| {
            let common = norms.iter().any(|n| stop_set().contains(n));
            let swap = if row.origin == "sheet" {
                overrides.get(&normalise(&row.source)).cloned().unwrap_or_else(|| row.swap.clone())
            } else {
                row.swap.clone()
            };
            let matchable = !row.source.is_empty() && !row.target.is_empty();
            let auto = !row.category.eq_ignore_ascii_case("system message")
                && row.other_targets.is_empty()
                && row.spellings().iter().all(|s| s.chars().count() >= 2)
                && !common
                && conflicts.is_empty();
            let swaps_now = enabled
                && matchable
                && match swap.as_str() {
                    "on" => true,
                    "off" => false,
                    _ => auto,
                };
            Analysed { row, norms, conflicts, common, swap, swaps_now }
        })
        .collect()
}

fn analyse_scope(conn: &Connection, scope: Scope) -> AppResult<Vec<Analysed>> {
    Ok(analyse(load_rows(conn, scope)?, &swap_overrides(conn, scope)?, swap_enabled(conn)))
}

fn norm_set(list: &[Analysed]) -> HashSet<&str> {
    list.iter().flat_map(|a| a.norms.iter().map(String::as_str)).collect()
}

fn forms_of(row: &Row) -> Vec<String> {
    let mut forms: Vec<String> = Vec::new();
    for s in row.spellings() {
        for f in [s.to_string(), normalise(s)] {
            if !forms.contains(&f) {
                forms.push(f);
            }
        }
    }
    forms.sort_by(|a, b| b.chars().count().cmp(&a.chars().count()).then_with(|| a.cmp(b)));
    forms
}

fn view(a: &Analysed, overrides_global: bool, overridden: bool) -> GlossaryTerm {
    let r = &a.row;
    let mut checks: Vec<String> = a.conflicts.iter().map(|t| format!("Conflict: also listed as {t}")).collect();
    if r.source.is_empty() {
        checks.push("No Chinese".into());
    }
    if r.target.is_empty() {
        checks.push("No English".into());
    }
    if a.common {
        checks.push("Common word".into());
    }
    GlossaryTerm {
        id: r.id,
        scope: if r.novel_id.is_some() { "novel" } else { "global" }.into(),
        novel_id: r.novel_id,
        category: r.category.clone(),
        source: r.source.clone(),
        aliases: r.aliases.clone(),
        target: r.target.clone(),
        other_targets: r.other_targets.clone(),
        forms: forms_of(r),
        notes: r.notes.clone(),
        details: r.details.clone(),
        chapters: r.chapters.clone(),
        gender: r.gender.clone(),
        origin: r.origin.clone(),
        swap: a.swap.clone(),
        swaps_now: a.swaps_now && !overridden,
        checks,
        overrides_global,
        overridden,
    }
}

pub fn get_info(conn: &Connection, scope: Scope) -> AppResult<GlossaryInfo> {
    let (sheet_url, synced_at) = conn
        .query_row("SELECT sheet_url, synced_at FROM glossary_sources WHERE scope = ?1", [scope_key(scope)], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?))
        })
        .optional()?
        .unwrap_or_default();
    let stored = stored_columns(conn, scope);
    let own = analyse_scope(conn, scope)?;
    let (terms, global_terms) = if scope.is_some() {
        let global = analyse_scope(conn, None)?;
        let (gset, nset) = (norm_set(&global), norm_set(&own));
        let terms = own.iter().map(|a| view(a, a.norms.iter().any(|n| gset.contains(n.as_str())), false)).collect();
        let globals = global.iter().map(|a| view(a, false, a.norms.iter().any(|n| nset.contains(n.as_str())))).collect();
        (terms, globals)
    } else {
        (own.iter().map(|a| view(a, false, false)).collect(), Vec::new())
    };
    Ok(GlossaryInfo {
        novel_id: scope,
        sheet_url,
        synced_at,
        columns: stored.as_ref().map(|c| c.labels.clone()).unwrap_or_default(),
        layout: stored.and_then(|c| c.layout),
        terms,
        global_terms,
    })
}

fn term_view(conn: &Connection, id: i64) -> AppResult<GlossaryTerm> {
    let scope = get_row(conn, id)?.novel_id;
    get_info(conn, scope)?.terms.into_iter().find(|t| t.id == id).ok_or_else(|| AppError::NotFound("That term".into()))
}

fn set_sheet(conn: &Connection, scope: Scope, url: &str) -> AppResult<()> {
    let url = url.trim();
    if !url.is_empty() && parse_sheet_url(url).is_none() {
        return Err(AppError::Invalid(NOT_A_SHEET.into()));
    }
    // A new link means new columns and an unsynced state; old sheet terms stay until the next sync.
    conn.execute(
        "INSERT INTO glossary_sources (scope, sheet_url) VALUES (?1, ?2) \
         ON CONFLICT(scope) DO UPDATE SET sheet_url = ?2, synced_at = NULL, columns = '[]'",
        params![scope_key(scope), url],
    )?;
    Ok(())
}

const INSERT_TERM: &str = "INSERT INTO glossary_terms \
    (novel_id, category, source, aliases, target, other_targets, notes, details, chapters, gender, origin, swap) \
    VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)";

/// Replaces the scope's sheet terms with `terms`, keeps local terms (dropping any whose
/// source is now in the sheet), and records the sync time and detected columns.
pub fn apply_sync(conn: &mut Connection, scope: Scope, terms: &[ParsedTerm], cols: &StoredColumns) -> AppResult<()> {
    let tx = conn.transaction()?;
    tx.execute("DELETE FROM glossary_terms WHERE novel_id IS ?1 AND origin = 'sheet'", [scope])?;
    let mut sheet_forms: HashSet<String> = HashSet::new();
    for t in terms {
        tx.execute(
            INSERT_TERM,
            params![
                scope,
                t.category,
                t.source,
                to_json(&t.aliases),
                t.target,
                to_json(&t.other_targets),
                t.notes,
                t.details,
                t.chapters,
                t.gender,
                "sheet",
                t.swap
            ],
        )?;
        for s in std::iter::once(&t.source).chain(&t.aliases).filter(|s| !s.is_empty()) {
            sheet_forms.insert(normalise(s));
        }
    }
    let dupes: Vec<i64> = load_rows(&tx, scope)?
        .into_iter()
        .filter(|r| r.origin == "local" && !r.source.is_empty() && sheet_forms.contains(&normalise(&r.source)))
        .map(|r| r.id)
        .collect();
    for id in dupes {
        tx.execute("DELETE FROM glossary_terms WHERE id = ?1", [id])?;
    }
    let json = serde_json::to_string(cols).map_err(|e| AppError::Invalid(e.to_string()))?;
    tx.execute(
        "UPDATE glossary_sources SET synced_at = datetime('now'), columns = ?2 WHERE scope = ?1",
        params![scope_key(scope), json],
    )?;
    tx.commit()?;
    Ok(())
}

fn tsv_clean(s: &str) -> String {
    s.replace(['\t', '\r', '\n'], " ")
}

/// Local terms as tab-separated rows in the sheet's column order (the standard order for
/// sectioned or unknown layouts).
pub fn export_terms(conn: &Connection, scope: Scope) -> AppResult<String> {
    let map = stored_columns(conn, scope).and_then(|c| c.map).unwrap_or_else(ColumnMap::standard);
    let slots = [
        Some(map.source),
        Some(map.target),
        map.other,
        map.notes,
        map.details,
        map.chapters,
        map.category,
        map.gender,
        map.swap,
    ];
    let width = slots.iter().flatten().max().map_or(0, |m| m + 1);
    let lines: Vec<String> = load_rows(conn, scope)?
        .iter()
        .filter(|r| r.origin == "local")
        .map(|r| {
            let spellings = std::iter::once(r.source.clone()).chain(r.aliases.iter().cloned()).collect::<Vec<_>>().join(" / ");
            let (target, other) = if map.other.is_some() {
                (r.target.clone(), r.other_targets.join(" / "))
            } else {
                (std::iter::once(r.target.clone()).chain(r.other_targets.iter().cloned()).collect::<Vec<_>>().join(" / "), String::new())
            };
            let swap = match r.swap.as_str() {
                "on" => "Yes",
                "off" => "No",
                _ => "",
            };
            let values = [&spellings, &target, &other, &r.notes, &r.details, &r.chapters, &r.category, &r.gender, &swap.to_string()];
            let mut cells = vec![String::new(); width];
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

struct Clean {
    category: String,
    source: String,
    aliases: Vec<String>,
    target: String,
    other_targets: Vec<String>,
    notes: String,
    details: String,
    chapters: String,
    gender: String,
}

fn clean_new(term: &NewTerm) -> AppResult<Clean> {
    let mut spellings = split_spellings(&term.source).into_iter();
    let source = spellings.next().unwrap_or_default();
    let mut options = split_options(&term.target).into_iter();
    let target = options.next().unwrap_or_default();
    if source.is_empty() || target.is_empty() {
        return Err(AppError::Invalid("Enter both the original text and its English translation.".into()));
    }
    Ok(Clean {
        category: term.category.trim().to_string(),
        source,
        aliases: spellings.collect(),
        target,
        other_targets: options.collect(),
        notes: term.notes.trim().to_string(),
        details: term.details.trim().to_string(),
        chapters: term.chapters.trim().to_string(),
        gender: term.gender.trim().to_string(),
    })
}

pub fn add_term(conn: &Connection, scope: Scope, term: &NewTerm) -> AppResult<GlossaryTerm> {
    let t = clean_new(term)?;
    conn.execute(
        INSERT_TERM,
        params![
            scope,
            t.category,
            t.source,
            to_json(&t.aliases),
            t.target,
            to_json(&t.other_targets),
            t.notes,
            t.details,
            t.chapters,
            t.gender,
            "local",
            "auto"
        ],
    )?;
    term_view(conn, conn.last_insert_rowid())
}

fn require_local(conn: &Connection, id: i64) -> AppResult<Row> {
    let row = get_row(conn, id)?;
    if row.origin != "local" {
        return Err(AppError::Invalid(SHEET_TERM.into()));
    }
    Ok(row)
}

pub fn update_term(conn: &Connection, id: i64, term: &NewTerm) -> AppResult<GlossaryTerm> {
    require_local(conn, id)?;
    let t = clean_new(term)?;
    conn.execute(
        "UPDATE glossary_terms SET category = ?2, source = ?3, aliases = ?4, target = ?5, other_targets = ?6, \
         notes = ?7, details = ?8, chapters = ?9, gender = ?10, updated_at = datetime('now') WHERE id = ?1",
        params![
            id,
            t.category,
            t.source,
            to_json(&t.aliases),
            t.target,
            to_json(&t.other_targets),
            t.notes,
            t.details,
            t.chapters,
            t.gender
        ],
    )?;
    term_view(conn, id)
}

pub fn delete_term(conn: &Connection, id: i64) -> AppResult<()> {
    require_local(conn, id)?;
    conn.execute("DELETE FROM glossary_terms WHERE id = ?1", [id])?;
    Ok(())
}

pub fn set_swap(conn: &Connection, id: i64, swap: &str) -> AppResult<GlossaryTerm> {
    if !matches!(swap, "auto" | "on" | "off") {
        return Err(AppError::Invalid("Swap must be auto, on or off.".into()));
    }
    let row = get_row(conn, id)?;
    if row.origin == "local" {
        conn.execute("UPDATE glossary_terms SET swap = ?2 WHERE id = ?1", params![id, swap])?;
    } else {
        conn.execute(
            "INSERT INTO glossary_swap (scope, source_norm, swap) VALUES (?1, ?2, ?3) \
             ON CONFLICT(scope, source_norm) DO UPDATE SET swap = ?3",
            params![scope_key(row.novel_id), normalise(&row.source), swap],
        )?;
    }
    term_view(conn, id)
}

pub fn move_term(conn: &Connection, id: i64, scope: Scope) -> AppResult<GlossaryTerm> {
    require_local(conn, id)?;
    if let Some(n) = scope {
        let exists: bool = conn.query_row("SELECT EXISTS(SELECT 1 FROM novels WHERE id = ?1)", [n], |r| r.get(0))?;
        if !exists {
            return Err(AppError::NotFound("That novel".into()));
        }
    }
    conn.execute("UPDATE glossary_terms SET novel_id = ?2 WHERE id = ?1", params![id, scope])?;
    term_view(conn, id)
}

// ---------- matching and applying terms ----------

/// The compiled glossary of one novel: its terms plus the global terms it doesn't override.
#[derive(Debug, Default)]
pub struct Glossary {
    entries: Vec<GlossEntry>,
    /// Normalised spellings by first character, longest first.
    index: HashMap<char, Vec<(Vec<char>, usize)>>,
    /// The `glossarySwap` setting.
    swap_setting: bool,
}

impl Glossary {
    pub fn new(entries: Vec<GlossEntry>, swap_setting: bool) -> Self {
        let mut index: HashMap<char, Vec<(Vec<char>, usize)>> = HashMap::new();
        for (i, e) in entries.iter().enumerate() {
            if e.target.is_empty() {
                continue;
            }
            let mut seen: Vec<Vec<char>> = Vec::new();
            for s in std::iter::once(&e.source).chain(&e.aliases).filter(|s| !s.is_empty()) {
                let f: Vec<char> = s.chars().map(simp).collect();
                if !seen.contains(&f) {
                    index.entry(f[0]).or_default().push((f.clone(), i));
                    seen.push(f);
                }
            }
        }
        for list in index.values_mut() {
            list.sort_by(|a, b| b.0.len().cmp(&a.0.len()).then(a.1.cmp(&b.1)));
        }
        Glossary { entries, index, swap_setting }
    }

    pub fn empty() -> Self {
        Self::new(Vec::new(), true)
    }
}

/// The effective glossary of a novel: its terms, plus global terms that no novel term overrides.
pub fn load_glossary(conn: &Connection, novel_id: i64) -> AppResult<Glossary> {
    let own = analyse_scope(conn, Some(novel_id))?;
    let global = analyse_scope(conn, None)?;
    let nset: HashSet<String> = norm_set(&own).into_iter().map(String::from).collect();
    let entries = own
        .into_iter()
        .chain(global.into_iter().filter(|a| !a.norms.iter().any(|n| nset.contains(n))))
        .filter(|a| !a.row.source.is_empty() && !a.row.target.is_empty())
        .map(|a| GlossEntry {
            source: a.row.source,
            aliases: a.row.aliases,
            target: a.row.target,
            other_targets: a.row.other_targets,
            notes: a.row.notes,
            gender: a.row.gender,
            swap: a.swaps_now,
        })
        .collect();
    Ok(Glossary::new(entries, swap_enabled(conn)))
}

/// One match of a term in a paragraph, in character positions of the original text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hit {
    pub entry: usize,
    pub start: usize,
    pub end: usize,
}

/// The terms found in a paragraph.
pub struct Matched<'a> {
    chars: Vec<char>,
    hits: Vec<Hit>,
    glossary: Option<&'a Glossary>,
    /// Each matched term once, longest source first.
    pub terms: Vec<&'a GlossEntry>,
}

impl<'a> Matched<'a> {
    pub fn none() -> Self {
        Matched { chars: Vec::new(), hits: Vec::new(), glossary: None, terms: Vec::new() }
    }
}

fn longest_first(a: &GlossEntry, b: &GlossEntry) -> std::cmp::Ordering {
    b.source.chars().count().cmp(&a.source.chars().count()).then_with(|| a.source.cmp(&b.source))
}

/// One left-to-right scan on the Simplified form of `text`, longest spelling first at each
/// position; a match is never rescanned, so a short term inside a longer one isn't counted.
pub fn find<'a>(g: &'a Glossary, text: &str) -> Matched<'a> {
    let chars: Vec<char> = text.chars().collect();
    let norm: Vec<char> = chars.iter().map(|&c| simp(c)).collect();
    let mut hits = Vec::new();
    let mut i = 0;
    while i < norm.len() {
        let found = g
            .index
            .get(&norm[i])
            .and_then(|list| list.iter().find(|(f, _)| norm[i..].starts_with(f)));
        match found {
            Some((f, entry)) => {
                hits.push(Hit { entry: *entry, start: i, end: i + f.len() });
                i += f.len();
            }
            None => i += 1,
        }
    }
    let mut terms: Vec<&GlossEntry> = Vec::new();
    for h in &hits {
        let e = &g.entries[h.entry];
        if !terms.iter().any(|t| std::ptr::eq(*t, e)) {
            terms.push(e);
        }
    }
    terms.sort_by(|a, b| longest_first(a, b));
    Matched { chars, hits, glossary: Some(g), terms }
}

/// The paragraph with each swapped term's spelling replaced by its English; every other
/// character is the original one.
pub fn substitute(m: &Matched) -> String {
    let mut out = String::with_capacity(m.chars.len() * 3);
    let mut pos = 0;
    for h in &m.hits {
        let e = &m.glossary.expect("hits imply a glossary").entries[h.entry];
        if !e.swap {
            continue;
        }
        out.extend(&m.chars[pos..h.start]);
        out.push_str(&e.target);
        pos = h.end;
    }
    out.extend(&m.chars[pos..]);
    out
}

/// Stable hash (FNV-1a 64, hex) of everything about the matched terms that changes the
/// request: spellings, targets, notes, gender, whether each is swapped (non-AI engines),
/// and the global swap setting. Empty when there are no terms.
pub fn gloss_hash(m: &Matched, ai: bool) -> String {
    if m.terms.is_empty() {
        return String::new();
    }
    let setting = m.glossary.is_some_and(|g| g.swap_setting);
    let mut lines: Vec<String> = m
        .terms
        .iter()
        .map(|t| {
            format!(
                "{}\u{1}{}\u{1}{}\u{1}{}\u{1}{}\u{1}{}\u{1}{}\u{1}{}\n",
                t.source,
                t.aliases.join("\u{2}"),
                t.target,
                t.other_targets.join("\u{2}"),
                t.notes,
                t.gender,
                t.swap && !ai,
                setting
            )
        })
        .collect();
    lines.sort();
    let mut h: u64 = 0xcbf29ce484222325;
    for b in lines.concat().bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}")
}

/// Sources of the matched terms whose target and every other target are absent from `output`.
pub fn misses(output: &str, terms: &[&GlossEntry]) -> Vec<String> {
    if output.trim().is_empty() {
        return Vec::new();
    }
    let out = output.to_lowercase();
    terms
        .iter()
        .filter(|t| {
            !std::iter::once(&t.target).chain(&t.other_targets).any(|x| !x.is_empty() && out.contains(&x.to_lowercase()))
        })
        .map(|t| t.source.clone())
        .collect()
}

/// Targets of the terms swapped into the source that appear in `output`.
pub fn used(output: &str, m: &Matched) -> Vec<String> {
    let out = output.to_lowercase();
    let mut list: Vec<String> = Vec::new();
    for t in m.terms.iter().filter(|t| t.swap) {
        if out.contains(&t.target.to_lowercase()) && !list.contains(&t.target) {
            list.push(t.target.clone());
        }
    }
    list
}

/// The terms of a chunk's paragraphs, each once, longest first.
pub fn union(lists: &[&Vec<&GlossEntry>]) -> Vec<GlossEntry> {
    let mut all: Vec<GlossEntry> = Vec::new();
    for t in lists.iter().copied().flatten() {
        if !all.iter().any(|a| a.source == t.source && a.target == t.target) {
            all.push((*t).clone());
        }
    }
    all.sort_by(longest_first);
    all
}

// ---------- commands ----------

#[tauri::command]
pub async fn get_glossary(db: tauri::State<'_, Db>, novel_id: Option<i64>) -> Result<GlossaryInfo, AppError> {
    db.with(|c| get_info(c, novel_id))
}

#[tauri::command]
pub async fn set_glossary_sheet(
    db: tauri::State<'_, Db>,
    novel_id: Option<i64>,
    url: String,
) -> Result<GlossaryInfo, AppError> {
    db.with(|c| {
        set_sheet(c, novel_id, &url)?;
        get_info(c, novel_id)
    })
}

async fn sync(db: &Db, scope: Scope) -> AppResult<GlossaryInfo> {
    let url: String = db.with(|c| {
        Ok(c.query_row("SELECT sheet_url FROM glossary_sources WHERE scope = ?1", [scope_key(scope)], |r| r.get(0))
            .optional()?
            .unwrap_or_default())
    })?;
    let (id, gid) = parse_sheet_url(&url).ok_or_else(|| AppError::Invalid("Add the sheet's link first.".into()))?;
    let csv = fetch_csv(&id, &gid).await?;
    let (terms, cols) = parse_sheet(&csv)?;
    db.with(|c| {
        apply_sync(c, scope, &terms, &cols)?;
        get_info(c, scope)
    })
}

#[tauri::command]
pub async fn sync_glossary(db: tauri::State<'_, Db>, novel_id: Option<i64>) -> Result<GlossaryInfo, AppError> {
    sync(&db, novel_id).await
}

fn is_stale(conn: &Connection, scope: Scope) -> AppResult<bool> {
    Ok(conn
        .query_row(
            "SELECT sheet_url <> '' AND (synced_at IS NULL OR synced_at < datetime('now', '-15 minutes')) \
             FROM glossary_sources WHERE scope = ?1",
            [scope_key(scope)],
            |r| r.get::<_, bool>(0),
        )
        .optional()?
        .unwrap_or(false))
}

#[tauri::command]
pub async fn sync_glossary_if_stale(db: tauri::State<'_, Db>, novel_id: i64) -> Result<(), AppError> {
    for scope in [None, Some(novel_id)] {
        if db.with(|c| is_stale(c, scope)).unwrap_or(false) {
            let _ = sync(&db, scope).await;
        }
    }
    Ok(())
}

#[tauri::command]
pub async fn add_glossary_term(
    db: tauri::State<'_, Db>,
    novel_id: Option<i64>,
    term: NewTerm,
) -> Result<GlossaryTerm, AppError> {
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
pub async fn set_term_swap(db: tauri::State<'_, Db>, id: i64, swap: String) -> Result<GlossaryTerm, AppError> {
    db.with(|c| set_swap(c, id, &swap))
}

#[tauri::command]
pub async fn move_glossary_term(
    db: tauri::State<'_, Db>,
    id: i64,
    novel_id: Option<i64>,
) -> Result<GlossaryTerm, AppError> {
    db.with(|c| move_term(c, id, novel_id))
}

#[tauri::command]
pub async fn export_new_terms(db: tauri::State<'_, Db>, novel_id: Option<i64>) -> Result<String, AppError> {
    db.with(|c| export_terms(c, novel_id))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn csv(s: &str) -> Vec<Vec<String>> {
        parse_csv(s)
    }

    fn entry(s: &str, t: &str) -> GlossEntry {
        GlossEntry { source: s.into(), target: t.into(), swap: true, ..Default::default() }
    }

    fn glossary_of(entries: Vec<GlossEntry>) -> Glossary {
        Glossary::new(entries, true)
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
    fn splitting_spellings_and_options() {
        assert_eq!(split_spellings("甲 / 乙"), vec!["甲", "乙"]);
        assert_eq!(split_spellings("甲／乙、丙"), vec!["甲", "乙", "丙"]);
        assert_eq!(split_spellings("甲, later becomes 乙"), vec!["甲", "乙"]);
        assert_eq!(split_spellings("甲,Later Becomes 乙 / 甲"), vec!["甲", "乙"]);
        assert_eq!(split_spellings("  "), Vec::<String>::new());
        assert_eq!(split_options("Main / Other One / Other Two"), vec!["Main", "Other One", "Other Two"]);
        assert_eq!(split_options("Yin/Yang"), vec!["Yin/Yang"]);
    }

    #[test]
    fn standard_layout() {
        let text = "\u{feff}Category,Original Term,English,Other English,Notes,Details,Chapters,Gender,Swap,Check\n\
                    Location,天牢,Sky Prison,,,,35,,Yes,\n\
                    Concept,通讯符,Transmission Talisman,Talisman / Charm,Calls,Detail text,\"5, 6\",,No,\n\
                    Character,甲 / 乙,Jia,,,,,male,,";
        let (terms, cols) = parse_sheet(text).unwrap();
        assert_eq!(cols.layout.as_deref(), Some("standard"));
        let m = cols.map.as_ref().unwrap();
        assert_eq!((m.category, m.source, m.target, m.other, m.swap), (Some(0), 1, 2, Some(3), Some(8)));
        assert_eq!(terms.len(), 3);
        assert_eq!(terms[0].category, "Location");
        assert_eq!(terms[0].swap, "on");
        assert_eq!(terms[1].other_targets, vec!["Talisman", "Charm"]);
        assert_eq!((terms[1].details.as_str(), terms[1].chapters.as_str(), terms[1].swap.as_str()), ("Detail text", "5, 6", "off"));
        assert_eq!((terms[2].source.as_str(), terms[2].aliases.clone(), terms[2].swap.as_str()), ("甲", vec!["乙".to_string()], "auto"));
        assert_eq!(terms[2].gender, "male");
    }

    #[test]
    fn flat_layout_with_unnamed_details_column() {
        let text = "Category,Original Term,English Translation,Notes,\n\
                    Character,李甲,Li Jia,The hero,\"Li Jia ran. Li Jia hid.\"\n\
                    Concept,系统,System,The entity,";
        let (terms, cols) = parse_sheet(text).unwrap();
        assert_eq!(cols.layout.as_deref(), Some("flat"));
        assert_eq!(terms.len(), 2);
        assert_eq!(terms[0].details, "Li Jia ran. Li Jia hid.");
        assert_eq!(terms[0].notes, "The hero");
        assert_eq!(cols.map.unwrap().details, Some(4));
    }

    #[test]
    fn sectioned_layout() {
        let text = "Characters,Items,Terms,\n\
                    Places,Monsters,,\n\
                    Characters,Chapters,Characteristics,Chinese Name\n\
                    Ling A,1,Original Female lead,甲甲\n\
                    Prince / Duke,\"2, 3\",,乙乙 / 丙丙\n\
                    Tao,\"36, 44\",,\"陶荧, later becomes 黑影\"\n\
                    Only English,5,,\n\
                    ,,,\n\
                    Places,Chapters,Characteristics,Chinese Name\n\
                    Sky Prison,35,,天牢\n\
                    Item,Chapters,Characteristics,Chinese Name\n\
                    Incense,32,,安神香\n\
                    System Messages,Chapters,Message,Chinese Name\n\
                    Mission Reminder,6,\"Mission 1 done.\",任务一完成\n\
                    Monsters,Chapters,Characteristics,Chinese Name\n\
                    Siren,59,,缠女";
        let (terms, cols) = parse_sheet(text).unwrap();
        assert_eq!(cols.layout.as_deref(), Some("sectioned"));
        assert!(cols.map.is_none());
        let by = |t: &str| terms.iter().find(|x| x.target == t).unwrap();
        assert_eq!(by("Ling A").category, "Character");
        assert_eq!(by("Ling A").notes, "Original Female lead");
        assert_eq!(by("Ling A").chapters, "1");
        let p = by("Prince");
        assert_eq!((p.source.as_str(), p.aliases.clone(), p.other_targets.clone()), ("乙乙", vec!["丙丙".to_string()], vec!["Duke".to_string()]));
        assert_eq!(by("Tao").aliases, vec!["黑影"]);
        let only = by("Only English");
        assert_eq!((only.source.as_str(), only.category.as_str()), ("", "Character"));
        assert_eq!(by("Sky Prison").category, "Location");
        assert_eq!(by("Incense").category, "Object");
        let msg = by("Mission 1 done.");
        assert_eq!((msg.category.as_str(), msg.notes.as_str(), msg.source.as_str()), ("System Message", "Mission Reminder", "任务一完成"));
        assert_eq!(by("Siren").category, "Monster");
        // The table-of-contents rows before the first header and the empty row are ignored.
        assert_eq!(terms.len(), 8);
    }

    #[test]
    fn data_rows_are_not_mistaken_for_headers() {
        let text = "Characters,Chapters,Characteristics,Chinese Name\nAA,1,Original villain,甲甲\nBB,2,,乙乙";
        let (terms, _) = parse_sheet(text).unwrap();
        assert_eq!(terms.len(), 2);
    }

    #[test]
    fn header_detection_other_names() {
        let (terms, cols) = parse_sheet(" 原文 ,译名,备注\n林凡,Lin Fan,x").unwrap();
        assert_eq!((terms[0].source.as_str(), terms[0].notes.as_str()), ("林凡", "x"));
        assert_eq!(cols.labels[2], "Notes: 备注");
        let (terms, _) = parse_sheet("RAW,Translation\n林凡,Lin Fan").unwrap();
        assert_eq!(terms.len(), 1);
        let (terms, cols) = parse_sheet("\u{feff}Chinese Name,Pinyin,English Name,Notes\n林凡,lin fan,Lin Fan,hi").unwrap();
        assert_eq!((terms[0].target.as_str(), terms[0].notes.as_str()), ("Lin Fan", "hi"));
        assert_eq!(cols.labels[0], "Source: Chinese Name");
    }

    #[test]
    fn headerless_cjk_fallback() {
        let (terms, cols) = parse_sheet("1,林凡,,Lin Fan\n2,魔教,,Demon Sect\n").unwrap();
        assert_eq!(terms.len(), 2);
        assert_eq!(terms[0].target, "Lin Fan");
        let m = cols.map.unwrap();
        assert_eq!((m.source, m.target), (1, 3));
        assert!(parse_sheet("hello,world").is_err());
        assert!(parse_sheet("foo,bar\n1,2").is_err());
    }

    #[test]
    fn rows_keep_one_sided_and_drop_exact_duplicates() {
        let (terms, _) = parse_sheet("中文,English\n林凡,Lin Fan\n,Nobody\n魔教,\n林凡,Lin Fan\n林凡,Other\n").unwrap();
        let view: Vec<(&str, &str)> = terms.iter().map(|t| (t.source.as_str(), t.target.as_str())).collect();
        assert_eq!(view, vec![("林凡", "Lin Fan"), ("", "Nobody"), ("魔教", ""), ("林凡", "Other")]);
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
    fn traditional_and_simplified_match_each_other() {
        // Sheet has Traditional 慕瑤, the raw text has Simplified 慕瑶.
        let g = glossary_of(vec![entry("慕瑤", "Mu Yao")]);
        let m = find(&g, "「慕瑶」说话");
        assert_eq!(m.terms.len(), 1);
        assert_eq!(substitute(&m), "「Mu Yao」说话");
        // And the other way round: Simplified in the sheet, Traditional in the raw.
        let g = glossary_of(vec![entry("慕瑶", "Mu Yao")]);
        assert_eq!(substitute(&find(&g, "說：慕瑤來了")), "說：Mu Yao來了");
        assert_eq!(normalise("慕瑤"), "慕瑶");
    }

    #[test]
    fn longest_first_no_rematch_and_aliases() {
        let g = glossary_of(vec![entry("林凡", "Lin Fan"), entry("林", "Lin"), entry("Lin", "XX")]);
        assert_eq!(substitute(&find(&g, "林凡说,林来了")), "Lin Fan说,Lin来了");
        // A replacement is never re-matched: "林" becomes "Lin", which is not turned into "XX".
        assert_eq!(substitute(&find(&g, "林 Lin")), "Lin XX");
        assert_eq!(substitute(&find(&g, "没有")), "没有");
        // 青云 inside 青云宗 isn't counted as a separate term.
        let g = glossary_of(vec![entry("青云", "Qingyun"), entry("青云宗", "Qingyun Sect")]);
        let m = find(&g, "青云宗的人");
        assert_eq!(m.terms.iter().map(|t| t.source.as_str()).collect::<Vec<_>>(), vec!["青云宗"]);
        let both = find(&g, "青云宗和青云");
        assert_eq!(both.terms.iter().map(|t| t.source.as_str()).collect::<Vec<_>>(), vec!["青云宗", "青云"]);
        // An alias matches too.
        let mut e = entry("陶荧", "Tao Ying");
        e.aliases = vec!["黑影".into()];
        let g = glossary_of(vec![e]);
        assert_eq!(substitute(&find(&g, "黑影来了")), "Tao Ying来了");
    }

    #[test]
    fn swap_flag_decides_substitution() {
        let mut off = entry("魔教", "Demon Sect");
        off.swap = false;
        let g = glossary_of(vec![entry("林凡", "Lin Fan"), off]);
        let m = find(&g, "林凡与魔教");
        assert_eq!(m.terms.len(), 2);
        assert_eq!(substitute(&m), "Lin Fan与魔教");
    }

    #[test]
    fn hash_misses_and_used() {
        let mut lin = entry("林凡", "Lin Fan");
        lin.other_targets = vec!["Fan Lin".into()];
        let g = glossary_of(vec![lin, entry("魔教", "Demon Sect")]);
        let m = find(&g, "林凡说");
        assert_eq!(gloss_hash(&find(&g, "没有"), false), "");
        let h = gloss_hash(&m, false);
        assert_eq!(h.len(), 16);
        assert_ne!(gloss_hash(&m, true), h, "swap state is part of the hash");
        assert!(misses("lin fan said", &m.terms).is_empty());
        assert!(misses("Fan Lin said", &m.terms).is_empty(), "other targets count");
        assert_eq!(misses("Lin Fen said", &m.terms), vec!["林凡"]);
        assert!(misses("", &m.terms).is_empty());
        assert_eq!(used("Lin Fan said", &m), vec!["Lin Fan"]);
        assert!(used("Fan Lin said", &m).is_empty(), "only the swapped target counts as used");
        // Every part of a term changes the hash.
        let variants: Vec<GlossEntry> = {
            let base = {
                let mut e = entry("林凡", "Lin Fan");
                e.other_targets = vec!["Fan Lin".into()];
                e
            };
            let mut v = Vec::new();
            for f in 0..5 {
                let mut e = base.clone();
                match f {
                    0 => e.target = "Lin Fen".into(),
                    1 => e.other_targets = vec![],
                    2 => e.notes = "n".into(),
                    3 => e.gender = "male".into(),
                    _ => e.swap = false,
                }
                v.push(e);
            }
            v
        };
        for e in variants {
            let g2 = glossary_of(vec![e]);
            assert_ne!(gloss_hash(&find(&g2, "林凡说"), false), h);
        }
        let off = Glossary::new(vec![entry("林凡", "Lin Fan")], false);
        let on = Glossary::new(vec![entry("林凡", "Lin Fan")], true);
        assert_ne!(gloss_hash(&find(&off, "林凡"), false), gloss_hash(&find(&on, "林凡"), false));
    }

    fn db_with_novels() -> Connection {
        let mut c = Connection::open_in_memory().unwrap();
        crate::db::migrations::run_migrations(&mut c).unwrap();
        c.execute("INSERT INTO novels (id, title_src, source_lang) VALUES (1, 'n', 'zh'), (2, 'm', 'zh')", []).unwrap();
        c
    }

    fn pt(s: &str, t: &str) -> ParsedTerm {
        ParsedTerm { source: s.into(), target: t.into(), swap: "auto".into(), ..Default::default() }
    }

    fn nt(s: &str, t: &str) -> NewTerm {
        NewTerm { source: s.into(), target: t.into(), ..Default::default() }
    }

    fn cols() -> StoredColumns {
        StoredColumns { map: Some(ColumnMap::standard()), labels: vec!["Source: 中文".into()], layout: Some("standard".into()) }
    }

    const URL: &str = "https://docs.google.com/spreadsheets/d/abc/edit";

    #[test]
    fn sync_replaces_sheet_keeps_local_drops_duplicates() {
        let mut c = db_with_novels();
        set_sheet(&c, Some(1), URL).unwrap();
        apply_sync(&mut c, Some(1), &[pt("林凡", "Lin Fan"), pt("魔教", "Demon Sect")], &cols()).unwrap();
        add_term(&c, Some(1), &nt("天道", "Heaven")).unwrap();
        add_term(&c, Some(1), &nt("劍", "Sword")).unwrap();
        // Next sync: 魔教 gone, 剑 (Simplified) now in the sheet so the local 劍 is dropped, 林凡 changed.
        apply_sync(&mut c, Some(1), &[pt("林凡", "Lin Fan II"), pt("剑", "Blade")], &cols()).unwrap();
        let info = get_info(&c, Some(1)).unwrap();
        let view: Vec<(&str, &str, &str)> =
            info.terms.iter().map(|t| (t.source.as_str(), t.target.as_str(), t.origin.as_str())).collect();
        assert_eq!(view.len(), 3);
        assert!(view.contains(&("林凡", "Lin Fan II", "sheet")));
        assert!(view.contains(&("剑", "Blade", "sheet")));
        assert!(view.contains(&("天道", "Heaven", "local")));
        assert!(info.synced_at.is_some());
        assert_eq!(info.columns, vec!["Source: 中文"]);
        assert_eq!(info.layout.as_deref(), Some("standard"));
        assert!(info.global_terms.is_empty());
    }

    #[test]
    fn local_term_rules() {
        let mut c = db_with_novels();
        assert!(add_term(&c, Some(1), &nt(" ", "x")).is_err());
        assert!(add_term(&c, Some(1), &nt("x", "")).is_err());
        let t = add_term(&c, Some(1), &nt(" 剑 / 劍 ", " Sword / Blade ")).unwrap();
        assert_eq!((t.source.as_str(), t.target.as_str(), t.origin.as_str(), t.scope.as_str()), ("剑", "Sword", "local", "novel"));
        assert_eq!((t.aliases.clone(), t.other_targets.clone()), (vec!["劍".to_string()], vec!["Blade".to_string()]));
        let u = update_term(&c, t.id, &nt("剑", "Blade")).unwrap();
        assert_eq!((u.target.as_str(), u.other_targets.len()), ("Blade", 0));
        set_sheet(&c, Some(1), URL).unwrap();
        apply_sync(&mut c, Some(1), &[pt("魔教", "Demon Sect")], &cols()).unwrap();
        let sheet_id = get_info(&c, Some(1)).unwrap().terms.iter().find(|t| t.origin == "sheet").unwrap().id;
        assert!(update_term(&c, sheet_id, &nt("a", "b")).unwrap_err().to_string().contains("Google Sheet"));
        assert!(delete_term(&c, sheet_id).is_err());
        assert!(move_term(&c, sheet_id, None).is_err());
        delete_term(&c, t.id).unwrap();
        assert!(delete_term(&c, t.id).is_err());
    }

    #[test]
    fn sheet_link_validation_and_scopes() {
        let c = db_with_novels();
        assert_eq!(set_sheet(&c, Some(1), "https://example.com").unwrap_err().to_string(), "That isn't a Google Sheets link.");
        set_sheet(&c, Some(1), "https://docs.google.com/spreadsheets/d/abc/edit#gid=5").unwrap();
        set_sheet(&c, None, "https://docs.google.com/spreadsheets/d/glob/edit").unwrap();
        assert!(is_stale(&c, Some(1)).unwrap());
        assert!(is_stale(&c, None).unwrap());
        assert!(!is_stale(&c, Some(2)).unwrap());
        set_sheet(&c, Some(1), "").unwrap();
        assert!(!is_stale(&c, Some(1)).unwrap());
        assert!(is_stale(&c, None).unwrap());
        assert_eq!(get_info(&c, Some(1)).unwrap().sheet_url, "");
        assert!(get_info(&c, None).unwrap().sheet_url.contains("glob"));
        // Deleting a novel removes its sheet link and swap overrides.
        set_sheet(&c, Some(2), URL).unwrap();
        c.execute("INSERT INTO glossary_swap (scope, source_norm, swap) VALUES (2, 'x', 'on')", []).unwrap();
        c.execute("DELETE FROM novels WHERE id = 2", []).unwrap();
        let left: i64 = c.query_row("SELECT COUNT(*) FROM glossary_sources WHERE scope = 2", [], |r| r.get(0)).unwrap();
        let swaps: i64 = c.query_row("SELECT COUNT(*) FROM glossary_swap WHERE scope = 2", [], |r| r.get(0)).unwrap();
        assert_eq!((left, swaps), (0, 0));
    }

    #[test]
    fn global_and_novel_precedence() {
        let c = db_with_novels();
        add_term(&c, None, &nt("轻功", "Qinggong")).unwrap();
        add_term(&c, None, &nt("系统", "System")).unwrap();
        let novel = add_term(&c, Some(1), &nt("輕功", "Light Skill")).unwrap();
        assert!(novel.overrides_global);
        let info = get_info(&c, Some(1)).unwrap();
        assert_eq!(info.terms.len(), 1);
        assert_eq!(info.global_terms.len(), 2);
        let g = |s: &str| info.global_terms.iter().find(|t| t.source == s).unwrap();
        assert!(g("轻功").overridden && !g("轻功").swaps_now);
        assert!(!g("系统").overridden);
        // The override isn't a conflict.
        assert!(info.terms[0].checks.is_empty());
        // A novel without its own term sees the global one.
        let other = get_info(&c, Some(2)).unwrap();
        assert_eq!(other.global_terms.iter().filter(|t| t.overridden).count(), 0);
        // Effective glossary: the novel's wording wins.
        let eff = load_glossary(&c, 1).unwrap();
        assert_eq!(substitute(&find(&eff, "他用轻功,看见系统")), "他用Light Skill,看见System");
        let eff2 = load_glossary(&c, 2).unwrap();
        assert_eq!(substitute(&find(&eff2, "他用轻功")), "他用Qinggong");
    }

    #[test]
    fn conflicts_disable_auto_swap_but_not_on() {
        let c = db_with_novels();
        let a = add_term(&c, None, &nt("慕瑤", "Mu Yao")).unwrap();
        let b = add_term(&c, None, &nt("慕瑶", "Mu Yaoyao")).unwrap();
        let info = get_info(&c, None).unwrap();
        for t in &info.terms {
            assert!(t.checks.iter().any(|x| x.starts_with("Conflict: also listed as")), "{:?}", t.checks);
            assert!(!t.swaps_now);
        }
        assert_eq!(info.terms.iter().find(|t| t.id == a.id).unwrap().checks[0], "Conflict: also listed as Mu Yaoyao");
        // Case differences aren't conflicts.
        add_term(&c, None, &nt("魔教", "Demon Sect")).unwrap();
        add_term(&c, None, &nt("魔教", "demon sect")).unwrap();
        let again = get_info(&c, None).unwrap();
        assert!(again.terms.iter().filter(|t| t.source == "魔教").all(|t| t.checks.is_empty() && t.swaps_now));
        // "On" swaps even a conflicting term.
        let on = set_swap(&c, b.id, "on").unwrap();
        assert!(on.swaps_now);
    }

    #[test]
    fn auto_swap_rule() {
        let c = db_with_novels();
        let add = |s: &str, t: &str, cat: &str| {
            let mut n = nt(s, t);
            n.category = cat.into();
            add_term(&c, None, &n).unwrap()
        };
        assert!(add("魔教", "Demon Sect", "").swaps_now);
        assert!(!add("剑", "Sword", "").swaps_now, "single character");
        assert!(!add("任务完成", "Mission complete", "System Message").swaps_now);
        let multi = add("天牢", "Sky Prison / Heaven Jail", "");
        assert!(!multi.swaps_now, "other options");
        let common = add("夫人", "Madam", "");
        assert!(!common.swaps_now);
        assert_eq!(common.checks, vec!["Common word"]);
        // Each spelling needs two characters.
        let mut n = nt("林凡 / 凡", "Lin Fan");
        n.category = "Character".into();
        assert!(!add_term(&c, None, &n).unwrap().swaps_now);
        // Explicit choices.
        assert!(set_swap(&c, common.id, "on").unwrap().swaps_now);
        assert!(!set_swap(&c, add("魔王", "Demon King", "").id, "off").unwrap().swaps_now);
        assert!(set_swap(&c, multi.id, "bogus").is_err());
        // The global setting.
        crate::db::settings::set(&c, "glossarySwap", &serde_json::json!(false)).unwrap();
        assert!(get_info(&c, None).unwrap().terms.iter().all(|t| !t.swaps_now));
        crate::db::settings::set(&c, "glossarySwap", &serde_json::json!("false")).unwrap();
        assert!(!swap_enabled(&c));
        crate::db::settings::set(&c, "glossarySwap", &serde_json::json!(true)).unwrap();
        assert!(swap_enabled(&c));
    }

    #[test]
    fn glossary_swap_off_keeps_terms_for_the_prompt() {
        let c = db_with_novels();
        add_term(&c, Some(1), &nt("林凡", "Lin Fan")).unwrap();
        crate::db::settings::set(&c, "glossarySwap", &serde_json::json!(false)).unwrap();
        let g = load_glossary(&c, 1).unwrap();
        let m = find(&g, "林凡说");
        assert_eq!(m.terms.len(), 1);
        assert_eq!(substitute(&m), "林凡说");
    }

    #[test]
    fn one_sided_rows_never_match_and_are_flagged() {
        let mut c = db_with_novels();
        apply_sync(&mut c, Some(1), &[pt("", "Nobody"), pt("魔教", ""), pt("林凡", "Lin Fan")], &cols()).unwrap();
        let info = get_info(&c, Some(1)).unwrap();
        let by = |s: &str| info.terms.iter().find(|t| t.source == s && (!s.is_empty() || t.target == "Nobody")).unwrap();
        assert_eq!(by("").checks, vec!["No Chinese"]);
        assert_eq!(by("魔教").checks, vec!["No English"]);
        assert!(!by("").swaps_now && !by("魔教").swaps_now);
        let g = load_glossary(&c, 1).unwrap();
        assert_eq!(find(&g, "魔教林凡").terms.len(), 1);
    }

    #[test]
    fn swap_override_survives_resync() {
        let mut c = db_with_novels();
        set_sheet(&c, Some(1), URL).unwrap();
        apply_sync(&mut c, Some(1), &[pt("剑", "Sword")], &cols()).unwrap();
        let id = get_info(&c, Some(1)).unwrap().terms[0].id;
        assert!(!get_info(&c, Some(1)).unwrap().terms[0].swaps_now);
        let t = set_swap(&c, id, "on").unwrap();
        assert_eq!((t.swap.as_str(), t.swaps_now), ("on", true));
        // The sheet replaces its terms (new ids); the override is keyed by the source.
        apply_sync(&mut c, Some(1), &[pt("劍", "Sword")], &cols()).unwrap();
        let t = &get_info(&c, Some(1)).unwrap().terms[0];
        assert_eq!((t.swap.as_str(), t.swaps_now), ("on", true));
        // A sheet's own Yes/No is the default; the override still beats it.
        let mut p = pt("劍", "Sword");
        p.swap = "off".into();
        apply_sync(&mut c, Some(1), &[p], &cols()).unwrap();
        assert_eq!(get_info(&c, Some(1)).unwrap().terms[0].swap, "on");
    }

    #[test]
    fn move_between_global_and_novel() {
        let c = db_with_novels();
        let t = add_term(&c, Some(1), &nt("魔教", "Demon Sect")).unwrap();
        let g = move_term(&c, t.id, None).unwrap();
        assert_eq!((g.scope.as_str(), g.novel_id), ("global", None));
        assert!(get_info(&c, Some(1)).unwrap().terms.is_empty());
        assert_eq!(get_info(&c, Some(1)).unwrap().global_terms.len(), 1);
        let n = move_term(&c, t.id, Some(2)).unwrap();
        assert_eq!((n.scope.as_str(), n.novel_id), ("novel", Some(2)));
        assert!(move_term(&c, t.id, Some(99)).is_err());
    }

    #[test]
    fn forms_include_simplified_longest_first() {
        let c = db_with_novels();
        let mut n = nt("慕瑤 / 瑤", "Mu Yao");
        n.category = "Character".into();
        let t = add_term(&c, None, &n).unwrap();
        assert_eq!(t.forms, vec!["慕瑤", "慕瑶", "瑤", "瑶"]);
    }

    #[test]
    fn export_follows_sheet_column_order() {
        let mut c = db_with_novels();
        let mut n = nt("林凡 / 凡凡", "Lin Fan / Fan");
        n.notes = "hero".into();
        n.gender = "male".into();
        n.category = "Character".into();
        add_term(&c, Some(1), &n).unwrap();
        // Never synced: Category, Original Term, English, Other English, Notes, Details, Chapters, Gender, Swap.
        assert_eq!(
            export_terms(&c, Some(1)).unwrap(),
            "Character\t林凡 / 凡凡\tLin Fan\tFan\thero\t\t\tmale\t"
        );
        set_sheet(&c, Some(1), URL).unwrap();
        let flat = StoredColumns {
            map: Some(ColumnMap { source: 1, target: 3, other: None, notes: Some(0), details: None, chapters: None, category: None, gender: None, swap: None }),
            labels: vec![],
            layout: Some("flat".into()),
        };
        apply_sync(&mut c, Some(1), &[], &flat).unwrap();
        assert_eq!(export_terms(&c, Some(1)).unwrap(), "hero\t林凡 / 凡凡\t\tLin Fan / Fan");
        // A sectioned sheet has no map: back to the standard order.
        let sectioned = StoredColumns { map: None, labels: vec![], layout: Some("sectioned".into()) };
        apply_sync(&mut c, Some(1), &[], &sectioned).unwrap();
        assert!(export_terms(&c, Some(1)).unwrap().starts_with("Character\t林凡 / 凡凡"));
        // Only the scope's own local terms are exported.
        assert_eq!(export_terms(&c, None).unwrap(), "");
    }

    #[test]
    fn old_stored_columns_still_read() {
        let json = r#"{"map":{"source":0,"target":1,"notes":2,"category":null,"gender":null},"labels":["Source: x"]}"#;
        let c: StoredColumns = serde_json::from_str(json).unwrap();
        assert_eq!(c.map.unwrap().other, None);
        assert_eq!(c.layout, None);
    }
}
