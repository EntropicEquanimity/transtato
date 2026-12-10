//! Which engines are on, in what order, and their non-secret settings.

use std::collections::HashMap;
use std::sync::Arc;

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use super::registry::{self, Registry};
use super::EngineConfig;
use crate::db::{Db, settings};
use crate::error::{AppError, AppResult};

const SETTINGS_KEY: &str = "engines";

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineCfg {
    pub base_url: Option<String>,
    pub model: Option<String>,
    pub region: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct EngineSettings {
    pub order: Vec<String>,
    pub enabled: HashMap<String, bool>,
    pub config: HashMap<String, EngineCfg>,
}

pub fn load(conn: &Connection) -> AppResult<EngineSettings> {
    Ok(match settings::get(conn, SETTINGS_KEY)? {
        Some(v) => serde_json::from_value(v).unwrap_or_default(),
        None => EngineSettings::default(),
    })
}

fn save(conn: &Connection, s: &EngineSettings) -> AppResult<()> {
    let v = serde_json::to_value(s).map_err(|e| AppError::Invalid(e.to_string()))?;
    settings::set(conn, SETTINGS_KEY, &v)
}

impl EngineSettings {
    pub fn is_enabled(&self, id: &str) -> bool {
        self.enabled.get(id).copied().unwrap_or(id == "google_free")
    }

    /// Stored order restricted to known engines, then any others in registry order.
    pub fn effective_order(&self, registry_ids: &[String]) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for id in self.order.iter().chain(registry_ids.iter()) {
            if registry_ids.contains(id) && !out.contains(id) {
                out.push(id.clone());
            }
        }
        out
    }
}

/// Builds the engine config for a call. `key` comes from the credential store.
pub fn engine_config(conn: &Connection, engine_id: &str, key: Option<String>) -> AppResult<EngineConfig> {
    let cfg = load(conn)?.config.remove(engine_id).unwrap_or_default();
    Ok(EngineConfig { key, base_url: cfg.base_url, model: cfg.model, region: cfg.region })
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineInfo {
    pub id: String,
    pub name: String,
    pub needs_key: bool,
    pub has_key: bool,
    pub enabled: bool,
    pub order: usize,
    pub color: String,
    pub free_note: String,
}

/// Pure listing logic; `has_key` is injected so it can be tested without the credential store.
pub fn build_list(
    registry: &Registry,
    conn: &Connection,
    has_key: &dyn Fn(&str) -> bool,
) -> AppResult<Vec<EngineInfo>> {
    let s = load(conn)?;
    let order = s.effective_order(&registry.ids());
    Ok(order
        .iter()
        .enumerate()
        .filter_map(|(i, id)| {
            let e = registry.get(id)?;
            Some(EngineInfo {
                id: id.clone(),
                name: e.display_name().to_string(),
                needs_key: e.needs_key(),
                has_key: has_key(id),
                enabled: s.is_enabled(id),
                order: i,
                color: registry::color(id).to_string(),
                free_note: registry::free_note(id).to_string(),
            })
        })
        .collect())
}

#[tauri::command]
pub fn list_engines(db: tauri::State<'_, Db>, registry: tauri::State<'_, Arc<Registry>>) -> AppResult<Vec<EngineInfo>> {
    db.with(|conn| build_list(&registry, conn, &|id| crate::keys::get(id).is_some()))
}

#[tauri::command]
pub fn set_engine_enabled(db: tauri::State<'_, Db>, engine_id: String, enabled: bool) -> AppResult<()> {
    db.with(|conn| {
        let mut s = load(conn)?;
        s.enabled.insert(engine_id, enabled);
        save(conn, &s)
    })
}

#[tauri::command]
pub fn set_engine_order(db: tauri::State<'_, Db>, ids: Vec<String>) -> AppResult<()> {
    db.with(|conn| {
        let mut s = load(conn)?;
        s.order = ids;
        save(conn, &s)
    })
}

#[tauri::command]
pub fn set_engine_config(db: tauri::State<'_, Db>, engine_id: String, config: EngineCfg) -> AppResult<()> {
    db.with(|conn| {
        let mut s = load(conn)?;
        s.config.insert(engine_id, config);
        save(conn, &s)
    })
}

#[tauri::command]
pub async fn test_engine(
    db: tauri::State<'_, Db>,
    registry: tauri::State<'_, Arc<Registry>>,
    engine_id: String,
) -> Result<(), AppError> {
    let engine = registry
        .get(&engine_id)
        .ok_or_else(|| AppError::NotFound("That translator".to_string()))?;
    let cfg = db.with(|conn| engine_config(conn, &engine_id, crate::keys::get(&engine_id)))?;
    engine.test(&cfg).await.map_err(AppError::from)
}
