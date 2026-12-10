//! Turning text into WAV bytes with `sherpa-onnx-offline-tts.exe`, run hidden.

use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use super::catalogue::{VoiceDef, VoiceKind};
use crate::error::{AppError, AppResult};

/// Longest text sent to the model in one call. Longer paragraphs are split at sentence marks.
pub const MAX_CHARS: usize = 300;

/// The sherpa `--lang` code Supertonic wants for an app language.
pub fn lang_code(lang: &str) -> &'static str {
    match lang {
        "ja" => "ja",
        "ko" => "ko",
        _ => "en",
    }
}

fn s(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

/// Command-line arguments for one synthesis call, ending with the text.
/// Piper flags are from the sherpa-onnx VITS docs; Supertonic flags from its docs page.
pub fn build_args(def: &VoiceDef, dir: &Path, lang: &str, out: &Path, text: &str) -> AppResult<Vec<String>> {
    let mut a: Vec<String> = Vec::new();
    match def.kind {
        VoiceKind::PiperVits => {
            let mut onnx: Vec<_> = std::fs::read_dir(dir)?
                .filter_map(|e| e.ok())
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|x| x == "onnx"))
                .collect();
            onnx.sort();
            let model = onnx.first().ok_or_else(|| AppError::NotFound("The voice's model file".into()))?;
            a.push(format!("--vits-model={}", s(model)));
            a.push(format!("--vits-tokens={}", s(&dir.join("tokens.txt"))));
            let data = dir.join("espeak-ng-data");
            if data.is_dir() {
                a.push(format!("--vits-data-dir={}", s(&data)));
            }
            let lexicon = dir.join("lexicon.txt");
            if lexicon.is_file() {
                a.push(format!("--vits-lexicon={}", s(&lexicon)));
            }
        }
        VoiceKind::Supertonic => {
            for (flag, file) in [
                ("supertonic-duration-predictor", "duration_predictor.int8.onnx"),
                ("supertonic-text-encoder", "text_encoder.int8.onnx"),
                ("supertonic-vector-estimator", "vector_estimator.int8.onnx"),
                ("supertonic-vocoder", "vocoder.int8.onnx"),
                ("supertonic-tts-json", "tts.json"),
                ("supertonic-unicode-indexer", "unicode_indexer.bin"),
                ("supertonic-voice-style", "voice.bin"),
            ] {
                a.push(format!("--{flag}={}", s(&dir.join(file))));
            }
            a.push(format!("--lang={}", lang_code(lang)));
        }
    }
    a.push("--sid=0".into());
    a.push(format!("--output-filename={}", s(out)));
    // A leading "-" could be read as a flag.
    a.push(text.trim().trim_start_matches('-').to_string());
    Ok(a)
}

/// Splits text into pieces of at most `max` characters, at sentence marks where possible.
pub fn split_text(text: &str, max: usize) -> Vec<String> {
    let mut sentences: Vec<String> = Vec::new();
    let mut cur = String::new();
    for c in text.chars() {
        cur.push(c);
        if matches!(c, '。' | '！' | '？' | '!' | '?' | '.' | '…' | '\n' | '；' | ';') {
            sentences.push(std::mem::take(&mut cur));
        }
    }
    if !cur.is_empty() {
        sentences.push(cur);
    }
    let mut parts: Vec<String> = Vec::new();
    let mut piece = String::new();
    for sent in sentences {
        let n = sent.chars().count();
        if n > max {
            if !piece.trim().is_empty() {
                parts.push(std::mem::take(&mut piece));
            }
            let chars: Vec<char> = sent.chars().collect();
            parts.extend(chars.chunks(max).map(|c| c.iter().collect::<String>()));
            continue;
        }
        if piece.chars().count() + n > max {
            parts.push(std::mem::take(&mut piece));
        }
        piece.push_str(&sent);
    }
    parts.push(piece);
    parts.into_iter().map(|p| p.trim().to_string()).filter(|p| !p.is_empty()).collect()
}

/// The `fmt ` chunk (with header) and the sample data of a RIFF/WAVE file.
fn wav_parts(b: &[u8]) -> Option<(Vec<u8>, Vec<u8>)> {
    if b.len() < 12 || &b[0..4] != b"RIFF" || &b[8..12] != b"WAVE" {
        return None;
    }
    let (mut i, mut fmt) = (12usize, None);
    while i + 8 <= b.len() {
        let id = &b[i..i + 4];
        let size = u32::from_le_bytes(b[i + 4..i + 8].try_into().ok()?) as usize;
        let body = i + 8;
        let end = body.saturating_add(size).min(b.len());
        if id == b"fmt " {
            fmt = Some(b[i..end].to_vec());
        } else if id == b"data" {
            return Some((fmt?, b[body..end].to_vec()));
        }
        i = end + (size & 1);
    }
    None
}

/// Joins WAV files that share one format into a single WAV.
pub fn merge_wavs(files: &[Vec<u8>]) -> AppResult<Vec<u8>> {
    let bad = || AppError::Invalid("The voice produced audio that couldn't be read.".into());
    let mut fmt: Option<Vec<u8>> = None;
    let mut data: Vec<u8> = Vec::new();
    for f in files {
        let (fm, d) = wav_parts(f).ok_or_else(bad)?;
        fmt.get_or_insert(fm);
        data.extend_from_slice(&d);
    }
    let fmt = fmt.ok_or_else(bad)?;
    let mut out = Vec::with_capacity(data.len() + fmt.len() + 20);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&((4 + fmt.len() + 8 + data.len()) as u32).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(&fmt);
    out.extend_from_slice(b"data");
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(&data);
    Ok(out)
}

static COUNTER: AtomicU64 = AtomicU64::new(0);

/// Runs the exe once per piece of text and returns the joined WAV. Blocking.
pub fn synthesize(exe: &Path, def: &VoiceDef, voice_dir: &Path, lang: &str, text: &str, tmp: &Path) -> AppResult<Vec<u8>> {
    std::fs::create_dir_all(tmp)?;
    let mut wavs = Vec::new();
    for piece in split_text(text, MAX_CHARS) {
        let out = tmp.join(format!("out-{}-{}.wav", std::process::id(), COUNTER.fetch_add(1, Ordering::Relaxed)));
        let args = build_args(def, voice_dir, lang, &out, &piece)?;
        let res = run_hidden(exe, &args).and_then(|_| std::fs::read(&out).map_err(AppError::from));
        let _ = std::fs::remove_file(&out);
        wavs.push(res?);
    }
    if wavs.is_empty() {
        return Err(AppError::Invalid("There is no text to read.".into()));
    }
    if wavs.len() == 1 { Ok(wavs.remove(0)) } else { merge_wavs(&wavs) }
}

fn run_hidden(exe: &Path, args: &[String]) -> AppResult<()> {
    let mut cmd = std::process::Command::new(exe);
    cmd.args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped());
    if let Some(dir) = exe.parent() {
        cmd.current_dir(dir);
        // The shared build keeps its DLLs next to the exe or in a sibling lib folder.
        let mut paths = vec![dir.to_path_buf()];
        if let Some(root) = dir.parent() {
            paths.push(root.join("lib"));
        }
        if let Some(old) = std::env::var_os("PATH") {
            paths.extend(std::env::split_paths(&old));
        }
        if let Ok(joined) = std::env::join_paths(paths) {
            cmd.env("PATH", joined);
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let out = cmd.output().map_err(|e| AppError::Invalid(format!("The voice engine couldn't start. ({e})")))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        let last = err.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("").trim();
        return Err(AppError::Invalid(format!("The voice engine failed. {last}")));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::narration::catalogue::voice;

    fn wav(samples: &[u8]) -> Vec<u8> {
        let mut v = b"RIFF".to_vec();
        v.extend_from_slice(&((36 + samples.len()) as u32).to_le_bytes());
        v.extend_from_slice(b"WAVEfmt ");
        v.extend_from_slice(&16u32.to_le_bytes());
        v.extend_from_slice(&[1, 0, 1, 0, 0x22, 0x56, 0, 0, 0x44, 0xAC, 0, 0, 2, 0, 16, 0]);
        v.extend_from_slice(b"data");
        v.extend_from_slice(&(samples.len() as u32).to_le_bytes());
        v.extend_from_slice(samples);
        v
    }

    #[test]
    fn merge_joins_data() {
        let m = merge_wavs(&[wav(&[1, 2]), wav(&[3, 4, 5, 6])]).unwrap();
        let (_, d) = wav_parts(&m).unwrap();
        assert_eq!(d, vec![1, 2, 3, 4, 5, 6]);
        assert!(merge_wavs(&[b"nope".to_vec()]).is_err());
    }

    #[test]
    fn splits_at_sentences_and_hard_limits() {
        assert_eq!(split_text("一。二。三。", 4), vec!["一。二。", "三。"]);
        assert_eq!(split_text("abcdef", 4), vec!["abcd", "ef"]);
        assert!(split_text("  \n ", 10).is_empty());
        assert_eq!(split_text("short", 300), vec!["short"]);
    }

    #[test]
    fn piper_args() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("zh.onnx"), b"").unwrap();
        std::fs::create_dir(d.path().join("espeak-ng-data")).unwrap();
        let a = build_args(voice("piper-zh-chaowen").unwrap(), d.path(), "zh", Path::new("o.wav"), "-你好").unwrap();
        assert!(a[0].starts_with("--vits-model=") && a[0].ends_with("zh.onnx"));
        assert!(a.iter().any(|x| x.starts_with("--vits-tokens=")));
        assert!(a.iter().any(|x| x.starts_with("--vits-data-dir=")));
        assert!(!a.iter().any(|x| x.starts_with("--vits-lexicon")));
        assert_eq!(a.last().unwrap(), "你好");
        assert!(a.contains(&"--output-filename=o.wav".to_string()));
    }

    #[test]
    fn supertonic_args() {
        let a = build_args(voice("supertonic-3").unwrap(), Path::new("v"), "ko", Path::new("o.wav"), "안녕").unwrap();
        assert!(a.iter().any(|x| x.starts_with("--supertonic-vocoder=") && x.ends_with("vocoder.int8.onnx")));
        assert!(a.contains(&"--lang=ko".to_string()));
        assert!(a.contains(&"--sid=0".to_string()));
        assert_eq!(a.last().unwrap(), "안녕");
    }

    #[test]
    fn piper_without_model_fails() {
        let d = tempfile::tempdir().unwrap();
        assert!(build_args(voice("piper-zh-chaowen").unwrap(), d.path(), "zh", Path::new("o.wav"), "x").is_err());
    }
}
