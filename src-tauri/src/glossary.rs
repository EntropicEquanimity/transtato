//! Glossaries: one global glossary plus one per novel, stored only in the local database.
//! Terms come in by hand or through import (CSV/TSV from a file or pasted from a spreadsheet),
//! merged without losing data, and go out as CSV. This module also works out the checks and
//! swap rules, and gives `translate.rs` the matching helpers.

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::db::Db;
use crate::engines::GlossEntry;
use crate::error::{AppError, AppResult};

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

/// RFC 4180 with any one-character separator: quoted fields, `""` escapes, CRLF or LF, newlines inside quotes.
/// A tab for pasted spreadsheet cells, a comma for a CSV file.
pub fn parse_delimited(text: &str, sep: char) -> Vec<Vec<String>> {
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
            c if c == sep => row.push(std::mem::take(&mut field)),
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

/// What reading an import found.
#[derive(Debug, Clone, PartialEq)]
pub struct Parsed {
    pub terms: Vec<ParsedTerm>,
    /// "standard", "flat", "sectioned" or "columns" (no header: columns guessed from the text).
    pub layout: &'static str,
    /// Rows that had data but neither an original nor an English.
    pub skipped: usize,
}

/// Tab-separated when the first non-empty line has tabs and at least as many as commas outside
/// quotes (cells copied from a spreadsheet); otherwise comma-separated.
fn delimiter_of(text: &str) -> char {
    let line = text.trim_start_matches('\u{feff}').lines().find(|l| !l.trim().is_empty()).unwrap_or("");
    let (mut tabs, mut commas, mut quoted) = (0, 0, false);
    for c in line.chars() {
        match c {
            '"' => quoted = !quoted,
            '\t' if !quoted => tabs += 1,
            ',' if !quoted => commas += 1,
            _ => {}
        }
    }
    if tabs > 0 && tabs >= commas { '\t' } else { ',' }
}

/// CSV or TSV text -> terms. Handles the standard, flat and sectioned layouts, and a
/// headerless table (the first CJK column is the source, the next filled one English).
pub fn parse_import(text: &str) -> AppResult<Parsed> {
    let rows = parse_delimited(text, delimiter_of(text));
    let mut current: Option<Header> = None;
    let mut first_seen = false;
    let mut standard_like = false;
    let mut sectioned = false;
    let mut terms: Vec<ParsedTerm> = Vec::new();
    let mut skipped = 0;
    let mut take = |row: &[String], h: &Header, terms: &mut Vec<ParsedTerm>| {
        let t = term_from_row(row, h);
        if !t.source.is_empty() || !t.target.is_empty() {
            terms.push(t);
        } else if row.iter().any(|c| !c.trim().is_empty()) {
            skipped += 1;
        }
    };
    for row in &rows {
        // After a normal header row, nothing else is a header (a data row such as
        // "Original Male Lead … No Chinese" can look like one). Sectioned sheets repeat
        // their header with the original in the same column.
        let header = match &current {
            None => read_header(row),
            Some(c) if c.section.is_some() => read_header(row).filter(|h| h.section.is_some() && h.source == c.source),
            Some(_) => None,
        };
        if let Some(mut h) = header {
            sectioned |= h.section.is_some();
            if !first_seen {
                first_seen = true;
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
            }
            current = Some(h);
            continue;
        }
        if let Some(h) = &current {
            take(row, h, &mut terms);
        }
    }
    if first_seen {
        let layout = if sectioned {
            "sectioned"
        } else if standard_like {
            "standard"
        } else {
            "flat"
        };
        return Ok(Parsed { terms, layout, skipped });
    }
    // No header: first column with CJK text is the source, the next one with text is English.
    let sample = &rows[..rows.len().min(20)];
    let not_found = || {
        AppError::Invalid(
            "Transtato couldn't find the original and English columns. Give them headers like \"中文\" and \"English\".".into(),
        )
    };
    let width = sample.iter().map(|r| r.len()).max().ok_or_else(not_found)?;
    let source = (0..width).find(|&c| sample.iter().any(|r| cell(r, c).chars().any(is_cjk))).ok_or_else(not_found)?;
    let target =
        (source + 1..width).find(|&c| sample.iter().any(|r| !cell(r, c).is_empty())).ok_or_else(not_found)?;
    let h = Header { source, english: target, ..Default::default() };
    for row in &rows {
        take(row, &h, &mut terms);
    }
    Ok(Parsed { terms, layout: "columns", skipped })
}

// ---------- storage ----------

type Scope = Option<i64>;

#[derive(Debug, Clone, PartialEq)]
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
    "id, novel_id, category, source, aliases, target, other_targets, notes, details, chapters, gender, swap";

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
        swap: r.get(11)?,
    })
}

fn get_row(conn: &Connection, id: i64) -> AppResult<Row> {
    conn.query_row(&format!("SELECT {ROW_COLS} FROM glossary_terms WHERE id = ?1"), [id], row_of)
        .optional()?
        .ok_or_else(|| AppError::NotFound("That term".into()))
}

fn load_rows(conn: &Connection, scope: Scope) -> AppResult<Vec<Row>> {
    let mut stmt =
        conn.prepare(&format!("SELECT {ROW_COLS} FROM glossary_terms WHERE novel_id IS ?1 ORDER BY source = '', source, target, id"))?;
    Ok(stmt.query_map([scope], row_of)?.collect::<Result<Vec<_>, _>>()?)
}

/// The setting `glossarySwap`: only a stored `false` (or "false") turns swapping off.
pub fn swap_enabled(conn: &Connection) -> bool {
    match crate::db::settings::get(conn, "glossarySwap") {
        Ok(Some(serde_json::Value::Bool(false))) => false,
        Ok(Some(serde_json::Value::String(s))) => s.trim() != "false",
        _ => true,
    }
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

fn analyse(rows: Vec<Row>, enabled: bool) -> Vec<Analysed> {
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
            let swap = row.swap.clone();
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
    Ok(analyse(load_rows(conn, scope)?, swap_enabled(conn)))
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
        swap: a.swap.clone(),
        swaps_now: a.swaps_now && !overridden,
        checks,
        overrides_global,
        overridden,
    }
}

pub fn get_info(conn: &Connection, scope: Scope) -> AppResult<GlossaryInfo> {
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
        terms,
        global_terms,
    })
}

fn term_view(conn: &Connection, id: i64) -> AppResult<GlossaryTerm> {
    let scope = get_row(conn, id)?.novel_id;
    get_info(conn, scope)?.terms.into_iter().find(|t| t.id == id).ok_or_else(|| AppError::NotFound("That term".into()))
}

const INSERT_TERM: &str = "INSERT INTO glossary_terms \
    (novel_id, category, source, aliases, target, other_targets, notes, details, chapters, gender, origin, swap) \
    VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 'local', ?11)";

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
            "auto"
        ],
    )?;
    term_view(conn, conn.last_insert_rowid())
}

pub fn update_term(conn: &Connection, id: i64, term: &NewTerm) -> AppResult<GlossaryTerm> {
    get_row(conn, id)?;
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
    get_row(conn, id)?;
    conn.execute("DELETE FROM glossary_terms WHERE id = ?1", [id])?;
    Ok(())
}

pub fn set_swap(conn: &Connection, id: i64, swap: &str) -> AppResult<GlossaryTerm> {
    if !matches!(swap, "auto" | "on" | "off") {
        return Err(AppError::Invalid("Swap must be auto, on or off.".into()));
    }
    get_row(conn, id)?;
    conn.execute("UPDATE glossary_terms SET swap = ?2 WHERE id = ?1", params![id, swap])?;
    term_view(conn, id)
}

pub fn move_term(conn: &Connection, id: i64, scope: Scope) -> AppResult<GlossaryTerm> {
    get_row(conn, id)?;
    if let Some(n) = scope {
        let exists: bool = conn.query_row("SELECT EXISTS(SELECT 1 FROM novels WHERE id = ?1)", [n], |r| r.get(0))?;
        if !exists {
            return Err(AppError::NotFound("That novel".into()));
        }
    }
    conn.execute("UPDATE glossary_terms SET novel_id = ?2 WHERE id = ?1", params![id, scope])?;
    term_view(conn, id)
}

/// Deletes every listed term in one transaction; returns how many existed.
pub fn delete_terms(conn: &mut Connection, ids: &[i64]) -> AppResult<usize> {
    let tx = conn.transaction()?;
    let mut n = 0;
    for id in ids {
        n += tx.execute("DELETE FROM glossary_terms WHERE id = ?1", [id])?;
    }
    tx.commit()?;
    Ok(n)
}

/// Sets the category and/or swap of every listed term in one transaction.
pub fn update_terms(conn: &mut Connection, ids: &[i64], category: Option<&str>, swap: Option<&str>) -> AppResult<usize> {
    if let Some(s) = swap
        && !matches!(s, "auto" | "on" | "off")
    {
        return Err(AppError::Invalid("Swap must be auto, on or off.".into()));
    }
    let tx = conn.transaction()?;
    let mut n = 0;
    for id in ids {
        if let Some(c) = category {
            n += tx.execute(
                "UPDATE glossary_terms SET category = ?2, updated_at = datetime('now') WHERE id = ?1",
                params![id, c.trim()],
            )?;
        }
        if let Some(s) = swap {
            n += tx.execute("UPDATE glossary_terms SET swap = ?2 WHERE id = ?1", params![id, s])?;
        }
    }
    tx.commit()?;
    Ok(n)
}

/// Moves every listed term to a scope (`None` is global) in one transaction.
pub fn move_terms(conn: &mut Connection, ids: &[i64], scope: Scope) -> AppResult<usize> {
    check_scope(conn, scope)?;
    let tx = conn.transaction()?;
    let mut n = 0;
    for id in ids {
        n += tx.execute("UPDATE glossary_terms SET novel_id = ?2 WHERE id = ?1", params![id, scope])?;
    }
    tx.commit()?;
    Ok(n)
}

// ---------- import and export ----------

/// What an import did to the glossary.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportResult {
    pub added: usize,
    pub updated: usize,
    /// Rows with data but no original and no English.
    pub skipped: usize,
    /// "standard", "flat", "sectioned" or "columns".
    pub layout: String,
}

/// `existing` plus each `" | "`-separated part of `imported` it doesn't already have.
fn merge_text(existing: &str, imported: &str) -> String {
    let mut out = existing.to_string();
    for part in imported.split(" | ").map(str::trim).filter(|p| !p.is_empty()) {
        if out.is_empty() {
            out = part.to_string();
        } else if !out.split(" | ").any(|p| p.trim() == part) {
            out.push_str(" | ");
            out.push_str(part);
        }
    }
    out
}

fn norms_of(row: &Row) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    for s in row.spellings() {
        let n = normalise(s);
        if !v.contains(&n) {
            v.push(n);
        }
    }
    v
}

/// Where each normalised spelling is, and the terms with no original (by their English).
#[derive(Default)]
struct Lookup {
    by_norm: HashMap<String, Vec<usize>>,
    no_source: HashMap<String, Vec<usize>>,
}

impl Lookup {
    fn add(&mut self, i: usize, row: &Row) {
        if row.source.is_empty() {
            self.no_source.entry(row.target.to_lowercase()).or_default().push(i);
        }
        for n in norms_of(row) {
            self.by_norm.entry(n).or_default().push(i);
        }
    }

    /// The existing term an imported row belongs to: the same spelling, preferring the one
    /// with the same English; a row with no original matches one with no original and that English.
    fn find(&self, rows: &[Row], t: &ParsedTerm) -> Option<usize> {
        let mut found: Vec<usize> = Vec::new();
        if t.source.is_empty() {
            found.extend(self.no_source.get(&t.target.to_lowercase()).into_iter().flatten());
        } else {
            for s in std::iter::once(&t.source).chain(&t.aliases) {
                found.extend(self.by_norm.get(&normalise(s)).into_iter().flatten());
            }
        }
        found
            .iter()
            .copied()
            .find(|&i| !t.target.is_empty() && rows[i].target.to_lowercase() == t.target.to_lowercase())
            .or_else(|| found.first().copied())
    }
}

/// Folds an imported row into an existing term without losing anything it had.
fn merge_into(row: &mut Row, t: &ParsedTerm) {
    if !t.target.is_empty() {
        // A different English becomes the main one; the old one is kept as an option.
        let old = std::mem::replace(&mut row.target, t.target.clone());
        if !old.is_empty() && !old.eq_ignore_ascii_case(&t.target) && !row.other_targets.contains(&old) {
            row.other_targets.push(old);
        }
    }
    for o in &t.other_targets {
        if !row.other_targets.contains(o) {
            row.other_targets.push(o.clone());
        }
    }
    let main = row.target.clone();
    row.other_targets.retain(|o| *o != main);
    let mut known = norms_of(row);
    for s in std::iter::once(&t.source).chain(&t.aliases).filter(|s| !s.is_empty()) {
        let n = normalise(s);
        if !known.contains(&n) {
            known.push(n);
            row.aliases.push(s.clone());
        }
    }
    // One category per term: keep the one it has, fill it only when empty.
    if row.category.is_empty() {
        row.category = t.category.clone();
    }
    row.notes = merge_text(&row.notes, &t.notes);
    row.details = merge_text(&row.details, &t.details);
    row.chapters = merge_text(&row.chapters, &t.chapters);
    row.gender = merge_text(&row.gender, &t.gender);
    if t.swap != "auto" {
        row.swap = t.swap.clone();
    }
}

fn row_from(scope: Scope, t: &ParsedTerm) -> Row {
    Row {
        id: 0,
        novel_id: scope,
        category: t.category.clone(),
        source: t.source.clone(),
        aliases: t.aliases.clone(),
        target: t.target.clone(),
        other_targets: t.other_targets.clone(),
        notes: t.notes.clone(),
        details: t.details.clone(),
        chapters: t.chapters.clone(),
        gender: t.gender.clone(),
        swap: t.swap.clone(),
    }
}

fn check_scope(conn: &Connection, scope: Scope) -> AppResult<()> {
    if let Some(n) = scope {
        let exists: bool = conn.query_row("SELECT EXISTS(SELECT 1 FROM novels WHERE id = ?1)", [n], |r| r.get(0))?;
        if !exists {
            return Err(AppError::NotFound("That novel".into()));
        }
    }
    Ok(())
}

/// Reads CSV or TSV text and merges its rows into the scope's glossary.
pub fn import_text(conn: &mut Connection, scope: Scope, text: &str) -> AppResult<ImportResult> {
    check_scope(conn, scope)?;
    let parsed = parse_import(text)?;
    let mut rows = load_rows(conn, scope)?;
    let mut lookup = Lookup::default();
    for (i, r) in rows.iter().enumerate() {
        lookup.add(i, r);
    }
    let before = rows.len();
    let originals = rows.clone();
    for t in &parsed.terms {
        match lookup.find(&rows, t) {
            Some(i) => {
                merge_into(&mut rows[i], t);
                let r = rows[i].clone();
                lookup.add(i, &r);
            }
            None => {
                rows.push(row_from(scope, t));
                let i = rows.len() - 1;
                let r = rows[i].clone();
                lookup.add(i, &r);
            }
        }
    }
    // Only terms that end up different count, however many import rows folded into them.
    let changed: Vec<usize> = (0..before).filter(|&i| rows[i] != originals[i]).collect();
    let tx = conn.transaction()?;
    for &i in &changed {
        let r = &rows[i];
        tx.execute(
            "UPDATE glossary_terms SET category = ?2, source = ?3, aliases = ?4, target = ?5, other_targets = ?6, \
             notes = ?7, details = ?8, chapters = ?9, gender = ?10, swap = ?11, updated_at = datetime('now') WHERE id = ?1",
            params![
                r.id,
                r.category,
                r.source,
                to_json(&r.aliases),
                r.target,
                to_json(&r.other_targets),
                r.notes,
                r.details,
                r.chapters,
                r.gender,
                r.swap
            ],
        )?;
    }
    for r in &rows[before..] {
        tx.execute(
            INSERT_TERM,
            params![
                scope,
                r.category,
                r.source,
                to_json(&r.aliases),
                r.target,
                to_json(&r.other_targets),
                r.notes,
                r.details,
                r.chapters,
                r.gender,
                r.swap
            ],
        )?;
    }
    tx.commit()?;
    Ok(ImportResult {
        added: rows.len() - before,
        updated: changed.len(),
        skipped: parsed.skipped,
        layout: parsed.layout.to_string(),
    })
}

fn read_text_file(path: &str) -> AppResult<String> {
    let bytes = std::fs::read(path)?;
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF][..]).unwrap_or(&bytes);
    String::from_utf8(bytes.to_vec()).map_err(|_| {
        AppError::Invalid(
            "This file isn't saved as UTF-8 text. In Google Sheets or Excel, export it as CSV (UTF-8), then try again."
                .into(),
        )
    })
}

pub const EXPORT_HEADER: [&str; 9] =
    ["Category", "Original Term", "English", "Other English", "Notes", "Details", "Chapters", "Gender", "Swap"];

fn csv_cell(s: &str) -> String {
    if s.contains([',', '"', '\n', '\r']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s.to_string() }
}

/// The scope's own terms as CSV in the standard layout (no BOM), and how many rows.
pub fn export_csv(conn: &Connection, scope: Scope) -> AppResult<(String, usize)> {
    let rows = load_rows(conn, scope)?;
    let mut out = EXPORT_HEADER.join(",");
    out.push_str("\r\n");
    for r in &rows {
        let spellings = r.spellings().join(" / ");
        let others = r.other_targets.join(" / ");
        let swap = match r.swap.as_str() {
            "on" => "On",
            "off" => "Off",
            _ => "",
        };
        let cells = [&r.category, &spellings, &r.target, &others, &r.notes, &r.details, &r.chapters, &r.gender];
        let mut line: Vec<String> = cells.iter().map(|c| csv_cell(c)).collect();
        line.push(swap.to_string());
        out.push_str(&line.join(","));
        out.push_str("\r\n");
    }
    Ok((out, rows.len()))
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

fn check_scope_and_export(db: &Db, scope: Scope, path: &str) -> AppResult<usize> {
    let (text, n) = db.with(|c| {
        check_scope(c, scope)?;
        export_csv(c, scope)
    })?;
    std::fs::write(path, format!("\u{feff}{text}"))?;
    Ok(n)
}

#[tauri::command]
pub async fn get_glossary(db: tauri::State<'_, Db>, novel_id: Option<i64>) -> Result<GlossaryInfo, AppError> {
    db.with(|c| get_info(c, novel_id))
}

#[tauri::command]
pub async fn import_glossary_text(
    db: tauri::State<'_, Db>,
    novel_id: Option<i64>,
    text: String,
) -> Result<ImportResult, AppError> {
    db.with(|c| import_text(c, novel_id, &text))
}

#[tauri::command]
pub async fn import_glossary_file(
    db: tauri::State<'_, Db>,
    novel_id: Option<i64>,
    path: String,
) -> Result<ImportResult, AppError> {
    let text = read_text_file(&path)?;
    db.with(|c| import_text(c, novel_id, &text))
}

#[tauri::command]
pub async fn export_glossary_file(
    db: tauri::State<'_, Db>,
    novel_id: Option<i64>,
    path: String,
) -> Result<usize, AppError> {
    check_scope_and_export(&db, novel_id, &path)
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
pub async fn delete_glossary_terms(db: tauri::State<'_, Db>, ids: Vec<i64>) -> Result<usize, AppError> {
    db.with(|c| delete_terms(c, &ids))
}

#[tauri::command]
pub async fn update_glossary_terms(
    db: tauri::State<'_, Db>,
    ids: Vec<i64>,
    category: Option<String>,
    swap: Option<String>,
) -> Result<usize, AppError> {
    db.with(|c| update_terms(c, &ids, category.as_deref(), swap.as_deref()))
}

#[tauri::command]
pub async fn move_glossary_terms(
    db: tauri::State<'_, Db>,
    ids: Vec<i64>,
    novel_id: Option<i64>,
) -> Result<usize, AppError> {
    db.with(|c| move_terms(c, &ids, novel_id))
}

/// The part of `source_text` that reads like `chinese` (compared after Traditional to Simplified),
/// as written in `source_text`. None when it does not occur.
pub fn find_in_source(chinese: &str, source_text: &str) -> Option<String> {
    let want: Vec<char> = normalise(chinese.trim()).chars().filter(|c| !c.is_whitespace()).collect();
    if want.is_empty() {
        return None;
    }
    let hay: Vec<char> = source_text.chars().collect();
    let norm: Vec<char> = hay.iter().map(|c| simp(*c)).collect();
    if norm.len() < want.len() {
        return None;
    }
    (0..=norm.len() - want.len())
        .find(|&i| norm[i..i + want.len()] == want[..])
        .map(|i| hay[i..i + want.len()].iter().collect())
}

/// Asks Google Translate (English to Chinese) for `english`, and returns the Chinese only if it occurs in `source_text`.
/// Any failure or a slow answer gives None.
#[tauri::command]
pub async fn guess_term_source(
    registry: tauri::State<'_, std::sync::Arc<crate::engines::registry::Registry>>,
    english: String,
    source_text: String,
) -> Result<Option<String>, AppError> {
    use crate::engines::{langs::Lang, EngineConfig, TranslateRequest};
    let english = english.trim().to_string();
    if english.is_empty() || source_text.trim().is_empty() {
        return Ok(None);
    }
    let Some(engine) = registry.get("google_free") else { return Ok(None) };
    let req = TranslateRequest { source: Lang::En, target: Lang::Zh, paragraphs: vec![english], glossary: vec![] };
    let cfg = EngineConfig::default();
    let call = engine.translate(&req, &cfg);
    let out = match tokio::time::timeout(std::time::Duration::from_secs(4), call).await {
        Ok(Ok(v)) => v,
        _ => return Ok(None),
    };
    Ok(out.first().and_then(|zh| find_in_source(zh, &source_text)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn find_in_source_matches_across_scripts() {
        assert_eq!(find_in_source("林凡", "这时林凡走了").as_deref(), Some("林凡"));
        // Simplified guess, Traditional source: the source's own characters come back.
        assert_eq!(find_in_source("青云宗", "他來到青雲宗門前").as_deref(), Some("青雲宗"));
        assert_eq!(find_in_source("门派", "他來到門派").as_deref(), Some("門派"));
        assert_eq!(find_in_source("不存在", "这时林凡走了"), None);
        assert_eq!(find_in_source("  ", "林凡"), None);
    }

    fn csv(s: &str) -> Vec<Vec<String>> {
        parse_delimited(s, ',')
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
        let p = parse_import(text).unwrap();
        let (terms, layout) = (p.terms, p.layout);
        assert_eq!(layout, "standard");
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
        let p = parse_import(text).unwrap();
        let (terms, layout) = (p.terms, p.layout);
        assert_eq!(layout, "flat");
        assert_eq!(terms.len(), 2);
        assert_eq!(terms[0].details, "Li Jia ran. Li Jia hid.");
        assert_eq!(terms[0].notes, "The hero");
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
        let p = parse_import(text).unwrap();
        let (terms, layout) = (p.terms, p.layout);
        assert_eq!(layout, "sectioned");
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
        let terms = parse_import(text).unwrap().terms;
        assert_eq!(terms.len(), 2);
    }

    #[test]
    fn header_detection_other_names() {
        let t = parse_import(" 原文 ,译名,备注\n林凡,Lin Fan,x").unwrap().terms;
        assert_eq!((t[0].source.as_str(), t[0].notes.as_str()), ("林凡", "x"));
        assert_eq!(parse_import("RAW,Translation\n林凡,Lin Fan").unwrap().terms.len(), 1);
        let t = parse_import("\u{feff}Chinese Name,Pinyin,English Name,Notes\n林凡,lin fan,Lin Fan,hi").unwrap().terms;
        assert_eq!((t[0].target.as_str(), t[0].notes.as_str()), ("Lin Fan", "hi"));
    }

    #[test]
    fn headerless_cjk_fallback() {
        let p = parse_import("1,林凡,,Lin Fan\n2,魔教,,Demon Sect\n").unwrap();
        assert_eq!((p.terms.len(), p.layout), (2, "columns"));
        assert_eq!(p.terms[0].target, "Lin Fan");
        assert!(parse_import("hello,world").is_err());
        assert!(parse_import("foo,bar\n1,2").is_err());
        assert!(parse_import("").is_err());
    }

    #[test]
    fn rows_keep_one_sided_and_count_empty_ones_as_skipped() {
        let p = parse_import("中文,English,Notes\n林凡,Lin Fan,\n,Nobody,\n魔教,,\n,,only a note\n\n,,\n林凡,Lin Fan,\n").unwrap();
        let view: Vec<(&str, &str)> = p.terms.iter().map(|t| (t.source.as_str(), t.target.as_str())).collect();
        assert_eq!(view, vec![("林凡", "Lin Fan"), ("", "Nobody"), ("魔教", ""), ("林凡", "Lin Fan")]);
        assert_eq!(p.skipped, 1);
    }

    #[test]
    fn pasted_spreadsheet_cells_are_tab_separated() {
        let tsv = "Category\tOriginal Term\tEnglish\tNotes\nCharacter\t林凡\tLin Fan\t\"likes tea, a lot\"\n";
        let p = parse_import(tsv).unwrap();
        assert_eq!(p.terms.len(), 1);
        assert_eq!((p.terms[0].category.as_str(), p.terms[0].notes.as_str()), ("Character", "likes tea, a lot"));
        // A comma-separated header with a tab inside a quoted cell stays CSV.
        assert_eq!(delimiter_of("\"a\tb\",Original Term,English\n"), ',');
        assert_eq!(delimiter_of("\n\nA\tB"), '\t');
        assert_eq!(delimiter_of("A,B\tC,D"), ',');
    }

    #[test]
    fn traditional_and_simplified_match_each_other() {
        // The glossary has Traditional 慕瑤, the raw text has Simplified 慕瑶.
        let g = glossary_of(vec![entry("慕瑤", "Mu Yao")]);
        let m = find(&g, "「慕瑶」说话");
        assert_eq!(m.terms.len(), 1);
        assert_eq!(substitute(&m), "「Mu Yao」说话");
        // And the other way round: Simplified in the glossary, Traditional in the raw.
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
        c.execute("DELETE FROM glossary_terms", []).unwrap(); // the starter terms
        c.execute("INSERT INTO novels (id, title_src, source_lang) VALUES (1, 'n', 'zh'), (2, 'm', 'zh')", []).unwrap();
        c
    }

    #[test]
    fn bulk_delete_update_and_move() {
        let mut c = db_with_novels();
        let a = add_term(&c, Some(1), &nt("甲甲", "Jia")).unwrap().id;
        let b = add_term(&c, Some(1), &nt("乙乙", "Yi")).unwrap().id;
        let d = add_term(&c, Some(1), &nt("丙丙", "Bing")).unwrap().id;
        assert_eq!(update_terms(&mut c, &[a, b], Some(" Object "), Some("off")).unwrap(), 4);
        let t = get_info(&c, Some(1)).unwrap().terms;
        let find = |id| t.iter().find(|x| x.id == id).unwrap();
        assert_eq!((find(a).category.as_str(), find(a).swap.as_str()), ("Object", "off"));
        assert_eq!((find(b).category.as_str(), find(d).category.as_str(), find(d).swap.as_str()), ("Object", "", "auto"));
        assert!(update_terms(&mut c, &[a], None, Some("maybe")).is_err());
        assert!(move_terms(&mut c, &[a], Some(99)).is_err());
        assert_eq!(move_terms(&mut c, &[a, b], None).unwrap(), 2);
        assert_eq!(get_info(&c, None).unwrap().terms.len(), 2);
        assert_eq!(delete_terms(&mut c, &[a, d, 12345]).unwrap(), 2);
        assert_eq!(get_info(&c, None).unwrap().terms.len(), 1);
        assert_eq!(get_info(&c, Some(1)).unwrap().terms.len(), 0);
    }

    fn nt(s: &str, t: &str) -> NewTerm {
        NewTerm { source: s.into(), target: t.into(), ..Default::default() }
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
        imp(&mut c, Some(1), "中文,English\n,Nobody\n魔教,\n林凡,Lin Fan");
        let info = get_info(&c, Some(1)).unwrap();
        let by = |s: &str| info.terms.iter().find(|t| t.source == s && (!s.is_empty() || t.target == "Nobody")).unwrap();
        assert_eq!(by("").checks, vec!["No Chinese"]);
        assert_eq!(by("魔教").checks, vec!["No English"]);
        assert!(!by("").swaps_now && !by("魔教").swaps_now);
        let g = load_glossary(&c, 1).unwrap();
        assert_eq!(find(&g, "魔教林凡").terms.len(), 1);
    }

    #[test]
    fn term_rules_have_no_read_only_terms() {
        let c = db_with_novels();
        assert!(add_term(&c, Some(1), &nt(" ", "x")).is_err());
        assert!(add_term(&c, Some(1), &nt("x", "")).is_err());
        let t = add_term(&c, Some(1), &nt(" 剑 / 劍 ", " Sword / Blade ")).unwrap();
        assert_eq!((t.source.as_str(), t.target.as_str(), t.scope.as_str()), ("剑", "Sword", "novel"));
        assert_eq!((t.aliases.clone(), t.other_targets.clone()), (vec!["劍".to_string()], vec!["Blade".to_string()]));
        let u = update_term(&c, t.id, &nt("剑", "Blade")).unwrap();
        assert_eq!((u.target.as_str(), u.other_targets.len()), ("Blade", 0));
        delete_term(&c, t.id).unwrap();
        assert!(delete_term(&c, t.id).is_err());
    }

    #[test]
    fn swap_choice_is_stored_on_the_term() {
        let mut c = db_with_novels();
        imp(&mut c, Some(1), "中文,English\n剑,Sword");
        let id = get_info(&c, Some(1)).unwrap().terms[0].id;
        assert!(!get_info(&c, Some(1)).unwrap().terms[0].swaps_now);
        let t = set_swap(&c, id, "on").unwrap();
        assert_eq!((t.swap.as_str(), t.swaps_now), ("on", true));
        let stored: String = c.query_row("SELECT swap FROM glossary_terms WHERE id = ?1", [id], |r| r.get(0)).unwrap();
        assert_eq!(stored, "on");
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

    fn imp(c: &mut Connection, scope: Scope, text: &str) -> ImportResult {
        import_text(c, scope, text).unwrap()
    }

    fn counts(r: &ImportResult) -> (usize, usize, usize) {
        (r.added, r.updated, r.skipped)
    }

    fn term_of(c: &Connection, scope: Scope, source: &str) -> GlossaryTerm {
        get_info(c, scope).unwrap().terms.into_iter().find(|t| t.source == source).unwrap()
    }

    const STANDARD: &str = "Category,Original Term,English,Other English,Notes,Details,Chapters,Gender,Swap\n";

    #[test]
    fn import_csv_adds_terms_with_every_field() {
        let mut c = db_with_novels();
        let text = format!(
            "{STANDARD}Location,天牢,Sky Prison,Heaven Jail,Cold,\"Long, detailed\",35,,Yes\nCharacter,甲 / 乙,Jia,,,,\"5, 6\",male,No\n,,,,,,,,\n"
        );
        let r = imp(&mut c, Some(1), &text);
        assert_eq!((counts(&r), r.layout.as_str()), ((2, 0, 0), "standard"));
        let t = term_of(&c, Some(1), "天牢");
        assert_eq!((t.category.as_str(), t.target.as_str(), t.swap.as_str()), ("Location", "Sky Prison", "on"));
        assert_eq!((t.other_targets.clone(), t.notes.as_str(), t.details.as_str()), (vec!["Heaven Jail".to_string()], "Cold", "Long, detailed"));
        let j = term_of(&c, Some(1), "甲");
        assert_eq!((j.aliases.clone(), j.chapters.as_str(), j.gender.as_str(), j.swap.as_str()), (vec!["乙".to_string()], "5, 6", "male", "off"));
        // Only the chosen scope changed.
        assert!(get_info(&c, None).unwrap().terms.is_empty());
        assert!(import_text(&mut c, Some(99), &text).is_err());
    }

    #[test]
    fn import_tsv_from_pasted_cells() {
        let mut c = db_with_novels();
        let r = imp(&mut c, None, "Category\tOriginal Term\tEnglish\tNotes\nObject\t安神香\tCalming Incense\t\"two\nlines\"\nObject\t,\t\t\n");
        assert_eq!((r.added, r.layout.as_str()), (2, "flat"));
        assert_eq!(term_of(&c, None, "安神香").notes, "two\nlines");
    }

    #[test]
    fn import_reads_flat_sectioned_and_headerless_layouts() {
        let mut c = db_with_novels();
        let flat = imp(&mut c, Some(1), "Category,Original Term,English Translation,Notes\nCharacter,李甲,Li Jia,hero");
        assert_eq!((flat.added, flat.layout.as_str()), (1, "flat"));
        let sectioned = "Characters,Chapters,Characteristics,Chinese Name\nTao,\"36, 44\",Cat,陶荧 / 黑影\n\
                         Places,Chapters,Characteristics,Chinese Name\nSky Prison,35,,天牢\n,,,\n";
        let s = imp(&mut c, Some(1), sectioned);
        assert_eq!((counts(&s), s.layout.as_str()), ((2, 0, 0), "sectioned"));
        let tao = term_of(&c, Some(1), "陶荧");
        assert_eq!((tao.category.as_str(), tao.aliases.clone(), tao.chapters.as_str()), ("Character", vec!["黑影".to_string()], "36, 44"));
        assert_eq!(term_of(&c, Some(1), "天牢").category, "Location");
        let h = imp(&mut c, Some(2), "1,林凡,,Lin Fan\n2,魔教,,Demon Sect\n");
        assert_eq!((h.added, h.layout.as_str()), (2, "columns"));
        assert!(import_text(&mut c, Some(2), "just,words\n1,2").is_err());
    }

    #[test]
    fn a_new_english_keeps_the_old_one_as_an_option() {
        let mut c = db_with_novels();
        imp(&mut c, Some(1), &format!("{STANDARD}Concept,钦天监,Qintian Prison,,,,,,"));
        imp(&mut c, Some(1), &format!("{STANDARD}Concept,欽天監,Celestial Bureau,,,,,,"));
        let t = term_of(&c, Some(1), "钦天监");
        assert_eq!((t.target.as_str(), t.other_targets.clone()), ("Celestial Bureau", vec!["Qintian Prison".to_string()]));
        assert!(!t.swaps_now, "a term with several English options isn't swapped automatically");
    }

    #[test]
    fn a_term_keeps_one_category_on_merge() {
        let mut c = db_with_novels();
        imp(&mut c, Some(1), &format!("{STANDARD}Character,林凡,Lin Fan,,,,,,"));
        imp(&mut c, Some(1), &format!("{STANDARD}Concept,林凡,Lin Fan,,,,,,"));
        assert_eq!(term_of(&c, Some(1), "林凡").category, "Character");
        imp(&mut c, Some(1), &format!("{STANDARD},李甲,Li Jia,,,,,,"));
        imp(&mut c, Some(1), &format!("{STANDARD}Character,李甲,Li Jia,,,,,,"));
        assert_eq!(term_of(&c, Some(1), "李甲").category, "Character");
    }

    #[test]
    fn data_rows_that_look_like_headers_stay_data() {
        let mut c = db_with_novels();
        let text = "Category,Original Term,English,Other English,Notes,Details,Chapters,Gender,Swap,Check\n\
                    Character,,Liu Fuyi,,Original Male Lead,,1,,No,No Chinese\n\
                    Character,李甲,Li Jia,,,,,,,\n";
        let r = imp(&mut c, Some(1), text);
        assert_eq!((counts(&r), r.layout.as_str()), ((2, 0, 0), "standard"));
        assert_eq!(term_of(&c, Some(1), "李甲").target, "Li Jia");
        // A sectioned sheet only re-detects headers with the original in the same column.
        let sectioned = "Characters,Chapters,Characteristics,Chinese Name\nTao,1,Original Female lead,陶荧\n\
                         Places,Chapters,Characteristics,Chinese Name\nSky Prison,35,,天牢\n";
        let s = imp(&mut c, Some(2), sectioned);
        assert_eq!(counts(&s), (2, 0, 0));
        assert_eq!(term_of(&c, Some(2), "天牢").category, "Location");
    }

    #[test]
    fn merge_fills_empty_fields_and_appends_different_ones() {
        let mut c = db_with_novels();
        imp(&mut c, Some(1), &format!("{STANDARD}Character,林凡,Lin Fan,,hero,,1,,"));
        // Fills what was empty, appends what differs, repeats nothing.
        let r = imp(&mut c, Some(1), &format!("{STANDARD}Person,林凡,Lin Fan,,villain,Detail,2,male,"));
        assert_eq!(counts(&r), (0, 1, 0));
        let t = term_of(&c, Some(1), "林凡");
        assert_eq!((t.category.as_str(), t.notes.as_str(), t.details.as_str()), ("Character | Person", "hero | villain", "Detail"));
        assert_eq!((t.chapters.as_str(), t.gender.as_str()), ("1 | 2", "male"));
        let again = imp(&mut c, Some(1), &format!("{STANDARD}Person,林凡,Lin Fan,,villain,Detail,2,male,"));
        assert_eq!(counts(&again), (0, 0, 0));
        // A value already inside an appended one isn't added twice.
        let again = imp(&mut c, Some(1), &format!("{STANDARD}Character | Person,林凡,Lin Fan,,hero | villain,,,,"));
        assert_eq!(counts(&again), (0, 0, 0));
        // An empty English keeps the existing one; a filled one replaces it.
        assert_eq!(counts(&imp(&mut c, Some(1), &format!("{STANDARD},林凡,,,,,,,"))), (0, 0, 0));
        assert_eq!(term_of(&c, Some(1), "林凡").target, "Lin Fan");
        assert_eq!(counts(&imp(&mut c, Some(1), &format!("{STANDARD},林凡,Lin Fan II,,,,,,"))), (0, 1, 0));
        assert_eq!(term_of(&c, Some(1), "林凡").target, "Lin Fan II");
    }

    #[test]
    fn merge_matches_by_simplified_form_or_alias_and_unions_the_lists() {
        let mut c = db_with_novels();
        imp(&mut c, Some(1), &format!("{STANDARD},陶荧 / 黑影,Tao,Ying,,,,,"));
        // A Traditional spelling and a shared alias both reach the same term.
        let r = imp(&mut c, Some(1), &format!("{STANDARD},陶熒 / 黑影 / 小影,Tao,Tao Ying / Ying,,,,,\n,小影,Tao,,,,,,"));
        assert_eq!(counts(&r), (0, 1, 0));
        let info = get_info(&c, Some(1)).unwrap();
        assert_eq!(info.terms.len(), 1);
        let t = &info.terms[0];
        assert_eq!(t.aliases, vec!["黑影", "小影"], "a Traditional spelling of the source is the same spelling");
        assert_eq!(t.other_targets, vec!["Ying", "Tao Ying"]);
        // Matching through an alias works even when the row leads with another spelling.
        let r = imp(&mut c, Some(1), &format!("{STANDARD},小影,Tao,,note,,,,"));
        assert_eq!(counts(&r), (0, 1, 0));
        assert_eq!(get_info(&c, Some(1)).unwrap().terms.len(), 1);
    }

    #[test]
    fn merge_swap_column_and_one_sided_matches() {
        let mut c = db_with_novels();
        imp(&mut c, None, &format!("{STANDARD},魔教,Demon Sect,,,,,,\n,,Nobody,,,,,,"));
        let on = imp(&mut c, None, &format!("{STANDARD},魔教,Demon Sect,,,,,,Yes"));
        assert_eq!(counts(&on), (0, 1, 0));
        assert_eq!(term_of(&c, None, "魔教").swap, "on");
        // Blank leaves the choice alone; No turns it off.
        assert_eq!(counts(&imp(&mut c, None, &format!("{STANDARD},魔教,Demon Sect,,,,,,"))), (0, 0, 0));
        assert_eq!(counts(&imp(&mut c, None, &format!("{STANDARD},魔教,Demon Sect,,,,,,No"))), (0, 1, 0));
        assert_eq!(term_of(&c, None, "魔教").swap, "off");
        // A row with no original matches the existing one with no original and that English.
        assert_eq!(counts(&imp(&mut c, None, &format!("{STANDARD},,Nobody,,,,,,"))), (0, 0, 0));
        assert_eq!(get_info(&c, None).unwrap().terms.len(), 2);
    }

    #[test]
    fn rows_repeated_inside_one_import_merge_into_one() {
        let mut c = db_with_novels();
        let text = format!(
            "{STANDARD}Character,林凡,Lin Fan,,hero,,,,\nCharacter,林凡,Lin Fan,,also this,,3,,\n,,,,,,,,\n,,,,only a note,,,,\nCharacter,魔教,Demon Sect,,,,,,\n"
        );
        let r = imp(&mut c, Some(1), &text);
        assert_eq!(counts(&r), (2, 0, 1));
        let info = get_info(&c, Some(1)).unwrap();
        assert_eq!(info.terms.len(), 2);
        let t = term_of(&c, Some(1), "林凡");
        assert_eq!((t.notes.as_str(), t.chapters.as_str()), ("hero | also this", "3"));
        // The same text again changes nothing.
        assert_eq!(counts(&imp(&mut c, Some(1), &text)), (0, 0, 1), "nothing new to add the second time");
    }

    #[test]
    fn importing_the_same_text_twice_changes_nothing_the_second_time() {
        let mut c = db_with_novels();
        // Two rows for one spelling with different English: the later one wins, and a second run
        // ends where the first did, so nothing counts as updated.
        let text = format!("{STANDARD}Character,林凡,Lin Fan,,a,,,,\nCharacter,林凡,Fan Lin,,b,,,,\n");
        assert_eq!(counts(&imp(&mut c, None, &text)), (1, 0, 0));
        assert_eq!(counts(&imp(&mut c, None, &text)), (0, 0, 0));
    }

    #[test]
    fn export_then_import_leaves_the_terms_unchanged() {
        let mut c = db_with_novels();
        let mut n = nt("林凡 / 凡凡", "Lin Fan / Fan");
        n.notes = "hero, \"main\"\nsecond line".into();
        n.details = "d".into();
        n.chapters = "1, 2".into();
        n.gender = "male".into();
        n.category = "Character".into();
        let a = add_term(&c, Some(1), &n).unwrap();
        set_swap(&c, a.id, "off").unwrap();
        let b = add_term(&c, Some(1), &nt("魔教", "Demon Sect")).unwrap();
        set_swap(&c, b.id, "on").unwrap();
        add_term(&c, Some(1), &nt("天牢", "Sky Prison")).unwrap();
        // A conflict and one-sided rows, which an import would merge but add_term keeps apart.
        add_term(&c, Some(1), &nt("慕瑤", "Mu Yao")).unwrap();
        add_term(&c, Some(1), &nt("慕瑶", "Mu Yaoyao")).unwrap();
        c.execute("INSERT INTO glossary_terms (novel_id, source, target, origin) VALUES (1, '', 'Nobody', 'local'), (1, '剑气', '', 'local')", [])
            .unwrap();
        let before = get_info(&c, Some(1)).unwrap().terms;
        let (csv, n) = export_csv(&c, Some(1)).unwrap();
        assert_eq!(n, 7);
        assert!(csv.starts_with("Category,Original Term,English,Other English,Notes,Details,Chapters,Gender,Swap\r\n"));
        let r = imp(&mut c, Some(1), &csv);
        assert_eq!((counts(&r), r.layout.as_str()), ((0, 0, 0), "standard"));
        let strip = |v: Vec<GlossaryTerm>| v.into_iter().map(|t| (t.id, t.source, t.aliases, t.target, t.other_targets, t.notes, t.swap)).collect::<Vec<_>>();
        assert_eq!(strip(get_info(&c, Some(1)).unwrap().terms), strip(before));
        // Into an empty novel it adds every row, and the swap choices come with it.
        let r2 = imp(&mut c, Some(2), &csv);
        assert_eq!(counts(&r2), (6, 0, 0), "the two spellings of 慕瑤 are one term to an import");
        assert_eq!(term_of(&c, Some(2), "林凡").swap, "off");
        assert_eq!(term_of(&c, Some(2), "魔教").swap, "on");
        // Through a file with a BOM, and the global scope exports on its own.
        let dir = std::env::temp_dir().join(format!("transtato-gloss-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("g.csv");
        std::fs::write(&path, format!("\u{feff}{csv}")).unwrap();
        assert_eq!(read_text_file(path.to_str().unwrap()).unwrap(), csv);
        std::fs::remove_dir_all(&dir).ok();
        assert_eq!(export_csv(&c, None).unwrap().1, 0);
    }
}
