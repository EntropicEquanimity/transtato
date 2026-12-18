//! The test passages and their glossary.

use std::path::Path;

pub struct Passage {
    /// The file name without its extension.
    pub id: String,
    /// One per non-empty line.
    pub paragraphs: Vec<String>,
}

impl Passage {
    pub fn chars(&self) -> usize {
        self.paragraphs.iter().map(|p| p.chars().count()).sum()
    }
}

pub struct Corpus {
    pub passages: Vec<Passage>,
    pub glossary_csv: String,
}

pub fn load(root: &Path) -> Result<Corpus, String> {
    let dir = root.join("bench").join("passages");
    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .map_err(|e| format!("can't read bench/passages: {}", e.kind()))?
        .filter_map(|f| f.ok().map(|f| f.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "txt"))
        .collect();
    files.sort();
    let mut passages = Vec::new();
    for file in files {
        let id = file.file_stem().and_then(|s| s.to_str()).unwrap_or_default().to_string();
        let text = std::fs::read_to_string(&file).map_err(|e| format!("can't read passage {id}: {}", e.kind()))?;
        let paragraphs: Vec<String> =
            text.trim_start_matches('\u{feff}').lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect();
        if !paragraphs.is_empty() {
            passages.push(Passage { id, paragraphs });
        }
    }
    if passages.is_empty() {
        return Err("no passages in bench/passages".into());
    }
    let glossary_csv = std::fs::read_to_string(root.join("bench").join("glossary.csv"))
        .map_err(|e| format!("can't read bench/glossary.csv: {}", e.kind()))?;
    Ok(Corpus { passages, glossary_csv })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repo_corpus_loads_and_glossary_imports_cleanly() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let corpus = load(root).unwrap();
        assert_eq!(corpus.passages.len(), 15);
        for p in &corpus.passages {
            assert!((200..=600).contains(&p.chars()), "{} has {} characters", p.id, p.chars());
        }
        let db = crate::db::Db::open_in_memory().unwrap();
        let r = db.with(|c| crate::glossary::import_text(c, None, &corpus.glossary_csv)).unwrap();
        assert_eq!(r.skipped, 0);
        assert!(r.added > 30);
    }
}
