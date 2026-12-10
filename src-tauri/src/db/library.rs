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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NovelStatus {
    Preview,
    InProgress,
    Complete,
    Inactive,
}

impl NovelStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            NovelStatus::Preview => "preview",
            NovelStatus::InProgress => "inProgress",
            NovelStatus::Complete => "complete",
            NovelStatus::Inactive => "inactive",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "preview" => NovelStatus::Preview,
            "inProgress" => NovelStatus::InProgress,
            "complete" => NovelStatus::Complete,
            "inactive" => NovelStatus::Inactive,
            _ => return None,
        })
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ChapterStatus {
    Raw,
    Drafted,
    Edited,
    Proofread,
    Ready,
}

impl ChapterStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            ChapterStatus::Raw => "raw",
            ChapterStatus::Drafted => "drafted",
            ChapterStatus::Edited => "edited",
            ChapterStatus::Proofread => "proofread",
            ChapterStatus::Ready => "ready",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "raw" => ChapterStatus::Raw,
            "drafted" => ChapterStatus::Drafted,
            "edited" => ChapterStatus::Edited,
            "proofread" => ChapterStatus::Proofread,
            "ready" => ChapterStatus::Ready,
            _ => return None,
        })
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
     chapters.part";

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
           (SELECT COUNT(*) FROM chapters c WHERE c.novel_id = novels.id), \
           (SELECT COUNT(*) FROM chapters c WHERE c.novel_id = novels.id \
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
         ORDER BY chapters.updated_at DESC, chapters.id DESC"
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params![novel_id, status.map(|s| s.as_str())], |row| {
        Ok(ChapterRow { chapter: chapter_from_row(row, 0)?, novel_title: row.get(10)? })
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

pub fn save_raw_chapter(
    conn: &mut Connection,
    novel_id: i64,
    number: i32,
    part: Option<i32>,
    title_src: &str,
    url: Option<&str>,
    paragraphs: &[String],
) -> AppResult<Chapter> {
    let part = part.filter(|p| *p >= 1);
    let tx = conn.transaction()?;
    get_novel(&tx, novel_id)?;
    let existing: Option<(i64, i32)> = tx
        .query_row(
            "SELECT id, raw_version FROM chapters \
             WHERE novel_id = ?1 AND number = ?2 AND COALESCE(part, 0) = COALESCE(?3, 0)",
            params![novel_id, number, part],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;

    let chapter_id = match existing {
        None => {
            tx.execute(
                "INSERT INTO chapters (novel_id, number, part, title_src, url, status, raw_version) \
                 VALUES (?1, ?2, ?3, ?4, ?5, 'raw', 1)",
                params![novel_id, number, part, title_src, url],
            )?;
            let id = tx.last_insert_rowid();
            for (i, text) in paragraphs.iter().enumerate() {
                tx.execute(
                    "INSERT INTO paragraphs (chapter_id, raw_version, idx, text) VALUES (?1, 1, ?2, ?3)",
                    params![id, i as i64, text],
                )?;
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
            for (i, text) in paragraphs.iter().enumerate() {
                let idx = i as i64;
                tx.execute(
                    "INSERT INTO paragraphs (chapter_id, raw_version, idx, text) VALUES (?1, ?2, ?3, ?4)",
                    params![id, new_v, idx, text],
                )?;
                let new_pid = tx.last_insert_rowid();
                let old: Option<(String, String, Option<String>, i64)> = tx
                    .query_row(
                        "SELECT p.text, d.text, d.source_engine, d.stale FROM paragraphs p \
                         JOIN drafts d ON d.paragraph_id = p.id \
                         WHERE p.chapter_id = ?1 AND p.raw_version = ?2 AND p.idx = ?3",
                        params![id, old_v, idx],
                        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
                    )
                    .optional()?;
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
    let chapter = load_chapter(&tx, chapter_id)?;
    tx.commit()?;
    Ok(chapter)
}

/// Saves a chapter, splitting it into parts at paragraph boundaries when its text is longer
/// than `limit` (0 = never split). A chapter that fits has no part. Re-saving carries drafts
/// over paragraph by paragraph. Parts left from an earlier split that no longer exist are
/// removed when they hold no drafts; otherwise they're kept with their drafts marked stale.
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
    let mut saved = Vec::with_capacity(groups.len());
    for (i, group) in groups.iter().enumerate() {
        let part = if single { None } else { Some(i as i32 + 1) };
        saved.push(save_raw_chapter(conn, novel_id, number, part, title_src, url, group)?);
    }

    let keep: Vec<i64> = saved.iter().map(|c| c.id).collect();
    let others: Vec<(i64, i32)> = {
        let mut stmt = conn.prepare(
            "SELECT id, raw_version FROM chapters WHERE novel_id = ?1 AND number = ?2",
        )?;
        let rows = stmt.query_map(params![novel_id, number], |r| Ok((r.get(0)?, r.get(1)?)))?;
        rows.collect::<Result<Vec<_>, _>>()?
    };
    for (id, raw_version) in others.into_iter().filter(|(id, _)| !keep.contains(id)) {
        let drafts: i64 = conn.query_row(
            "SELECT COUNT(*) FROM drafts d JOIN paragraphs p ON p.id = d.paragraph_id \
             WHERE p.chapter_id = ?1",
            params![id],
            |r| r.get(0),
        )?;
        if drafts == 0 {
            conn.execute("DELETE FROM chapters WHERE id = ?1", params![id])?;
        } else {
            conn.execute(
                "UPDATE drafts SET stale = 1 WHERE paragraph_id IN \
                 (SELECT id FROM paragraphs WHERE chapter_id = ?1 AND raw_version = ?2)",
                params![id, raw_version],
            )?;
        }
    }
    Ok(saved)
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
    let new_number = number.unwrap_or(cur.number);
    let new_part = match part {
        None => cur.part,
        Some(p) => p.filter(|p| *p >= 1),
    };
    let clash: i64 = conn.query_row(
        "SELECT COUNT(*) FROM chapters WHERE novel_id = ?1 AND number = ?2 \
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

pub fn save_drafts(conn: &mut Connection, drafts: &[DraftInput]) -> AppResult<()> {
    let tx = conn.transaction()?;
    for d in drafts {
        let n = tx.execute(
            "INSERT INTO drafts (paragraph_id, text, source_engine, stale, updated_at) \
             VALUES (?1, ?2, ?3, 0, datetime('now')) \
             ON CONFLICT(paragraph_id) DO UPDATE SET text = excluded.text, \
               source_engine = excluded.source_engine, stale = 0, updated_at = datetime('now')",
            params![d.paragraph_id, d.text, d.source_engine],
        )?;
        debug_assert!(n > 0);
        tx.execute(
            "UPDATE chapters SET updated_at = datetime('now') \
             WHERE id = (SELECT chapter_id FROM paragraphs WHERE id = ?1)",
            params![d.paragraph_id],
        )?;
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
        "SELECT MAX(number) FROM chapters WHERE novel_id = ?1",
        params![novel_id],
        |r| r.get(0),
    )?;
    Ok(max.map_or(1, |m| m + 1))
}

pub mod commands {
    use super::*;
    use crate::db::Db;

    #[tauri::command]
    pub fn list_novels(db: tauri::State<'_, Db>) -> Result<Vec<NovelSummary>, AppError> {
        db.with(|c| super::list_novels(c))
    }

    #[tauri::command]
    pub fn create_novel(db: tauri::State<'_, Db>, novel: NewNovel) -> Result<Novel, AppError> {
        db.with(|c| super::create_novel(c, &novel))
    }

    #[tauri::command]
    pub fn list_chapters(
        db: tauri::State<'_, Db>,
        novel_id: Option<i64>,
        status: Option<ChapterStatus>,
    ) -> Result<Vec<ChapterRow>, AppError> {
        db.with(|c| super::list_chapters(c, novel_id, status))
    }

    #[tauri::command]
    pub fn get_chapter(db: tauri::State<'_, Db>, id: i64) -> Result<ChapterDetail, AppError> {
        db.with(|c| super::get_chapter(c, id))
    }

    #[tauri::command]
    pub fn save_raw_chapter(
        db: tauri::State<'_, Db>,
        novel_id: i64,
        number: i32,
        part: Option<i32>,
        title_src: String,
        url: Option<String>,
        paragraphs: Vec<String>,
    ) -> Result<Chapter, AppError> {
        db.with(|c| {
            super::save_raw_chapter(c, novel_id, number, part, &title_src, url.as_deref(), &paragraphs)
        })
    }

    /// The splitting limit from Settings (characters, default 4000, 0 = never split).
    pub fn split_limit(conn: &Connection) -> AppResult<usize> {
        Ok(crate::db::settings::get(conn, "splitLimit")?
            .and_then(|v| v.as_u64())
            .map_or(4000, |n| n as usize))
    }

    #[tauri::command]
    pub fn save_raw_chapter_split(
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
    pub fn update_novel(
        db: tauri::State<'_, Db>,
        id: i64,
        patch: NovelPatch,
    ) -> Result<Novel, AppError> {
        db.with(|c| super::update_novel(c, id, &patch))
    }

    #[tauri::command]
    pub fn delete_novel(db: tauri::State<'_, Db>, id: i64) -> Result<(), AppError> {
        db.with(|c| super::delete_novel(c, id))
    }

    #[tauri::command]
    pub fn delete_chapter(db: tauri::State<'_, Db>, id: i64) -> Result<(), AppError> {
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
    pub fn update_chapter_meta(
        db: tauri::State<'_, Db>,
        id: i64,
        patch: ChapterMetaPatch,
    ) -> Result<Chapter, AppError> {
        db.with(|c| super::update_chapter_meta(c, id, patch.title_en, patch.number, patch.part))
    }

    #[tauri::command]
    pub fn save_drafts(db: tauri::State<'_, Db>, drafts: Vec<DraftInput>) -> Result<(), AppError> {
        db.with(|c| super::save_drafts(c, &drafts))
    }

    #[tauri::command]
    pub fn set_chapter_status(
        db: tauri::State<'_, Db>,
        id: i64,
        status: ChapterStatus,
    ) -> Result<(), AppError> {
        db.with(|c| super::set_chapter_status(c, id, status))
    }

    #[tauri::command]
    pub fn next_chapter_number(db: tauri::State<'_, Db>, novel_id: i64) -> Result<i32, AppError> {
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
            )?;
            let again = save_raw_chapter_parts(c, nid, 5, "T", None, &paras, 4000)?;
            assert_eq!(again.len(), 3);
            assert_eq!(again[0].id, parts[0].id);
            assert_eq!(again[0].raw_version, 2);
            let d = get_chapter(c, again[0].id)?;
            assert_eq!(d.paragraphs[0].draft.as_deref(), Some("d"));
            assert!(!d.paragraphs[0].stale_draft);
            // shrinking to one chapter: the old part rows with a draft stay (stale), empty ones go
            let one = save_raw_chapter_parts(c, nid, 5, "T", None, &paras, 0)?;
            assert_eq!(one.len(), 1);
            assert_eq!(one[0].part, None);
            let rows = list_chapters(c, Some(nid), None)?;
            assert_eq!(rows.len(), 2);
            let kept = get_chapter(c, parts[0].id)?;
            assert!(kept.paragraphs[0].stale_draft);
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
            save_drafts(c, &[DraftInput { paragraph_id: pid, text: "d".into(), source_engine: None }])?;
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
}
