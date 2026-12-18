//! API keys live only in the operating system's credential store.

use crate::error::{AppError, AppResult};

const SERVICE: &str = "transtato";

fn entry(engine_id: &str) -> AppResult<keyring::Entry> {
    keyring::Entry::new(SERVICE, engine_id).map_err(store_err)
}

fn store_err(e: keyring::Error) -> AppError {
    AppError::Invalid(format!("Couldn't use this computer's password store: {e}"))
}

pub fn set(engine_id: &str, key: &str) -> AppResult<()> {
    entry(engine_id)?.set_password(key).map_err(store_err)
}

pub fn get(engine_id: &str) -> Option<String> {
    // The benchmark can take a key from the environment instead of the store.
    #[cfg(feature = "bench")]
    if let Ok(key) = std::env::var(format!("TRANSTATO_BENCH_KEY_{}", engine_id.to_uppercase()))
        && !key.trim().is_empty()
    {
        return Some(key);
    }
    entry(engine_id).ok()?.get_password().ok()
}

pub fn delete(engine_id: &str) -> AppResult<()> {
    match entry(engine_id)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(store_err(e)),
    }
}

#[derive(serde::Serialize)]
pub struct Saved {
    pub saved: bool,
}

/// Stores a key. The key is never returned to the UI.
#[tauri::command]
pub fn set_engine_key(engine_id: String, key: String) -> AppResult<Saved> {
    let key = key.trim();
    if key.is_empty() {
        return Err(AppError::Invalid("Paste the key first.".to_string()));
    }
    set(&engine_id, key)?;
    Ok(Saved { saved: true })
}

#[cfg(test)]
pub fn use_mock_store() {
    use std::sync::Once;
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        keyring::set_default_credential_builder(keyring::mock::default_credential_builder());
    });
}
