# Transtato Phase 1 — Compare and Grab: Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Ship Transtato's first release: a Windows installer (macOS and Linux best-effort) for a local desktop app. In it, a translator grabs a raw chapter in the built-in browser, translates any selection with one or more engines in a side panel, keeps a draft, and exports. The app updates itself from GitHub Releases.

**Architecture:** A Tauri 2 app at the repo root. The Rust core owns everything that touches keys, the network, the disk and the browser webview. The React UI only calls typed IPC commands and listens to events. The built-in browser is a child webview inside the main window, carried over from the spike. Data lives in one local SQLite database. Engine results are cached per paragraph and engine, so nothing is paid for twice.

**Tech Stack:**
- Tauri 2.13 (`unstable` feature, for the child webview), Rust stable (MSVC).
- Rust crates:
  - rusqlite (bundled) and rusqlite_migration for the database
  - reqwest (rustls) for HTTP
  - keyring for API keys
  - serde, tokio, thiserror
  - docx-rs for Word files, epub for reading EPUB
  - wiremock (dev) for engine tests
- Tauri plugins: updater, dialog, process.
- UI: React 18, TypeScript, Vite, Tailwind CSS 4, shadcn/ui (Radix).
- UI libraries: zustand for state, `diff` (jsdiff) for highlighting, @dnd-kit for dragging bookmarks, driver.js for tours, @mozilla/readability for grabbing.
- Tests: Vitest with Testing Library for the UI, cargo test for Rust.

**Spec:** `docs/superpowers/specs/2026-12-10-transtato-design.md` (Phase 1 §5, §6, §8a, §10). Spike lessons: `spikes/01-webview/RESULT.md`. Approved look: https://claude.ai/artifact/EVASDoRrLzMaVtqbzRqXtf.

## Global Constraints

- **No server of ours.** No accounts and no telemetry. The network is used only for enabled engines, pages the user opens, sites they publish to, and GitHub Releases.
- **API keys** live only in the OS credential store (the `keyring` crate, service `transtato`). They are never sent to the web UI, never written to the database, logs or exports, and never bundled.
- **Browser and capabilities.** The browser is a child webview labelled `browser` inside window `main`. Capabilities are scoped with `"webviews": [...]` and never `"windows"`. The browser capability allows only `allow-grab-result`, for remote `https://*`. The app never extracts cookies.
- **No decoding of scrambled or obfuscated text.** Detect it and warn instead.
- **Silent.** The browser webview and sign-in popups are muted with `ICoreWebView2_8::SetIsMuted(true)`. Tests and agent runs never play sound and never launch the app (except `run` checks the user asks for).
- **Grabbed chapter text is never committed.** Test fixtures use invented text only.
- **Identifiers.** Bundle id `io.github.entropicequanimity.transtato`; product name `Transtato`; GPL-3.0.
- **Defaults:**
  - theme Dark
  - engines shown at once: 1
  - default engine Google Translate (free web), with a one-time notice
  - "Forget logins on close": off
  - update mode: Tell me
  - export mode: one file, `.docx`
- **Look.** Follow the mockups:
  - left sidebar (Library, Translate, Browse, Glossary, Settings)
  - Inter and Noto Sans SC fonts, amber accent `#F2B544`
  - one colour per engine
  - the six theme palettes exactly as in the mockup's Settings → Appearance
- **Glossary** is Phase 2. The Phase 1 sidebar shows Glossary as "Coming soon", and no glossary highlighting ships.
- **First-release engines:** Google Translate (free web, on), Bing (free web, off), DeepL, Google Cloud, Azure, Gemini, Claude, OpenAI-compatible (presets: OpenAI, DeepSeek, OpenRouter, Local). Papago, Tencent, Baidu and Alibaba come later.
- **Plain-language copy.** No developer jargon anywhere a user can see.

## Review Focus

1. **An engine fails partway through a selection** (rate limit, Google free endpoint blocked, bad key). Results that already arrived stay. The failing engine's card shows a plain error. For Google free, the panel offers one-click DeepL or Gemini setup. Tested in Task 5 (partial results) and Task 8 (fallback offer).
2. **Very long chapters** (300+ paragraphs, 20k+ characters). Requests are split under each engine's size limit, and the chapter view stays responsive (virtualized list). Tested in Task 6 (chunking) and Task 8 (virtualized render of 500 paragraphs).
3. **Re-grabbing a chapter the user already drafted.** The draft is never lost; mismatched paragraphs are flagged. Tested in Task 3.
4. **A key leaking.** Keys never come back through any IPC command, settings dump or log line. Tested in Task 5.
5. **Japanese and Korean sources.** Garble detection doesn't flag normal kana or hangul text, and each engine gets the right language code (`zh-CN` vs `ZH`, `ja`, `ko`). Tested in Task 6 (code maps) and Task 10 (garble check).

---

## File structure

```
package.json, vite.config.ts, tsconfig.json, index.html
src/                                  React UI
  main.tsx, App.tsx                   shell + router
  theme/palettes.ts, theme/ThemeProvider.tsx
  lib/ipc.ts                          typed invoke/listen wrappers (the only place that calls Tauri)
  lib/diff.ts                         engine-difference highlighting
  components/Sidebar.tsx, components/ui/*   (shadcn)
  features/library/*  features/translate/*  features/browse/*
  features/settings/*  features/onboarding/*
src-tauri/
  tauri.conf.json, Cargo.toml, build.rs
  capabilities/main.json, capabilities/browser.json
  src/lib.rs                          builder, plugin + command registration
  src/error.rs                        AppError (serde-serializable for IPC)
  src/db/{mod.rs, migrations.rs, library.rs, settings.rs, bookmarks.rs, backup.rs}
  src/engines/{mod.rs, registry.rs, langs.rs, prompt.rs, google_free.rs, bing_free.rs,
               deepl.rs, google_cloud.rs, azure.rs, gemini.rs, claude.rs, openai_compat.rs}
  src/keys.rs  src/usage.rs  src/translate.rs
  src/browser/{mod.rs, popup.rs, capabilities_test.rs}
  src/grab/{mod.rs, garble.rs, batch.rs, extract.js, sites/qidian.js, common_zh.txt}
  src/io/{import.rs, export.rs}
  src/updater.rs
.github/workflows/{ci.yml, release.yml}
spikes/                               untouched reference
```

**Shared Rust types** (in `src/db/library.rs` unless noted; all `serde` with camelCase):
- `Novel { id: i64, title_src: String, title_en: String, source_lang: Lang, site: String, book_url_prefix: Option<String>, updated_at: String }`
- `ChapterStatus` enum: `Raw | Drafted | Edited | Proofread | Ready`
- `Chapter { id, novel_id, number: i32, title_src, title_en, url: Option<String>, status: ChapterStatus, raw_version: i32, updated_at }`
- `Paragraph { id: i64, chapter_id, raw_version: i32, idx: i32, text: String, draft: Option<String>, stale_draft: bool }`
- `Lang` (`src/engines/langs.rs`): `Zh | ZhHant | Ja | Ko | En`

**Shared TS types** (`src/lib/ipc.ts`) mirror these exactly.

---

### Task 1: App scaffold, shell, themes, CI

**Files:**
- Create: the Tauri app at the repo root (`package.json`, `src/`, `src-tauri/`), `src/theme/palettes.ts`, `src/theme/ThemeProvider.tsx`, `src/components/Sidebar.tsx`, `src/App.tsx`, `.github/workflows/ci.yml`
- Test: `src/theme/palettes.test.ts`, `src/App.test.tsx`

**Interfaces:**
- Produces:
  - `type ThemeName = 'light'|'dark'|'highContrast'|'green'|'blue'|'orange'`
  - `palettes: Record<ThemeName, Palette>`, where `Palette = {bg, panel, nav, border, text, muted, accent, onAccent, ink, sel}`
  - `applyTheme(name)` sets `--tt-<key>` CSS variables on `:root`
  - Routes `/library`, `/translate/:chapterId?`, `/browse`, `/glossary`, `/settings/:tab?`

- [ ] **Step 1: Scaffold.**
  - Run `npm create tauri-app@latest . -- --template react-ts --manager npm --yes` in a temp folder and move the output to the root (keep `docs/`, `spikes/`, `LICENSE` and `README.md`).
  - Add Tailwind 4 and `npx shadcn@latest init`.
  - Set the bundle id and product name from Global Constraints.
  - Set the tauri features `["unstable"]` and add the vitest config.
- [ ] **Step 2: Write the failing tests.**
  - `palettes.test.ts`:
    - All six palettes have all 10 keys.
    - `palettes.dark.accent === '#F2B544'`.
    - `palettes.highContrast.bg === '#000000'`.
    - Every palette's `text`/`bg` contrast is ≥ 4.5 (WCAG formula in the test helper).
  - `App.test.tsx`: renders the sidebar with the 5 links. Glossary shows "Coming soon". Clicking Library renders the heading "Library".
- [ ] **Step 3: Run** `npx vitest run`. Expected: FAIL (modules missing).
- [ ] **Step 4: Implement.**
  - Copy the palettes from the mockup's Settings artboard.
  - `ThemeProvider` reads the `theme` setting (default `dark`; until Task 2 it falls back to a local default) and calls `applyTheme`.
  - Write the Sidebar and the router with empty pages styled from the CSS variables.
- [ ] **Step 5: Run** `npx vitest run && npx tsc --noEmit && (cd src-tauri && cargo test)`. Expected: PASS.
- [ ] **Step 6: Add CI.** `ci.yml` runs on push and PR on `windows-latest`: npm ci, tsc, vitest, cargo test. Commit with the message `feat: app scaffold, sidebar, six themes, CI`. Push, and confirm the CI run is green with `gh run watch`.

### Task 2: Database, settings, daily backups

**Files:**
- Create: `src-tauri/src/db/{mod.rs,migrations.rs,settings.rs,backup.rs}`, `src-tauri/src/error.rs`
- Modify: `src-tauri/src/lib.rs`, `src/lib/ipc.ts`, `src/theme/ThemeProvider.tsx`

**Interfaces:**
- Produces:
  - `Db` (an `Arc<Mutex<rusqlite::Connection>>` managed state) with `Db::open(path) -> Result<Db>`, which runs migrations
  - Commands `get_setting(key) -> Option<serde_json::Value>` and `set_setting(key, value)`
  - `backup::daily(db_path, dir) -> Result<Option<PathBuf>>`, which makes at most one copy per day and keeps the newest 14
  - `backup::pre_update(db_path, dir, schema_version) -> Result<PathBuf>`, which keeps the newest 3 and names files `pre-update-v{schema}-{timestamp}.sqlite`
  - TS: `getSetting<T>(key, fallback)` and `setSetting(key, value)`
- Schema v1, all tables:
  - `novels`
  - `chapters`
  - `paragraphs(id, chapter_id, raw_version, idx, text)`
  - `drafts(paragraph_id PK, text, source_engine, updated_at)`
  - `engine_results(paragraph_id, engine_id, text, created_at, PK(paragraph_id, engine_id))`
  - `bookmarks(id, parent_id, kind, title, url, position)`
  - `settings(key PK, value)`
  - `usage(engine_id, month, chars, PK(engine_id, month))`

- [ ] **Step 1: Write the failing tests** (Rust, temp dir):
  - `migrations_create_all_tables` lists all 8 tables.
  - `settings_round_trip` stores and reads back JSON `{"a":1}`.
  - `daily_backup_once_per_day_keeps_14`: 20 simulated days give 14 files, and a second call on the same day returns `None`.
  - `pre_update_keeps_3`.
- [ ] **Step 2: Run** `cargo test db::`. Expected: FAIL.
- [ ] **Step 3: Implement.**
  - The database lives at `app_data_dir/transtato.sqlite`, with backups in `app_data_dir/backups/`.
  - `daily` runs at startup. Use `rusqlite`'s backup API, not a file copy.
  - `AppError` serializes as `{kind, message}`, and `message` is plain language.
  - Wire the theme setting into `ThemeProvider`.
- [ ] **Step 4: Run** `cargo test db::` and `npx vitest run`. Expected: PASS.
- [ ] **Step 5: Commit** with the message `feat: SQLite store, settings, daily backups`.

### Task 3: Library data and Library page

**Files:**
- Create: `src-tauri/src/db/library.rs`, `src/features/library/{LibraryPage.tsx,NovelCard.tsx,ChapterTable.tsx}`
- Test: in-file Rust tests, `src/features/library/LibraryPage.test.tsx`

**Interfaces:**
- Produces these commands:
  - `list_novels() -> Vec<NovelSummary>`, where `NovelSummary = Novel + {chapters_total, chapters_done}` and done means status ≥ Edited
  - `create_novel(NewNovel) -> Novel`
  - `list_chapters(novel_id: Option<i64>, status: Option<ChapterStatus>) -> Vec<ChapterRow>`, which is `Chapter + novel title`
  - `get_chapter(id) -> {chapter: Chapter, paragraphs: Vec<Paragraph>}`, which returns the latest `raw_version` only
  - `save_raw_chapter(novel_id, number, title_src, url, paragraphs: Vec<String>) -> Chapter`, which creates a chapter or adds a new raw version
  - `save_drafts(Vec<{paragraph_id, text, source_engine: Option<String>}>)`
  - `set_chapter_status(id, ChapterStatus)`
- Re-grab rule (spec §8a): a new raw version gets new paragraph rows. A draft carries over by paragraph `idx` when the new text equals the old text; otherwise it is copied with `stale_draft = true`. Drafts are never deleted.

- [ ] **Step 1: Write the failing tests:**
  - `save_raw_then_get`: 3 paragraphs come back in order.
  - `regrab_keeps_drafts`: draft paragraph 1, then re-grab with paragraph 1 unchanged and paragraph 2 changed. Paragraph 1's draft is intact and `stale_draft == false`; paragraph 2's draft is present with `stale_draft == true`.
  - `status_counts`.
  - UI: the status filter "Ready" shows only Ready rows.
- [ ] **Step 2: Run.** Expected: FAIL.
- [ ] **Step 3: Implement** the commands and the Library page as in the mockup: novel cards with progress, a recent-chapters table with status chips and filter pills, and **+ Add novel**, a dialog with source title, English title, language and site. Clicking a chapter opens `/translate/:id`.
- [ ] **Step 4: Run** `cargo test library` and `npx vitest run library`. Expected: PASS.
- [ ] **Step 5: Commit** with the message `feat: library data model and Library page`.

### Task 4: Import and export

**Files:**
- Create: `src-tauri/src/io/{import.rs,export.rs}`
- Test: in-file, with invented text fixtures under `src-tauri/tests/fixtures/`

**Interfaces:**
- Produces:
  - `split_paragraphs(text: &str) -> Vec<String>` splits on blank lines, or on single newlines when the text has no blank lines; trims and drops empty paragraphs.
  - Command `import_file(path) -> {title: Option<String>, chapters: Vec<{title, paragraphs}>}` for `.txt`, `.docx` and `.epub`. EPUB gives one chapter per spine item.
  - `ExportMode = OneFile | Split`, `ExportFormat = Docx | Txt | Md`
  - Command `export_chapter(chapter_id, mode, format, dir) -> Vec<PathBuf>`
  - Command `chapter_as_text(chapter_id) -> String`, which returns the draft for the clipboard
- File naming: `Ch{number} - {title_en or title_src} - {variant}.{ext}`, where variant is `raw`, `draft` or the engine display name. OneFile uses `Ch{number} - {title}.{ext}`, with sections in the order Raw, Draft, then each engine that has results. Characters invalid in Windows file names are replaced with `_`.

- [ ] **Step 1: Write the failing tests:**
  - `split_blank_lines`
  - `split_single_newlines`
  - `docx_import_reads_paragraphs` (a fixture made in the test with docx-rs)
  - `epub_import_chapters` (a fixture zipped in the test)
  - `export_split_makes_one_file_per_variant`: raw, draft, Google Translate and DeepL give 4 files with the exact names.
  - `export_one_file_has_sections_in_order`
  - `export_names_strip_invalid_chars`
- [ ] **Step 2: Run.** Expected: FAIL.
- [ ] **Step 3: Implement.** In the UI, the Library gets **Import** with two tabs: **Open a file** (file dialog) and **Paste text** (a text box, split with `split_paragraphs`). Either way the user chooses or creates a novel, and the chapters are saved as Raw. The Translate header gets **Export**, which uses the saved mode and format and opens a folder picker that remembers the last folder, and **Copy draft**, which copies `chapter_as_text` to the clipboard.
- [ ] **Step 4: Run.** Expected: PASS.
- [ ] **Step 5: Commit** with the message `feat: import txt/docx/epub, export one-file or split`.

### Task 5: Engine core: trait, keys, cache, usage, translate command

**Files:**
- Create: `src-tauri/src/engines/{mod.rs,registry.rs,langs.rs,prompt.rs}`, `src-tauri/src/keys.rs`, `src-tauri/src/usage.rs`, `src-tauri/src/translate.rs`

**Interfaces:**
- Produces:
  ```rust
  #[async_trait] pub trait Engine: Send + Sync {
      fn id(&self) -> &'static str;              // "google_free", "deepl", ...
      fn display_name(&self) -> &'static str;
      fn needs_key(&self) -> bool;
      fn max_chars_per_request(&self) -> usize;
      async fn translate(&self, req: &TranslateRequest, cfg: &EngineConfig) -> Result<Vec<String>, EngineError>;
      async fn test(&self, cfg: &EngineConfig) -> Result<(), EngineError>;
  }
  pub struct TranslateRequest { pub source: Lang, pub target: Lang, pub paragraphs: Vec<String> }
  pub struct EngineConfig { pub key: Option<String>, pub base_url: Option<String>, pub model: Option<String>, pub region: Option<String> }
  pub enum EngineError { BadKey, QuotaExceeded, RateLimited, Blocked, Network(String), BadResponse(String) }
  ```
- `keys::set(engine_id, key)`, `keys::get(engine_id) -> Option<String>`, `keys::delete(engine_id)`
- Commands:
  - `set_engine_key(engine_id, key)`, which returns only `{saved: true}`
  - `engine_has_key(engine_id) -> bool`
  - `test_engine(engine_id) -> Result<(), AppError>`
  - `list_engines() -> Vec<EngineInfo {id, name, needs_key, has_key, enabled, order, color, free_note}>`
  - `set_engine_enabled`, `set_engine_order(Vec<id>)`, `set_engine_config(id, {base_url, model, region})`
  - `translate(paragraph_ids: Vec<i64>, engine_ids: Vec<String>) -> ()`. It emits `translation` events `{engineId, paragraphId, text?: string, error?: {kind, message}}`, serves cached rows without calling the engine, and splits requests by `max_chars_per_request`.
  - `get_usage() -> Vec<{engine_id, month, chars, free_limit}>` and `set_free_limit(engine_id, chars)`
- Default free limits: deepl 500000, google_cloud 500000, azure 2000000; others none.
- `prompt::numbered(paragraphs) -> String` formats `[1] …\n\n[2] …`.
- `prompt::parse_numbered(text, n) -> Result<Vec<String>, EngineError>`.

- [ ] **Step 1: Write the failing tests** (with a `MockEngine` that counts calls):
  - `cache_hit_skips_engine`: the second translate of the same paragraph makes 0 calls.
  - `partial_failure_keeps_successes`: one engine errors and the other's results are still emitted and cached.
  - `requests_chunked_by_limit`: limit 100 and 5 paragraphs of 60 characters give 3 calls.
  - `usage_counts_source_chars_per_month`
  - `parse_numbered_ok`, `parse_numbered_missing_index_errs`
  - `keys_never_in_list_engines_or_settings`: set key `"SECRET123"`, then assert the serialized `list_engines()`, all `settings` rows and captured log output don't contain it.
- [ ] **Step 2: Run** `cargo test engines translate usage`. Expected: FAIL.
- [ ] **Step 3: Implement.** In keyring tests, use the `keyring` mock credential builder; never touch the real Windows store from tests.
- [ ] **Step 4: Run.** Expected: PASS.
- [ ] **Step 5: Commit** with the message `feat: engine core with key storage, cache, chunking, usage`.

### Task 6: Classic engines: Google free, Bing free, DeepL, Google Cloud, Azure

**Files:**
- Create: `src-tauri/src/engines/{google_free.rs,bing_free.rs,deepl.rs,google_cloud.rs,azure.rs}`
- Modify: `registry.rs`

**Interfaces:**
- Consumes the `Engine` trait from Task 5. Each engine takes an optional `base_url` override, used by the tests.
- Request shapes:
  - `google_free`:
    - GET `https://translate.googleapis.com/translate_a/single?client=gtx&sl={sl}&tl=en&dt=t&q={text}`
    - The response is nested arrays; join `[0][*][0]`.
    - One request per paragraph group ≤ 4500 characters, with paragraphs joined by `\n\n` and split back on `\n\n`.
    - HTTP 429 or a captcha HTML body gives `Blocked`.
  - `bing_free`: same pattern against Bing's web endpoint. Off by default. It's best-effort, so the builder confirms the current endpoint and token flow and documents it in a code comment.
  - `deepl`:
    - POST `{host}/v2/translate`, where host is `https://api-free.deepl.com` if the key ends with `:fx`, else `https://api.deepl.com`.
    - Header `Authorization: DeepL-Auth-Key {key}`.
    - JSON `{text: [...], source_lang, target_lang: "EN-US"}`.
    - 403 gives `BadKey`; 456 gives `QuotaExceeded`.
    - `test` calls `GET /v2/usage`.
  - `google_cloud`: POST `https://translation.googleapis.com/language/translate/v2?key={key}` with `{q: [...], source, target: "en", format: "text"}`.
  - `azure`:
    - POST `https://api.cognitive.microsofttranslator.com/translate?api-version=3.0&from={code}&to=en`
    - Headers `Ocp-Apim-Subscription-Key`, and `Ocp-Apim-Subscription-Region` when a region is set.
    - Body `[{"Text": ...}]`.
- Language codes (`langs.rs`):

  | `Lang` | google | deepl | azure |
  |---|---|---|---|
  | Zh | `zh-CN` | `ZH` | `zh-Hans` |
  | ZhHant | `zh-TW` | `ZH` | `zh-Hant` |
  | Ja | `ja` | `JA` | `ja` |
  | Ko | `ko` | `KO` | `ko` |

- [ ] **Step 1: Write the failing tests** (wiremock):
  - For each engine: the request has the exact path, headers and body, and the response parses to the right `Vec<String>`.
  - `deepl_free_key_uses_free_host`
  - `deepl_456_is_quota`
  - `google_free_429_is_blocked`
  - `google_free_splits_over_4500_chars`
  - `lang_codes_table` asserts every cell above.
- [ ] **Step 2: Run.** Expected: FAIL.
- [ ] **Step 3: Implement**, and register the engines: google_free enabled with order 0, the others disabled.
- [ ] **Step 4: Run.** Expected: PASS.
- [ ] **Step 5: Commit** with the message `feat: Google free, Bing free, DeepL, Google Cloud, Azure engines`.

### Task 7: AI engines: Gemini, Claude, OpenAI-compatible

**Files:**
- Create: `src-tauri/src/engines/{gemini.rs,claude.rs,openai_compat.rs}`

**Interfaces:**
- All three send `prompt::numbered` under a system instruction: "Translate each numbered paragraph from {source language} to natural English for a web novel. Keep the numbering. Output only the numbered translations." They parse the reply with `parse_numbered`. On a count mismatch, they retry each paragraph on its own once.
- `gemini`:
  - POST `https://generativelanguage.googleapis.com/v1beta/models/{model}:generateContent?key={key}`
  - The default model is set by the builder from Google's current docs at build time and recorded in a const with a comment.
- `claude`:
  - POST `https://api.anthropic.com/v1/messages`
  - Headers `x-api-key` and `anthropic-version: 2023-06-01`
  - Default model `claude-sonnet-5-5`, `max_tokens` 8192
- `openai_compat`:
  - POST `{base_url}/chat/completions` with `Authorization: Bearer {key}`; no key needed for local.
  - Presets, shown as separate entries in `list_engines` that share the implementation:
    - `openai`: `https://api.openai.com/v1`
    - `deepseek`: `https://api.deepseek.com/v1`
    - `openrouter`: `https://openrouter.ai/api/v1`
    - `local`: `http://127.0.0.1:11434/v1`, editable, with an LM Studio hint of `:1234`
  - The model is a user setting. It's required, except local, which defaults to the first model from `GET /models`.

- [ ] **Step 1: Write the failing tests** (wiremock):
  - The request shape for each.
  - `numbered_reply_parsed`
  - `count_mismatch_retries_per_paragraph`
  - `refusal_or_empty_is_bad_response`
  - `local_needs_no_key`
  - `openrouter_sends_bearer`
- [ ] **Step 2: Run.** Expected: FAIL.
- [ ] **Step 3: Implement** and register the engines (disabled by default).
- [ ] **Step 4: Run.** Expected: PASS.
- [ ] **Step 5: Commit** with the message `feat: Gemini, Claude and OpenAI-compatible engines`.

### Task 8: Translate view: full chapter and side panel

**Files:**
- Create:
  - `src/features/translate/{TranslatePage.tsx, ChapterView.tsx, TranslatePanel.tsx, EngineCard.tsx, useTranslation.ts, selection.ts}`
  - `src/lib/diff.ts`
  - `src/features/onboarding/GoogleNotice.tsx`

**Interfaces:**
- Consumes these commands: `get_chapter`, `translate` and its `translation` events, `save_drafts`, `set_chapter_status`, `list_engines`, `get_setting('enginesShown')`.
- Produces:
  - `diffHighlights(texts: string[]): Segment[][]`, where `Segment = {text: string, unique: boolean}`. A word is `unique` when no other text's word-level diff (`diffWords`) matches it.
  - `selectionReducer(state: number[], action: {type:'click'|'shiftClick', index: number}): number[]`

**Behaviour** (mockup "Translate"):
- **The chapter view** shows the whole chapter as one text: the source, with drafts below each paragraph and a Hide/Show drafts toggle. The paragraph list is virtualized.
- **Selecting:** click a paragraph to select it; Shift-click selects a range.
- **The panel** opens when the user presses **Translate selection**. It shows N engine cards, where N comes from the `enginesShown` setting (default 1) or the panel's 1–4 switch, and the cards are the first N enabled engines in order.
- **Highlights** appear only when N ≥ 2.
- **Use** fills the draft box with that engine's wording.
- **Insert into chapter** saves drafts: split on blank lines when the count matches the selection, else everything goes into the first selected paragraph. Inserting also sets the chapter to Drafted if it was Raw.
- **Header** shows a progress chip ("x of y paragraphs drafted"), **Export**, and a status menu.
- **Google free notice:** the first time google_free runs, a one-time notice explains that it's unofficial, may stop working, and is against Google's terms. It offers **Set up DeepL** and **Set up Gemini** (deep links to their setup guides) and **Continue**. It's stored as the setting `googleNoticeSeen`.
- **When google_free errors** with `Blocked`, its card shows "Google Translate isn't responding right now" plus the same two set-up buttons.

- [ ] **Step 1: Write the failing tests:**
  - `diff.test.ts`:
    - identical texts have no unique words
    - `["The boy did", "The man did"]` gives `boy` unique in 0 and `man` unique in 1
    - one text alone has no unique words
  - `selection.test.ts`:
    - click selects one
    - Shift-click from 2 to 5 gives `[2,3,4,5]`
    - Shift-click backwards
  - `TranslatePanel.test.tsx`:
    - with the default settings, exactly 1 card named "Google Translate" and no `<mark>`
    - switching to 2 shows 2 cards with marks
    - Insert splits on blank lines
  - `GoogleNotice.test.tsx`: shows once, then not after `googleNoticeSeen`.
  - `ChapterView.test.tsx`: renders 500 paragraphs, with fewer than 100 in the DOM.
- [ ] **Step 2: Run.** Expected: FAIL.
- [ ] **Step 3: Implement**, following the mockup's layout and colours: the selected paragraph uses an amber tint and border, and engine dots use the engine colour.
- [ ] **Step 4: Run** `npx vitest run translate diff`. Expected: PASS.
- [ ] **Step 5: Commit** with the message `feat: full-chapter Translate view with engine side panel`.

### Task 9: Built-in browser

**Files:**
- Create: `src-tauri/src/browser/{mod.rs,popup.rs}`, `src-tauri/capabilities/{main.json,browser.json}`, `src/features/browse/{BrowsePage.tsx,BrowserToolbar.tsx}`
- Port from: `spikes/01-webview/src-tauri/src/browser.rs` and `lib.rs` (resize handler)

**Interfaces:**
- Produces these commands: `open_url(url)`, `show_view("browse"|"app")`, `browser_nav("back"|"forward"|"reload")`, `forget_logins()`, `open_devtools()` (debug only).
- Events: `browser-url`, `browser-title`, `view-changed`.
- Setting `forgetLoginsOnClose`, which wipes the profile at exit.
- The `TOOLBAR_H` offset is measured from the real toolbar height (sent by the UI through `set_browser_top(px)`), not hard-coded.

- [ ] **Step 1: Port the tests:**
  - `browser_capability_only_grab_result`
  - `no_capability_uses_windows_key`
  - all of `is_signin_popup`'s tests
- [ ] **Step 2: Write a new test:** `browser_profile_dir_under_app_data`.
- [ ] **Step 3: Run.** Expected: FAIL until ported.
- [ ] **Step 4: Implement** from the spike, following RESULT.md's lessons:
  - a child webview below the app's toolbar
  - `get_webview("browser")` everywhere
  - new-tab links navigate in place
  - sign-in popups share the profile, are muted, and close on `WindowCloseRequested`
  - the browser is hidden when the user leaves Browse
- [ ] **Step 5: Write the toolbar UI** as in the mockup: back, forward, reload, the address bar (Enter navigates, a padlock for https), ★ bookmark, **Grab chapter** and **Grab next…**.
- [ ] **Step 6: Run** `cargo test browser`. Expected: PASS.
- [ ] **Step 7: Commit** with the message `feat: built-in browser inside the main window`.

### Task 10: Grabbing: extraction, garble check, novel matching, batch

**Files:**
- Create: `src-tauri/src/grab/{mod.rs,garble.rs,batch.rs,extract.js,sites/qidian.js,common_zh.txt}`, `src/features/browse/{GrabToast.tsx,AssignNovelDialog.tsx}`
- Port from: `spikes/01-webview/grab/extract.js` and `grab.rs`

**Interfaces:**
- Produces:
  - `garble::check(paragraphs: &[String], lang: Lang) -> GarbleVerdict { Ok | Garbled { reason: String } }`. The rules, from spec §8a:
    - private-use characters above 2%
    - any `U+FFFD`
    - for `Zh` only: more than 30% of CJK characters outside `common_zh.txt` (the 3,500-character Level 1 list of the General Standard Chinese Characters table, bundled with `include_str!`)
  - `match_novel(url, novels) -> Option<i64>`, the longest `book_url_prefix` match.
  - Commands `grab()`, which emits `grab-done {result, verdict, novelId?}`, and `grab_next(n: u32)`.
- Batch loop: grab, then navigate to `next_url`, wait for the page-load-finished event (15 s timeout), wait 2 s, and repeat. It stops on: no `next_url`, a garbled verdict, a login wall (fewer than 3 paragraphs), an error, or n reached. It emits `batch-progress {done, total, stoppedReason?}`.

- [ ] **Step 1: Write the failing tests:**
  - `garble_ok_for_plain_chinese`
  - `garble_pua_over_2pct`
  - `garble_replacement_char`
  - `garble_rare_chars_zh_only`: the same rare-character text passes as `Ja`
  - `garble_ok_for_kana_and_hangul`
  - `match_novel_longest_prefix`
  - `batch_stops_on_*`: one test for each stop reason, using a fake grabber trait
- [ ] **Step 2: Run.** Expected: FAIL.
- [ ] **Step 3: Implement.**
  - The first grab from an unknown book opens **AssignNovelDialog**: create a new novel (prefilled from the page title, with the book prefix taken from the URL) or pick an existing one. The chapter number is the next one after the novel's last.
  - **GrabToast** follows the mockup: "Chapter N grabbed · x paragraphs · no garbled text", with **Translate now** and **Keep browsing**. A garbled grab shows a warning and saves nothing.
  - The **Grab next…** menu offers 5, 10 and 20 with a stop button.
- [ ] **Step 4: Run** `cargo test grab`. Expected: PASS.
- [ ] **Step 5: Commit** with the message `feat: chapter grabbing with garble check and batch grab`.

### Task 11: Bookmarks with folders

**Files:**
- Create: `src-tauri/src/db/bookmarks.rs`, `src/features/browse/{BookmarksBar.tsx,BookmarkFolderMenu.tsx,bookmarkOps.ts}`

**Interfaces:**
- Produces these commands:
  - `list_bookmarks() -> Vec<Bookmark {id, parent_id, kind: Link|Folder, title, url?, position}>`
  - `add_bookmark(title, url, parent_id?)`
  - `rename_bookmark(id, title)`
  - `delete_bookmark(id)`, which also deletes a folder's children
  - `move_bookmark(id, parent_id?, position)`
  - `make_folder_from_drop(dragged_id, target_id) -> folder_id`
- Defaults, seeded on first run in this order:
  1. Second Life Translations — `https://secondlifetranslations.com/login/`
  2. folder **Raw sites**: Qidian `https://www.qidian.com/`, JJWXC `https://www.jjwxc.net/`, Syosetu `https://syosetu.com/`, Kakuyomu `https://kakuyomu.jp/`, Naver Series `https://series.naver.com/`, Kakao Page `https://page.kakao.com/`
  3. NovelUpdates `https://www.novelupdates.com/`
  4. Patreon `https://www.patreon.com/`
  5. Ko-fi `https://ko-fi.com/`
  6. My WordPress `https://wordpress.com/log-in`
- `bookmarkOps.dropResult(over: Bookmark, dragged: Bookmark) -> 'intoFolder' | 'makeFolder' | 'reorder'`

- [ ] **Step 1: Write the failing tests:**
  - `seed_order_exact`, with SLT first
  - `drop_link_on_link_makes_folder_named_New_folder_with_both`
  - `drop_on_folder_moves_inside`
  - `delete_folder_deletes_children`
  - UI: `dropResult` cases; the folder button opens the menu listing its children; Ctrl+D on a page adds a bookmark
- [ ] **Step 2: Run.** Expected: FAIL.
- [ ] **Step 3: Implement** with @dnd-kit, following the mockup. The bar shows a "drag onto another to make a folder" tip until the user makes their first folder. The ★ in the address bar toggles a bookmark for the current page.
- [ ] **Step 4: Run.** Expected: PASS.
- [ ] **Step 5: Commit** with the message `feat: bookmarks bar with folders and defaults`.

### Task 12: Settings pages

**Files:**
- Create: `src/features/settings/{SettingsPage.tsx, EnginesTab.tsx, EngineSetupGuide.tsx, engineGuides.ts, AppearanceTab.tsx, ExportTab.tsx, BrowserTab.tsx, UpdatesTab.tsx, AboutTab.tsx}`

**Interfaces:**
- Consumes the engine commands (Task 5), settings (Task 2) and updater commands (Task 15; until then, UpdatesTab shows a disabled state).
- `engineGuides: Record<engineId, {cost: string, signupUrl: string, steps: string[], fields: ('key'|'region'|'model'|'baseUrl')[]}>`. The copy comes from the mockup and spec (DeepL, Gemini, Google Cloud, Azure, Claude, OpenAI, DeepSeek, OpenRouter, Local, Google free warning, Bing free warning).
- The signup link opens in the built-in browser (`open_url` + `show_view('browse')`).

**Tabs** (mockup "Settings"):
- **Sidebar usage meter** (as in the first mockup): the most-used keyed engine this month against its free limit, from `get_usage`. It is hidden when only Google free is in use.
- **Engines:**
  - the "Engines shown at once" 1–4 switch (`enginesShown`)
  - engine rows with drag-to-reorder, an on/off switch, status (Ready, Connected, Needs key, Off, Unofficial) and the free-tier meter
  - **Set up** opens the guide with the key field (`type=password`), **Test key** and **Save and turn on**
- **Appearance:** the six theme cards with a live preview.
- **Saving and export:** the one-file and separate-files cards with example file names that follow the chosen format, plus the format pills.
- **Browser and logins:** the "Forget my logins when I close the app" switch and **Forget logins now**.
- **Updates:** see Task 15.
- **About and credits:**
  - version and **Check for updates**
  - the sponsor card "Sponsored by Build with Liann" linking to `https://www.instagram.com/buildwithliann/`, opened in the system browser via the opener plugin
  - credits (Tauri, Mozilla Readability, CC-CEDICT, JMdict, Inter, Noto Sans SC)
  - GPL-3.0 and the repo link

- [ ] **Step 1: Write the failing tests:**
  - `engineGuides` has an entry for every engine `list_engines` returns
  - the guide for `deepl` shows its signup URL and a key field; `local` shows a base URL and no key field
  - **Test key** shows a success or plain-language error from a mocked `test_engine`
  - the theme click calls `setSetting('theme', ...)`
  - the export example names update when the format changes
  - About contains the exact sponsor URL
- [ ] **Step 2: Run.** Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run.** Expected: PASS.
- [ ] **Step 5: Commit** with the message `feat: settings — engines, appearance, export, browser, about`.

### Task 13: First-run tour and walkthroughs

**Files:**
- Create: `src/features/onboarding/{tours.ts,useTour.ts,HelpMenu.tsx}`

**Interfaces:**
- `tours: Record<TourId, DriveStep[]>`, with TourIds:
  - `firstRun` (sidebar → Browse → Grab → Translate selection → panel → Settings engines)
  - `engineSetup`
  - `batchGrab`
  - `compareEngines` (the highlighting)
  - `exportModes`
  - `bookmarkFolders`
- The Phase 2 topics (glossary, clean-up rules, WordPress passwords) are added in Phase 2.
- `useTour(id)` starts the tour, and `firstRun` starts automatically once (setting `tourSeen.firstRun`).
- `HelpMenu` sits at the bottom of the sidebar and lists every tour.

- [ ] **Step 1: Write the failing tests:**
  - `firstRun` starts on the first launch and not after
  - every tour step's `element` selector exists on its page (render each page and query)
  - HelpMenu lists 6 tours
- [ ] **Step 2: Run.** Expected: FAIL.
- [ ] **Step 3: Implement** with driver.js, styled with the theme variables. Add `data-tour="…"` attributes to the targeted elements.
- [ ] **Step 4: Run.** Expected: PASS.
- [ ] **Step 5: Commit** with the message `feat: first-run tour and feature walkthroughs`.

### Task 14: Qidian left-click investigation (time-boxed to half a day)

**Files:**
- Modify: `src-tauri/src/browser/mod.rs` (only if a fix is found)
- Create: `docs/notes/qidian-left-click.md`

- [ ] **Step 1: Reproduce with the user.** In a dev build, log the left-click with a devtools console `click` listener on `document` (capture phase) and read Qidian's handler stack.
- [ ] **Step 2: Compare with Edge.** Compare `navigator.userAgent`, `navigator.webdriver`, `window.chrome` and the presence of `__TAURI_INTERNALS__` between the app and Edge on the same page.
- [ ] **Step 3: Try the likely fixes one at a time,** asking the user to click after each:
  - set the webview user agent to Edge's
  - hide `__TAURI_INTERNALS__` on qidian.com (an init script that deletes it; grabbing there then falls back to the `transtato-grab://` navigation path)
  - make an injected script turn left-clicks on `<a target=_blank>` into same-tab navigation
- [ ] **Step 4: Write up.** Record the findings in the notes file. If a fix works, add a test of its pure part (for example, a user-agent string builder) and commit with the message `fix: Qidian left-clicks in built-in browser`. Otherwise commit the notes with the message `docs: Qidian left-click findings`; middle-click stays as the documented workaround.

### Task 15: Updater, release pipeline, installer

**Files:**
- Create: `src-tauri/src/updater.rs`, `src/features/settings/UpdatesTab.tsx` (complete it), `.github/workflows/release.yml`
- Modify: `tauri.conf.json` (`bundle.windows.nsis.installMode: "currentUser"`, updater `pubkey`, `createUpdaterArtifacts: true`), `README.md`

**Interfaces:**
- Produces:
  - `UpdateMode = Tell | Auto | Off`
  - Setting `updateMode` (default `Tell`) and setting `betaUpdates` (default false)
  - `choose_endpoint(beta: bool, releases: &[GhRelease]) -> Option<Url>`. Stable is `https://github.com/EntropicEquanimity/transtato/releases/latest/download/latest.json`; beta is the newest release, prerelease included, from the unauthenticated GitHub API list, using that release's `latest.json` asset.
  - `is_skipped(version, skipped: &[String]) -> bool`
  - Commands:
    - `check_update(force: bool) -> Option<{version, notes}>`
    - `install_update()`, which runs `backup::pre_update` and then the plugin's download-and-install
    - `go_back()`, which finds the previous release's NSIS `.exe` in the GitHub API list, downloads it to temp, and runs it. It records the version being left in `skippedVersions`, and the database restore happens on the next launch if the schema version is newer than that version's.
  - A background check at startup and every 6 hours. It emits `update-ready`, which shows the banner "Update ready: Transtato {v} (you have {cur})" with **Install**. In Auto mode it installs at the next quiet restart.

- [ ] **Step 1: Write the failing tests:**
  - `choose_endpoint_stable`
  - `choose_endpoint_beta_picks_newest_prerelease`
  - `skipped_version_not_offered_unless_forced`
  - `pre_update_backup_named_with_schema`
- [ ] **Step 2: Run.** Expected: FAIL.
- [ ] **Step 3: Implement**, with the UpdatesTab (mode radio, beta switch, **Check now**, release notes, **Go back**) and the banner component.
- [ ] **Step 4: Run.** Expected: PASS.
- [ ] **Step 5: Set up signing (needs the user's OK).** Run `npx tauri signer generate -w ~/.tauri/transtato.key` and put the public key in `tauri.conf.json`. With the user's go-ahead, set the repo secrets `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` using `gh secret set`. The private key never enters the repo.
- [ ] **Step 6: Write `release.yml`.**
  - Triggers: `workflow_dispatch` with a `version` input, and tags `v*`.
  - It runs the CI checks, sets the version in `package.json`, `Cargo.toml` and `tauri.conf.json`, then runs `tauri-apps/tauri-action` on a matrix of windows-latest, macos-latest and ubuntu-22.04 with `includeUpdaterJson: true`.
  - It publishes the GitHub Release, as a prerelease when the version contains `-`.
- [ ] **Step 7: Update the README** with plain install steps (download `Transtato_x.y.z_x64-setup.exe`, then the "Windows protected your PC" → More info → Run anyway step, plus macOS right-click → Open) and screenshots taken from the app.
- [ ] **Step 8: Release a pre-release.** Run the workflow with `0.1.0-beta.1`, install it on this PC, then release `0.1.0-beta.2` and confirm the app offers and installs the update. **Go back** returns to beta.1.
- [ ] **Step 9: Commit** with the message `feat: self-updater, release pipeline, per-user installer`.

---

## After Phase 1

- Run a whole-branch review. Then the user does a hands-on pass of the installed beta: grab a chapter, translate with 1 and then 2 engines, insert, export both modes, change the theme, use bookmark folders, and update.
- Then write the Phase 2 plan (glossary, editor, clean-up rules, dictionary, EPUB export) and the Phase 3 plan. For Phase 3, check first which platform Second Life Translations runs on.
