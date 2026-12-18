//! Export one chapter as .docx, .txt or .md.

use std::path::{Path, PathBuf};

use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

use crate::db::library;
use crate::engines::registry::Registry;
use crate::error::{AppError, AppResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ExportMode {
    OneFile,
    Split,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ExportFormat {
    Docx,
    Txt,
    Md,
}

impl ExportFormat {
    pub fn ext(self) -> &'static str {
        match self {
            ExportFormat::Docx => "docx",
            ExportFormat::Txt => "txt",
            ExportFormat::Md => "md",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Variant {
    pub file_label: String,
    pub heading: String,
    pub paragraphs: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExportDoc {
    pub number: i32,
    pub kind: library::ChapterKind,
    pub title: String,
    pub variants: Vec<Variant>,
}

/// Replace characters invalid in Windows file names with '_' and trim trailing dots/spaces.
pub fn sanitize_filename(s: &str) -> String {
    let replaced: String = s
        .chars()
        .map(|c| {
            if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || c.is_control() {
                '_'
            } else {
                c
            }
        })
        .collect();
    replaced.trim_end_matches(['.', ' ']).to_string()
}

pub fn load_export_doc(conn: &Connection, registry: &Registry, chapter_id: i64) -> AppResult<ExportDoc> {
    let detail = library::get_chapter(conn, chapter_id)?;
    let ch = &detail.chapter;
    let title = if ch.title_en.is_empty() { ch.title_src.clone() } else { ch.title_en.clone() };
    let mut variants = vec![Variant {
        file_label: "raw".into(),
        heading: "Raw".into(),
        paragraphs: detail.paragraphs.iter().map(|p| p.text.clone()).collect(),
    }];
    let drafts: Vec<String> = detail.paragraphs.iter().filter_map(|p| p.draft.clone()).collect();
    if !drafts.is_empty() {
        variants.push(Variant { file_label: "draft".into(), heading: "Draft".into(), paragraphs: drafts });
    }

    let mut stmt = conn.prepare(
        "SELECT er.engine_id, er.text FROM engine_results er \
         JOIN paragraphs p ON p.id = er.paragraph_id \
         WHERE p.chapter_id = ?1 AND p.raw_version = ?2 \
         ORDER BY er.engine_id ASC, p.idx ASC",
    )?;
    let rows = stmt.query_map(params![chapter_id, ch.raw_version], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
    })?;
    let mut by_engine: Vec<(String, Vec<String>)> = Vec::new();
    for row in rows {
        let (engine, text) = row?;
        match by_engine.last_mut() {
            Some((e, v)) if *e == engine => v.push(text),
            _ => by_engine.push((engine, vec![text])),
        }
    }
    for (engine, paragraphs) in by_engine {
        let name = registry.get(&engine).map(|e| e.display_name().to_string()).unwrap_or(engine);
        variants.push(Variant { file_label: name.clone(), heading: name, paragraphs });
    }
    Ok(ExportDoc { number: ch.number, kind: ch.kind, title, variants })
}

fn write_docx(path: &Path, items: &[(String, bool)]) -> AppResult<()> {
    use docx_rs::{Docx, Paragraph, Run};
    let mut docx = Docx::new();
    for (text, heading) in items {
        let run = Run::new().add_text(text);
        let run = if *heading { run.bold().size(32) } else { run };
        docx = docx.add_paragraph(Paragraph::new().add_run(run));
    }
    let file = std::fs::File::create(path)?;
    docx.build().pack(file).map_err(|e| AppError::Io(e.to_string()))?;
    Ok(())
}

fn write_one(path: &Path, format: ExportFormat, items: &[(String, bool)], text: &str) -> AppResult<()> {
    match format {
        ExportFormat::Docx => write_docx(path, items),
        _ => Ok(std::fs::write(path, text)?),
    }
}

pub fn write_export(
    doc: &ExportDoc,
    mode: ExportMode,
    format: ExportFormat,
    dir: &Path,
) -> AppResult<Vec<PathBuf>> {
    std::fs::create_dir_all(dir)?;
    let base = match doc.kind {
        library::ChapterKind::Summary if doc.title.is_empty() => "Summary".to_string(),
        library::ChapterKind::Summary => format!("Summary - {}", doc.title),
        library::ChapterKind::Chapter => format!("Ch{} - {}", doc.number, doc.title),
    };
    let ext = format.ext();
    let mut written = Vec::new();
    match mode {
        ExportMode::OneFile => {
            let path = dir.join(format!("{}.{ext}", sanitize_filename(&base)));
            let mut items: Vec<(String, bool)> = Vec::new();
            let mut sections: Vec<String> = Vec::new();
            for v in &doc.variants {
                items.push((v.heading.clone(), true));
                items.extend(v.paragraphs.iter().map(|p| (p.clone(), false)));
                let body = v.paragraphs.join("\n\n");
                sections.push(match format {
                    ExportFormat::Md => format!("## {}\n\n{}", v.heading, body),
                    _ => format!("{}\n\n{}", v.heading, body),
                });
            }
            let sep = if format == ExportFormat::Md { "\n\n" } else { "\n\n\n" };
            write_one(&path, format, &items, &sections.join(sep))?;
            written.push(path);
        }
        ExportMode::Split => {
            for v in &doc.variants {
                let stem = sanitize_filename(&format!("{base} - {}", v.file_label));
                let path = dir.join(format!("{stem}.{ext}"));
                let items: Vec<(String, bool)> = v.paragraphs.iter().map(|p| (p.clone(), false)).collect();
                let body = v.paragraphs.join("\n\n");
                let text = if format == ExportFormat::Md {
                    format!("# {}\n\n{}", doc.title, body)
                } else {
                    body
                };
                write_one(&path, format, &items, &text)?;
                written.push(path);
            }
        }
    }
    Ok(written)
}

pub fn chapter_as_text(conn: &Connection, chapter_id: i64) -> AppResult<String> {
    let detail = library::get_chapter(conn, chapter_id)?;
    let drafts: Vec<String> = detail.paragraphs.into_iter().filter_map(|p| p.draft).collect();
    Ok(drafts.join("\n\n"))
}

pub mod commands {
    use super::*;

    #[tauri::command]
    pub fn export_chapter(
        db: tauri::State<'_, crate::db::Db>,
        registry: tauri::State<'_, std::sync::Arc<Registry>>,
        chapter_id: i64,
        mode: ExportMode,
        format: ExportFormat,
        dir: String,
    ) -> Result<Vec<String>, AppError> {
        let doc = db.with(|c| super::load_export_doc(c, &registry, chapter_id))?;
        let paths = super::write_export(&doc, mode, format, Path::new(&dir))?;
        Ok(paths.into_iter().map(|p| p.to_string_lossy().into_owned()).collect())
    }

    #[tauri::command]
    pub fn chapter_as_text(
        db: tauri::State<'_, crate::db::Db>,
        chapter_id: i64,
    ) -> Result<String, AppError> {
        db.with(|c| super::chapter_as_text(c, chapter_id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::library::{DraftInput, NewNovel};
    use crate::db::Db;
    use crate::engines::langs::Lang;

    fn reg() -> Registry {
        Registry::new(Registry::default_engines())
    }

    fn fixture(conn: &mut Connection) -> i64 {
        let novel = library::create_novel(
            conn,
            &NewNovel {
                title_src: "测试小说".into(),
                title_en: "".into(),
                source_lang: Lang::Zh,
                site: "".into(),
                book_url_prefix: None,
            },
        )
        .unwrap();
        let ch = library::save_raw_chapter(conn, novel.id, 3, None, "测试", None, &["甲".into(), "乙".into()])
            .unwrap();
        conn.execute("UPDATE chapters SET title_en = 'The Test' WHERE id = ?1", params![ch.id]).unwrap();
        let d = library::get_chapter(conn, ch.id).unwrap();
        library::save_drafts(
            conn,
            &[DraftInput { paragraph_id: d.paragraphs[0].id, text: "A".into(), source_engine: None }],
            false,
        )
        .unwrap();
        for (engine, texts) in [("google_free", ["GA", "GB"]), ("deepl", ["DA", "DB"])] {
            for (p, t) in d.paragraphs.iter().zip(texts) {
                conn.execute(
                    "INSERT INTO engine_results (paragraph_id, engine_id, text) VALUES (?1, ?2, ?3)",
                    params![p.id, engine, t],
                )
                .unwrap();
            }
        }
        ch.id
    }

    #[test]
    fn export_split_makes_one_file_per_variant() {
        let db = Db::open_in_memory().unwrap();
        let doc = db.with(|c| { let id = fixture(c); load_export_doc(c, &reg(), id) }).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let paths = write_export(&doc, ExportMode::Split, ExportFormat::Txt, dir.path()).unwrap();
        let names: Vec<String> =
            paths.iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
        assert_eq!(
            names,
            vec![
                "Ch3 - The Test - raw.txt",
                "Ch3 - The Test - draft.txt",
                "Ch3 - The Test - DeepL.txt",
                "Ch3 - The Test - Google Translate.txt",
            ]
        );
        assert!(paths.iter().all(|p| p.exists()));
        assert_eq!(std::fs::read_to_string(&paths[0]).unwrap(), "甲\n\n乙");
    }

    #[test]
    fn export_one_file_has_sections_in_order() {
        let db = Db::open_in_memory().unwrap();
        let doc = db.with(|c| { let id = fixture(c); load_export_doc(c, &reg(), id) }).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let paths = write_export(&doc, ExportMode::OneFile, ExportFormat::Md, dir.path()).unwrap();
        assert_eq!(paths.len(), 1);
        assert_eq!(paths[0].file_name().unwrap().to_string_lossy(), "Ch3 - The Test.md");
        let s = std::fs::read_to_string(&paths[0]).unwrap();
        let pos = |h: &str| s.find(h).unwrap_or_else(|| panic!("missing {h}"));
        assert!(pos("## Raw") < pos("## Draft"));
        assert!(pos("## Draft") < pos("## DeepL"));
        assert!(pos("## DeepL") < pos("## Google Translate"));
    }

    #[test]
    fn export_docx_writes_file() {
        let db = Db::open_in_memory().unwrap();
        let doc = db.with(|c| { let id = fixture(c); load_export_doc(c, &reg(), id) }).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let paths = write_export(&doc, ExportMode::OneFile, ExportFormat::Docx, dir.path()).unwrap();
        assert!(std::fs::metadata(&paths[0]).unwrap().len() > 0);
    }

    #[test]
    fn export_names_strip_invalid_chars() {
        assert_eq!(sanitize_filename("a<b>:c\"d/e\\f|g?h*"), "a_b__c_d_e_f_g_h_");
        let doc = ExportDoc {
            number: 1,
            kind: library::ChapterKind::Chapter,
            title: "Who? Me.".into(),
            variants: vec![Variant { file_label: "raw".into(), heading: "Raw".into(), paragraphs: vec!["x".into()] }],
        };
        let dir = tempfile::tempdir().unwrap();
        let paths = write_export(&doc, ExportMode::OneFile, ExportFormat::Txt, dir.path()).unwrap();
        let stem = paths[0].file_stem().unwrap().to_string_lossy().into_owned();
        assert!(!stem.contains('?'));
        assert!(!stem.ends_with('.'));
    }

    #[test]
    fn summary_export_file_is_named_summary() {
        let db = Db::open_in_memory().unwrap();
        let (doc_s, doc_c) = db
            .with(|c| {
                let id = fixture(c);
                let novel_id = library::get_chapter(c, id)?.chapter.novel_id;
                let s = library::save_summary(c, novel_id, "简介", &["内容".into()])?;
                Ok((load_export_doc(c, &reg(), s.id)?, load_export_doc(c, &reg(), id)?))
            })
            .unwrap();
        assert_eq!(doc_s.kind, library::ChapterKind::Summary);
        let dir = tempfile::tempdir().unwrap();
        let paths = write_export(&doc_s, ExportMode::OneFile, ExportFormat::Txt, dir.path()).unwrap();
        let name = paths[0].file_name().unwrap().to_string_lossy().into_owned();
        assert!(name.starts_with("Summary"), "{name}");
        assert!(!name.contains("Ch0"), "{name}");
        let mut empty = doc_s.clone();
        empty.title = String::new();
        let p = write_export(&empty, ExportMode::OneFile, ExportFormat::Txt, dir.path()).unwrap();
        assert_eq!(p[0].file_name().unwrap().to_string_lossy(), "Summary.txt");
        let p = write_export(&doc_c, ExportMode::OneFile, ExportFormat::Txt, dir.path()).unwrap();
        assert!(p[0].file_name().unwrap().to_string_lossy().starts_with("Ch3 - "));
    }

    #[test]
    fn chapter_as_text_joins_drafts() {
        let db = Db::open_in_memory().unwrap();
        let s = db.with(|c| { let id = fixture(c); chapter_as_text(c, id) }).unwrap();
        assert_eq!(s, "A");
    }
}
