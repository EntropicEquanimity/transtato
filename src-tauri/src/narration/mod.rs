//! Optional downloadable narration voices (sherpa-onnx, run as a hidden subprocess).
//! See docs/notes/narration-runtime.md. Nothing is fetched until the user clicks Download.

pub mod catalogue;
pub mod install;
pub mod synth;

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

use base64::Engine;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::error::{AppError, AppResult};
use catalogue::{RUNTIME, RUNTIME_EXE, VOICES, VoiceDef};

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct VoiceStatus {
    pub id: &'static str,
    pub name: &'static str,
    pub languages: &'static [&'static str],
    pub size_bytes: u64,
    pub installed: bool,
    pub licence: &'static str,
    pub licence_note: &'static str,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct NarrationStatus {
    pub runtime_installed: bool,
    pub runtime_size_bytes: u64,
    pub voices: Vec<VoiceStatus>,
}

#[derive(Debug, Clone, Serialize)]
struct Progress {
    id: String,
    done: u64,
    total: u64,
}

/// Downloads in progress (voice ids, and "runtime"): a second one of the same is refused.
static DOWNLOADING: Mutex<Option<HashSet<String>>> = Mutex::new(None);

/// Holds the claim on some download keys until dropped.
struct DownloadClaim(Vec<String>);

impl DownloadClaim {
    fn take(keys: &[&str]) -> AppResult<Self> {
        let mut g = DOWNLOADING.lock().unwrap();
        let set = g.get_or_insert_with(HashSet::new);
        if keys.iter().any(|k| set.contains(*k)) {
            return Err(AppError::Invalid(
                "That voice (or the narration runtime) is already downloading. Wait for it to finish.".into(),
            ));
        }
        set.extend(keys.iter().map(|k| k.to_string()));
        Ok(DownloadClaim(keys.iter().map(|k| k.to_string()).collect()))
    }
}

impl Drop for DownloadClaim {
    fn drop(&mut self) {
        if let Some(set) = DOWNLOADING.lock().unwrap().as_mut() {
            for k in &self.0 {
                set.remove(k);
            }
        }
    }
}

fn data_dir(app: &AppHandle) -> AppResult<PathBuf> {
    app.path().app_data_dir().map_err(|e| AppError::Io(e.to_string()))
}

fn runtime_exe(base: &std::path::Path) -> Option<PathBuf> {
    install::find_file(&install::runtime_dir(base), RUNTIME_EXE)
}

pub fn status_at(base: &std::path::Path) -> NarrationStatus {
    NarrationStatus {
        runtime_installed: runtime_exe(base).is_some(),
        runtime_size_bytes: RUNTIME.size_bytes,
        voices: VOICES
            .iter()
            .map(|v| VoiceStatus {
                id: v.id,
                name: v.name,
                languages: v.languages,
                size_bytes: v.archive.size_bytes,
                installed: install::voice_dir(base, v.id).is_dir(),
                licence: v.licence,
                licence_note: v.licence_note,
            })
            .collect(),
    }
}

fn def(id: &str) -> AppResult<&'static VoiceDef> {
    catalogue::voice(id).ok_or_else(|| AppError::NotFound("That voice".into()))
}

#[tauri::command]
pub async fn narration_status(app: AppHandle) -> Result<NarrationStatus, AppError> {
    Ok(status_at(&data_dir(&app)?))
}

/// Downloads the voice, and the runtime first when it is missing. Progress covers both.
#[tauri::command]
pub async fn narration_download(app: AppHandle, id: String) -> Result<(), AppError> {
    let v = def(&id)?;
    let base = data_dir(&app)?;
    let client = install::client();
    let need_runtime = runtime_exe(&base).is_none();
    let keys: Vec<&str> = if need_runtime { vec![v.id, "runtime"] } else { vec![v.id] };
    let _claim = DownloadClaim::take(&keys)?;
    let total = v.archive.size_bytes + if need_runtime { RUNTIME.size_bytes } else { 0 };
    let emit = |done: u64| {
        let _ = app.emit("narration-progress", Progress { id: id.clone(), done, total });
    };
    emit(0);
    let mut offset = 0;
    if need_runtime {
        install::install_archive(&client, &RUNTIME, &install::runtime_dir(&base), &install::work_dir(&base, "runtime"), |d, _| {
            emit(d.min(RUNTIME.size_bytes))
        })
        .await?;
        offset = RUNTIME.size_bytes;
    }
    install::install_archive(&client, &v.archive, &install::voice_dir(&base, v.id), &install::work_dir(&base, v.id), |d, _| {
        emit(offset + d.min(v.archive.size_bytes))
    })
    .await?;
    emit(total);
    Ok(())
}

#[tauri::command]
pub async fn narration_remove(app: AppHandle, id: String) -> Result<(), AppError> {
    let v = def(&id)?;
    let dir = install::voice_dir(&data_dir(&app)?, v.id);
    if dir.exists() {
        std::fs::remove_dir_all(dir)?;
    }
    Ok(())
}

fn converter() -> Option<&'static ferrous_opencc::OpenCC> {
    static C: OnceLock<Option<ferrous_opencc::OpenCC>> = OnceLock::new();
    C.get_or_init(|| ferrous_opencc::OpenCC::from_config(ferrous_opencc::config::BuiltinConfig::T2s).ok())
        .as_ref()
}

/// Mandarin voices are trained on Simplified text.
pub fn prepare_text(text: &str, lang: &str, voice: &VoiceDef) -> String {
    if lang == "zhHant" && voice.languages.contains(&"zh") {
        if let Some(c) = converter() {
            return c.convert(text);
        }
    }
    text.to_string()
}

/// Reads `text` aloud with a downloaded voice and returns the WAV bytes, base64 encoded
/// (a byte array would cross the IPC bridge as a huge JSON number list).
/// `lang` is the novel's app language (`zh`, `zhHant`, `ja`, `ko`); it picks the Supertonic
/// language and turns on Traditional to Simplified conversion for the Mandarin voice.
#[tauri::command]
pub async fn narrate(app: AppHandle, text: String, voice_id: String, lang: Option<String>) -> Result<String, AppError> {
    let v = def(&voice_id)?;
    let base = data_dir(&app)?;
    let dir = install::voice_dir(&base, v.id);
    let exe = runtime_exe(&base).filter(|_| dir.is_dir()).ok_or_else(|| {
        AppError::NotFound("The voice (download it in Settings → Narration)".into())
    })?;
    let lang = lang.unwrap_or_else(|| v.languages[0].to_string());
    let text = prepare_text(&text, &lang, v);
    let tmp = install::narration_dir(&base).join("tmp-out");
    let wav = tokio::task::spawn_blocking(move || synth::synthesize(&exe, v, &dir, &lang, &text, &tmp))
        .await
        .map_err(|e| AppError::Io(e.to_string()))??;
    Ok(base64::engine::general_purpose::STANDARD.encode(wav))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn second_download_of_same_key_is_refused() {
        let a = DownloadClaim::take(&["test-voice-x", "test-runtime-x"]).unwrap();
        assert!(DownloadClaim::take(&["test-voice-x"]).is_err());
        assert!(DownloadClaim::take(&["other-voice-x", "test-runtime-x"]).is_err());
        assert!(DownloadClaim::take(&["other-voice-x"]).is_ok());
        drop(a);
        assert!(DownloadClaim::take(&["test-voice-x"]).is_ok());
    }

    #[test]
    fn status_reflects_folders() {
        let d = tempfile::tempdir().unwrap();
        let s = status_at(d.path());
        assert!(!s.runtime_installed);
        assert!(s.voices.iter().all(|v| !v.installed));
        std::fs::create_dir_all(install::voice_dir(d.path(), "supertonic-3")).unwrap();
        let rt = install::runtime_dir(d.path()).join("bin");
        std::fs::create_dir_all(&rt).unwrap();
        std::fs::write(rt.join(RUNTIME_EXE), b"").unwrap();
        let s = status_at(d.path());
        assert!(s.runtime_installed);
        assert!(s.voices.iter().find(|v| v.id == "supertonic-3").unwrap().installed);
    }

    #[test]
    fn traditional_becomes_simplified_for_mandarin_only() {
        let zh = catalogue::voice("piper-zh-chaowen").unwrap();
        assert_eq!(prepare_text("這個國家", "zhHant", zh), "这个国家");
        assert_eq!(prepare_text("這個國家", "zh", zh), "這個國家");
        let ja = catalogue::voice("supertonic-3").unwrap();
        assert_eq!(prepare_text("國", "ja", ja), "國");
    }
}
