//! Turning text into WAV bytes with the sherpa-onnx C API DLL, called in-process (see `engine`).

use std::path::{Path, PathBuf};

use super::catalogue::{VoiceDef, VoiceKind};
use super::engine::{self, OwnedConfig};
use crate::error::{AppError, AppResult};

/// Longest text sent to the model in one call. Longer paragraphs are split at sentence marks.
pub const MAX_CHARS: usize = 300;

/// The language code Supertonic wants for an app language.
pub fn lang_code(lang: &str) -> &'static str {
    match lang {
        "ja" => "ja",
        "ko" => "ko",
        _ => "en",
    }
}

/// The model files of a downloaded voice, as the C API config wants them.
#[derive(Debug, PartialEq)]
pub enum VoiceFiles {
    Vits { model: PathBuf, tokens: PathBuf, lexicon: Option<PathBuf>, data_dir: Option<PathBuf>, rule_fsts: String },
    /// Field names follow `SherpaOnnxOfflineTtsSupertonicModelConfig`.
    Supertonic {
        duration_predictor: PathBuf,
        text_encoder: PathBuf,
        vector_estimator: PathBuf,
        vocoder: PathBuf,
        tts_json: PathBuf,
        unicode_indexer: PathBuf,
        voice_style: PathBuf,
    },
}

/// The voice folder's text-normalisation rule files that exist, comma-joined, in the order
/// the sherpa-onnx examples list them.
pub fn rule_fsts(dir: &Path) -> String {
    ["date.fst", "phone.fst", "number.fst"]
        .iter()
        .map(|f| dir.join(f))
        .filter(|p| p.is_file())
        .map(|p| p.to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join(",")
}

/// Picks the model files for a voice from its folder.
pub fn voice_files(def: &VoiceDef, dir: &Path) -> AppResult<VoiceFiles> {
    Ok(match def.kind {
        VoiceKind::PiperVits => {
            let mut onnx: Vec<_> = std::fs::read_dir(dir)?
                .filter_map(|e| e.ok())
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|x| x == "onnx"))
                .collect();
            onnx.sort();
            let model = onnx.into_iter().next().ok_or_else(|| AppError::NotFound("The voice's model file".into()))?;
            VoiceFiles::Vits {
                model,
                tokens: dir.join("tokens.txt"),
                lexicon: Some(dir.join("lexicon.txt")).filter(|p| p.is_file()),
                data_dir: Some(dir.join("espeak-ng-data")).filter(|p| p.is_dir()),
                rule_fsts: rule_fsts(dir),
            }
        }
        VoiceKind::Supertonic => VoiceFiles::Supertonic {
            duration_predictor: dir.join("duration_predictor.int8.onnx"),
            text_encoder: dir.join("text_encoder.int8.onnx"),
            vector_estimator: dir.join("vector_estimator.int8.onnx"),
            vocoder: dir.join("vocoder.int8.onnx"),
            tts_json: dir.join("tts.json"),
            unicode_indexer: dir.join("unicode_indexer.bin"),
            voice_style: dir.join("voice.bin"),
        },
    })
}

/// Builds the C API config for the voice. The strings live in the returned value.
pub fn tts_config(files: &VoiceFiles) -> OwnedConfig {
    let mut c = OwnedConfig::new();
    match files {
        VoiceFiles::Vits { model, tokens, lexicon, data_dir, rule_fsts } => {
            c.raw.model.vits.model = c.path(model);
            c.raw.model.vits.tokens = c.path(tokens);
            if let Some(l) = lexicon {
                c.raw.model.vits.lexicon = c.path(l);
            }
            if let Some(d) = data_dir {
                c.raw.model.vits.data_dir = c.path(d);
            }
            c.raw.rule_fsts = c.s(rule_fsts);
        }
        VoiceFiles::Supertonic {
            duration_predictor,
            text_encoder,
            vector_estimator,
            vocoder,
            tts_json,
            unicode_indexer,
            voice_style,
        } => {
            let st = (
                c.path(duration_predictor),
                c.path(text_encoder),
                c.path(vector_estimator),
                c.path(vocoder),
                c.path(tts_json),
                c.path(unicode_indexer),
                c.path(voice_style),
            );
            let m = &mut c.raw.model.supertonic;
            (m.duration_predictor, m.text_encoder, m.vector_estimator, m.vocoder, m.tts_json, m.unicode_indexer, m.voice_style) = st;
        }
    }
    c.raw.model.num_threads = 2;
    c.raw.model.provider = c.s("cpu");
    c.raw.max_num_sentences = 1;
    c
}

/// The generation-time JSON for a voice: Supertonic takes its language here.
pub fn extra_json(def: &VoiceDef, lang: &str) -> String {
    match def.kind {
        VoiceKind::Supertonic => format!("{{\"lang\":\"{}\"}}", lang_code(lang)),
        VoiceKind::PiperVits => "{}".into(),
    }
}

/// Mono float samples in [-1, 1] as a 16-bit PCM WAV (out-of-range samples are clamped).
pub fn wav_from_f32(samples: &[f32], sample_rate: u32) -> Vec<u8> {
    let data_len = samples.len() * 2;
    let mut v = Vec::with_capacity(44 + data_len);
    v.extend_from_slice(b"RIFF");
    v.extend_from_slice(&((36 + data_len) as u32).to_le_bytes());
    v.extend_from_slice(b"WAVEfmt ");
    v.extend_from_slice(&16u32.to_le_bytes());
    v.extend_from_slice(&1u16.to_le_bytes()); // PCM
    v.extend_from_slice(&1u16.to_le_bytes()); // mono
    v.extend_from_slice(&sample_rate.to_le_bytes());
    v.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    v.extend_from_slice(&2u16.to_le_bytes());
    v.extend_from_slice(&16u16.to_le_bytes());
    v.extend_from_slice(b"data");
    v.extend_from_slice(&(data_len as u32).to_le_bytes());
    for &x in samples {
        let x = if x.is_nan() { 0.0 } else { x.clamp(-1.0, 1.0) };
        v.extend_from_slice(&((x * 32767.0).round() as i16).to_le_bytes());
    }
    v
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
pub(super) fn wav_parts(b: &[u8]) -> Option<(Vec<u8>, Vec<u8>)> {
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

/// Reads `text` with the voice in `voice_dir` and returns the joined WAV. Blocking.
/// `dll` is the runtime's `sherpa-onnx-c-api.dll`. The loaded voice is kept for the next call.
pub fn synthesize(dll: &Path, def: &VoiceDef, voice_dir: &Path, lang: &str, text: &str) -> AppResult<Vec<u8>> {
    let pieces = split_text(text, MAX_CHARS);
    if pieces.is_empty() {
        return Err(AppError::Invalid("There is no text to read.".into()));
    }
    let key = format!("{}|{}", def.id, voice_dir.display());
    let extra = extra_json(def, lang);
    let mut wavs = engine::with_tts(
        dll,
        &key,
        || Ok(tts_config(&voice_files(def, voice_dir)?)),
        |tts| {
            pieces
                .iter()
                .map(|p| {
                    let a = tts.generate(p, &extra)?;
                    if a.samples.is_empty() || a.sample_rate <= 0 {
                        return Err(AppError::Invalid("The voice produced no audio.".into()));
                    }
                    Ok(wav_from_f32(&a.samples, a.sample_rate as u32))
                })
                .collect::<AppResult<Vec<_>>>()
        },
    )?;
    if wavs.len() == 1 { Ok(wavs.remove(0)) } else { merge_wavs(&wavs) }
}

/// Frees the voice if it is the one kept loaded (before its folder is deleted).
pub fn unload_voice(id: &str) {
    engine::unload(&format!("{id}|"));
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
    fn wav_from_floats_clamps() {
        let w = wav_from_f32(&[0.0, 1.0, -1.0, 2.0, -3.0, 0.5, f32::NAN], 22050);
        let (fmt, d) = wav_parts(&w).unwrap();
        assert_eq!(u32::from_le_bytes(fmt[12..16].try_into().unwrap()), 22050);
        let s: Vec<i16> = d.chunks(2).map(|c| i16::from_le_bytes([c[0], c[1]])).collect();
        assert_eq!(s, vec![0, 32767, -32767, 32767, -32767, 16384, 0]);
        // Same format as the test helper, so merging works.
        assert!(merge_wavs(&[w.clone(), w]).is_ok());
    }

    #[test]
    fn rule_fsts_lists_existing_in_order() {
        let d = tempfile::tempdir().unwrap();
        assert_eq!(rule_fsts(d.path()), "");
        for f in ["number.fst", "phone.fst", "date.fst"] {
            std::fs::write(d.path().join(f), b"").unwrap();
        }
        let r = rule_fsts(d.path());
        let names: Vec<_> = r.split(',').map(|p| Path::new(p).file_name().unwrap().to_string_lossy().into_owned()).collect();
        assert_eq!(names, ["date.fst", "phone.fst", "number.fst"]);
        assert!(r.split(',').all(|p| Path::new(p).starts_with(d.path())));
        std::fs::remove_file(d.path().join("phone.fst")).unwrap();
        assert_eq!(rule_fsts(d.path()).split(',').count(), 2);
    }

    #[test]
    fn piper_config() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("zh.onnx"), b"").unwrap();
        std::fs::write(d.path().join("lexicon.txt"), b"").unwrap();
        std::fs::write(d.path().join("date.fst"), b"").unwrap();
        let f = voice_files(voice("piper-zh-chaowen").unwrap(), d.path()).unwrap();
        let VoiceFiles::Vits { model, lexicon, data_dir, .. } = &f else { panic!("not vits") };
        assert!(model.ends_with("zh.onnx"));
        assert!(lexicon.is_some() && data_dir.is_none());
        let c = tts_config(&f);
        let get = OwnedConfig::get;
        assert!(get(c.raw.model.vits.model).ends_with("zh.onnx"));
        assert!(get(c.raw.model.vits.tokens).ends_with("tokens.txt"));
        assert!(get(c.raw.model.vits.lexicon).ends_with("lexicon.txt"));
        assert_eq!(get(c.raw.model.vits.data_dir), "");
        assert!(get(c.raw.rule_fsts).ends_with("date.fst"));
        assert_eq!(get(c.raw.model.supertonic.vocoder), "");
        assert_eq!(get(c.raw.model.provider), "cpu");
        assert_eq!((c.raw.model.num_threads, c.raw.max_num_sentences), (2, 1));
        assert_eq!(extra_json(voice("piper-zh-chaowen").unwrap(), "zh"), "{}");
    }

    #[test]
    fn supertonic_config() {
        let v = voice("supertonic-3").unwrap();
        let c = tts_config(&voice_files(v, Path::new("v")).unwrap());
        let get = OwnedConfig::get;
        assert!(get(c.raw.model.supertonic.vocoder).ends_with("vocoder.int8.onnx"));
        assert!(get(c.raw.model.supertonic.voice_style).ends_with("voice.bin"));
        assert!(get(c.raw.model.supertonic.unicode_indexer).ends_with("unicode_indexer.bin"));
        assert_eq!(get(c.raw.model.vits.model), "");
        assert_eq!(get(c.raw.rule_fsts), "");
        assert_eq!(extra_json(v, "ko"), r#"{"lang":"ko"}"#);
        assert_eq!(extra_json(v, "zh"), r#"{"lang":"en"}"#);
    }

    #[test]
    fn piper_without_model_fails() {
        let d = tempfile::tempdir().unwrap();
        assert!(voice_files(voice("piper-zh-chaowen").unwrap(), d.path()).is_err());
    }

    #[test]
    fn no_text_is_refused_before_loading() {
        let d = tempfile::tempdir().unwrap();
        let r = synthesize(&d.path().join("missing.dll"), voice("piper-zh-chaowen").unwrap(), d.path(), "zh", "  ");
        assert!(matches!(r, Err(AppError::Invalid(_))));
    }
}
