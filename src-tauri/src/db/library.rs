//! Library data layer: novels, chapters, paragraphs and drafts.

use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};

use crate::engines::langs::Lang;
use crate::error::{AppError, AppResult};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Novel {
    pub id: i64,
    pub title_src: String,
    pub title_en: String,
    pub source_lang: Lang,
    pub site: String,
    pub book_url_prefix: Option<String>,
    pub updated_at: String,
    pub status: NovelStatus,
    pub acronym: String,
    pub wp_category: String,
    pub wp_tags: Vec<String>,
    pub chapter_type: String,
}

/// Declares a status enum with `as_str`/`parse` sharing one variant-to-string table.
/// The strings match the serde camelCase names.
macro_rules! str_enum {
    ($(#[$m:meta])* $name:ident { $($var:ident => $s:literal),+ $(,)? }) => {
        $(#[$m])*
        #[serde(rename_all = "camelCase")]
        pub enum $name { $($var),+ }

        impl $name {
            pub fn as_str(self) -> &'static str {
                match self { $($name::$var => $s),+ }
            }

            pub fn parse(s: &str) -> Option<Self> {
                match s { $($s => Some($name::$var),)+ _ => None }
            }
        }
    };
}

str_enum! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    NovelStatus {
        Preview => "preview",
        InProgress => "inProgress",
        Complete => "complete",
        Inactive => "inactive",
    }
}

/// Fields to change on a novel; anything left out stays as it is.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct NovelPatch {
    pub title_en: Option<String>,
    pub status: Option<NovelStatus>,
    pub acronym: Option<String>,
    pub wp_category: Option<String>,
    pub wp_tags: Option<Vec<String>>,
    pub chapter_type: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NovelSummary {
    #[serde(flatten)]
    pub novel: Novel,
    pub chapters_total: i64,
    pub chapters_done: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewNovel {
    pub title_src: String,
    pub title_en: String,
    pub source_lang: Lang,
    pub site: String,
    pub book_url_prefix: Option<String>,
}

str_enum! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
    ChapterStatus {
        Raw => "raw",
        Drafted => "drafted",
        Edited => "edited",
        Proofread => "proofread",
        Ready => "ready",
    }
}

str_enum! {
    /// A real chapter, or the novel's one summary page (number 0, no part).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    ChapterKind {
        Chapter => "chapter",
        Summary => "summary",
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Chapter {
    pub id: i64,
    pub novel_id: i64,
    pub number: i32,
    pub title_src: String,
    pub title_en: String,
    pub url: Option<String>,
    pub status: ChapterStatus,
    pub raw_version: i32,
    pub updated_at: String,
    pub part: Option<i32>,
    pub kind: ChapterKind,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChapterRow {
    #[serde(flatten)]
    pub chapter: Chapter,
    pub novel_title: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Paragraph {
    pub id: i64,
    pub chapter_id: i64,
    pub raw_version: i32,
    pub idx: i32,
    pub text: String,
    pub draft: Option<String>,
    pub stale_draft: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChapterDetail {
    pub chapter: Chapter,
    pub paragraphs: Vec<Paragraph>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DraftInput {
    pub paragraph_id: i64,
    pub text: String,
    pub source_engine: Option<String>,
}

const NOVEL_COLS: &str =
    "novels.id, novels.title_src, novels.title_en, novels.source_lang, novels.site, \
     novels.book_url_prefix, COALESCE(novels.updated_at, ''), novels.status, novels.acronym, \
     novels.wp_category, novels.wp_tags, novels.chapter_type";

const CHAPTER_COLS: &str =
    "chapters.id, chapters.novel_id, chapters.number, chapters.title_src, chapters.title_en, \
     chapters.url, chapters.status, chapters.raw_version, COALESCE(chapters.updated_at, ''), \
     chapters.part, chapters.kind";

fn bad_value(msg: String) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(
        0,
        rusqlite::types::Type::Text,
        Box::new(std::io::Error::new(std::io::ErrorKind::InvalidData, msg)),
    )
}

/// Reads a novel from the columns in `NOVEL_COLS`, starting at column `o`.
fn novel_from_row(row: &Row, o: usize) -> rusqlite::Result<Novel> {
    let lang: String = row.get(o + 3)?;
    let status: String = row.get(o + 7)?;
    let tags: String = row.get(o + 10)?;
    Ok(Novel {
        id: row.get(o)?,
        title_src: row.get(o + 1)?,
        title_en: row.get(o + 2)?,
        source_lang: Lang::parse(&lang).ok_or_else(|| bad_value(format!("unknown language {lang}")))?,
        site: row.get(o + 4)?,
        book_url_prefix: row.get(o + 5)?,
        updated_at: row.get(o + 6)?,
        status: NovelStatus::parse(&status)
            .ok_or_else(|| bad_value(format!("unknown novel status {status}")))?,
        acronym: row.get(o + 8)?,
        wp_category: row.get(o + 9)?,
        wp_tags: serde_json::from_str(&tags).unwrap_or_default(),
        chapter_type: row.get(o + 11)?,
    })
}

/// Reads a chapter from the columns in `CHAPTER_COLS`, starting at column `o`.
fn chapter_from_row(row: &Row, o: usize) -> rusqlite::Result<Chapter> {
    let status: String = row.get(o + 6)?;
    let kind: String = row.get(o + 10)?;
    Ok(Chapter {
        id: row.get(o)?,
        novel_id: row.get(o + 1)?,
        number: row.get(o + 2)?,
        title_src: row.get(o + 3)?,
        title_en: row.get(o + 4)?,
        url: row.get(o + 5)?,
        status: ChapterStatus::parse(&status)
            .ok_or_else(|| bad_value(format!("unknown status {status}")))?,
        raw_version: row.get(o + 7)?,
        updated_at: row.get(o + 8)?,
        part: row.get(o + 9)?,
        kind: ChapterKind::parse(&kind).ok_or_else(|| bad_value(format!("unknown kind {kind}")))?,
    })
}

pub fn create_novel(conn: &Connection, n: &NewNovel) -> AppResult<Novel> {
    conn.execute(
        "INSERT INTO novels (title_src, title_en, source_lang, site, book_url_prefix) \
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![n.title_src, n.title_en, n.source_lang.as_str(), n.site, n.book_url_prefix],
    )?;
    get_novel(conn, conn.last_insert_rowid())
}

pub fn list_novels(conn: &Connection) -> AppResult<Vec<NovelSummary>> {
    let sql = format!(
        "SELECT {NOVEL_COLS}, \
           (SELECT COUNT(*) FROM chapters c WHERE c.novel_id = novels.id AND c.kind = 'chapter'), \
           (SELECT COUNT(*) FROM chapters c WHERE c.novel_id = novels.id AND c.kind = 'chapter' \
              AND c.status IN ('edited','proofread','ready')) \
         FROM novels ORDER BY novels.updated_at DESC, novels.id DESC"
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map([], |row| {
        Ok(NovelSummary {
            novel: novel_from_row(row, 0)?,
            chapters_total: row.get(12)?,
            chapters_done: row.get(13)?,
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn get_novel(conn: &Connection, id: i64) -> AppResult<Novel> {
    let sql = format!("SELECT {NOVEL_COLS} FROM novels WHERE id = ?1");
    conn.query_row(&sql, params![id], |row| novel_from_row(row, 0))
        .optional()?
        .ok_or_else(|| AppError::NotFound("That novel".into()))
}

pub fn list_chapters(
    conn: &Connection,
    novel_id: Option<i64>,
    status: Option<ChapterStatus>,
) -> AppResult<Vec<ChapterRow>> {
    let sql = format!(
        "SELECT {CHAPTER_COLS}, \
           CASE WHEN novels.title_en <> '' THEN novels.title_en ELSE novels.title_src END \
         FROM chapters JOIN novels ON novels.id = chapters.novel_id \
         WHERE (?1 IS NULL OR chapters.novel_id = ?1) AND (?2 IS NULL OR chapters.status = ?2) \
         ORDER BY (chapters.kind = 'summary') DESC, chapters.updated_at DESC, chapters.id DESC"
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params![novel_id, status.map(|s| s.as_str())], |row| {
        Ok(ChapterRow { chapter: chapter_from_row(row, 0)?, novel_title: row.get(11)? })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

fn load_chapter(conn: &Connection, id: i64) -> AppResult<Chapter> {
    let sql = format!("SELECT {CHAPTER_COLS} FROM chapters WHERE id = ?1");
    conn.query_row(&sql, params![id], |row| chapter_from_row(row, 0))
        .optional()?
        .ok_or_else(|| AppError::NotFound("That chapter".into()))
}

pub fn get_chapter(conn: &Connection, id: i64) -> AppResult<ChapterDetail> {
    let chapter = load_chapter(conn, id)?;
    let mut stmt = conn.prepare(
        "SELECT p.id, p.chapter_id, p.raw_version, p.idx, p.text, d.text, COALESCE(d.stale, 0) \
         FROM paragraphs p LEFT JOIN drafts d ON d.paragraph_id = p.id \
         WHERE p.chapter_id = ?1 AND p.raw_version = ?2 ORDER BY p.idx",
    )?;
    let rows = stmt.query_map(params![id, chapter.raw_version], |row| {
        Ok(Paragraph {
            id: row.get(0)?,
            chapter_id: row.get(1)?,
            raw_version: row.get(2)?,
            idx: row.get(3)?,
            text: row.get(4)?,
            draft: row.get(5)?,
            stale_draft: row.get::<_, i64>(6)? != 0,
        })
    })?;
    let paragraphs = rows.collect::<Result<Vec<_>, _>>()?;
    Ok(ChapterDetail { chapter, paragraphs })
}

#[cfg(test)]
pub fn save_raw_chapter(
    conn: &mut Connection,
    novel_id: i64,
    number: i32,
    part: Option<i32>,
    title_src: &str,
    url: Option<&str>,
    paragraphs: &[String],
) -> AppResult<Chapter> {
    let tx = conn.transaction()?;
    let (chapter_id, _) = save_raw_in(
        &tx, novel_id, number, part, title_src, url, paragraphs, true, ChapterKind::Chapter,
    )?;
    let chapter = load_chapter(&tx, chapter_id)?;
    tx.commit()?;
    Ok(chapter)
}

/// Saves one chapter row inside the caller's transaction. Returns the row's id and the ids of
/// its new paragraphs. With `carry`, drafts move over by paragraph index (stale when the text
/// changed); without it the caller carries them itself.
#[allow(clippy::too_many_arguments)]
fn save_raw_in(
    tx: &Connection,
    novel_id: i64,
    number: i32,
    part: Option<i32>,
    title_src: &str,
    url: Option<&str>,
    paragraphs: &[String],
    carry: bool,
    kind: ChapterKind,
) -> AppResult<(i64, Vec<i64>)> {
    let part = part.filter(|p| *p >= 1);
    get_novel(tx, novel_id)?;
    let existing: Option<(i64, i32)> = tx
        .query_row(
            "SELECT id, raw_version FROM chapters \
             WHERE novel_id = ?1 AND number = ?2 AND COALESCE(part, 0) = COALESCE(?3, 0) \
             AND kind = ?4",
            params![novel_id, number, part, kind.as_str()],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;

    let mut pids = Vec::with_capacity(paragraphs.len());
    let chapter_id = match existing {
        None => {
            tx.execute(
                "INSERT INTO chapters (novel_id, number, part, title_src, url, status, raw_version, kind) \
                 VALUES (?1, ?2, ?3, ?4, ?5, 'raw', 1, ?6)",
                params![novel_id, number, part, title_src, url, kind.as_str()],
            )?;
            let id = tx.last_insert_rowid();
            for (i, text) in paragraphs.iter().enumerate() {
                tx.execute(
                    "INSERT INTO paragraphs (chapter_id, raw_version, idx, text) VALUES (?1, 1, ?2, ?3)",
                    params![id, i as i64, text],
                )?;
                pids.push(tx.last_insert_rowid());
            }
            id
        }
        Some((id, old_v)) => {
            let new_v = old_v + 1;
            tx.execute(
                "UPDATE chapters SET raw_version = ?1, title_src = ?2, url = COALESCE(?3, url), \
                 updated_at = datetime('now') WHERE id = ?4",
                params![new_v, title_src, url, id],
            )?;
            // Old version's paragraph text and draft by idx, loaded once.
            let mut old_by_idx: std::collections::HashMap<i64, (String, String, Option<String>, i64)> =
                std::collections::HashMap::new();
            if carry {
                let mut stmt = tx.prepare(
                    "SELECT p.idx, p.text, d.text, d.source_engine, d.stale FROM paragraphs p                      JOIN drafts d ON d.paragraph_id = p.id                      WHERE p.chapter_id = ?1 AND p.raw_version = ?2",
                )?;
                let rows = stmt.query_map(params![id, old_v], |r| {
                    Ok((r.get(0)?, (r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))
                })?;
                for row in rows {
                    let (idx, v) = row?;
                    old_by_idx.insert(idx, v);
                }
            }
            for (i, text) in paragraphs.iter().enumerate() {
                let idx = i as i64;
                tx.execute(
                    "INSERT INTO paragraphs (chapter_id, raw_version, idx, text) VALUES (?1, ?2, ?3, ?4)",
                    params![id, new_v, idx, text],
                )?;
                let new_pid = tx.last_insert_rowid();
                pids.push(new_pid);
                if !carry {
                    continue;
                }
                let old = old_by_idx.remove(&idx);
                if let Some((old_text, draft, engine, was_stale)) = old {
                    let stale = if was_stale != 0 || old_text != *text { 1 } else { 0 };
                    tx.execute(
                        "INSERT INTO drafts (paragraph_id, text, source_engine, stale) \
                         VALUES (?1, ?2, ?3, ?4)",
                        params![new_pid, draft, engine, stale],
                    )?;
                }
            }
            id
        }
    };
    tx.execute("UPDATE novels SET updated_at = datetime('now') WHERE id = ?1", params![novel_id])?;
    Ok((chapter_id, pids))
}

/// An old paragraph (current version of a row) and its draft, for carrying across a re-split.
struct OldPara {
    row_id: i64,
    text: String,
    /// (draft text, source engine, stale)
    draft: Option<(String, Option<String>, bool)>,
}

/// Maps each new paragraph to an old one (index into `old`): identical text first (same
/// position, then the nearest free one), then the old paragraph at the same overall position
/// when it is still free.
fn match_paragraphs(old: &[String], new: &[String]) -> Vec<Option<usize>> {
    let mut used = vec![false; old.len()];
    let mut out: Vec<Option<usize>> = vec![None; new.len()];
    for (j, t) in new.iter().enumerate() {
        if j < old.len() && old[j] == *t {
            used[j] = true;
            out[j] = Some(j);
        }
    }
    for (j, t) in new.iter().enumerate() {
        if out[j].is_some() {
            continue;
        }
        let best = (0..old.len())
            .filter(|i| !used[*i] && old[*i] == *t)
            .min_by_key(|i| i.abs_diff(j));
        if let Some(i) = best {
            used[i] = true;
            out[j] = Some(i);
        }
    }
    for j in 0..new.len() {
        if out[j].is_none() && j < old.len() && !used[j] {
            used[j] = true;
            out[j] = Some(j);
        }
    }
    out
}

/// Saves a chapter, splitting it into parts at paragraph boundaries when its text is longer
/// than `limit` (0 = never split). A chapter that fits has no part. Re-saving carries drafts
/// over: paragraph by paragraph when the parts are the same as before; otherwise (unsplit to
/// split, a changed limit, ...) by reading order across all parts, matching identical text
/// first, then position, and marking a draft stale when its text changed. Old rows that no
/// longer exist as parts are removed once their drafts have been carried; a row holding a
/// draft that couldn't be placed is kept with that draft marked stale. One transaction.
pub fn save_raw_chapter_parts(
    conn: &mut Connection,
    novel_id: i64,
    number: i32,
    title_src: &str,
    url: Option<&str>,
    paragraphs: &[String],
    limit: usize,
) -> AppResult<Vec<Chapter>> {
    let groups = super::split::split_paragraphs(paragraphs, limit);
    let single = groups.len() == 1;
    let new_parts: Vec<Option<i32>> =
        (0..groups.len()).map(|i| if single { None } else { Some(i as i32 + 1) }).collect();

    let tx = conn.transaction()?;
    let old_rows: Vec<(i64, Option<i32>, i32)> = {
        let mut stmt = tx.prepare(
            "SELECT id, part, raw_version FROM chapters WHERE novel_id = ?1 AND number = ?2 \
             AND kind = 'chapter' ORDER BY COALESCE(part, 0), id",
        )?;
        let rows = stmt.query_map(params![novel_id, number], |r| {
            Ok((r.get(0)?, r.get::<_, Option<i32>>(1)?.filter(|p| *p >= 1), r.get(2)?))
        })?;
        rows.collect::<Result<Vec<_>, _>>()?
    };
    // Same layout: the same parts, each with as many paragraphs as before.
    let mut same_layout = old_rows.len() == new_parts.len();
    if same_layout {
        for ((row_id, part, raw_version), (group, new_part)) in
            old_rows.iter().zip(groups.iter().zip(&new_parts))
        {
            let n: i64 = tx.query_row(
                "SELECT COUNT(*) FROM paragraphs WHERE chapter_id = ?1 AND raw_version = ?2",
                params![row_id, raw_version],
                |r| r.get(0),
            )?;
            if part != new_part || n as usize != group.len() {
                same_layout = false;
                break;
            }
        }
    }

    // Old paragraphs in reading order, read before any row is bumped to a new version.
    let mut old: Vec<OldPara> = Vec::new();
    if !same_layout {
        for (row_id, _, raw_version) in &old_rows {
            let mut stmt = tx.prepare(
                "SELECT p.text, d.text, d.source_engine, d.stale FROM paragraphs p \
                 LEFT JOIN drafts d ON d.paragraph_id = p.id \
                 WHERE p.chapter_id = ?1 AND p.raw_version = ?2 ORDER BY p.idx",
            )?;
            let rows = stmt.query_map(params![row_id, raw_version], |r| {
                let dt: Option<String> = r.get(1)?;
                Ok(OldPara {
                    row_id: *row_id,
                    text: r.get(0)?,
                    draft: match dt {
                        Some(t) => Some((t, r.get(2)?, r.get::<_, i64>(3)? != 0)),
                        None => None,
                    },
                })
            })?;
            for p in rows {
                old.push(p?);
            }
        }
    }

    let mut ids = Vec::with_capacity(groups.len());
    let mut new_pids: Vec<i64> = Vec::new();
    for (group, part) in groups.iter().zip(&new_parts) {
        let (id, pids) =
            save_raw_in(
                &tx, novel_id, number, *part, title_src, url, group, same_layout, ChapterKind::Chapter,
            )?;
        ids.push(id);
        new_pids.extend(pids);
    }

    if !same_layout {
        let old_texts: Vec<String> = old.iter().map(|o| o.text.clone()).collect();
        let new_texts: Vec<String> = groups.iter().flatten().cloned().collect();
        let map = match_paragraphs(&old_texts, &new_texts);
        let mut placed = vec![false; old.len()];
        for (j, m) in map.iter().enumerate() {
            let Some(i) = *m else { continue };
            let Some((text, engine, was_stale)) = &old[i].draft else { continue };
            let stale = *was_stale || old[i].text != new_texts[j];
            tx.execute(
                "INSERT INTO drafts (paragraph_id, text, source_engine, stale) \
                 VALUES (?1, ?2, ?3, ?4)",
                params![new_pids[j], text, engine, stale as i64],
            )?;
            placed[i] = true;
        }
        // Rows that are no longer parts: delete once every draft was carried, else keep them
        // with their drafts marked stale.
        for (row_id, _, raw_version) in old_rows.iter().filter(|(id, ..)| !ids.contains(id)) {
            let lost = old
                .iter()
                .enumerate()
                .any(|(i, o)| o.row_id == *row_id && o.draft.is_some() && !placed[i]);
            if lost {
                tx.execute(
                    "UPDATE drafts SET stale = 1 WHERE paragraph_id IN \
                     (SELECT id FROM paragraphs WHERE chapter_id = ?1 AND raw_version = ?2)",
                    params![row_id, raw_version],
                )?;
            } else {
                tx.execute("DELETE FROM chapters WHERE id = ?1", params![row_id])?;
            }
        }
    }

    let saved = ids
        .iter()
        .map(|id| load_chapter(&tx, *id))
        .collect::<AppResult<Vec<_>>>()?;
    tx.commit()?;
    Ok(saved)
}

/// Saves the novel's one summary page (number 0, no part, never split). Saving again replaces
/// its text and carries drafts over by paragraph index (stale when the text changed).
pub fn save_summary(
    conn: &mut Connection,
    novel_id: i64,
    title_src: &str,
    paragraphs: &[String],
) -> AppResult<Chapter> {
    let tx = conn.transaction()?;
    let (id, _) = save_raw_in(
        &tx, novel_id, 0, None, title_src, None, paragraphs, true, ChapterKind::Summary,
    )?;
    let chapter = load_chapter(&tx, id)?;
    tx.commit()?;
    Ok(chapter)
}

pub fn get_summary(conn: &Connection, novel_id: i64) -> AppResult<Option<Chapter>> {
    let sql = format!("SELECT {CHAPTER_COLS} FROM chapters WHERE novel_id = ?1 AND kind = 'summary'");
    Ok(conn.query_row(&sql, params![novel_id], |row| chapter_from_row(row, 0)).optional()?)
}

pub fn update_novel(conn: &Connection, id: i64, patch: &NovelPatch) -> AppResult<Novel> {
    let cur = get_novel(conn, id)?;
    let tags = patch.wp_tags.as_ref().unwrap_or(&cur.wp_tags);
    conn.execute(
        "UPDATE novels SET title_en = ?1, status = ?2, acronym = ?3, wp_category = ?4, \
         wp_tags = ?5, chapter_type = ?6, updated_at = datetime('now') WHERE id = ?7",
        params![
            patch.title_en.as_ref().unwrap_or(&cur.title_en),
            patch.status.unwrap_or(cur.status).as_str(),
            patch.acronym.as_ref().unwrap_or(&cur.acronym),
            patch.wp_category.as_ref().unwrap_or(&cur.wp_category),
            serde_json::to_string(tags).map_err(|e| AppError::Invalid(e.to_string()))?,
            patch.chapter_type.as_ref().unwrap_or(&cur.chapter_type),
            id
        ],
    )?;
    get_novel(conn, id)
}

pub fn delete_novel(conn: &Connection, id: i64) -> AppResult<()> {
    let n = conn.execute("DELETE FROM novels WHERE id = ?1", params![id])?;
    if n == 0 {
        return Err(AppError::NotFound("That novel".into()));
    }
    Ok(())
}

pub fn delete_chapter(conn: &Connection, id: i64) -> AppResult<()> {
    let n = conn.execute("DELETE FROM chapters WHERE id = ?1", params![id])?;
    if n == 0 {
        return Err(AppError::NotFound("That chapter".into()));
    }
    Ok(())
}

/// Edits a chapter's English title, number and part. `part`: `None` leaves it, `Some(None)`
/// clears it, `Some(Some(n))` sets it (anything below 1 clears it).
pub fn update_chapter_meta(
    conn: &Connection,
    id: i64,
    title_en: Option<String>,
    number: Option<i32>,
    part: Option<Option<i32>>,
) -> AppResult<Chapter> {
    let cur = load_chapter(conn, id)?;
    if cur.kind == ChapterKind::Summary && (number.is_some() || part.is_some()) {
        return Err(AppError::Invalid("The summary page has no number or part.".into()));
    }
    if number.is_some_and(|n| n < 1) {
        return Err(AppError::Invalid("Chapter number must be 1 or more.".into()));
    }
    let new_number = number.unwrap_or(cur.number);
    let new_part = match part {
        None => cur.part,
        Some(p) => p.filter(|p| *p >= 1),
    };
    let clash: i64 = conn.query_row(
        "SELECT COUNT(*) FROM chapters WHERE novel_id = ?1 AND number = ?2 AND kind = 'chapter' \
         AND COALESCE(part, 0) = COALESCE(?3, 0) AND id <> ?4",
        params![cur.novel_id, new_number, new_part, id],
        |r| r.get(0),
    )?;
    if clash > 0 {
        return Err(AppError::Invalid(
            "Another chapter already has that number and part.".into(),
        ));
    }
    conn.execute(
        "UPDATE chapters SET title_en = ?1, number = ?2, part = ?3, updated_at = datetime('now') \
         WHERE id = ?4",
        params![title_en.unwrap_or(cur.title_en), new_number, new_part, id],
    )?;
    load_chapter(conn, id)
}

/// Saves drafts. With `only_empty`, paragraphs that already have a non-empty draft for the
/// current raw version are skipped (so a background run can't overwrite what was typed).
pub fn save_drafts(conn: &mut Connection, drafts: &[DraftInput], only_empty: bool) -> AppResult<()> {
    let tx = conn.transaction()?;
    let mut touched: Vec<i64> = Vec::new();
    {
        // With `only_empty`, the conflict branch does nothing when the paragraph's current
        // version already has a non-empty draft; the statement then changes 0 rows.
        let mut upsert = tx.prepare_cached(
            "INSERT INTO drafts (paragraph_id, text, source_engine, stale, updated_at)              VALUES (?1, ?2, ?3, 0, datetime('now'))              ON CONFLICT(paragraph_id) DO UPDATE SET text = excluded.text,                source_engine = excluded.source_engine, stale = 0, updated_at = datetime('now')              WHERE ?4 = 0 OR NOT (TRIM(drafts.text) <> '' AND EXISTS(                SELECT 1 FROM paragraphs p JOIN chapters c                ON c.id = p.chapter_id AND c.raw_version = p.raw_version                WHERE p.id = drafts.paragraph_id))",
        )?;
        let mut chapter_of =
            tx.prepare_cached("SELECT chapter_id FROM paragraphs WHERE id = ?1")?;
        for d in drafts {
            let n = upsert.execute(params![d.paragraph_id, d.text, d.source_engine, only_empty])?;
            if n == 0 {
                continue;
            }
            let chapter_id: Option<i64> = chapter_of
                .query_row(params![d.paragraph_id], |r| r.get(0))
                .optional()?;
            if let Some(cid) = chapter_id {
                if !touched.contains(&cid) {
                    touched.push(cid);
                }
            }
        }
    }
    for cid in touched {
        tx.execute("UPDATE chapters SET updated_at = datetime('now') WHERE id = ?1", params![cid])?;
    }
    tx.commit()?;
    Ok(())
}

pub fn set_chapter_status(conn: &Connection, id: i64, status: ChapterStatus) -> AppResult<()> {
    let n = conn.execute(
        "UPDATE chapters SET status = ?1, updated_at = datetime('now') WHERE id = ?2",
        params![status.as_str(), id],
    )?;
    if n == 0 {
        return Err(AppError::NotFound("That chapter".into()));
    }
    Ok(())
}

pub fn next_chapter_number(conn: &Connection, novel_id: i64) -> AppResult<i32> {
    let max: Option<i32> = conn.query_row(
        "SELECT MAX(number) FROM chapters WHERE novel_id = ?1 AND kind = 'chapter'",
        params![novel_id],
        |r| r.get(0),
    )?;
    Ok(max.map_or(1, |m| m + 1))
}

pub mod commands {
    use super::*;
    use crate::db::Db;

    #[tauri::command]
    pub async fn list_novels(db: tauri::State<'_, Db>) -> Result<Vec<NovelSummary>, AppError> {
        db.with(|c| super::list_novels(c))
    }

    #[tauri::command]
    pub async fn get_novel(db: tauri::State<'_, Db>, id: i64) -> Result<Novel, AppError> {
        db.with(|c| super::get_novel(c, id))
    }

    #[tauri::command]
    pub async fn create_novel(db: tauri::State<'_, Db>, novel: NewNovel) -> Result<Novel, AppError> {
        db.with(|c| super::create_novel(c, &novel))
    }

    #[tauri::command]
    pub async fn list_chapters(
        db: tauri::State<'_, Db>,
        novel_id: Option<i64>,
        status: Option<ChapterStatus>,
    ) -> Result<Vec<ChapterRow>, AppError> {
        db.with(|c| super::list_chapters(c, novel_id, status))
    }

    #[tauri::command]
    pub async fn get_chapter(db: tauri::State<'_, Db>, id: i64) -> Result<ChapterDetail, AppError> {
        db.with(|c| super::get_chapter(c, id))
    }

    /// The splitting limit from Settings (characters, default 4000, 0 = never split).
    pub fn split_limit(conn: &Connection) -> AppResult<usize> {
        Ok(crate::db::settings::get(conn, "splitLimit")?
            .and_then(|v| v.as_u64())
            .map_or(4000, |n| n as usize))
    }

    #[tauri::command]
    pub async fn save_raw_chapter_split(
        db: tauri::State<'_, Db>,
        novel_id: i64,
        number: i32,
        title_src: String,
        url: Option<String>,
        paragraphs: Vec<String>,
    ) -> Result<Vec<Chapter>, AppError> {
        db.with(|c| {
            let limit = split_limit(c)?;
            super::save_raw_chapter_parts(c, novel_id, number, &title_src, url.as_deref(), &paragraphs, limit)
        })
    }

    #[tauri::command]
    pub async fn save_summary(
        db: tauri::State<'_, Db>,
        novel_id: i64,
        title_src: String,
        paragraphs: Vec<String>,
    ) -> Result<Chapter, AppError> {
        db.with(|c| super::save_summary(c, novel_id, &title_src, &paragraphs))
    }

    #[tauri::command]
    pub async fn get_summary(db: tauri::State<'_, Db>, novel_id: i64) -> Result<Option<Chapter>, AppError> {
        db.with(|c| super::get_summary(c, novel_id))
    }

    #[tauri::command]
    pub async fn update_novel(
        db: tauri::State<'_, Db>,
        id: i64,
        patch: NovelPatch,
    ) -> Result<Novel, AppError> {
        db.with(|c| super::update_novel(c, id, &patch))
    }

    #[tauri::command]
    pub async fn delete_novel(db: tauri::State<'_, Db>, id: i64) -> Result<(), AppError> {
        db.with(|c| super::delete_novel(c, id))
    }

    #[tauri::command]
    pub async fn delete_chapter(db: tauri::State<'_, Db>, id: i64) -> Result<(), AppError> {
        db.with(|c| super::delete_chapter(c, id))
    }

    /// `part` is read from the JSON so that `null` (clear the part) differs from leaving it out.
    #[derive(Debug, Default, Deserialize)]
    #[serde(rename_all = "camelCase", default)]
    pub struct ChapterMetaPatch {
        pub title_en: Option<String>,
        pub number: Option<i32>,
        #[serde(deserialize_with = "double_option")]
        pub part: Option<Option<i32>>,
    }

    fn double_option<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Option<i32>>, D::Error> {
        Option::<i32>::deserialize(d).map(Some)
    }

    #[tauri::command]
    pub async fn update_chapter_meta(
        db: tauri::State<'_, Db>,
        id: i64,
        patch: ChapterMetaPatch,
    ) -> Result<Chapter, AppError> {
        db.with(|c| super::update_chapter_meta(c, id, patch.title_en, patch.number, patch.part))
    }

    #[tauri::command]
    pub async fn save_drafts(
        db: tauri::State<'_, Db>,
        drafts: Vec<DraftInput>,
        only_empty: Option<bool>,
    ) -> Result<(), AppError> {
        db.with(|c| super::save_drafts(c, &drafts, only_empty.unwrap_or(false)))
    }

    #[tauri::command]
    pub async fn set_chapter_status(
        db: tauri::State<'_, Db>,
        id: i64,
        status: ChapterStatus,
    ) -> Result<(), AppError> {
        db.with(|c| super::set_chapter_status(c, id, status))
    }

    #[tauri::command]
    pub async fn next_chapter_number(db: tauri::State<'_, Db>, novel_id: i64) -> Result<i32, AppError> {
        db.with(|c| super::next_chapter_number(c, novel_id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;

    fn novel(conn: &Connection) -> i64 {
        create_novel(
            conn,
            &NewNovel {
                title_src: "测试小说".into(),
                title_en: "".into(),
                source_lang: Lang::Zh,
                site: "".into(),
                book_url_prefix: None,
            },
        )
        .unwrap()
        .id
    }

    fn strs(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn save_raw_then_get() {
        let db = Db::open_in_memory().unwrap();
        db.with(|c| {
            let nid = novel(c);
            let ch = save_raw_chapter(c, nid, 1, None, "第一章", None, &strs(&["一", "二", "三"]))?;
            let d = get_chapter(c, ch.id)?;
            assert_eq!(d.chapter.status, ChapterStatus::Raw);
            assert_eq!(d.paragraphs.len(), 3);
            for (i, p) in d.paragraphs.iter().enumerate() {
                assert_eq!(p.idx, i as i32);
                assert!(p.draft.is_none());
            }
            assert_eq!(d.paragraphs[2].text, "三");
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn regrab_keeps_drafts() {
        let db = Db::open_in_memory().unwrap();
        db.with(|c| {
            let nid = novel(c);
            let ch = save_raw_chapter(c, nid, 1, None, "T", None, &strs(&["A", "B", "C"]))?;
            let d = get_chapter(c, ch.id)?;
            save_drafts(
                c,
                &[
                    DraftInput { paragraph_id: d.paragraphs[0].id, text: "draft A".into(), source_engine: None },
                    DraftInput { paragraph_id: d.paragraphs[1].id, text: "draft B".into(), source_engine: Some("deepl".into()) },
                ],
                false,
            )?;
            save_raw_chapter(c, nid, 1, None, "T", None, &strs(&["A", "B changed", "C"]))?;
            let d = get_chapter(c, ch.id)?;
            assert_eq!(d.chapter.raw_version, 2);
            assert_eq!(d.paragraphs[0].draft.as_deref(), Some("draft A"));
            assert!(!d.paragraphs[0].stale_draft);
            assert_eq!(d.paragraphs[1].draft.as_deref(), Some("draft B"));
            assert!(d.paragraphs[1].stale_draft);
            assert!(d.paragraphs[2].draft.is_none());
            let n: i64 = c.query_row("SELECT COUNT(*) FROM drafts", [], |r| r.get(0))?;
            assert_eq!(n, 4);
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn status_counts() {
        let db = Db::open_in_memory().unwrap();
        db.with(|c| {
            let nid = novel(c);
            for (n, s) in [(1, ChapterStatus::Raw), (2, ChapterStatus::Edited), (3, ChapterStatus::Ready)] {
                let ch = save_raw_chapter(c, nid, n, None, "T", None, &strs(&["x"]))?;
                set_chapter_status(c, ch.id, s)?;
            }
            let l = list_novels(c)?;
            assert_eq!(l.len(), 1);
            assert_eq!(l[0].chapters_total, 3);
            assert_eq!(l[0].chapters_done, 2);
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn list_chapters_filters_by_status() {
        let db = Db::open_in_memory().unwrap();
        db.with(|c| {
            let nid = novel(c);
            let a = save_raw_chapter(c, nid, 1, None, "T", None, &strs(&["x"]))?;
            save_raw_chapter(c, nid, 2, None, "T", None, &strs(&["x"]))?;
            set_chapter_status(c, a.id, ChapterStatus::Drafted)?;
            assert_eq!(list_chapters(c, None, None)?.len(), 2);
            let drafted = list_chapters(c, Some(nid), Some(ChapterStatus::Drafted))?;
            assert_eq!(drafted.len(), 1);
            assert_eq!(drafted[0].chapter.id, a.id);
            assert_eq!(drafted[0].novel_title, "测试小说");
            assert!(list_chapters(c, Some(nid + 99), None)?.is_empty());
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn next_number() {
        let db = Db::open_in_memory().unwrap();
        db.with(|c| {
            let nid = novel(c);
            assert_eq!(next_chapter_number(c, nid)?, 1);
            save_raw_chapter(c, nid, 1, None, "T", None, &strs(&["x"]))?;
            save_raw_chapter(c, nid, 2, None, "T", None, &strs(&["x"]))?;
            assert_eq!(next_chapter_number(c, nid)?, 3);
            Ok(())
        })
        .unwrap();
    }

    fn long_paras(n: usize) -> Vec<String> {
        (0..n).map(|i| format!("{}{}", "字".repeat(99), i % 10)).collect()
    }

    #[test]
    fn long_chapter_saves_as_parts() {
        let db = Db::open_in_memory().unwrap();
        db.with(|c| {
            let nid = novel(c);
            let parts = save_raw_chapter_parts(c, nid, 5, "T", Some("u"), &long_paras(90), 4000)?;
            assert_eq!(parts.len(), 3);
            let ps: Vec<Option<i32>> = parts.iter().map(|p| p.part).collect();
            assert_eq!(ps, [Some(1), Some(2), Some(3)]);
            assert!(parts.iter().all(|p| p.number == 5));
            let total: usize = parts.iter().map(|p| get_chapter(c, p.id).unwrap().paragraphs.len()).sum();
            assert_eq!(total, 90);
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn short_chapter_has_no_part() {
        let db = Db::open_in_memory().unwrap();
        db.with(|c| {
            let nid = novel(c);
            let parts = save_raw_chapter_parts(c, nid, 1, "T", None, &strs(&["a", "b"]), 4000)?;
            assert_eq!(parts.len(), 1);
            assert_eq!(parts[0].part, None);
            let off = save_raw_chapter_parts(c, nid, 2, "T", None, &long_paras(90), 0)?;
            assert_eq!(off.len(), 1);
            assert_eq!(off[0].part, None);
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn regrab_carries_drafts_into_parts() {
        let db = Db::open_in_memory().unwrap();
        db.with(|c| {
            let nid = novel(c);
            let paras = long_paras(90);
            let parts = save_raw_chapter_parts(c, nid, 5, "T", None, &paras, 4000)?;
            let first = get_chapter(c, parts[0].id)?;
            save_drafts(
                c,
                &[DraftInput { paragraph_id: first.paragraphs[0].id, text: "d".into(), source_engine: None }],
                false,
            )?;
            let again = save_raw_chapter_parts(c, nid, 5, "T", None, &paras, 4000)?;
            assert_eq!(again.len(), 3);
            assert_eq!(again[0].id, parts[0].id);
            assert_eq!(again[0].raw_version, 2);
            let d = get_chapter(c, again[0].id)?;
            assert_eq!(d.paragraphs[0].draft.as_deref(), Some("d"));
            assert!(!d.paragraphs[0].stale_draft);
            // shrinking to one chapter carries the draft and drops the emptied part rows
            let one = save_raw_chapter_parts(c, nid, 5, "T", None, &paras, 0)?;
            assert_eq!(one.len(), 1);
            assert_eq!(one[0].part, None);
            assert_eq!(list_chapters(c, Some(nid), None)?.len(), 1);
            let d = get_chapter(c, one[0].id)?;
            assert_eq!(d.paragraphs[0].draft.as_deref(), Some("d"));
            assert!(!d.paragraphs[0].stale_draft);
            Ok(())
        })
        .unwrap();
    }

    fn draft_texts(c: &Connection, chapter_id: i64) -> Vec<Option<(String, bool)>> {
        get_chapter(c, chapter_id)
            .unwrap()
            .paragraphs
            .into_iter()
            .map(|p| p.draft.map(|d| (d, p.stale_draft)))
            .collect()
    }

    fn draft_all(c: &mut Connection, ids: &[i64], texts: &[String]) {
        let mut inputs = Vec::new();
        for id in ids {
            for p in get_chapter(c, *id).unwrap().paragraphs {
                inputs.push(DraftInput {
                    paragraph_id: p.id,
                    text: format!("d:{}", p.text),
                    source_engine: None,
                });
            }
        }
        assert_eq!(inputs.len(), texts.len());
        save_drafts(c, &inputs, false).unwrap();
    }

    #[test]
    fn regrab_unsplit_to_split_carries_drafts() {
        let db = Db::open_in_memory().unwrap();
        db.with(|c| {
            let nid = novel(c);
            let paras = long_paras(90);
            let one = save_raw_chapter_parts(c, nid, 5, "T", None, &paras, 0)?;
            assert_eq!(one.len(), 1);
            draft_all(c, &[one[0].id], &paras);
            let parts = save_raw_chapter_parts(c, nid, 5, "T", None, &paras, 4000)?;
            assert_eq!(parts.len(), 3);
            // The old unsplit row is gone; every paragraph kept its draft, none stale.
            assert_eq!(list_chapters(c, Some(nid), None)?.len(), 3);
            let n: i64 = c.query_row("SELECT COUNT(*) FROM drafts", [], |r| r.get(0))?;
            assert_eq!(n, 90);
            for p in &parts {
                for (i, d) in get_chapter(c, p.id)?.paragraphs.iter().enumerate() {
                    assert_eq!(d.draft.as_deref(), Some(format!("d:{}", d.text).as_str()), "{i}");
                    assert!(!d.stale_draft);
                }
            }
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn regrab_changed_limit_carries_drafts() {
        let db = Db::open_in_memory().unwrap();
        db.with(|c| {
            let nid = novel(c);
            let paras = long_paras(90);
            let parts = save_raw_chapter_parts(c, nid, 5, "T", None, &paras, 4000)?;
            let ids: Vec<i64> = parts.iter().map(|p| p.id).collect();
            draft_all(c, &ids, &paras);
            // A smaller limit gives more parts; one paragraph's text also changed.
            let mut changed = paras.clone();
            changed[10] = "新的一段".into();
            let again = save_raw_chapter_parts(c, nid, 5, "T", None, &changed, 2500)?;
            assert!(again.len() > 3);
            let mut seen = 0;
            for p in &again {
                for d in get_chapter(c, p.id)?.paragraphs {
                    let want_stale = d.text == "新的一段";
                    if want_stale {
                        // Position fallback: it got the draft of the paragraph it replaced.
                        assert_eq!(d.draft.as_deref(), Some(format!("d:{}", paras[10]).as_str()));
                    } else {
                        assert_eq!(d.draft.as_deref(), Some(format!("d:{}", d.text).as_str()));
                    }
                    assert_eq!(d.stale_draft, want_stale);
                    seen += 1;
                }
            }
            assert_eq!(seen, 90);
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn regrab_keeps_row_with_unplaceable_draft() {
        let db = Db::open_in_memory().unwrap();
        db.with(|c| {
            let nid = novel(c);
            let one = save_raw_chapter_parts(c, nid, 1, "T", None, &strs(&["A", "B", "C"]), 0)?;
            draft_all(c, &[one[0].id], &strs(&["A", "B", "C"]));
            // Two paragraphs now, split into parts: the third old draft has nowhere to go.
            let big = vec!["字".repeat(30), "字".repeat(31)];
            let new = save_raw_chapter_parts(c, nid, 1, "T", None, &big, 20)?;
            assert_eq!(new.len(), 2);
            let rows = list_chapters(c, Some(nid), None)?;
            assert_eq!(rows.len(), 3);
            let kept = draft_texts(c, one[0].id);
            assert!(kept.iter().all(|d| d.as_ref().is_some_and(|(_, stale)| *stale)));
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn regrab_is_atomic() {
        let db = Db::open_in_memory().unwrap();
        db.with(|c| {
            let nid = novel(c);
            let paras = long_paras(90);
            let one = save_raw_chapter_parts(c, nid, 5, "T", None, &paras, 0)?;
            save_drafts(
                c,
                &[DraftInput {
                    paragraph_id: get_chapter(c, one[0].id)?.paragraphs[3].id,
                    text: "boom".into(),
                    source_engine: None,
                }],
                false,
            )?;
            c.execute_batch(
                "CREATE TEMP TRIGGER fail_carry BEFORE INSERT ON drafts WHEN NEW.text = 'boom' \
                 BEGIN SELECT RAISE(ABORT, 'simulated failure'); END;",
            )?;
            let err = save_raw_chapter_parts(c, nid, 5, "T", None, &paras, 4000);
            assert!(err.is_err());
            // Nothing changed: still the one unsplit row at version 1, one draft.
            let rows = list_chapters(c, Some(nid), None)?;
            assert_eq!(rows.len(), 1);
            assert_eq!(rows[0].chapter.id, one[0].id);
            assert_eq!(rows[0].chapter.raw_version, 1);
            assert_eq!(rows[0].chapter.part, None);
            let np: i64 = c.query_row("SELECT COUNT(*) FROM paragraphs", [], |r| r.get(0))?;
            assert_eq!(np, 90);
            let nd: i64 = c.query_row("SELECT COUNT(*) FROM drafts", [], |r| r.get(0))?;
            assert_eq!(nd, 1);
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn save_drafts_only_empty_skips_existing() {
        let db = Db::open_in_memory().unwrap();
        db.with(|c| {
            let nid = novel(c);
            let ch = save_raw_chapter(c, nid, 1, None, "T", None, &strs(&["A", "B", "C"]))?;
            let ps = get_chapter(c, ch.id)?.paragraphs;
            let inp = |i: usize, t: &str| DraftInput { paragraph_id: ps[i].id, text: t.into(), source_engine: None };
            save_drafts(c, &[inp(0, "typed"), inp(1, "   ")], false)?;
            save_drafts(c, &[inp(0, "machine"), inp(1, "machine"), inp(2, "machine")], true)?;
            let d: Vec<Option<String>> =
                get_chapter(c, ch.id)?.paragraphs.into_iter().map(|p| p.draft).collect();
            assert_eq!(d[0].as_deref(), Some("typed"));
            assert_eq!(d[1].as_deref(), Some("machine"));
            assert_eq!(d[2].as_deref(), Some("machine"));
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn update_chapter_meta_rejects_number_below_one() {
        let db = Db::open_in_memory().unwrap();
        db.with(|c| {
            let nid = novel(c);
            let ch = save_raw_chapter(c, nid, 1, None, "T", None, &strs(&["A"]))?;
            assert!(update_chapter_meta(c, ch.id, None, Some(0), None).is_err());
            assert!(update_chapter_meta(c, ch.id, None, Some(-3), None).is_err());
            assert!(update_chapter_meta(c, ch.id, None, Some(2), None).is_ok());
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn delete_novel_cascades() {
        let db = Db::open_in_memory().unwrap();
        db.with(|c| {
            let nid = novel(c);
            let ch = save_raw_chapter(c, nid, 1, None, "T", None, &strs(&["x"]))?;
            let pid = get_chapter(c, ch.id)?.paragraphs[0].id;
            save_drafts(c, &[DraftInput { paragraph_id: pid, text: "d".into(), source_engine: None }], false)?;
            c.execute("INSERT INTO engine_results (paragraph_id, engine_id, text) VALUES (?1, 'e', 't')", [pid])?;
            delete_novel(c, nid)?;
            for t in ["novels", "chapters", "paragraphs", "drafts", "engine_results"] {
                let n: i64 = c.query_row(&format!("SELECT COUNT(*) FROM {t}"), [], |r| r.get(0))?;
                assert_eq!(n, 0, "{t} not empty");
            }
            assert!(matches!(delete_novel(c, nid), Err(AppError::NotFound(_))));
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn delete_chapter_leaves_others() {
        let db = Db::open_in_memory().unwrap();
        db.with(|c| {
            let nid = novel(c);
            let a = save_raw_chapter(c, nid, 1, None, "T", None, &strs(&["x"]))?;
            let b = save_raw_chapter(c, nid, 2, None, "T", None, &strs(&["y"]))?;
            delete_chapter(c, a.id)?;
            assert!(get_chapter(c, a.id).is_err());
            assert_eq!(get_chapter(c, b.id)?.paragraphs.len(), 1);
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn update_novel_patch_only_changes_given_fields() {
        let db = Db::open_in_memory().unwrap();
        db.with(|c| {
            let nid = novel(c);
            let n = get_novel(c, nid)?;
            assert_eq!(n.status, NovelStatus::InProgress);
            assert_eq!(n.chapter_type, "Chapter");
            assert!(n.wp_tags.is_empty());
            let u = update_novel(
                c,
                nid,
                &NovelPatch {
                    acronym: Some("tcsay".into()),
                    wp_tags: Some(vec!["a".into(), "b".into()]),
                    status: Some(NovelStatus::Complete),
                    ..Default::default()
                },
            )?;
            assert_eq!(u.acronym, "tcsay");
            assert_eq!(u.wp_tags, ["a", "b"]);
            assert_eq!(u.status, NovelStatus::Complete);
            assert_eq!(u.title_src, n.title_src);
            assert_eq!(u.title_en, n.title_en);
            assert_eq!(u.chapter_type, "Chapter");
            assert_eq!(u.wp_category, "");
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn update_chapter_meta_rejects_duplicate_number_part() {
        let db = Db::open_in_memory().unwrap();
        db.with(|c| {
            let nid = novel(c);
            let a = save_raw_chapter(c, nid, 1, None, "T", None, &strs(&["x"]))?;
            let b = save_raw_chapter(c, nid, 2, None, "T", None, &strs(&["y"]))?;
            let err = update_chapter_meta(c, b.id, None, Some(1), None).unwrap_err();
            assert!(matches!(err, AppError::Invalid(_)));
            let ok = update_chapter_meta(c, b.id, Some("Hi".into()), Some(1), Some(Some(2)))?;
            assert_eq!((ok.title_en.as_str(), ok.number, ok.part), ("Hi", 1, Some(2)));
            let cleared = update_chapter_meta(c, ok.id, None, Some(3), Some(None))?;
            assert_eq!(cleared.part, None);
            assert_eq!(get_chapter(c, a.id)?.chapter.number, 1);
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn summary_counts_and_numbering() {
        let db = Db::open_in_memory().unwrap();
        db.with(|c| {
            let nid = novel(c);
            save_raw_chapter(c, nid, 1, None, "一", None, &strs(&["a"]))?;
            save_raw_chapter(c, nid, 2, None, "二", None, &strs(&["b"]))?;
            save_summary(c, nid, "简介", &strs(&["intro"]))?;
            let n = list_novels(c)?;
            assert_eq!(n[0].chapters_total, 2);
            assert_eq!(next_chapter_number(c, nid)?, 3);
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn summary_only_novel_counts_zero_next_is_one() {
        let db = Db::open_in_memory().unwrap();
        db.with(|c| {
            let nid = novel(c);
            save_summary(c, nid, "简介", &strs(&["intro"]))?;
            assert_eq!(list_novels(c)?[0].chapters_total, 0);
            assert_eq!(next_chapter_number(c, nid)?, 1);
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn summary_and_chapter_zero_coexist() {
        let db = Db::open_in_memory().unwrap();
        db.with(|c| {
            let nid = novel(c);
            let s = save_summary(c, nid, "简介", &strs(&["intro"]))?;
            let z = save_raw_chapter(c, nid, 0, None, "序章", None, &strs(&["prologue"]))?;
            assert_ne!(s.id, z.id);
            assert_eq!((s.kind, z.kind), (ChapterKind::Summary, ChapterKind::Chapter));
            let z2 = save_raw_chapter(c, nid, 0, None, "序章", None, &strs(&["prologue 2"]))?;
            assert_eq!(z2.id, z.id);
            let s2 = get_summary(c, nid)?.unwrap();
            assert_eq!(s2.raw_version, 1);
            assert_eq!(get_chapter(c, s.id)?.paragraphs[0].text, "intro");
            // split saves for chapter 0 leave the summary alone too
            save_raw_chapter_parts(c, nid, 0, "序章", None, &strs(&["x"]), 0)?;
            assert!(get_summary(c, nid)?.is_some());
            let n: i64 = c.query_row("SELECT COUNT(*) FROM chapters", [], |r| r.get(0))?;
            assert_eq!(n, 2);
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn deleting_novel_deletes_its_summary() {
        let db = Db::open_in_memory().unwrap();
        db.with(|c| {
            let nid = novel(c);
            save_raw_chapter(c, nid, 1, None, "T", None, &strs(&["x"]))?;
            save_summary(c, nid, "简介", &strs(&["A"]))?;
            delete_novel(c, nid)?;
            let n: i64 = c.query_row("SELECT COUNT(*) FROM chapters WHERE novel_id = ?1", [nid], |r| r.get(0))?;
            assert_eq!(n, 0);
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn save_summary_twice_replaces_text_keeps_row() {
        let db = Db::open_in_memory().unwrap();
        db.with(|c| {
            let nid = novel(c);
            let s = save_summary(c, nid, "简介", &strs(&["A", "B"]))?;
            let d = get_chapter(c, s.id)?;
            save_drafts(
                c,
                &[
                    DraftInput { paragraph_id: d.paragraphs[0].id, text: "draft A".into(), source_engine: None },
                    DraftInput { paragraph_id: d.paragraphs[1].id, text: "draft B".into(), source_engine: None },
                ],
                false,
            )?;
            let s2 = save_summary(c, nid, "简介", &strs(&["A", "B changed"]))?;
            assert_eq!(s2.id, s.id);
            assert_eq!(s2.raw_version, 2);
            let d = get_chapter(c, s.id)?;
            assert_eq!(d.paragraphs[0].draft.as_deref(), Some("draft A"));
            assert!(!d.paragraphs[0].stale_draft);
            assert_eq!(d.paragraphs[1].draft.as_deref(), Some("draft B"));
            assert!(d.paragraphs[1].stale_draft);
            let n: i64 = c.query_row("SELECT COUNT(*) FROM chapters WHERE kind = 'summary'", [], |r| r.get(0))?;
            assert_eq!(n, 1);
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn summary_lists_first() {
        let db = Db::open_in_memory().unwrap();
        db.with(|c| {
            let nid = novel(c);
            let s = save_summary(c, nid, "简介", &strs(&["intro"]))?;
            let ch = save_raw_chapter(c, nid, 1, None, "一", None, &strs(&["a"]))?;
            c.execute("UPDATE chapters SET updated_at = '2099-01-01 00:00:00' WHERE id = ?1", [ch.id])?;
            c.execute("UPDATE chapters SET updated_at = '2000-01-01 00:00:00' WHERE id = ?1", [s.id])?;
            let rows = list_chapters(c, Some(nid), None)?;
            assert_eq!(rows[0].chapter.id, s.id);
            assert_eq!(rows[1].chapter.id, ch.id);
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn summary_meta_is_locked() {
        let db = Db::open_in_memory().unwrap();
        db.with(|c| {
            let nid = novel(c);
            let s = save_summary(c, nid, "简介", &strs(&["intro"]))?;
            assert!(matches!(update_chapter_meta(c, s.id, None, Some(5), None), Err(AppError::Invalid(_))));
            assert!(matches!(update_chapter_meta(c, s.id, None, None, Some(Some(2))), Err(AppError::Invalid(_))));
            let u = update_chapter_meta(c, s.id, Some("Summary".into()), None, None)?;
            assert_eq!((u.title_en.as_str(), u.number, u.part), ("Summary", 0, None));
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn get_summary_none_then_some() {
        let db = Db::open_in_memory().unwrap();
        db.with(|c| {
            let nid = novel(c);
            assert!(get_summary(c, nid)?.is_none());
            save_raw_chapter(c, nid, 0, None, "序章", None, &strs(&["p"]))?;
            assert!(get_summary(c, nid)?.is_none());
            let s = save_summary(c, nid, "简介", &strs(&["intro"]))?;
            assert_eq!(get_summary(c, nid)?.unwrap().id, s.id);
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn deleting_summary_keeps_chapters() {
        let db = Db::open_in_memory().unwrap();
        db.with(|c| {
            let nid = novel(c);
            save_raw_chapter(c, nid, 1, None, "一", None, &strs(&["a"]))?;
            let s = save_summary(c, nid, "简介", &strs(&["intro"]))?;
            delete_chapter(c, s.id)?;
            assert!(get_summary(c, nid)?.is_none());
            assert_eq!(list_novels(c)?[0].chapters_total, 1);
            assert_eq!(next_chapter_number(c, nid)?, 2);
            Ok(())
        })
        .unwrap();
    }
}
