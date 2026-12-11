//! In-process calls into the downloaded `sherpa-onnx-c-api.dll`, loaded at runtime.
//!
//! The DLL is never linked at build time, so the app starts without it. Struct layouts are
//! transcribed from the v2.0.4 `c-api.h` (the pinned runtime, see `catalogue::RUNTIME`):
//! every field in header order, `const char*` -> `*const c_char`, `int32_t` -> `i32`,
//! `float` -> `f32`. A layout mistake here crashes the app, so change them only against the
//! header of the runtime version being pinned.

use std::ffi::{CString, c_char, c_void};
use std::path::Path;
use std::sync::{Mutex, OnceLock};

use crate::error::{AppError, AppResult};

/// The empty string, for every string field the config does not use (the C++ side may read them).
const E: *const c_char = c"".as_ptr();

#[repr(C)]
pub struct VitsModelConfig {
    pub model: *const c_char,
    pub lexicon: *const c_char,
    pub tokens: *const c_char,
    pub data_dir: *const c_char,
    pub noise_scale: f32,
    pub noise_scale_w: f32,
    pub length_scale: f32,
    pub dict_dir: *const c_char,
}

#[repr(C)]
pub struct MatchaModelConfig {
    pub acoustic_model: *const c_char,
    pub vocoder: *const c_char,
    pub lexicon: *const c_char,
    pub tokens: *const c_char,
    pub data_dir: *const c_char,
    pub noise_scale: f32,
    pub length_scale: f32,
    pub dict_dir: *const c_char,
}

#[repr(C)]
pub struct KokoroModelConfig {
    pub model: *const c_char,
    pub voices: *const c_char,
    pub tokens: *const c_char,
    pub data_dir: *const c_char,
    pub length_scale: f32,
    pub dict_dir: *const c_char,
    pub lexicon: *const c_char,
    pub lang: *const c_char,
}

#[repr(C)]
pub struct KittenModelConfig {
    pub model: *const c_char,
    pub voices: *const c_char,
    pub tokens: *const c_char,
    pub data_dir: *const c_char,
    pub length_scale: f32,
    pub lexicon: *const c_char,
}

#[repr(C)]
pub struct ZipvoiceModelConfig {
    pub tokens: *const c_char,
    pub encoder: *const c_char,
    pub decoder: *const c_char,
    pub vocoder: *const c_char,
    pub data_dir: *const c_char,
    pub lexicon: *const c_char,
    pub feat_scale: f32,
    pub t_shift: f32,
    pub target_rms: f32,
    pub guidance_scale: f32,
}

#[repr(C)]
pub struct PocketModelConfig {
    pub lm_flow: *const c_char,
    pub lm_main: *const c_char,
    pub encoder: *const c_char,
    pub decoder: *const c_char,
    pub text_conditioner: *const c_char,
    pub vocab_json: *const c_char,
    pub token_scores_json: *const c_char,
    pub voice_embedding_cache_capacity: i32,
}

#[repr(C)]
pub struct SupertonicModelConfig {
    pub duration_predictor: *const c_char,
    pub text_encoder: *const c_char,
    pub vector_estimator: *const c_char,
    pub vocoder: *const c_char,
    pub tts_json: *const c_char,
    pub unicode_indexer: *const c_char,
    pub voice_style: *const c_char,
}

#[repr(C)]
pub struct ModelConfig {
    pub vits: VitsModelConfig,
    pub num_threads: i32,
    pub debug: i32,
    pub provider: *const c_char,
    pub matcha: MatchaModelConfig,
    pub kokoro: KokoroModelConfig,
    pub kitten: KittenModelConfig,
    pub zipvoice: ZipvoiceModelConfig,
    pub pocket: PocketModelConfig,
    pub supertonic: SupertonicModelConfig,
}

#[repr(C)]
pub struct TtsConfig {
    pub model: ModelConfig,
    pub rule_fsts: *const c_char,
    pub max_num_sentences: i32,
    pub rule_fars: *const c_char,
    pub silence_scale: f32,
}

#[repr(C)]
pub struct GeneratedAudio {
    pub samples: *const f32,
    pub n: i32,
    pub sample_rate: i32,
}

#[repr(C)]
pub struct GenerationConfig {
    pub silence_scale: f32,
    pub speed: f32,
    pub sid: i32,
    pub reference_audio: *const f32,
    pub reference_audio_len: i32,
    pub reference_sample_rate: i32,
    pub reference_text: *const c_char,
    pub num_steps: i32,
    pub extra: *const c_char,
    pub phoneme_codepoints: *const i32,
    pub phoneme_codepoints_lens: *const i32,
    pub phoneme_codepoints_num_sentences: i32,
    pub tokens: *const *const c_char,
    pub tokens_lens: *const i32,
    pub tokens_num_sentences: i32,
}

impl TtsConfig {
    /// Every string field "" and every number 0 (the C API treats 0 as "use the default").
    pub fn empty() -> Self {
        TtsConfig {
            model: ModelConfig {
                vits: VitsModelConfig {
                    model: E,
                    lexicon: E,
                    tokens: E,
                    data_dir: E,
                    noise_scale: 0.0,
                    noise_scale_w: 0.0,
                    length_scale: 0.0,
                    dict_dir: E,
                },
                num_threads: 0,
                debug: 0,
                provider: E,
                matcha: MatchaModelConfig {
                    acoustic_model: E,
                    vocoder: E,
                    lexicon: E,
                    tokens: E,
                    data_dir: E,
                    noise_scale: 0.0,
                    length_scale: 0.0,
                    dict_dir: E,
                },
                kokoro: KokoroModelConfig {
                    model: E,
                    voices: E,
                    tokens: E,
                    data_dir: E,
                    length_scale: 0.0,
                    dict_dir: E,
                    lexicon: E,
                    lang: E,
                },
                kitten: KittenModelConfig { model: E, voices: E, tokens: E, data_dir: E, length_scale: 0.0, lexicon: E },
                zipvoice: ZipvoiceModelConfig {
                    tokens: E,
                    encoder: E,
                    decoder: E,
                    vocoder: E,
                    data_dir: E,
                    lexicon: E,
                    feat_scale: 0.0,
                    t_shift: 0.0,
                    target_rms: 0.0,
                    guidance_scale: 0.0,
                },
                pocket: PocketModelConfig {
                    lm_flow: E,
                    lm_main: E,
                    encoder: E,
                    decoder: E,
                    text_conditioner: E,
                    vocab_json: E,
                    token_scores_json: E,
                    voice_embedding_cache_capacity: 0,
                },
                supertonic: SupertonicModelConfig {
                    duration_predictor: E,
                    text_encoder: E,
                    vector_estimator: E,
                    vocoder: E,
                    tts_json: E,
                    unicode_indexer: E,
                    voice_style: E,
                },
            },
            rule_fsts: E,
            max_num_sentences: 0,
            rule_fars: E,
            silence_scale: 0.0,
        }
    }
}

type CreateFn = unsafe extern "C" fn(*const TtsConfig) -> *const c_void;
type DestroyFn = unsafe extern "C" fn(*const c_void);
type ProgressFn = unsafe extern "C" fn(*const f32, i32, f32, *mut c_void) -> i32;
type GenerateFn =
    unsafe extern "C" fn(*const c_void, *const c_char, *const GenerationConfig, Option<ProgressFn>, *mut c_void) -> *const GeneratedAudio;
type DestroyAudioFn = unsafe extern "C" fn(*const GeneratedAudio);

/// The C API functions, copied out of the library, which stays loaded for the process lifetime.
struct Api {
    _lib: libloading::Library,
    create: CreateFn,
    destroy: DestroyFn,
    generate: GenerateFn,
    destroy_audio: DestroyAudioFn,
}

static API: OnceLock<Api> = OnceLock::new();

fn load_library(dll: &Path) -> AppResult<libloading::Library> {
    let dll = std::path::absolute(dll)?;
    let fail = |e: libloading::Error| AppError::Invalid(format!("The voice engine couldn't be loaded. ({e})"));
    // SAFETY: loading the sherpa-onnx DLL runs its initialisers; it is the pinned official build.
    #[cfg(windows)]
    let lib = unsafe {
        // Resolves onnxruntime.dll from the DLL's own folder rather than the app's.
        libloading::os::windows::Library::load_with_flags(&dll, libloading::os::windows::LOAD_WITH_ALTERED_SEARCH_PATH)
            .map(libloading::Library::from)
            .map_err(fail)?
    };
    #[cfg(not(windows))]
    let lib = unsafe { libloading::Library::new(&dll).map_err(fail)? };
    Ok(lib)
}

fn api(dll: &Path) -> AppResult<&'static Api> {
    if let Some(a) = API.get() {
        return Ok(a);
    }
    let lib = load_library(dll)?;
    fn sym<T: Copy>(lib: &libloading::Library, name: &str) -> AppResult<T> {
        // SAFETY: T is the exact function pointer type from c-api.h for this symbol.
        unsafe { lib.get::<T>(name).map(|s| *s) }
            .map_err(|_| AppError::Invalid(format!("The voice engine is missing {name}. Remove a voice and download it again.")))
    }
    let a = Api {
        create: sym(&lib, "SherpaOnnxCreateOfflineTts")?,
        destroy: sym(&lib, "SherpaOnnxDestroyOfflineTts")?,
        generate: sym(&lib, "SherpaOnnxOfflineTtsGenerateWithConfig")?,
        destroy_audio: sym(&lib, "SherpaOnnxDestroyOfflineTtsGeneratedAudio")?,
        _lib: lib,
    };
    // If another thread won the race its copy is kept; ours is dropped (FreeLibrary only drops a ref).
    Ok(API.get_or_init(|| a))
}

/// A loaded voice. Destroyed when dropped.
pub struct Tts {
    ptr: *const c_void,
    api: &'static Api,
}

// SAFETY: the handle is an opaque heap object with no thread affinity; it is only ever used
// while the CACHE mutex is held, so no two threads touch it at once.
unsafe impl Send for Tts {}

impl Drop for Tts {
    fn drop(&mut self) {
        // SAFETY: ptr came from SherpaOnnxCreateOfflineTts and is destroyed once.
        unsafe { (self.api.destroy)(self.ptr) }
    }
}

/// One generated piece of audio: mono samples in [-1, 1].
pub struct Audio {
    pub samples: Vec<f32>,
    pub sample_rate: i32,
}

impl Tts {
    /// Generates speech for `text`. `extra` is the model-specific JSON (for example the Supertonic language).
    pub fn generate(&self, text: &str, extra: &str) -> AppResult<Audio> {
        let text = CString::new(text.replace('\0', "")).expect("nul bytes removed");
        let extra = CString::new(extra.replace('\0', "")).expect("nul bytes removed");
        let cfg = GenerationConfig {
            silence_scale: 0.2,
            speed: 1.0,
            sid: 0,
            reference_audio: std::ptr::null(),
            reference_audio_len: 0,
            reference_sample_rate: 0,
            reference_text: E,
            num_steps: 0,
            extra: extra.as_ptr(),
            phoneme_codepoints: std::ptr::null(),
            phoneme_codepoints_lens: std::ptr::null(),
            phoneme_codepoints_num_sentences: 0,
            tokens: std::ptr::null(),
            tokens_lens: std::ptr::null(),
            tokens_num_sentences: 0,
        };
        // SAFETY: all pointers are valid for the call; the returned audio is freed below.
        let p = unsafe { (self.api.generate)(self.ptr, text.as_ptr(), &cfg, None, std::ptr::null_mut()) };
        if p.is_null() {
            return Err(AppError::Invalid("The voice couldn't read this text.".into()));
        }
        // SAFETY: p is a valid GeneratedAudio owning n samples until destroyed.
        let out = unsafe {
            let a = &*p;
            let samples = if a.samples.is_null() || a.n <= 0 {
                Vec::new()
            } else {
                std::slice::from_raw_parts(a.samples, a.n as usize).to_vec()
            };
            let rate = a.sample_rate;
            (self.api.destroy_audio)(p);
            Audio { samples, sample_rate: rate }
        };
        Ok(out)
    }
}

/// The one voice kept loaded, with the key it was loaded for.
static CACHE: Mutex<Option<(String, Tts)>> = Mutex::new(None);

/// Runs `f` with the voice for `key` loaded, creating it with `make_config` when the cached
/// voice is a different one (the old one is destroyed first). The cache lock is held throughout.
pub fn with_tts<R>(
    dll: &Path,
    key: &str,
    make_config: impl FnOnce() -> AppResult<OwnedConfig>,
    f: impl FnOnce(&Tts) -> AppResult<R>,
) -> AppResult<R> {
    let api = api(dll)?;
    let mut g = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if g.as_ref().is_none_or(|(k, _)| k != key) {
        *g = None; // destroy the old voice before loading another
        let cfg = make_config()?;
        // SAFETY: cfg.raw points into cfg's CStrings, which outlive the call.
        let ptr = unsafe { (api.create)(&cfg.raw) };
        if ptr.is_null() {
            return Err(AppError::Invalid("The voice couldn't be loaded. Try removing and downloading it again.".into()));
        }
        *g = Some((key.to_string(), Tts { ptr, api }));
    }
    f(&g.as_ref().expect("loaded above").1)
}

/// Drops the cached voice when its key starts with `prefix`.
pub fn unload(prefix: &str) {
    let mut g = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if g.as_ref().is_some_and(|(k, _)| k.starts_with(prefix)) {
        *g = None;
    }
}

/// A `TtsConfig` together with the strings it points to.
pub struct OwnedConfig {
    pub raw: TtsConfig,
    _strings: Vec<CString>,
}

impl OwnedConfig {
    pub fn new() -> Self {
        OwnedConfig { raw: TtsConfig::empty(), _strings: Vec::new() }
    }

    /// Keeps `s` alive with the config and returns a pointer to it.
    pub fn s(&mut self, s: &str) -> *const c_char {
        let c = CString::new(s.replace('\0', "")).expect("nul bytes removed");
        let p = c.as_ptr(); // the heap buffer does not move when the CString is moved
        self._strings.push(c);
        p
    }

    pub fn path(&mut self, p: &Path) -> *const c_char {
        self.s(&p.to_string_lossy())
    }

    /// Reads back a string field (for tests).
    #[cfg(test)]
    pub fn get(p: *const c_char) -> String {
        // SAFETY: p points to one of our CStrings or to E.
        unsafe { std::ffi::CStr::from_ptr(p) }.to_string_lossy().into_owned()
    }
}
