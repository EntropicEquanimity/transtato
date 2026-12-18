use rusqlite_migration::M;

pub const SCHEMA_VERSION: u32 = 7;

pub fn migrations() -> rusqlite_migration::Migrations<'static> {
    rusqlite_migration::Migrations::new(vec![
        M::up(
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
        ),
        // Migration 2 rebuilds `chapters` (SQLite can't drop its table-level
        // UNIQUE(novel_id, number) in place). It must run with foreign keys OFF, or
        // dropping the old table would cascade-delete every paragraph, so callers go
        // through `run_migrations`. Ids are copied unchanged, so paragraphs, drafts
        // and engine results keep pointing at the same chapters.
        M::up(
            r#"
ALTER TABLE novels ADD COLUMN status TEXT NOT NULL DEFAULT 'inProgress';
ALTER TABLE novels ADD COLUMN acronym TEXT NOT NULL DEFAULT '';
ALTER TABLE novels ADD COLUMN wp_category TEXT NOT NULL DEFAULT '';
ALTER TABLE novels ADD COLUMN wp_tags TEXT NOT NULL DEFAULT '[]';
ALTER TABLE novels ADD COLUMN chapter_type TEXT NOT NULL DEFAULT 'Chapter';

CREATE TABLE chapters_new (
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
    part INTEGER
);
INSERT INTO chapters_new
    (id, novel_id, number, title_src, title_en, url, status, raw_version, created_at, updated_at)
    SELECT id, novel_id, number, title_src, title_en, url, status, raw_version, created_at, updated_at
    FROM chapters;
DROP TABLE chapters;
ALTER TABLE chapters_new RENAME TO chapters;
CREATE UNIQUE INDEX chapters_novel_number_part ON chapters(novel_id, number, COALESCE(part, 0));

CREATE TABLE tabs (
    id INTEGER PRIMARY KEY,
    url TEXT NOT NULL,
    title TEXT NOT NULL DEFAULT '',
    position INTEGER NOT NULL,
    active INTEGER NOT NULL DEFAULT 0
);

UPDATE bookmarks SET url = 'https://secondlifetranslations.com/wp-admin/index.php'
    WHERE url = 'https://secondlifetranslations.com/login/' AND title = 'Second Life Translations';
"#,
        )
        .foreign_key_check(),
        M::up(
            r#"
CREATE TABLE glossary_terms (
    id INTEGER PRIMARY KEY,
    novel_id INTEGER NOT NULL REFERENCES novels(id) ON DELETE CASCADE,
    source TEXT NOT NULL,
    target TEXT NOT NULL,
    notes TEXT NOT NULL DEFAULT '',
    category TEXT NOT NULL DEFAULT '',
    gender TEXT NOT NULL DEFAULT '',
    origin TEXT NOT NULL CHECK(origin IN ('sheet','local')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);
CREATE INDEX glossary_terms_novel ON glossary_terms(novel_id);

CREATE TABLE glossary_sources (
    novel_id INTEGER PRIMARY KEY REFERENCES novels(id) ON DELETE CASCADE,
    sheet_url TEXT NOT NULL DEFAULT '',
    synced_at TEXT,
    columns TEXT NOT NULL DEFAULT '[]'
);

ALTER TABLE engine_results ADD COLUMN gloss TEXT NOT NULL DEFAULT '';
"#,
        ),
        // Glossary v2: a global glossary (novel_id NULL), spelling and English alternatives,
        // per-term swap, and per-scope sheet links (scope 0 = global, else the novel id).
        M::up(
            r#"
CREATE TABLE glossary_terms_new (
    id INTEGER PRIMARY KEY,
    novel_id INTEGER REFERENCES novels(id) ON DELETE CASCADE,
    category TEXT NOT NULL DEFAULT '',
    source TEXT NOT NULL,
    aliases TEXT NOT NULL DEFAULT '[]',
    target TEXT NOT NULL,
    other_targets TEXT NOT NULL DEFAULT '[]',
    notes TEXT NOT NULL DEFAULT '',
    details TEXT NOT NULL DEFAULT '',
    chapters TEXT NOT NULL DEFAULT '',
    gender TEXT NOT NULL DEFAULT '',
    origin TEXT NOT NULL CHECK(origin IN ('sheet','local')),
    swap TEXT NOT NULL DEFAULT 'auto' CHECK(swap IN ('auto','on','off')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);
INSERT INTO glossary_terms_new (id, novel_id, category, source, target, notes, gender, origin, updated_at)
    SELECT id, novel_id, category, source, target, notes, gender, origin, updated_at FROM glossary_terms;
DROP TABLE glossary_terms;
ALTER TABLE glossary_terms_new RENAME TO glossary_terms;
CREATE INDEX glossary_terms_novel ON glossary_terms(novel_id);

CREATE TABLE glossary_sources_new (
    scope INTEGER PRIMARY KEY,
    sheet_url TEXT NOT NULL DEFAULT '',
    synced_at TEXT,
    columns TEXT NOT NULL DEFAULT '[]'
);
INSERT INTO glossary_sources_new (scope, sheet_url, synced_at, columns)
    SELECT novel_id, sheet_url, synced_at, columns FROM glossary_sources;
DROP TABLE glossary_sources;
ALTER TABLE glossary_sources_new RENAME TO glossary_sources;

CREATE TABLE glossary_swap (
    scope INTEGER NOT NULL,
    source_norm TEXT NOT NULL,
    swap TEXT NOT NULL CHECK(swap IN ('auto','on','off')),
    PRIMARY KEY (scope, source_norm)
);

CREATE TRIGGER glossary_novel_deleted AFTER DELETE ON novels BEGIN
    DELETE FROM glossary_sources WHERE scope = OLD.id;
    DELETE FROM glossary_swap WHERE scope = OLD.id;
END;
"#,
        )
        .foreign_key_check(),
        // Glossary is local only: every term becomes a plain local term. A swap choice made on a
        // sheet term (kept in glossary_swap, keyed by the normalised source) moves onto the term
        // itself. glossary_swap and glossary_sources stay in place, unused.
        M::up_with_hook("SELECT 1;", |tx: &rusqlite::Transaction| {
            let overrides: Vec<(i64, String, String)> = tx
                .prepare("SELECT scope, source_norm, swap FROM glossary_swap")?
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
                .collect::<Result<_, _>>()?;
            for (scope, norm, swap) in overrides {
                let ids: Vec<(i64, String)> = tx
                    .prepare("SELECT id, source FROM glossary_terms WHERE origin = 'sheet' AND COALESCE(novel_id, 0) = ?1")?
                    .query_map([scope], |r| Ok((r.get(0)?, r.get(1)?)))?
                    .collect::<Result<_, _>>()?;
                for (id, source) in ids {
                    if crate::glossary::normalise(&source) == norm {
                        tx.execute("UPDATE glossary_terms SET swap = ?2 WHERE id = ?1", rusqlite::params![id, swap])?;
                    }
                }
            }
            tx.execute("UPDATE glossary_terms SET origin = 'local'", [])?;
            Ok(())
        }),
        // Starter terms so a new user sees how the glossary works. Only into an empty glossary,
        // so nobody's existing terms change.
        M::up_with_hook("SELECT 1;", |tx: &rusqlite::Transaction| {
            let any: bool = tx.query_row("SELECT EXISTS(SELECT 1 FROM glossary_terms)", [], |r| r.get(0))?;
            if any {
                return Ok(());
            }
            let starters: [(&str, &str, &str, &str, &str); 4] = [
                ("师父", "Master", "[]", "Title/Rank", "Example term. Common words like this are never swapped automatically; AI engines still follow it."),
                ("丹田", "dantian", "[]", "Concept", "Example term. Swapped into the Chinese before Google, Bing or DeepL translate it, so the English always matches."),
                ("金丹", "Golden Core", "[\"Golden Elixir\"]", "Concept", "Example term. It has another option, so it isn't swapped until you pick one (set Swap to On)."),
                ("灵石", "spirit stone", "[]", "Object", "Example term. Edit or delete these examples any time."),
            ];
            for (source, target, other, category, notes) in starters {
                tx.execute(
                    "INSERT INTO glossary_terms (novel_id, category, source, target, other_targets, notes, origin, swap)                      VALUES (NULL, ?1, ?2, ?3, ?4, ?5, 'local', 'auto')",
                    rusqlite::params![category, source, target, other, notes],
                )?;
            }
            Ok(())
        }),
        // A chapter row can be the novel's one summary page (kind = 'summary', number 0). The
        // number/part index only covers real chapters, so a chapter 0 can sit next to it.
        M::up(
            r#"
ALTER TABLE chapters ADD COLUMN kind TEXT NOT NULL DEFAULT 'chapter';
DROP INDEX chapters_novel_number_part;
CREATE UNIQUE INDEX chapters_novel_number_part ON chapters(novel_id, number, COALESCE(part, 0)) WHERE kind = 'chapter';
CREATE UNIQUE INDEX chapters_one_summary ON chapters(novel_id) WHERE kind = 'summary';
"#,
        )
        .foreign_key_check(),
    ])
}

/// Brings `conn` up to the latest schema. Foreign keys are switched off while migrating
/// (the pragma is a no-op inside a transaction) and restored afterwards.
pub fn run_migrations(conn: &mut rusqlite::Connection) -> Result<(), String> {
    let was_on: bool = conn
        .query_row("PRAGMA foreign_keys", [], |r| r.get(0))
        .map_err(|e| e.to_string())?;
    conn.pragma_update(None, "foreign_keys", false).map_err(|e| e.to_string())?;
    let result = migrations().to_latest(conn).map_err(|e| e.to_string());
    conn.pragma_update(None, "foreign_keys", was_on).map_err(|e| e.to_string())?;
    result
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
            "glossary_terms",
            "glossary_sources",
            "glossary_swap",
        ];

        for table in &expected {
            assert!(
                names.iter().any(|n| n == table),
                "missing table: {table}"
            );
        }
    }

    fn v1_db() -> Connection {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.pragma_update(None, "foreign_keys", true).unwrap();
        migrations().to_version(&mut conn, 1).unwrap();
        conn
    }

    #[test]
    fn migration_2_keeps_chapters_and_drafts() {
        let mut conn = v1_db();
        conn.execute_batch(
            "INSERT INTO novels (id, title_src, source_lang) VALUES (1, 'N', 'zh');
             INSERT INTO chapters (id, novel_id, number, title_src, status, raw_version)
                 VALUES (7, 1, 3, 'T', 'drafted', 2);
             INSERT INTO paragraphs (id, chapter_id, raw_version, idx, text) VALUES (11, 7, 2, 0, 'p');
             INSERT INTO drafts (paragraph_id, text) VALUES (11, 'draft');
             INSERT INTO engine_results (paragraph_id, engine_id, text) VALUES (11, 'deepl', 'r');",
        )
        .unwrap();
        run_migrations(&mut conn).unwrap();
        // foreign keys are back on
        let fk: i64 = conn.query_row("PRAGMA foreign_keys", [], |r| r.get(0)).unwrap();
        assert_eq!(fk, 1);
        let (id, number, status, rv, part): (i64, i32, String, i32, Option<i32>) = conn
            .query_row("SELECT id, number, status, raw_version, part FROM chapters", [], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
            })
            .unwrap();
        assert_eq!((id, number, status.as_str(), rv, part), (7, 3, "drafted", 2, None));
        let n: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM paragraphs p JOIN chapters c ON c.id = p.chapter_id                  JOIN drafts d ON d.paragraph_id = p.id JOIN engine_results e ON e.paragraph_id = p.id                  WHERE c.id = 7 AND p.id = 11",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(n, 1);
        let bad: i64 = conn
            .query_row("SELECT COUNT(*) FROM pragma_foreign_key_check", [], |r| r.get(0))
            .unwrap();
        assert_eq!(bad, 0);
        // cascade still works on the rebuilt table
        conn.execute("DELETE FROM novels WHERE id = 1", []).unwrap();
        let left: i64 = conn.query_row("SELECT COUNT(*) FROM paragraphs", [], |r| r.get(0)).unwrap();
        assert_eq!(left, 0);
    }

    #[test]
    fn two_parts_share_a_number() {
        let mut conn = Connection::open_in_memory().unwrap();
        run_migrations(&mut conn).unwrap();
        conn.execute("INSERT INTO novels (id, title_src, source_lang) VALUES (1, 'N', 'zh')", []).unwrap();
        let ins = |part: Option<i32>| {
            conn.execute(
                "INSERT INTO chapters (novel_id, number, part) VALUES (1, 118, ?1)",
                rusqlite::params![part],
            )
        };
        assert!(ins(Some(1)).is_ok());
        assert!(ins(Some(2)).is_ok());
        assert!(ins(Some(1)).is_err());
        assert!(ins(None).is_ok());
        assert!(ins(None).is_err());
    }

    #[test]
    fn slt_bookmark_updated_only_if_untouched() {
        let mut conn = v1_db();
        conn.execute_batch(
            "INSERT INTO bookmarks (id, kind, title, url, position)
                 VALUES (1, 'link', 'Second Life Translations', 'https://secondlifetranslations.com/login/', 0),
                        (2, 'link', 'Second Life Translations', 'https://example.com/mine', 1);",
        )
        .unwrap();
        run_migrations(&mut conn).unwrap();
        let url = |id: i64| -> String {
            conn.query_row("SELECT url FROM bookmarks WHERE id = ?1", [id], |r| r.get(0)).unwrap()
        };
        assert_eq!(url(1), "https://secondlifetranslations.com/wp-admin/index.php");
        assert_eq!(url(2), "https://example.com/mine");
    }

    #[test]
    fn existing_novels_default_in_progress() {
        let mut conn = v1_db();
        conn.execute("INSERT INTO novels (title_src, source_lang) VALUES ('N', 'zh')", []).unwrap();
        run_migrations(&mut conn).unwrap();
        let (st, ac, cat, tags, ty): (String, String, String, String, String) = conn
            .query_row(
                "SELECT status, acronym, wp_category, wp_tags, chapter_type FROM novels",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .unwrap();
        assert_eq!((st.as_str(), ac.as_str(), cat.as_str(), tags.as_str(), ty.as_str()), ("inProgress", "", "", "[]", "Chapter"));
    }

    #[test]
    fn migration_4_keeps_glossary_and_allows_global_terms() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.pragma_update(None, "foreign_keys", true).unwrap();
        migrations().to_version(&mut conn, 3).unwrap();
        conn.execute_batch(
            "INSERT INTO novels (id, title_src, source_lang) VALUES (1, 'N', 'zh');
             INSERT INTO glossary_terms (id, novel_id, source, target, notes, category, gender, origin)
                 VALUES (5, 1, '林凡', 'Lin Fan', 'hero', 'Character', 'male', 'local');
             INSERT INTO glossary_sources (novel_id, sheet_url, synced_at, columns)
                 VALUES (1, 'https://docs.google.com/spreadsheets/d/abc/edit', '2026-12-01 00:00:00', '[]');",
        )
        .unwrap();
        run_migrations(&mut conn).unwrap();
        let (id, novel, src, tgt, aliases, other, swap): (i64, Option<i64>, String, String, String, String, String) = conn
            .query_row(
                "SELECT id, novel_id, source, target, aliases, other_targets, swap FROM glossary_terms",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)),
            )
            .unwrap();
        assert_eq!((id, novel, src.as_str(), tgt.as_str()), (5, Some(1), "林凡", "Lin Fan"));
        assert_eq!((aliases.as_str(), other.as_str(), swap.as_str()), ("[]", "[]", "auto"));
        let (scope, url): (i64, String) =
            conn.query_row("SELECT scope, sheet_url FROM glossary_sources", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
        assert_eq!((scope, url.as_str()), (1, "https://docs.google.com/spreadsheets/d/abc/edit"));
        // A global term (no novel) is allowed, and the cascade still removes a novel's terms.
        conn.execute("INSERT INTO glossary_terms (novel_id, source, target, origin) VALUES (NULL, '系统', 'System', 'local')", [])
            .unwrap();
        conn.execute("DELETE FROM novels WHERE id = 1", []).unwrap();
        let left: i64 = conn.query_row("SELECT COUNT(*) FROM glossary_terms", [], |r| r.get(0)).unwrap();
        let sources: i64 = conn.query_row("SELECT COUNT(*) FROM glossary_sources", [], |r| r.get(0)).unwrap();
        assert_eq!((left, sources), (1, 0));
        let bad: i64 = conn.query_row("SELECT COUNT(*) FROM pragma_foreign_key_check", [], |r| r.get(0)).unwrap();
        assert_eq!(bad, 0);
    }

    #[test]
    fn migration_5_folds_swap_overrides_and_makes_terms_local() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.pragma_update(None, "foreign_keys", true).unwrap();
        migrations().to_version(&mut conn, 4).unwrap();
        conn.execute_batch(
            "INSERT INTO novels (id, title_src, source_lang) VALUES (1, 'N', 'zh');
             INSERT INTO glossary_terms (id, novel_id, source, target, origin, swap) VALUES
                 (1, 1, '劍', 'Sword', 'sheet', 'auto'),
                 (2, 1, '魔教', 'Demon Sect', 'sheet', 'auto'),
                 (3, NULL, '系统', 'System', 'sheet', 'auto'),
                 (4, 1, '林凡', 'Lin Fan', 'local', 'off'),
                 (5, 1, '天道', 'Heaven', 'sheet', 'off');
             INSERT INTO glossary_swap (scope, source_norm, swap) VALUES
                 (1, '剑', 'on'), (0, '系统', 'off'), (1, '林凡', 'on'), (1, '天道', 'auto'), (2, '魔教', 'on');",
        )
        .unwrap();
        run_migrations(&mut conn).unwrap();
        let get = |id: i64| -> (String, String) {
            conn.query_row("SELECT swap, origin FROM glossary_terms WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?)))
                .unwrap()
        };
        let v = |id: i64| {
            let (s, o) = get(id);
            (s, o)
        };
        assert_eq!(v(1), ("on".into(), "local".into()), "override applied to a sheet term (Traditional matches too)");
        assert_eq!(v(2), ("auto".into(), "local".into()), "another novel's override is not used");
        assert_eq!(v(3), ("off".into(), "local".into()), "global scope is 0");
        assert_eq!(v(4), ("off".into(), "local".into()), "a local term keeps its own swap");
        assert_eq!(v(5), ("auto".into(), "local".into()));
        let sheet: i64 = conn.query_row("SELECT COUNT(*) FROM glossary_terms WHERE origin = 'sheet'", [], |r| r.get(0)).unwrap();
        assert_eq!(sheet, 0);
    }

    #[test]
    fn migration_6_adds_starter_terms_only_to_an_empty_glossary() {
        let mut fresh = Connection::open_in_memory().unwrap();
        run_migrations(&mut fresh).unwrap();
        let rows: Vec<(String, String, Option<i64>, String)> = fresh
            .prepare("SELECT source, target, novel_id, swap FROM glossary_terms ORDER BY id")
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        let sources: Vec<&str> = rows.iter().map(|r| r.0.as_str()).collect();
        assert_eq!(sources, ["师父", "丹田", "金丹", "灵石"]);
        assert!(rows.iter().all(|r| r.2.is_none() && r.3 == "auto"));
        let other: String =
            fresh.query_row("SELECT other_targets FROM glossary_terms WHERE source = '金丹'", [], |r| r.get(0)).unwrap();
        assert_eq!(other, "[\"Golden Elixir\"]");

        let mut used = Connection::open_in_memory().unwrap();
        migrations().to_version(&mut used, 5).unwrap();
        used.execute("INSERT INTO glossary_terms (novel_id, source, target, origin) VALUES (NULL, '系统', 'System', 'local')", [])
            .unwrap();
        run_migrations(&mut used).unwrap();
        let n: i64 = used.query_row("SELECT COUNT(*) FROM glossary_terms", [], |r| r.get(0)).unwrap();
        assert_eq!(n, 1);
    }

    #[test]
    fn migration_7_adds_kind_and_keeps_chapters() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.pragma_update(None, "foreign_keys", true).unwrap();
        migrations().to_version(&mut conn, 6).unwrap();
        conn.execute_batch(
            "INSERT INTO novels (id, title_src, source_lang) VALUES (1, 'N', 'zh');
             INSERT INTO chapters (id, novel_id, number, title_src, raw_version) VALUES (7, 1, 3, 'T', 1);
             INSERT INTO chapters (id, novel_id, number, part, title_src, raw_version) VALUES (8, 1, 4, 2, 'U', 1);
             INSERT INTO paragraphs (id, chapter_id, raw_version, idx, text) VALUES (11, 7, 1, 0, 'p');
             INSERT INTO drafts (paragraph_id, text) VALUES (11, 'draft');",
        )
        .unwrap();
        run_migrations(&mut conn).unwrap();
        let rows: Vec<(i64, i32, Option<i32>, String)> = conn
            .prepare("SELECT id, number, part, kind FROM chapters ORDER BY id")
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(
            rows,
            vec![(7, 3, None, "chapter".to_string()), (8, 4, Some(2), "chapter".to_string())]
        );
        let d: String = conn.query_row("SELECT text FROM drafts WHERE paragraph_id = 11", [], |r| r.get(0)).unwrap();
        assert_eq!(d, "draft");
        let bad: i64 = conn.query_row("SELECT COUNT(*) FROM pragma_foreign_key_check", [], |r| r.get(0)).unwrap();
        assert_eq!(bad, 0);
    }

    #[test]
    fn migration_7_allows_chapter_zero_next_to_one_summary() {
        let mut conn = Connection::open_in_memory().unwrap();
        run_migrations(&mut conn).unwrap();
        conn.execute("INSERT INTO novels (id, title_src, source_lang) VALUES (1, 'N', 'zh')", []).unwrap();
        let ins = |kind: &str, part: Option<i32>| {
            conn.execute(
                "INSERT INTO chapters (novel_id, number, part, kind) VALUES (1, 0, ?1, ?2)",
                rusqlite::params![part, kind],
            )
        };
        assert!(ins("chapter", None).is_ok());
        assert!(ins("summary", None).is_ok());
        assert!(ins("summary", None).is_err());
        assert!(ins("chapter", None).is_err());
        assert!(ins("chapter", Some(1)).is_ok());
    }
}
