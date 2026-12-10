use rusqlite::Connection;

use crate::error::{AppError, AppResult};

/// Reads the JSON value stored under `key`. Returns `None` if the key does not exist.
pub fn get(conn: &Connection, key: &str) -> AppResult<Option<serde_json::Value>> {
    let mut stmt = conn.prepare("SELECT value FROM settings WHERE key = ?1")?;
    let mut rows = stmt.query_map([key], |row| row.get::<_, String>(0))?;

    if let Some(json_str) = rows.next() {
        let json_str = json_str?;
        let value: serde_json::Value =
            serde_json::from_str(&json_str).map_err(|e| AppError::Invalid(e.to_string()))?;
        Ok(Some(value))
    } else {
        Ok(None)
    }
}

/// Inserts or updates the JSON value stored under `key`.
pub fn set(conn: &Connection, key: &str, value: &serde_json::Value) -> AppResult<()> {
    let json_str =
        serde_json::to_string(value).map_err(|e| AppError::Invalid(e.to_string()))?;
    conn.execute(
        "INSERT INTO settings (key, value) VALUES (?1, ?2) \
         ON CONFLICT(key) DO UPDATE SET value = ?2",
        rusqlite::params![key, json_str],
    )?;
    Ok(())
}

/// Returns all setting keys currently stored.
pub fn all_keys(conn: &Connection) -> AppResult<Vec<String>> {
    let mut stmt = conn.prepare("SELECT key FROM settings ORDER BY key")?;
    let keys = stmt
        .query_map([], |row| row.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(keys)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn setup() -> Connection {
        let mut conn = Connection::open_in_memory().unwrap();
        crate::db::migrations::migrations()
            .to_latest(&mut conn)
            .unwrap();
        conn
    }

    #[test]
    fn settings_round_trip() {
        let conn = setup();
        let value = json!({"a": 1});
        set(&conn, "x", &value).unwrap();
        let result = get(&conn, "x").unwrap();
        assert_eq!(result, Some(value));
    }

    #[test]
    fn missing_is_none() {
        let conn = setup();
        let result = get(&conn, "nonexistent").unwrap();
        assert_eq!(result, None);
    }

    #[test]
    fn set_overwrites() {
        let conn = setup();
        let v1 = json!({"a": 1});
        let v2 = json!({"b": 2});
        set(&conn, "x", &v1).unwrap();
        set(&conn, "x", &v2).unwrap();
        let result = get(&conn, "x").unwrap();
        assert_eq!(result, Some(v2));
    }
}
