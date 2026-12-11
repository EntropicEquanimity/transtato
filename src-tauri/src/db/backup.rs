use std::path::{Path, PathBuf};

use rusqlite::Connection;

use crate::error::{AppError, AppResult};

/// Back up `src` to the file at `dest` using SQLite's online backup API.
pub fn backup_to(src: &Connection, dest: &Path) -> AppResult<()> {
    let mut dst_conn = Connection::open(dest)?;
    let backup = rusqlite::backup::Backup::new(src, &mut dst_conn)?;
    // All pages in one step, no pause: sleeping between small steps made a 10 MB backup take minutes.
    backup.run_to_completion(i32::MAX, std::time::Duration::ZERO, None)?;
    Ok(())
}

/// Create a daily backup named `daily-YYYY-MM-DD.sqlite` in `dir`.
///
/// If the file for `today` already exists, returns `Ok(None)`.
/// Otherwise writes the backup, prunes to the newest 14, and returns the path.
pub fn daily(src: &Connection, dir: &Path, today: chrono::NaiveDate) -> AppResult<Option<PathBuf>> {
    std::fs::create_dir_all(dir)
        .map_err(|e| AppError::Io(format!("failed to create backup directory: {e}")))?;

    let filename = format!("daily-{}.sqlite", today.format("%Y-%m-%d"));
    let path = dir.join(&filename);

    if path.exists() {
        return Ok(None);
    }

    backup_to(src, &path)?;
    prune(dir, "daily-", 14)?;

    Ok(Some(path))
}

/// Create a pre-update backup named `pre-update-v{schema}-{YYYYMMDD-HHMMSS}.sqlite`.
///
/// Keeps only the newest 3 such files in `dir`.
pub fn pre_update(
    src: &Connection,
    dir: &Path,
    schema_version: u32,
    now: chrono::NaiveDateTime,
) -> AppResult<PathBuf> {
    std::fs::create_dir_all(dir)
        .map_err(|e| AppError::Io(format!("failed to create backup directory: {e}")))?;

    let filename = format!(
        "pre-update-v{}-{}.sqlite",
        schema_version,
        now.format("%Y%m%d-%H%M%S")
    );
    let path = dir.join(&filename);

    backup_to(src, &path)?;
    prune(dir, "pre-update-", 3)?;

    Ok(path)
}

/// Remove all files in `dir` whose name starts with `prefix` and that end with `.sqlite`,
/// keeping only the newest `keep` entries (sorted lexicographically by filename).
fn prune(dir: &Path, prefix: &str, keep: usize) -> AppResult<()> {
    let entries = std::fs::read_dir(dir)
        .map_err(|e| AppError::Io(format!("failed to read directory: {e}")))?;

    let mut files: Vec<PathBuf> = entries
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .map(|n| n.starts_with(prefix) && n.ends_with(".sqlite"))
                .unwrap_or(false)
        })
        .collect();

    if files.len() <= keep {
        return Ok(());
    }

    // Sort lexicographically by filename (works for both daily and pre-update naming).
    files.sort();

    // Remove the oldest files (everything except the last `keep`).
    let to_remove = files.len() - keep;
    for path in &files[..to_remove] {
        std::fs::remove_file(path)
            .map_err(|e| AppError::Io(format!("failed to remove old backup: {e}")))?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{NaiveDate, NaiveDateTime};
    use rusqlite::Connection;
    use tempfile::tempdir;

    fn setup_connection() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE items (id INTEGER PRIMARY KEY, name TEXT NOT NULL);
             INSERT INTO items (name) VALUES ('test_item');",
        )
        .unwrap();
        conn
    }

    #[test]
    fn daily_once_per_day() {
        let conn = setup_connection();
        let dir = tempdir().unwrap();
        let today = NaiveDate::from_ymd_opt(2024, 6, 15).unwrap();

        let first = daily(&conn, dir.path(), today).unwrap();
        assert!(first.is_some());
        assert!(first.unwrap().exists());

        let second = daily(&conn, dir.path(), today).unwrap();
        assert!(second.is_none());
    }

    #[test]
    fn daily_keeps_14() {
        let conn = setup_connection();
        let dir = tempdir().unwrap();
        let start = NaiveDate::from_ymd_opt(2024, 1, 1).unwrap();

        for i in 0..20 {
            let date = start + chrono::Duration::days(i);
            daily(&conn, dir.path(), date).unwrap();
        }

        let mut entries: Vec<String> = std::fs::read_dir(dir.path())
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().to_string())
            .collect();
        entries.sort();

        assert_eq!(entries.len(), 14);

        // The oldest 6 dates (Jan 1–6) should be gone.
        for i in 0..6 {
            let date = start + chrono::Duration::days(i);
            let name = format!("daily-{}.sqlite", date.format("%Y-%m-%d"));
            assert!(
                !entries.contains(&name),
                "expected {} to be pruned",
                name
            );
        }

        // The newest 14 (Jan 7–20) should remain.
        for i in 6..20 {
            let date = start + chrono::Duration::days(i);
            let name = format!("daily-{}.sqlite", date.format("%Y-%m-%d"));
            assert!(entries.contains(&name), "expected {} to remain", name);
        }
    }

    #[test]
    fn backup_contains_data() {
        let conn = setup_connection();
        let dir = tempdir().unwrap();
        let backup_path = dir.path().join("test-backup.sqlite");

        backup_to(&conn, &backup_path).unwrap();

        let backup_conn = Connection::open(&backup_path).unwrap();
        let mut stmt = backup_conn
            .prepare("SELECT name FROM items WHERE id = 1")
            .unwrap();
        let name: String = stmt
            .query_row([], |row| row.get(0))
            .unwrap();
        assert_eq!(name, "test_item");
    }

    #[test]
    fn pre_update_keeps_3() {
        let conn = setup_connection();
        let dir = tempdir().unwrap();
        let base = NaiveDate::from_ymd_opt(2024, 3, 10)
            .unwrap()
            .and_hms_opt(10, 0, 0)
            .unwrap();

        for i in 0..5u32 {
            let now = base + chrono::Duration::seconds(i as i64 * 10);
            pre_update(&conn, dir.path(), 1, now).unwrap();
        }

        let mut entries: Vec<String> = std::fs::read_dir(dir.path())
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().to_string())
            .collect();
        entries.sort();

        assert_eq!(entries.len(), 3);
        for name in &entries {
            assert!(name.contains("-v1-"), "name {} missing '-v1-'", name);
        }
    }
}
