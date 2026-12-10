use std::collections::BTreeMap;

use rusqlite::Connection;
use serde::Serialize;

use crate::db::{Db, settings};
use crate::error::{AppError, AppResult};

const LIMITS_KEY: &str = "freeLimits";

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageRow {
    pub engine_id: String,
    pub month: String,
    pub chars: i64,
    pub free_limit: Option<i64>,
}

pub fn current_month() -> String {
    chrono::Local::now().format("%Y-%m").to_string()
}

fn default_limits() -> BTreeMap<String, i64> {
    [("deepl", 500_000), ("google_cloud", 500_000), ("azure", 2_000_000)]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect()
}

fn limits(conn: &Connection) -> AppResult<BTreeMap<String, i64>> {
    let mut map = default_limits();
    if let Some(serde_json::Value::Object(obj)) = settings::get(conn, LIMITS_KEY)? {
        for (k, v) in obj {
            if let Some(n) = v.as_i64() {
                map.insert(k, n);
            }
        }
    }
    Ok(map)
}

/// Adds `chars` source characters to an engine's tally for `month` ("YYYY-MM").
pub fn add(conn: &Connection, engine_id: &str, chars: i64, month: &str) -> AppResult<()> {
    conn.execute(
        "INSERT INTO usage (engine_id, month, chars) VALUES (?1, ?2, ?3) \
         ON CONFLICT(engine_id, month) DO UPDATE SET chars = chars + ?3",
        rusqlite::params![engine_id, month, chars],
    )?;
    Ok(())
}

/// Usage for `month`, including engines that have a free limit but no usage yet.
pub fn list_for_month(conn: &Connection, month: &str) -> AppResult<Vec<UsageRow>> {
    let limits = limits(conn)?;
    let mut stmt = conn.prepare("SELECT engine_id, chars FROM usage WHERE month = ?1")?;
    let mut by_engine: BTreeMap<String, i64> = stmt
        .query_map([month], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?
        .collect::<Result<_, _>>()?;
    for id in limits.keys() {
        by_engine.entry(id.clone()).or_insert(0);
    }
    Ok(by_engine
        .into_iter()
        .map(|(engine_id, chars)| UsageRow {
            free_limit: limits.get(&engine_id).copied(),
            engine_id,
            month: month.to_string(),
            chars,
        })
        .collect())
}

/// Usage for the current month.
pub fn list(conn: &Connection) -> AppResult<Vec<UsageRow>> {
    list_for_month(conn, &current_month())
}

pub fn set_limit(conn: &Connection, engine_id: &str, chars: i64) -> AppResult<()> {
    if chars < 0 {
        return Err(AppError::Invalid("The limit can't be negative.".to_string()));
    }
    let mut obj = match settings::get(conn, LIMITS_KEY)? {
        Some(serde_json::Value::Object(o)) => o,
        _ => serde_json::Map::new(),
    };
    obj.insert(engine_id.to_string(), serde_json::json!(chars));
    settings::set(conn, LIMITS_KEY, &serde_json::Value::Object(obj))
}

#[tauri::command]
pub fn get_usage(db: tauri::State<'_, Db>) -> AppResult<Vec<UsageRow>> {
    db.with(|conn| list(conn))
}

#[tauri::command]
pub fn set_free_limit(db: tauri::State<'_, Db>, engine_id: String, chars: i64) -> AppResult<()> {
    db.with(|conn| set_limit(conn, &engine_id, chars))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usage_counts_source_chars_per_month() {
        let db = Db::open_in_memory().unwrap();
        db.with(|c| {
            add(c, "deepl", 100, "2026-11")?;
            add(c, "deepl", 50, "2026-12")?;
            add(c, "deepl", 25, "2026-12")?;
            add(c, "gemini", 7, "2026-12")?;
            let dec = list_for_month(c, "2026-12")?;
            let deepl = dec.iter().find(|r| r.engine_id == "deepl").unwrap();
            assert_eq!(deepl.chars, 75);
            assert_eq!(deepl.free_limit, Some(500_000));
            let gemini = dec.iter().find(|r| r.engine_id == "gemini").unwrap();
            assert_eq!((gemini.chars, gemini.free_limit), (7, None));
            let nov = list_for_month(c, "2026-11")?;
            assert_eq!(nov.iter().find(|r| r.engine_id == "deepl").unwrap().chars, 100);
            set_limit(c, "deepl", 1000)?;
            let dec = list_for_month(c, "2026-12")?;
            assert_eq!(dec.iter().find(|r| r.engine_id == "deepl").unwrap().free_limit, Some(1000));
            Ok(())
        })
        .unwrap();
    }
}
