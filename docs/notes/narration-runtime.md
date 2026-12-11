# Narration runtime research (Task 23, step 1)

> **Update 2026-12-11:** the shipped design no longer runs `sherpa-onnx-offline-tts.exe`. On Windows the exe receives its text argument in the ANSI code page, so CJK text arrived as `????` and produced silence. Narration now loads `lib/sherpa-onnx-c-api.dll` from the same downloaded runtime with `libloading` (`src-tauri/src/narration/engine.rs`), passes UTF-8 text, and keeps one voice loaded between calls. Verified with the ignored `live_narration` test for the Chaowen voice. Supertonic (ja/ko) is not yet tested live; its language goes in the generation config's `extra` JSON (`{"lang":"ko"}`), which is unconfirmed.

Written 2026-12-11. Facts below come from the sources listed at the end. Numbers marked (est.) are my estimates, not measured; nothing was downloaded or built.

## Recommendation

- **Runtime: sherpa-onnx** (Apache-2.0, very active: v2.0.4 released 2026-12-09, last push 2026-12-10, 16.5k stars). One runtime runs every model below (Piper/VITS, Matcha, Kokoro, Supertonic) and bundles onnxruntime and the phonemizer data, so there is no separate espeak-ng or `ort` work.
- **How to ship it: download the runtime on demand, do not link it.** The installer grows by 0 MB. The first time the user clicks Download in Settings, the app fetches the official prebuilt archive `sherpa-onnx-v2.0.4-win-x64-shared-MD-Release.tar.bz2` (28.7 MB; it contains `sherpa-onnx-offline-tts.exe` plus its DLLs, including onnxruntime) from the sherpa-onnx GitHub release, checks its sha256, and unpacks it into the app data folder. `narrate` runs that exe as a hidden subprocess and reads back the WAV.
- **Does it exceed the 15 MB rule?** Not with the on-demand plan (0 MB). If instead we linked the Rust crate `sherpa-onnx` (default static link), the installer would grow by an amount I could not measure; the static prebuilt libs are 100-130 MB compressed, so the exe growth is probably well over 15 MB (est. 20-40 MB). The shared-DLL variant (8.0 MB compressed archive; est. 15-25 MB unpacked) probably lands near or under 15 MB in the installer but also makes the app fail to start if a DLL is missing. So: **if we ever link it, ask the user first; the recommended plan avoids the question.**
- **Voices (all int8 or small, all downloaded on demand):**

| Language | Voice | Download | Licence | Notes |
|---|---|---|---|---|
| Mandarin (Simplified) | Piper `zh_CN-chaowen-medium` int8 | 14.0 MB | CC0 dataset, MIT repo | Fast on CPU, single speaker, 22 kHz. Best default. |
| Mandarin (alt, richer) | Kokoro multi-lang v1.1 int8 | 147 MB | Apache-2.0 model (confirm LICENSE file in archive) | 100+ speakers, English and Chinese, more natural. |
| Mandarin from Traditional text | same voices, after converting the text to Simplified | 0 | n/a | See gaps. |
| Japanese | Supertonic 3 int8 | 128.8 MB | OpenRAIL-M model, MIT sample code | Only maintained Japanese option in sherpa-onnx. |
| Korean | Supertonic 3 int8 (same download as Japanese) | 128.8 MB | OpenRAIL-M | One download covers Korean and Japanese. |
| Cantonese (optional, skip in v1) | `vits-cantonese-hf-xiaomaiiwn` | 108 MB | unknown | Do not offer unless the licence is confirmed. |

So the whole catalogue is two voice downloads (14 MB Chinese, 129 MB Japanese+Korean) plus the 28.7 MB runtime.

## 1. Runtime options (Windows x64)

| Option | Linking | Size / DLLs | Licence | Status |
|---|---|---|---|---|
| **sherpa-onnx** (C API, official Rust crate `sherpa-onnx` 2.0.4, community `sherpa-rs`) | Crate default is static (its build script downloads a prebuilt archive); `--no-default-features --features shared` gives DLLs copied next to the exe. Prebuilt archives exist for static/shared x MD/MT x Release/MinSizeRel. | Shared MD Release "lib" archive 8.0 MB compressed (MinSizeRel 6.7 MB); includes onnxruntime DLL. Static MT Release lib 130 MB compressed (huge build input, exe growth unmeasured). | Apache-2.0 | Very active. Needs the right CRT: older docs say the default Windows build forces static MT, which clashes with Rust's default dynamic CRT; v2.0.4 now ships MD variants too. |
| Piper alone (onnx + espeak-ng) | Needs `ort` plus espeak-ng linked or bundled; you write the phonemizer glue | onnxruntime DLL (~10-15 MB est.) plus espeak-ng data | piper1 is GPL-3; old rhasspy piper is MIT but archived | Messy licence and glue; sherpa-onnx already wraps Piper models. Not recommended. |
| Kokoro via `ort` | `ort` crate with downloaded or bundled onnxruntime | onnxruntime DLL plus 310 MB fp32 / ~130 MB int8 model | Apache-2.0 model | Needs our own G2P for Chinese; Japanese needs `misaki`-style G2P not in Rust. More work for less coverage. Not recommended. |

## 2. Voice models by language

Hosted on the sherpa-onnx GitHub release tag `tts-models` (stable URLs of the form `https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/<file>.tar.bz2`), sizes from the GitHub API.

- **Mandarin:** `vits-piper-zh_CN-chaowen-medium-int8` 14.0 MB (CC0 data, usable). `vits-piper-zh_CN-xiao_ya-medium-int8` 14.0 MB is trained on BZNSYP, which is **non-commercial only**: avoid. `vits-piper-zh_CN-huayan-medium` 67 MB has an "unknown" dataset licence: avoid. `matcha-icefall-zh-baker` 75 MB is also BZNSYP (non-commercial). `vits-melo-tts-zh_en` 167 MB (MeloTTS is MIT; fine as a mid option). Kokoro multi-lang v1.0 int8 132 MB / v1.1 int8 147 MB (Chinese plus English).
- **Japanese:** Kokoro v1.0 has Japanese voices on Hugging Face, but the sherpa-onnx docs say its multi-lang build supports only English and Chinese, so Japanese is not usable there. Piper has no Japanese voice. **Supertonic 3** supports Japanese (and Korean) in sherpa-onnx.
- **Korean:** Supertonic 3 (above). The only other sherpa-onnx Korean model, `vits-mimic3-ko_KO-kss_low` (66.8 MB, low quality), uses the KSS dataset, which I believe is non-commercial: avoid. Meta MMS-TTS Korean is CC-BY-NC: avoid.
- **Traditional Chinese:** no model is trained on Traditional text. Convert to Simplified before synthesis (see gaps).
- **Cantonese:** only the unverified model above; out of scope for v1.

## 3. Integration outline

- **Files:** `<app data>/narration/runtime/<version>/` (the unpacked sherpa-onnx archive) and `<app data>/narration/voices/<voiceId>/` (the unpacked model). A small `narration.json` records installed ids, versions and sha256.
- **Catalogue:** a Rust constant list `{ id, languages, display name, url, sha256, size_bytes, unpacked_bytes, licence, kind }`, grouped by language for the Settings tab. The runtime entry is a hidden dependency of every voice (downloaded first, shown as "Voice engine, 29 MB").
- **Download:** on click only. Stream with `reqwest` to `<name>.part`, emit progress events, verify sha256 against the pinned value (pin it at release time by hashing the file once; do not trust a hash fetched at runtime), then untar (bzip2 + tar crates) into a temp folder and rename into place. Remove = delete the folder. Delete the `.part` file on failure or cancel.
- **Command:** `narrate(text, voiceId) -> Vec<u8>` writes `text` to a temp UTF-8 file, spawns `sherpa-onnx-offline-tts.exe` with `CREATE_NO_WINDOW` and the model flags for that voice (`--output-filename` to a temp wav, `--sid`, `--lang` for Supertonic), reads the WAV bytes, deletes temps. Run it on a blocking thread so the UI stays responsive. The frontend wraps the bytes in a Blob and plays them with `Audio`.
- **Latency:** each spawn reloads the model (est. 0.5-2 s). Mitigate by narrating a paragraph at a time and prefetching the next paragraph while the current one plays. If this feels slow, step two is a tiny helper exe of our own (or the in-process crate, shared build, delay-loaded) that keeps the model loaded.
- **Memory (est.):** Piper int8 about 100-200 MB while running; Supertonic 3 about 300-500 MB; Kokoro int8 about 500 MB. The process exits after each call, so nothing stays resident. Cap text per call (for example 300 characters, split on sentence marks).
- **Tests:** voice list by language and download path building in Rust and TypeScript; sha256 check on a tiny fixture; download mocked.

## 4. Gaps and open points

- **Traditional text:** add a Traditional-to-Simplified converter (an OpenCC port such as the `ferrous-opencc` crate, or a small char map) before calling Mandarin voices. Not researched in depth; verify the crate's licence and size.
- **Japanese and Korean share one large download** (129 MB); Chinese is small. Korean has exactly one acceptable model.
- **Supertonic is OpenRAIL-M:** redistribution is allowed but with use-based restrictions that must travel with the model; show the licence link in the Settings row. Confirm the exact archive layout and the sherpa-onnx flags for Supertonic 3 (the docs page did not list the voice ids) when implementing.
- **Chinese segmentation / numbers:** the Piper Chinese model reads digits and dates poorly; the Kokoro and Matcha entries ship FST rule files for this.
- **CRT:** pick the MD (dynamic CRT) archive; do not mix with MT.
- **Quality was not listened to.** Run a short listening test of chaowen, Kokoro v1.1 and Supertonic 3 (ja, ko) on real novel text before finalising the list.
- **Hosting risk:** the plan relies on sherpa-onnx's GitHub release assets staying put. If that worry matters, mirror the pinned archives in Transtato's own release.

## Sources (checked 2026-12-10/11)

- sherpa-onnx repo and releases (licence Apache-2.0, v2.0.4, asset list and sizes via GitHub API): https://github.com/k2-fsa/sherpa-onnx/releases
- TTS model release tag: https://github.com/k2-fsa/sherpa-onnx/releases/tag/tts-models
- Rust crate docs (static default, `shared` feature): https://docs.rs/sherpa-onnx and https://github.com/k2-fsa/sherpa-onnx/tree/master/rust-api-examples
- Static MT / CRT caveat: https://www.amd.com/en/developer/resources/technical-articles/2026/a-practical-approach-to-using-sherpa-onnx-production-ready-on-wi.html
- Kokoro in sherpa-onnx (English and Chinese only): https://k2-fsa.github.io/sherpa/onnx/tts/pretrained_models/kokoro.html
- Supertonic 3 in sherpa-onnx (31 languages incl. ko, ja): https://k2-fsa.github.io/sherpa/onnx/tts/supertonic.html
- Supertonic 3 licence (OpenRAIL-M model, MIT code): https://huggingface.co/Supertone/supertonic-3
- Piper voices model cards (chaowen CC0, xiao_ya BZNSYP non-commercial, huayan unknown): https://huggingface.co/rhasspy/piper-voices/tree/main/zh/zh_CN
- Model index: https://k2-fsa.github.io/sherpa/onnx/tts/pretrained_models/index.html
