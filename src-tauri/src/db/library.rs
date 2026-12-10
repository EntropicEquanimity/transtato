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
     novels.book_url_prefix, COALESCE(novels.updated_at, '')";

const CHAPTER_COLS: &str =
    "chapters.id, chapters.novel_id, chapters.number, chapters.title_src, chapters.title_en, \
     chapters.url, chapters.status, chapters.raw_version, COALESCE(chapters.updated_at, '')";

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
    Ok(Novel {
        id: row.get(o)?,
        title_src: row.get(o + 1)?,
        title_en: row.get(o + 2)?,
        source_lang: Lang::parse(&lang).ok_or_else(|| bad_value(format!("unknown language {lang}")))?,
        site: row.get(o + 4)?,
        book_url_prefix: row.get(o + 5)?,
        updated_at: row.get(o + 6)?,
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
            chapters_total: row.get(7)?,
            chapters_done: row.get(8)?,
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
        Ok(ChapterRow { chapter: chapter_from_row(row, 0)?, novel_title: row.get(9)? })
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
    title_src: &str,
    url: Option<&str>,
    paragraphs: &[String],
) -> AppResult<Chapter> {
    let tx = conn.transaction()?;
    get_novel(&tx, novel_id)?;
    let existing: Option<(i64, i32)> = tx
        .query_row(
            "SELECT id, raw_version FROM chapters WHERE novel_id = ?1 AND number = ?2",
            params![novel_id, number],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;

    let chapter_id = match existing {
        None => {
            tx.execute(
                "INSERT INTO chapters (novel_id, number, title_src, url, status, raw_version) \
                 VALUES (?1, ?2, ?3, ?4, 'raw', 1)",
                params![novel_id, number, title_src, url],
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
        title_src: String,
        url: Option<String>,
        paragraphs: Vec<String>,
    ) -> Result<Chapter, AppError> {
        db.with(|c| super::save_raw_chapter(c, novel_id, number, &title_src, url.as_deref(), &paragraphs))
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
            let ch = save_raw_chapter(c, nid, 1, "第一章", None, &strs(&["一", "二", "三"]))?;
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
            let ch = save_raw_chapter(c, nid, 1, "T", None, &strs(&["A", "B", "C"]))?;
            let d = get_chapter(c, ch.id)?;
            save_drafts(
                c,
                &[
                    DraftInput { paragraph_id: d.paragraphs[0].id, text: "draft A".into(), source_engine: None },
                    DraftInput { paragraph_id: d.paragraphs[1].id, text: "draft B".into(), source_engine: Some("deepl".into()) },
                ],
            )?;
            save_raw_chapter(c, nid, 1, "T", None, &strs(&["A", "B changed", "C"]))?;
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
                let ch = save_raw_chapter(c, nid, n, "T", None, &strs(&["x"]))?;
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
            let a = save_raw_chapter(c, nid, 1, "T", None, &strs(&["x"]))?;
            save_raw_chapter(c, nid, 2, "T", None, &strs(&["x"]))?;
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
            save_raw_chapter(c, nid, 1, "T", None, &strs(&["x"]))?;
            save_raw_chapter(c, nid, 2, "T", None, &strs(&["x"]))?;
            assert_eq!(next_chapter_number(c, nid)?, 3);
            Ok(())
        })
        .unwrap();
    }
}
