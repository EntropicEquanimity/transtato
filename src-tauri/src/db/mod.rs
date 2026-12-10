pub mod backup;
pub mod bookmarks;
pub mod library;
pub mod migrations;
pub mod settings;

use std::path::Path;
use std::sync::Mutex;

use rusqlite::Connection;

use crate::error::{AppError, AppResult};

/// Wrapper around a SQLite connection protected by a mutex so it can be
/// shared across Tauri threads.
pub struct Db(pub Mutex<Connection>);

impl Db {
    /// Open (or create) a database at `path`, creating parent directories as
    /// needed, applying pragmas and running migrations.
    pub fn open(path: &Path) -> AppResult<Db> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| AppError::Io(format!("failed to create parent directories: {e}")))?;
            }
        }

        let mut conn = Connection::open(path)
            .map_err(|e| AppError::Db(format!("failed to open database: {e}")))?;

        conn.execute_batch("PRAGMA foreign_keys = ON; PRAGMA journal_mode = WAL;")
            .map_err(|e| AppError::Db(format!("failed to set pragmas: {e}")))?;

        migrations::migrations()
            .to_latest(&mut conn)
            .map_err(|e| AppError::Db(e.to_string()))?;

        Ok(Db(Mutex::new(conn)))
    }

    /// Open a fully-migrated in-memory database (no WAL). Useful for tests.
    pub fn open_in_memory() -> AppResult<Db> {
        let mut conn = Connection::open_in_memory()
            .map_err(|e| AppError::Db(format!("failed to open in-memory database: {e}")))?;

        conn.execute_batch("PRAGMA foreign_keys = ON;")
            .map_err(|e| AppError::Db(format!("failed to set pragmas: {e}")))?;

        migrations::migrations()
            .to_latest(&mut conn)
            .map_err(|e| AppError::Db(e.to_string()))?;

        Ok(Db(Mutex::new(conn)))
    }

    /// Lock the inner connection and run `f`.
    pub fn with<T>(&self, f: impl FnOnce(&mut Connection) -> AppResult<T>) -> AppResult<T> {
        let mut guard = self
            .0
            .lock()
            .map_err(|_| AppError::Db("database lock poisoned".to_string()))?;
        f(&mut guard)
    }
}

/// Retrieve a setting value by key.
#[tauri::command]
pub fn get_setting(
    db: tauri::State<'_, Db>,
    key: String,
) -> Result<Option<serde_json::Value>, AppError> {
    db.with(|conn| settings::get(conn, &key))
}

/// Store a setting value under the given key.
#[tauri::command]
pub fn set_setting(
    db: tauri::State<'_, Db>,
    key: String,
    value: serde_json::Value,
) -> Result<(), AppError> {
    db.with(|conn| settings::set(conn, &key, &value))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_creates_file_and_tables() {
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("t.sqlite");

        let db = Db::open(&db_path).unwrap();

        // set a setting
        let value = serde_json::json!("hello");
        db.with(|conn| settings::set(conn, "test_key", &value))
            .unwrap();

        // get it back
        let got = db
            .with(|conn| settings::get(conn, "test_key"))
            .unwrap();
        assert_eq!(got, Some(value));

        // file should exist on disk
        assert!(db_path.exists());
    }

    #[test]
    fn foreign_keys_on() {
        let db = Db::open_in_memory().unwrap();
        let result: i64 = db
            .with(|conn| {
                conn.query_row("PRAGMA foreign_keys", [], |row| row.get(0))
                    .map_err(AppError::from)
            })
            .unwrap();
        assert_eq!(result, 1);
    }
}
