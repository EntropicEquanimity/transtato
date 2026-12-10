use rusqlite_migration::M;

pub const SCHEMA_VERSION: u32 = 1;

pub fn migrations() -> rusqlite_migration::Migrations<'static> {
    rusqlite_migration::Migrations::new(vec![M::up(
        r#"
CREATE TABLE novels (
    id INTEGER PRIMARY KEY,
    title_src TEXT NOT NULL,
    title_en TEXT NOT NULL DEFAULT '',
    source_lang TEXT NOT NULL,
    site TEXT NOT NULL DEFAULT '',
    book_url_prefix TEXT,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE chapters (
    id INTEGER PRIMARY KEY,
    novel_id INTEGER NOT NULL REFERENCES novels(id) ON DELETE CASCADE,
    number INTEGER NOT NULL,
    title_src TEXT NOT NULL DEFAULT '',
    title_en TEXT NOT NULL DEFAULT '',
    url TEXT,
    status TEXT NOT NULL DEFAULT 'raw',
    raw_version INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now')),
    UNIQUE(novel_id, number)
);

CREATE TABLE paragraphs (
    id INTEGER PRIMARY KEY,
    chapter_id INTEGER NOT NULL REFERENCES chapters(id) ON DELETE CASCADE,
    raw_version INTEGER NOT NULL,
    idx INTEGER NOT NULL,
    text TEXT NOT NULL,
    UNIQUE(chapter_id, raw_version, idx)
);

CREATE TABLE drafts (
    paragraph_id INTEGER PRIMARY KEY REFERENCES paragraphs(id) ON DELETE CASCADE,
    text TEXT NOT NULL,
    source_engine TEXT,
    stale INTEGER NOT NULL DEFAULT 0,
    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE engine_results (
    paragraph_id INTEGER NOT NULL REFERENCES paragraphs(id) ON DELETE CASCADE,
    engine_id TEXT NOT NULL,
    text TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    PRIMARY KEY(paragraph_id, engine_id)
);

CREATE TABLE bookmarks (
    id INTEGER PRIMARY KEY,
    parent_id INTEGER REFERENCES bookmarks(id) ON DELETE CASCADE,
    kind TEXT NOT NULL CHECK(kind IN ('link','folder')),
    title TEXT NOT NULL,
    url TEXT,
    position INTEGER NOT NULL
);

CREATE TABLE settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

CREATE TABLE usage (
    engine_id TEXT NOT NULL,
    month TEXT NOT NULL,
    chars INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY(engine_id, month)
);
"#,
    )])
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::Connection;

    #[test]
    fn migrations_validate() {
        let m = migrations();
        assert!(m.validate().is_ok());
    }

    #[test]
    fn migrations_create_all_tables() {
        let mut conn = Connection::open_in_memory().unwrap();
        migrations().to_latest(&mut conn).unwrap();

        let mut stmt = conn
            .prepare("SELECT name FROM sqlite_master WHERE type='table'")
            .unwrap();
        let names: Vec<String> = stmt
            .query_map([], |row| row.get(0))
            .unwrap()
            .filter_map(|r| r.ok())
            .collect();

        let expected = [
            "novels",
            "chapters",
            "paragraphs",
            "drafts",
            "engine_results",
            "bookmarks",
            "settings",
            "usage",
        ];

        for table in &expected {
            assert!(
                names.iter().any(|n| n == table),
                "missing table: {table}"
            );
        }
    }
}
