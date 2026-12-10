//! Import chapters from .txt, .docx and .epub files.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportedChapter {
    pub title: String,
    pub paragraphs: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportResult {
    pub title: Option<String>,
    pub chapters: Vec<ImportedChapter>,
}

fn damaged() -> AppError {
    AppError::Invalid("Couldn't read this file. It may be damaged.".into())
}

fn file_stem(path: &Path) -> String {
    path.file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Split on blank lines; if the text has no blank line, split on single newlines.
pub fn split_paragraphs(text: &str) -> Vec<String> {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<&str> = text.trim().lines().map(|l| l.trim()).collect();
    let has_blank = lines.iter().any(|l| l.is_empty());
    let mut out = Vec::new();
    if has_blank {
        let mut cur: Vec<&str> = Vec::new();
        for line in lines.iter().chain(std::iter::once(&"")) {
            if line.is_empty() {
                if !cur.is_empty() {
                    out.push(cur.join("\n"));
                    cur.clear();
                }
            } else {
                cur.push(line);
            }
        }
    } else {
        out.extend(lines.iter().map(|l| l.to_string()));
    }
    out
}

const BREAK: char = '\u{0}';

fn decode_entities(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(pos) = rest.find('&') {
        out.push_str(&rest[..pos]);
        let after = &rest[pos + 1..];
        let decoded = after.find(';').filter(|&e| e <= 10).and_then(|end| {
            let name = &after[..end];
            let ch = match name {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                "nbsp" => Some('\u{a0}'),
                _ => {
                    let num = name.strip_prefix('#')?;
                    let code = match num.strip_prefix(['x', 'X']) {
                        Some(h) => u32::from_str_radix(h, 16).ok()?,
                        None => num.parse::<u32>().ok()?,
                    };
                    char::from_u32(code)
                }
            }?;
            Some((ch, end))
        });
        match decoded {
            Some((ch, end)) => {
                out.push(ch);
                rest = &after[end + 1..];
            }
            None => {
                out.push('&');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// Strip HTML/XHTML to paragraphs.
pub fn html_to_paragraphs(html: &str) -> Vec<String> {
    let lower = html.to_ascii_lowercase();
    let mut text = String::with_capacity(html.len());
    let mut i = 0;
    while i < html.len() {
        let Some(off) = html[i..].find('<') else {
            text.push_str(&html[i..]);
            break;
        };
        text.push_str(&html[i..i + off]);
        i += off;
        if html[i..].starts_with("<!--") {
            i = html[i..].find("-->").map_or(html.len(), |e| i + e + 3);
            continue;
        }
        let Some(end) = html[i..].find('>') else {
            // Unterminated tag: treat the rest as text.
            text.push_str(&html[i..]);
            break;
        };
        let inner = &lower[i + 1..i + end];
        let closing = inner.starts_with('/');
        let name: String = inner
            .trim_start_matches('/')
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric())
            .collect();
        i += end + 1;
        match name.as_str() {
            "head" | "script" | "style" if !closing => {
                let close = format!("</{name}");
                i = match lower[i..].find(&close) {
                    Some(c) => {
                        let from = i + c;
                        lower[from..].find('>').map_or(html.len(), |e| from + e + 1)
                    }
                    None => html.len(),
                };
            }
            "br" => text.push(BREAK),
            "p" | "div" | "li" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" if closing => {
                text.push(BREAK)
            }
            _ => {}
        }
    }
    decode_entities(&text)
        .split(BREAK)
        .map(|p| p.trim_matches(|c: char| c.is_whitespace() || c == '\u{a0}').to_string())
        .filter(|p| !p.is_empty())
        .collect()
}

/// Text of the first `<tag>…</tag>` in `html` (tags inside stripped), if non-empty.
fn first_tag_text(html: &str, tag: &str) -> Option<String> {
    let lower = html.to_ascii_lowercase();
    let open = format!("<{tag}");
    let mut from = 0;
    while let Some(p) = lower[from..].find(&open) {
        let start = from + p;
        let after = lower.as_bytes().get(start + open.len()).copied();
        if matches!(after, Some(b'>') | Some(b' ') | Some(b'\t') | Some(b'\n') | Some(b'\r')) {
            let content_start = start + lower[start..].find('>')? + 1;
            let content_end = lower[content_start..]
                .find(&format!("</{tag}"))
                .map_or(html.len(), |e| content_start + e);
            let text = html_to_paragraphs(&html[content_start..content_end]).join(" ");
            return if text.is_empty() { None } else { Some(text) };
        }
        from = start + open.len();
    }
    None
}

pub fn import_txt(path: &Path) -> AppResult<ImportResult> {
    let bytes = std::fs::read(path)?;
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF][..]).unwrap_or(&bytes);
    let text = std::str::from_utf8(bytes).map_err(|_| {
        AppError::Invalid(
            "This file isn't saved as UTF-8 text. Open it in Notepad and save it as UTF-8, then try again."
                .into(),
        )
    })?;
    Ok(ImportResult {
        title: None,
        chapters: vec![ImportedChapter { title: file_stem(path), paragraphs: split_paragraphs(text) }],
    })
}

pub fn import_docx(path: &Path) -> AppResult<ImportResult> {
    use docx_rs::{DocumentChild, ParagraphChild, RunChild};
    let bytes = std::fs::read(path)?;
    let docx = docx_rs::read_docx(&bytes).map_err(|_| damaged())?;
    let mut paragraphs = Vec::new();
    for child in &docx.document.children {
        if let DocumentChild::Paragraph(p) = child {
            let mut text = String::new();
            for pc in &p.children {
                if let ParagraphChild::Run(r) = pc {
                    for rc in &r.children {
                        if let RunChild::Text(t) = rc {
                            text.push_str(&t.text);
                        }
                    }
                }
            }
            let text = text.trim();
            if !text.is_empty() {
                paragraphs.push(text.to_string());
            }
        }
    }
    Ok(ImportResult {
        title: None,
        chapters: vec![ImportedChapter { title: file_stem(path), paragraphs }],
    })
}

pub fn import_epub(path: &Path) -> AppResult<ImportResult> {
    let mut doc = epub::doc::EpubDoc::new(path).map_err(|_| damaged())?;
    let title = doc.get_title();
    let ids: Vec<String> = doc.spine.iter().map(|s| s.idref.clone()).collect();
    let mut chapters: Vec<ImportedChapter> = Vec::new();
    for id in ids {
        let Some((html, _mime)) = doc.get_resource_str(&id) else { continue };
        let paragraphs = html_to_paragraphs(&html);
        if paragraphs.is_empty() {
            continue;
        }
        let title = ["h1", "h2", "title"]
            .iter()
            .find_map(|t| first_tag_text(&html, t))
            .unwrap_or_else(|| format!("Chapter {}", chapters.len() + 1));
        chapters.push(ImportedChapter { title, paragraphs });
    }
    Ok(ImportResult { title, chapters })
}

pub fn import_file(path: &Path) -> AppResult<ImportResult> {
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "txt" => import_txt(path),
        "docx" => import_docx(path),
        "epub" => import_epub(path),
        _ => Err(AppError::Invalid("Transtato can open .txt, .docx and .epub files.".into())),
    }
}

pub mod commands {
    use super::*;

    #[tauri::command]
    pub fn import_file(path: String) -> Result<ImportResult, AppError> {
        super::import_file(Path::new(&path))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn split_blank_lines() {
        let p = split_paragraphs("第一段\n第一段续\n\n第二段\n\n\n第三段");
        assert_eq!(p.len(), 3);
        assert_eq!(p[0], "第一段\n第一段续");
    }

    #[test]
    fn split_single_newlines() {
        assert_eq!(split_paragraphs("一\n二\r\n  三  \n"), vec!["一", "二", "三"]);
    }

    #[test]
    fn html_paragraphs() {
        let h = "<html><head><title>T</title></head><body><h1>第1章</h1><p>甲&amp;乙</p><p>丙<br/>丁</p></body></html>";
        assert_eq!(html_to_paragraphs(h), vec!["第1章", "甲&乙", "丙", "丁"]);
    }

    #[test]
    fn html_entities_numeric() {
        assert_eq!(html_to_paragraphs("<p>&#65;&#x42;&lt;i&gt;</p>"), vec!["AB<i>"]);
    }

    #[test]
    fn docx_import_reads_paragraphs() {
        use docx_rs::{Docx, Paragraph, Run};
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sample.docx");
        let f = std::fs::File::create(&path).unwrap();
        Docx::new()
            .add_paragraph(Paragraph::new().add_run(Run::new().add_text("你好")))
            .add_paragraph(Paragraph::new())
            .add_paragraph(Paragraph::new().add_run(Run::new().add_text("世界")))
            .build()
            .pack(f)
            .unwrap();
        let r = import_file(&path).unwrap();
        assert_eq!(r.chapters.len(), 1);
        assert_eq!(r.chapters[0].title, "sample");
        assert_eq!(r.chapters[0].paragraphs, vec!["你好", "世界"]);
    }

    #[test]
    fn epub_import_chapters() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("book.epub");
        let f = std::fs::File::create(&path).unwrap();
        let mut z = zip::ZipWriter::new(f);
        let stored = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        let opts = zip::write::SimpleFileOptions::default();
        let files: Vec<(&str, &str)> = vec![
            ("META-INF/container.xml", r#"<?xml version="1.0"?><container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"#),
            ("OEBPS/content.opf", r#"<?xml version="1.0"?><package xmlns="http://www.idpf.org/2007/opf" version="2.0" unique-identifier="id"><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>测试书</dc:title><dc:identifier id="id">test-1</dc:identifier><dc:language>zh</dc:language></metadata><manifest><item id="c1" href="c1.xhtml" media-type="application/xhtml+xml"/><item id="c2" href="c2.xhtml" media-type="application/xhtml+xml"/><item id="ncx" href="toc.ncx" media-type="application/x-dtbncx+xml"/></manifest><spine toc="ncx"><itemref idref="c1"/><itemref idref="c2"/></spine></package>"#),
            ("OEBPS/toc.ncx", r#"<?xml version="1.0"?><ncx xmlns="http://www.daisy.org/z3986/2005/ncx/" version="2005-1"><head><meta name="dtb:uid" content="test-1"/></head><docTitle><text>测试书</text></docTitle><navMap><navPoint id="n1" playOrder="1"><navLabel><text>一</text></navLabel><content src="c1.xhtml"/></navPoint></navMap></ncx>"#),
            ("OEBPS/c1.xhtml", r#"<?xml version="1.0"?><html xmlns="http://www.w3.org/1999/xhtml"><body><h1>第一章</h1><p>甲</p><p>乙</p></body></html>"#),
            ("OEBPS/c2.xhtml", r#"<?xml version="1.0"?><html xmlns="http://www.w3.org/1999/xhtml"><body><h1>第二章</h1><p>丙</p></body></html>"#),
        ];
        z.start_file("mimetype", stored).unwrap();
        z.write_all(b"application/epub+zip").unwrap();
        for (name, body) in files {
            z.start_file(name, opts).unwrap();
            z.write_all(body.as_bytes()).unwrap();
        }
        z.finish().unwrap();

        let r = import_file(&path).unwrap();
        assert_eq!(r.title.as_deref(), Some("测试书"));
        assert_eq!(r.chapters.len(), 2);
        assert_eq!(r.chapters[0].title, "第一章");
        assert_eq!(r.chapters[0].paragraphs, vec!["第一章", "甲", "乙"]);
    }

    #[test]
    fn txt_import_strips_bom() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.TXT");
        std::fs::write(&path, b"\xEF\xBB\xBF\xE4\xB8\x80\n\xE4\xBA\x8C").unwrap();
        let r = import_file(&path).unwrap();
        assert_eq!(r.chapters[0].paragraphs, vec!["一", "二"]);
        std::fs::write(&path, b"\xff\xfe\x00").unwrap();
        assert!(matches!(import_file(&path), Err(AppError::Invalid(_))));
    }

    #[test]
    fn unknown_extension_is_invalid() {
        let err = import_file(Path::new("x.pdf")).unwrap_err();
        assert!(matches!(err, AppError::Invalid(_)));
    }
}
