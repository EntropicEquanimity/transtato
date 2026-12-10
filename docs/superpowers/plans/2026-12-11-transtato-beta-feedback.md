# Beta feedback batch: implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Ship the six batches of beta feedback: polish, library, browser tabs, translate page, WordPress posting and audio. The result is one beta release the user tests in one pass.

**Architecture:**
- **Backend:** Rust/Tauri, with SQLite through rusqlite_migration.
- **Front end:** React 19 with zustand, Tailwind 4 and vitest.
- **Browser tabs:** each tab is a child webview of window `main`, labelled `browser-{tabId}`, sharing the one browser profile.
- **WordPress posting:** fills the block editor from inside a browser tab, through a script Rust injects.
- **Logic:** pure functions in their own files with unit tests; UI and commands call them.

**Tech Stack:**
- Tauri 2.13 (unstable multi-webview), Rust 2024, rusqlite, rusqlite_migration
- React 19, TypeScript, Tailwind 4, zustand, @dnd-kit, vitest with jsdom

**Spec:** `docs/superpowers/specs/2026-12-11-transtato-beta-feedback-design.md`. Read it with this plan; it holds the reasons and the user's decisions.

## Global Constraints

- **Async webview commands:** every Tauri command that creates, closes, shows or navigates a webview is `async`, and `webview_creating_commands_are_async` in `src-tauri/src/browser/capabilities_test.rs` lists each one. A sync command creating a webview deadlocks the main thread on Windows.
- **Migrations:** additive only. Add migration 2; never edit migration 1. Don't rebuild tables, so an older build can still open the database. The one exception is the `chapters` rebuild in Task 5.
- **No orange defaults:** Light and Dark use a non-orange accent. Every accent use reads `var(--accent)` / `var(--ink)` and its palette siblings; no hard-coded amber (`#F2B544`, `#F2C66B`, `#8A5A00`).
- **Releases:** Windows only, through `.github/workflows/release.yml`.
- **Testing:** don't install or launch the installed app from a session. Test with `src-tauri\target\release\transtato.exe` (`npx tauri build --no-bundle`), moved to the second monitor (x -1920 to 0). Real clicks go through `%TEMP%\claude\s\589323471498\scratchpad\wininfo.ps1`, or a copy of it.
- **Commands:**
  - Run cargo from PowerShell with `$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"`.
  - Rust tests: `cargo test --manifest-path src-tauri/Cargo.toml`.
  - Front-end tests: `npx vitest run`.
  - Type check: `npx tsc --noEmit`.
  - Filter output to failures and totals.
- **Silence:** runs stay silent; the narration tests must not play audio.
- **Commits:** commit and push after each task with tests passing; Conventional Commits; end with the `Co-Authored-By` line.
- **Copy:** UI text follows the existing style: plain words, sentence case, no jargon.

## Review Focus

1. **Splitting edges:**
   - one paragraph alone over the limit stays whole as its own part
   - a chapter exactly at the limit isn't split
   - text with no Chinese (Korean, Japanese) counts characters the same way
   - Pinned in Task 7.
2. **Tabs across restarts:**
   - closing the active tab activates its neighbour
   - closing the last tab leaves a blank state the user can type a URL into, not a crash
   - a saved tab list with no active tab activates the first
   - Pinned in Task 9.
3. **Address bar guesses:**
   - `localhost:1420` and `192.168.1.5` open as addresses
   - `reborn chapter 5` and `重生` are searched
   - `https://x.com/a b` opens as an address
   - Pinned in Task 11.
4. **Slug and title building:**
   - an acronym with capitals or spaces is lower-cased with spaces turned into hyphens
   - no acronym means no slug, with a note, not `-chapter-118`
   - part 0 or no part means no part suffix
   - Pinned in Task 19.
5. **Deleting the reopened chapter:** deleting the chapter that "Reopen the last chapter" points to shows the picker, not an error. Pinned in Task 14.

---

## Batch 1: Polish

### Task 1: App icon from the user's potato

**Files:**
- Create: `scripts/cutout-icon.mjs`, `src-tauri/icons/source/transtato-potato-cutout.png`
- Modify: `src-tauri/icons/*` (regenerated), `src/features/settings/AboutTab.tsx`, `README.md`

**Interfaces:**
- Produces: `src-tauri/icons/source/transtato-potato-cutout.png` (transparent background). The About page shows `src-tauri/icons/source/transtato-logo.png`; copy it to `src/assets/transtato-logo.png` for the bundler.

- [ ] **Step 1:** Write `scripts/cutout-icon.mjs <in.png> <out.png>`. It flood-fills from the four corners, making near-black pixels (each channel ≤ 24) transparent, so the potato's dark outline, which is enclosed, survives. It also crops to the potato's bounding box with 6% padding on a square canvas. Use `pngjs` as a dev dependency.
- [ ] **Step 2:** Run it on `transtato-potato.png`, then open the output (Read the PNG). Expected: the potato and its outline, no black box around it.
- [ ] **Step 3:** Run `npx tauri icon src-tauri/icons/source/transtato-potato-cutout.png`. Expected: `src-tauri/icons/` regenerated, with `icon.ico` among the files.
- [ ] **Step 4:** Show the full logo at the top of the About page (max width 220 px). Add it to the top of the README.
- [ ] **Step 5:** Build with `npx tauri build --no-bundle`. Check the exe's icon: `(Get-Item src-tauri\target\release\transtato.exe)` has the icon, and it shows in the title bar when launched.
- [ ] **Step 6:** Commit with `feat: potato app icon`.

### Task 2: Colours, scrollbars, highlight toggle, text-only note

**Files:**
- Modify: `src/theme/palettes.ts`, `src/theme/palettes.test.ts`, `src/index.css`, `src/features/settings/AppearanceTab.tsx`
- Modify: whichever files `src/features/translate/EngineCard.tsx` and `src/lib/diff.ts` touch for highlight rendering
- Modify: `README.md`, `src/features/settings/AboutTab.tsx`

**Interfaces:**
- Produces: setting `diffHighlights: boolean`, default `true`, read with `getSetting("diffHighlights", true)`.

- [ ] **Step 1: Test.** In `palettes.test.ts`, add `light and dark accents are not orange`. For `light` and `dark`, convert `accent` to HSL and assert the hue is outside 15°–50°. Keep the existing contrast tests passing.
- [ ] **Step 2:** Run vitest. Expected: the new test fails on `#F2B544`.
- [ ] **Step 3: Accents.** Set Light `accent #5B5BD6, onAccent #FFFFFF, ink #3E3EB8` and Dark `accent #8B8CF8, onAccent #0B0B24, ink #A9AAFF`. These are a violet-blue; adjust within that hue if a contrast test fails.
- [ ] **Step 4: Hard-coded amber.** Grep `src/` for `F2B544`, `F2C66B`, `8A5A00`, `amber`, `orange` and `yellow-` in class names; replace each use with the palette variables.
- [ ] **Step 5: Scrollbars.** In `src/index.css`, theme scrollbars for the app:
  - `scrollbar-color: var(--border) transparent`
  - `::-webkit-scrollbar` 10 px wide
  - thumb `var(--border)`, hover `var(--muted)`, track transparent
- [ ] **Step 6: Highlight toggle.** Add a "Highlight where engines disagree" switch to Appearance, bound to `diffHighlights`. When it's off, `EngineCard` renders plain text. Test in `TranslatePanel.test.tsx`: `diff highlights off renders no marks`, asserting no `mark` elements when the setting is false.
- [ ] **Step 7: Text-only note.** Add the line "Transtato works with text only: webtoons, manga and manhwa aren't supported." to the README (under what it does) and the About page.
- [ ] **Step 8:** Run vitest and tsc. Expected: all pass.
- [ ] **Step 9:** Commit with `feat: non-orange accents, themed scrollbars, highlight toggle`.

### Task 3: Grab notice as a 5-second pop-up

**Files:**
- Modify: `src/features/browse/GrabToast.tsx`, `src/features/browse/GrabToast.test.tsx`, `src/features/browse/BrowsePage.tsx`

**Interfaces:**
- Consumes: the existing `GrabToast` props.
- Produces: `GrabToast` adds `autoHideMs?: number` (default `5000`) and calls `onClose` when the time is up.

- [ ] **Step 1: Tests** with `vi.useFakeTimers()`:
  - `closes after 5 seconds`: advance 5000 ms; `onClose` has been called once
  - `pauses while hovered`: fire `mouseEnter`, advance 10000 ms, and `onClose` hasn't been called; fire `mouseLeave`, advance 5000 ms, and it has been called
- [ ] **Step 2:** Run vitest. Expected: both fail.
- [ ] **Step 3: Implement.** A position-fixed card in the bottom-right corner of the browse area, overlaying the page, with a slide-in and a timer that pauses on hover. Remove the space `BrowsePage` reserved for it. The browser webview is a native child window, so a DOM element can't draw over it. Instead, while the pop-up shows, shrink the browser bounds from the bottom by the card's height plus 16 px, and restore them on close.
- [ ] **Step 4:** Run vitest. Expected: both pass.
- [ ] **Step 5:** Commit with `feat: grab notice pops up and hides after 5 seconds`.

### Task 4: Own title bar

**Files:**
- Create: `src/components/TitleBar.tsx`, `src/components/TitleBar.test.tsx`
- Modify: `src-tauri/tauri.conf.json` (`"decorations": false` on the main window), `src-tauri/capabilities/main.json`, `src/App.tsx`, `src/features/browse/BrowsePage.tsx`

**Interfaces:**
- Produces: `<TitleBar />`, 32 px high, as the first row of the app shell. The browser's reported top (`setBrowserTop`) must include the 32 px.

- [ ] **Step 1: Test.** `TitleBar.test.tsx`: the minimise, maximise and close buttons call the mocked `getCurrentWindow().minimize()`, `toggleMaximize()` and `close()`, and the bar has `data-tauri-drag-region`.
- [ ] **Step 2:** Run vitest. Expected: fails (no component).
- [ ] **Step 3: Implement.**
  - The bar holds the potato icon, "Transtato" and three 46 px buttons, using `var(--nav)` and `var(--text)`; close hovers red `#C42B1C`.
  - Add `core:window:allow-minimize`, `core:window:allow-toggle-maximize`, `core:window:allow-close`, `core:window:allow-start-dragging` and `core:window:allow-is-maximized` to `main.json`.
  - Swap the maximise and restore icons on the window's resize event.
- [ ] **Step 4:** Run vitest. Expected: passes.
- [ ] **Step 5: Real-window check.** Use the local build on the second monitor, with real clicks:
  - drag moves the window
  - double-click maximises
  - minimise and close work
  - the window resizes from its right and bottom edges
  - the browser webview starts below both the title bar and the toolbar

  If edge resizing doesn't work, use Tauri's `startResizeDragging` from thin edge strips (add `core:window:allow-start-resize-dragging`).
- [ ] **Step 6:** Commit with `feat: themed title bar`.

## Batch 2: Library

### Task 5: Migration 2 and model fields

**Files:**
- Modify: `src-tauri/src/db/migrations.rs`, `src-tauri/src/db/library.rs` (structs and queries), `src-tauri/src/db/bookmarks.rs` (seed URL), `src/lib/ipc.ts` (types)

**Interfaces:**
- **New novel fields:**
  - `status TEXT NOT NULL DEFAULT 'inProgress'`, one of `preview | inProgress | complete | inactive`
  - `acronym TEXT NOT NULL DEFAULT ''`
  - `wp_category TEXT NOT NULL DEFAULT ''`
  - `wp_tags TEXT NOT NULL DEFAULT '[]'` (a JSON array of strings)
  - `chapter_type TEXT NOT NULL DEFAULT 'Chapter'`
- **New chapter field:** `part INTEGER` (nullable).
- **Chapters table rebuild:** the table-level `UNIQUE(novel_id, number)` would stop two parts sharing a number, and SQLite can't drop it in place. So migration 2 rebuilds `chapters`:
  1. Create `chapters_new` with the same columns plus `part INTEGER` and no table-level uniqueness rule.
  2. Copy the rows, drop the old table, rename the new one.
  3. Add `CREATE UNIQUE INDEX chapters_novel_number_part ON chapters(novel_id, number, COALESCE(part, 0))`.

  Run it with foreign keys off for the copy (`PRAGMA foreign_keys=OFF` before, `PRAGMA foreign_key_check` then `ON` after, as SQLite's table-rebuild steps describe), so drafts and engine results keep their chapter IDs. This is the one allowed exception to "no rebuilds". An older build can still open the database, because the column set is a superset.
- **Tabs table:** `CREATE TABLE tabs (id INTEGER PRIMARY KEY, url TEXT NOT NULL, title TEXT NOT NULL DEFAULT '', position INTEGER NOT NULL, active INTEGER NOT NULL DEFAULT 0)`.
- **SLT bookmark:** `UPDATE bookmarks SET url='https://secondlifetranslations.com/wp-admin/index.php' WHERE url='https://secondlifetranslations.com/login/' AND title='Second Life Translations'`, and change the seed to the new URL.
- **Rust:** `NovelStatus` enum (serde camelCase), `Novel` gains `status, acronym, wp_category, wp_tags: Vec<String>, chapter_type`, and `Chapter` gains `part: Option<i32>`.
- **TypeScript:** `NovelStatus = "preview" | "inProgress" | "complete" | "inactive"`; `Novel` gains `status, acronym, wpCategory, wpTags: string[], chapterType`; `Chapter` gains `part: number | null`.

- [ ] **Step 1: Tests** in `migrations.rs` and `library.rs`:
  - `migration_2_keeps_chapters_and_drafts`: a database at migration 1 with one chapter and a draft keeps both after migrating up
  - `two_parts_share_a_number`: inserting chapter 118 part 1 and part 2 succeeds; a second part 1 fails
  - `slt_bookmark_updated_only_if_untouched`
  - `existing_novels_default_in_progress`
- [ ] **Step 2:** Run cargo test. Expected: the new tests fail.
- [ ] **Step 3: Implement** migration 2 and the struct and query changes. `save_raw_chapter` keeps matching on `(novel_id, number, part)`.
- [ ] **Step 4:** Run cargo test, vitest and tsc. Expected: all pass.
- [ ] **Step 5:** Commit with `feat: library schema for status, WordPress fields, parts and tabs`.

### Task 6: Library commands

**Files:**
- Modify: `src-tauri/src/db/library.rs`, `src-tauri/src/lib.rs` (handler list), `src/lib/ipc.ts`

**Interfaces:**
- Produces Rust functions plus commands with the same names, and the matching `ipc.ts` wrappers:
  - `update_novel(id: i64, patch: NovelPatch) -> Novel`, where `NovelPatch` has all-optional `title_en, status, acronym, wp_category, wp_tags, chapter_type`
  - `delete_novel(id: i64)`
  - `delete_chapter(id: i64)`
  - `update_chapter_meta(id: i64, title_en: Option<String>, number: Option<i32>, part: Option<Option<i32>>) -> Chapter`
- `ipc.ts` wrappers: `updateNovel(id, patch)`, `deleteNovel(id)`, `deleteChapter(id)`, `updateChapterMeta(id, {titleEn?, number?, part?})`.

- [ ] **Step 1: Tests:**
  - `delete_novel_cascades`: chapters, paragraphs, drafts and engine_results are gone
  - `delete_chapter_leaves_others`
  - `update_novel_patch_only_changes_given_fields`
  - `update_chapter_meta_rejects_duplicate_number_part`: returns `AppError::Invalid`
- [ ] **Step 2:** Run cargo test. Expected: fails.
- [ ] **Step 3:** Implement and register the commands.
- [ ] **Step 4:** Run cargo test. Expected: passes.
- [ ] **Step 5:** Commit with `feat: edit and delete novels and chapters`.

### Task 7: Automatic chapter splitting

**Files:**
- Create: `src-tauri/src/db/split.rs` (pure logic, declared in `db/mod.rs`)
- Modify: `src-tauri/src/db/library.rs`, `src-tauri/src/grab/mod.rs:112`, `src/features/library/ImportDialog.tsx`, `src/lib/ipc.ts`, `src/features/settings/ExportTab.tsx` (setting UI)

**Interfaces:**
- `pub fn char_count(s: &str) -> usize`: counts characters that aren't whitespace.
- `pub fn split_paragraphs(paras: &[String], limit: usize) -> Vec<Vec<String>>`. Returns one group when `limit == 0` or the total is at most `limit`.
- `pub fn save_raw_chapter_parts(conn, novel_id, number, title_src, url, paragraphs, limit) -> AppResult<Vec<Chapter>>`.
  - Calls `save_raw_chapter` once per group, with `part = None` for a single group and `Some(1..)` otherwise.
  - Re-grab carries drafts by paragraph as `save_raw_chapter` does today.
  - Leftover higher parts from an earlier longer split are deleted only if they have no drafts; otherwise they're kept and marked stale.
- Command `save_raw_chapter` gains `part: Option<i32>`, and a new command `save_raw_chapter_split(novel_id, number, title_src, url, paragraphs) -> Vec<Chapter>` reads the limit from the settings.
- Setting `splitLimit: number`, default `4000`; `0` means off. It's read in Rust through `settings::get(conn, "splitLimit")`.
- `GrabDone` keeps its shape; its chapter is part 1.

**Algorithm (not determined by the signature):** fill greedily up to `limit`. A paragraph that alone exceeds `limit` becomes its own group. Then, if there are two or more groups, rebalance the last two by moving paragraphs from the second-to-last group to the last while the difference between them shrinks.

- [ ] **Step 1: Tests** in `split.rs`:
  - `under_limit_is_one_group`
  - `exactly_limit_is_one_group`
  - `nine_thousand_chars_make_three_groups_at_paragraph_boundaries`, where no group exceeds 4000 except a single oversize paragraph
  - `huge_single_paragraph_stays_whole`
  - `last_two_groups_are_balanced`, with the size difference at most the largest moved paragraph
  - `zero_limit_means_off`
  - `korean_counts_without_spaces`
- [ ] **Step 2: Tests** in `library.rs`:
  - `long_chapter_saves_as_parts`
  - `short_chapter_has_no_part`
  - `regrab_carries_drafts_into_parts`
- [ ] **Step 3:** Run cargo test. Expected: fails.
- [ ] **Step 4: Implement.** Grab calls `save_raw_chapter_parts`, and `ImportDialog` calls `saveRawChapterSplit`. Add a "Split chapters longer than [4000] characters (0 = never)" number field in Settings → Saving and export.
- [ ] **Step 5:** Run cargo test, vitest and tsc. Expected: all pass.
- [ ] **Step 6:** Commit with `feat: split long chapters into parts`.

### Task 8: Library page controls

**Files:**
- Create: `src/features/library/EditNovelDialog.tsx`, `src/features/library/NovelMenu.tsx`
- Modify: `src/features/library/LibraryPage.tsx`, `NovelCard.tsx`, `ChapterTable.tsx`, `LibraryPage.test.tsx`

**Interfaces:**
- Consumes: Task 6 wrappers; `listChapters(novelId, status)`.

- [ ] **Step 1: Tests** in `LibraryPage.test.tsx`:
  - `clicking a novel filters chapters`: `listChapters` is called with that novel's id, and "All novels" calls it with `null`
  - `deleting a novel asks first`: the confirm names the novel, and `deleteNovel` is called only after confirming
  - `status badge shows In-Progress by default`
  - `chapter row shows part`: renders "118 · Part 2"
- [ ] **Step 2:** Run vitest. Expected: fails.
- [ ] **Step 3: Implement.**
  - **Novel menu (⋯):** Edit, then Status (Pre-view / In-Progress / Complete / Inactive), then Delete.
  - **Edit novel dialog:** English title, acronym, WordPress category, tags (comma-separated) and chapter type.
  - **Chapter row menu:** Delete.
  - **Confirm copy:** "Delete {title} and its {n} chapters? Daily backups can bring it back."
- [ ] **Step 4:** Run vitest and tsc. Expected: passes.
- [ ] **Step 5:** Commit with `feat: library filtering, status, edit and delete`.

## Batch 3: Browser

### Task 9: Tabs in Rust

**Files:**
- Create: `src-tauri/src/browser/tabs.rs` (state, persistence, pure helpers)
- Modify: `src-tauri/src/browser/mod.rs`, `src-tauri/src/browser/popup.rs`, `src-tauri/src/grab/mod.rs`, `src-tauri/src/lib.rs`, `src-tauri/capabilities/browser.json` (`"webviews": ["browser-*"]`), `capabilities_test.rs`, `src/lib/ipc.ts`

**Interfaces:**
- `pub struct TabInfo { id: i64, url: String, title: String, active: bool, loaded: bool }`, serialised camelCase.
- **Async commands:**
  - `tab_list() -> Vec<TabInfo>`
  - `tab_new(url: Option<String>, background: bool) -> TabInfo`
  - `tab_close(id: i64) -> Vec<TabInfo>`
  - `tab_activate(id: i64)`
  - `tab_move(id: i64, index: usize) -> Vec<TabInfo>`
  - `tab_reopen_closed() -> Option<TabInfo>`
  - `open_url(url)` now navigates the active tab, creating one if there are none.
- **Event:** `tabs-changed` with `Vec<TabInfo>` after any change, plus the existing `browser-url` and `browser-title` events for the active tab.
- **Active-tab only:** `browser_nav`, `browser_current`, grab, `grab_next` and `forget_logins` act on the active tab; `forget_logins` closes all tabs' webviews.
- **Pure helpers in `tabs.rs`, tested:**
  - `next_active_after_close(tabs: &[TabInfo], closing: i64) -> Option<i64>`: the right neighbour, else the left
  - `normalize_restored(tabs: Vec<TabInfo>) -> Vec<TabInfo>`: exactly one active; the first when none
- **Persistence:** saved to the `tabs` table on every change (URL and title updates included). Restored at start-up without creating webviews; the active tab's webview is created when Browse is first shown, others when first activated. The closed-tab stack is in memory, capped at 20.
- **New-window requests** (`popup::handle_new_window`): sign-in pop-ups unchanged; otherwise `tab_new(url, background=false)`. *Note:* WebView2's new-window event doesn't say which mouse button was used. Open in the foreground and record this deviation in the spec's notes unless Task 12 finds a way to tell.

- [ ] **Step 1: Tests:**
  - `next_active_after_close_prefers_right`, `_falls_back_left`, `_none_when_last`
  - `normalize_restored_picks_first_when_none_active`, `_keeps_single_active`
  - `tabs_round_trip_through_db`
  - extend `webview_creating_commands_are_async` to assert `pub async fn` for `tab_new`, `tab_close`, `tab_activate`, `tab_reopen_closed` and `open_url`
- [ ] **Step 2:** Run cargo test. Expected: fails.
- [ ] **Step 3:** Implement. Webview creation stays inside async commands; the `BROWSER_LABEL` const becomes `fn tab_label(id: i64) -> String`.
- [ ] **Step 4:** Run cargo test. Expected: passes.
- [ ] **Step 5:** Commit with `feat: browser tabs in the backend`.

### Task 10: Tab strip

**Files:**
- Create: `src/features/browse/TabStrip.tsx`, `TabStrip.test.tsx`
- Modify: `src/features/browse/BrowsePage.tsx`, `BrowserToolbar.tsx`

**Interfaces:**
- Consumes: Task 9 commands and `tabs-changed`.

- [ ] **Step 1: Tests:**
  - `plus opens a new tab`
  - `middle-click closes a tab`
  - `Ctrl+T, Ctrl+W, Ctrl+Tab and Ctrl+Shift+T call the right commands`
  - `drag reorders`: `tab_move` is called with the new index
- [ ] **Step 2:** Run vitest. Expected: fails.
- [ ] **Step 3: Implement.**
  - Each tab shows its title (or the host while loading) and a × button; tabs take a width of 200 px and shrink.
  - Reorder with @dnd-kit sortable.
  - Shortcuts work while Browse is shown. The browser webview holds focus while the user is in a page, so also register `Ctrl+T`, `Ctrl+W` and `Ctrl+Tab` as webview accelerators if the DOM listener doesn't get them; check this in Step 5.
  - The strip sits above the toolbar, and the reported browser top includes it.
- [ ] **Step 4:** Run vitest and tsc. Expected: passes.
- [ ] **Step 5: Local build check**, real clicks:
  - open 3 tabs, switch, close and reorder
  - restart the exe; the tabs come back with the same one active
  - check the shortcuts work with focus inside a web page
- [ ] **Step 6:** Commit with `feat: browser tab strip`.

### Task 11: Search from the address bar

**Files:**
- Create: `src/features/browse/address.ts`, `address.test.ts`
- Modify: `BrowserToolbar.tsx`, `src/features/settings/BrowserTab.tsx`

**Interfaces:**
- `export type SearchEngine = "duckduckgo" | "google" | "bing" | "baidu"`
- `export function resolveAddress(input: string, engine: SearchEngine): string`
- Search URLs:
  - DuckDuckGo: `https://duckduckgo.com/?q=`
  - Google: `https://www.google.com/search?q=`
  - Bing: `https://www.bing.com/search?q=`
  - Baidu: `https://www.baidu.com/s?wd=`
  - plus `encodeURIComponent(input.trim())`
- Setting `searchEngine`, default `"duckduckgo"`.

- [ ] **Step 1: Tests** (`resolveAddress`):
  - `example.com` gives `https://example.com`
  - `http://a.b` stays as typed
  - `localhost:1420` gives `http://localhost:1420`
  - `192.168.1.5` gives `http://192.168.1.5`
  - `reborn chapter 5` gives a DuckDuckGo URL
  - `重生` gives a search URL
  - `https://x.com/a b` stays as an address
  - `reborn` gives a search URL
  - `baidu` engine: `重生` gives `https://www.baidu.com/s?wd=%E9%87%8D%E7%94%9F`
- [ ] **Step 2:** Run vitest. Expected: fails.
- [ ] **Step 3: Implement.** Anything with a scheme is an address; `localhost` and IP addresses (with an optional port) use `http`; text with no spaces and a dot is an address with `https://`; everything else is a search. Add the engine choice to Settings → Browser.
- [ ] **Step 4:** Run vitest. Expected: passes.
- [ ] **Step 5:** Commit with `feat: search from the address bar`.

### Task 12: JJWXC and Qidian left-clicks

**Files:**
- Create or update: `docs/notes/qidian-left-click.md` (rename to `docs/notes/left-click-sites.md`)
- Modify: whatever the root cause points to (likely `src-tauri/src/browser/popup.rs` or `same_tab.js`)

- [ ] **Step 1: Reproduce.** Use the local build with tabs, the second monitor and real left-clicks on a JJWXC chapter-list link and a Qidian chapter link. Record what happens in the browser devtools (`open_devtools`), with a capture-phase `click` and `auxclick` logger, plus whether a new-window request reaches `handle_new_window` (add an `eprintln!` temporarily).
- [ ] **Step 2: Root cause.** Write the cause in the notes file before changing code. Follow superpowers:systematic-debugging.
- [ ] **Step 3: Test.** Add a failing test for the pure part of the fix (for example a URL rule in `popup.rs`, or extend `sameTab.test.ts`).
- [ ] **Step 4:** Fix generally. Remove the qidian-only script if the general fix covers it.
- [ ] **Step 5:** Re-check both sites with real left-clicks. Run cargo test and vitest. Expected: both sites open their links on left-click.
- [ ] **Step 6:** Commit with `fix: left-clicks on JJWXC and Qidian`.

### Task 13: Bookmark drag and drop like Chrome

**Files:**
- Modify: `src/features/browse/bookmarkOps.ts`, `bookmarkOps.test.ts`, `BookmarksBar.tsx`, `BookmarkFolderMenu.tsx`

**Interfaces:**
- `export type DropTarget = { kind: "bar"; index: number } | { kind: "folder"; folderId: number } | { kind: "inFolder"; folderId: number; index: number }`
- `export function planDrop(tree: Bookmark[], draggedId: number, target: DropTarget): { parentId: number | null; position: number } | null` (`null` when the move is invalid)
- Consumes: `moveBookmark(id, parentId, position)`.

- [ ] **Step 1: Tests** (`planDrop`):
  - `drag out of folder to bar` gives parent `null` at the bar index
  - `drag onto folder` puts it last in that folder
  - `reorder within folder`
  - `folder into itself or its descendant` gives `null`
  - `same place` gives `null`
- [ ] **Step 2:** Run vitest. Expected: fails.
- [ ] **Step 3: Implement.** Items in an open folder's menu are draggable; the bar shows an insertion line between items; hovering a folder for 600 ms while dragging opens it.
- [ ] **Step 4:** Run vitest. Expected: passes.
- [ ] **Step 5:** Commit with `feat: Chrome-style bookmark drag and drop`.

## Batch 4: Translate page

### Task 14: Reopen the last chapter

**Files:**
- Modify: `src/features/translate/TranslatePage.tsx`, `src/App.tsx` (the sidebar link), `src/features/settings/ExportTab.tsx` (toggle; or a new "Translate" settings tab if it fits better)

**Interfaces:**
- Settings:
  - `lastChapterId: number | null`, written whenever a chapter is opened
  - `reopenLastChapter: boolean`, default `true`
- On `/translate` with no id: if the toggle is on and `getChapter(lastChapterId)` succeeds, navigate (replace) to `/translate/{id}`; on failure, clear `lastChapterId` and show the picker.

- [ ] **Step 1: Tests:**
  - `opens last chapter`
  - `deleted last chapter shows picker and clears the setting`
  - `toggle off shows picker`
- [ ] **Step 2:** Run vitest. Expected: fails.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run vitest. Expected: passes.
- [ ] **Step 5:** Commit with `feat: reopen the last chapter`.

### Task 15: Draft box, engines-at-once, prefill

**Files:**
- Modify: `src/features/translate/TranslatePanel.tsx`, `TranslatePanel.test.tsx`

**Interfaces:**
- `export function prefillDraft(selected: Paragraph[]): string`: drafts joined by `"\n\n"`, an empty string when none have drafts. When only some have drafts, a paragraph with no draft contributes an empty block, so positions still line up.

- [ ] **Step 1: Tests:**
  - `prefillDraft joins existing drafts`
  - `prefillDraft empty when none`
  - `prefillDraft keeps positions for partial drafts`
  - `panel has no engines-at-once control`: no buttons labelled 1–4
  - `draft box min height grows with selection`: the textarea `rows` is at least `Math.max(6, 3 * selected.length)`, capped at 24
- [ ] **Step 2:** Run vitest. Expected: fails.
- [ ] **Step 3: Implement.**
  - The textarea is `flex-none` with the computed `rows` and grows with its content; fix the parent flex so it doesn't shrink.
  - Remove the engines-at-once control; read `enginesShown` from settings only.
  - Selecting paragraphs fills the draft box through `prefillDraft`.
- [ ] **Step 4:** Run vitest. Expected: passes.
- [ ] **Step 5: Local build check:** select 3 paragraphs; the draft box is at least 9 lines high.
- [ ] **Step 6:** Commit with `fix: roomy draft box, prefilled drafts, engines-at-once in Settings only`.

### Task 16: Title, number and part at the top of the chapter

**Files:**
- Modify: `src/features/translate/ChapterView.tsx`, `ChapterView.test.tsx`, `TranslatePage.tsx`

**Interfaces:**
- Consumes: `updateChapterMeta` (Task 6).

- [ ] **Step 1: Tests:**
  - `title row is the first child of the chapter view`
  - `editing English title saves on blur`: `updateChapterMeta` is called with `{titleEn}`
  - `duplicate number/part shows an error and keeps the old value`
- [ ] **Step 2:** Run vitest. Expected: fails.
- [ ] **Step 3: Implement.** The first block shows the source title (read-only), then an English title input, then number and part inputs (part blank means none). Remove the old title above the chapter.
- [ ] **Step 4:** Run vitest. Expected: passes.
- [ ] **Step 5:** Commit with `feat: edit chapter title, number and part in place`.

### Task 17: Formatting toolbar and shortcuts

**Files:**
- Create: `src/features/translate/format.ts`, `format.test.ts`, `FormatToolbar.tsx`
- Modify: `TranslatePanel.tsx`

**Interfaces:**
- `export type FormatKind = "bold" | "italic" | "strike" | "link" | "separator" | "lineBreak" | "mfn"`
- `export function applyFormat(text: string, start: number, end: number, kind: FormatKind): { text: string; start: number; end: number }`
- **Markers:**
  - bold `**…**`, italic `*…*`, strikethrough `~~…~~`
  - link `[…](url)`, with the selection ending on `url`
  - separator: `\n\n---\n\n` at the cursor
  - line break: `\n` at the cursor
  - comment `[mfn]…[/mfn]`
- **Shortcuts:**
  - `Ctrl+B` bold, `Ctrl+I` italic, `Ctrl+Shift+X` strikethrough, `Ctrl+K` link
  - `Ctrl+Shift+M` comment, `Ctrl+Shift+Enter` line break, `Ctrl+Shift+-` separator

- [ ] **Step 1: Tests:**
  - each kind wraps a selection
  - with no selection, the cursor lands between the markers
  - `separator` inserts on its own lines
  - `link` selects `url`
  - bold toggled again on `**x**` unwraps it
- [ ] **Step 2:** Run vitest. Expected: fails.
- [ ] **Step 3: Implement.** The toolbar sits under the draft box; tooltips show the shortcuts; the keys work in the draft textarea.
- [ ] **Step 4:** Run vitest. Expected: passes.
- [ ] **Step 5:** Commit with `feat: formatting toolbar with SLT comment and shortcuts`.

### Task 18: Whole-chapter quick translate

**Files:**
- Create: `src/features/translate/quickTranslate.ts`, `quickTranslate.test.ts`
- Modify: `TranslatePage.tsx`, `src/features/settings/EnginesTab.tsx`

**Interfaces:**
- Setting `defaultEngine: string | null`. When unset, the first enabled engine in order.
- `export async function quickTranslate(opts: { paragraphs: Paragraph[]; engineId: string; translate: typeof import("@/lib/ipc").translate; onTranslation: typeof import("@/lib/ipc").onTranslation; saveDrafts: typeof import("@/lib/ipc").saveDrafts; signal: AbortSignal; onProgress: (done: number, total: number) => void }): Promise<{ done: number; failed: number }>`
  - Translates only paragraphs with `draft === null`, in batches of 20.
  - Saves each result as a draft with `sourceEngine = engineId`.
  - Stops between batches when the signal is aborted.
- Confirm copy: "Translate the entire chapter using {engine name}?", with "{n} paragraphs without a draft will be translated. Your existing drafts stay as they are." Paid engines add "This uses your {engine} key."

- [ ] **Step 1: Tests** with mocked IPC:
  - `skips paragraphs that have drafts`
  - `batches of 20`
  - `abort stops after the current batch`
  - `failed paragraphs are counted, not saved`
- [ ] **Step 2:** Run vitest. Expected: fails.
- [ ] **Step 3: Implement.** A "Translate whole chapter" button next to the Translate section heading opens the confirm, then shows a progress bar with Cancel. Add a default engine picker in Settings → Engines.
- [ ] **Step 4:** Run vitest and tsc. Expected: passes.
- [ ] **Step 5:** Commit with `feat: translate a whole chapter with the default engine`.

## Batch 5: WordPress posting

### Task 19: Post details

**Files:**
- Create: `src/features/wordpress/post.ts`, `post.test.ts`
- Modify: `src/features/settings/SettingsPage.tsx` (new tab `wordpress`), create `src/features/settings/WordPressTab.tsx`

**Interfaces:**
- `export interface PostPlan { title: string; slug: string | null; category: string | null; tags: string[]; chapterType: string; chapterNumber: number; chapterPart: number | null; content: string; notes: string[] }`
- `export function buildPostPlan(novel: Novel, chapter: Chapter, paragraphs: Paragraph[]): PostPlan`
- **Title:** `Chapter {n}: {titleEn}`, plus ` (Part {p})` when `part` is at least 1. With no English title it's `Chapter {n}`.
- **Slug:** `{acronym}-chapter-{n}`, plus `-part-{p}` when the chapter has a part. The acronym is lower-cased and trimmed, with spaces turned into `-`. `null` when there's no acronym, plus the note "Set the novel's acronym to fill in the slug."
- **Content:** drafts joined by `"\n\n"`, skipping empty drafts.
- `notes` lists what couldn't be filled.
- Setting `wpSite`, default `"https://secondlifetranslations.com"`.

- [ ] **Step 1: Tests:**
  - `title with part`: "Chapter 118: Parents' Extra Chapter (Part 1)"
  - `title without English title`
  - `slug with part`: `tcsay-chapter-118-part-1`
  - `slug lowercases and hyphenates acronym`: `TC SAY` gives `tc-say-chapter-5`
  - `no acronym gives null slug and a note`
  - `part 0 means no part`
  - `content skips empty drafts`
- [ ] **Step 2:** Run vitest. Expected: fails.
- [ ] **Step 3:** Implement, plus the WordPress settings tab with the site address.
- [ ] **Step 4:** Run vitest. Expected: passes.
- [ ] **Step 5:** Commit with `feat: build WordPress post details`.

### Task 20: Create new post button and preview

**Files:**
- Create: `src/features/wordpress/PostPreviewDialog.tsx`, `PostPreviewDialog.test.tsx`
- Modify: `src/features/translate/TranslatePage.tsx`, `src/lib/ipc.ts`

**Interfaces:**
- Consumes: `buildPostPlan` (Task 19); `wpCreatePost(plan: PostPlan): Promise<void>` (Task 21).
- The dialog shows every `PostPlan` field editable, the notes, and a content preview (first 300 characters).

- [ ] **Step 1: Tests:**
  - `opens with built plan`
  - `edits are passed to wpCreatePost`
  - `Go switches to Browse`: `showView("browse")` is called after `wpCreatePost` resolves
- [ ] **Step 2:** Run vitest. Expected: fails.
- [ ] **Step 3:** Implement the "Create new post" button in the translate page header.
- [ ] **Step 4:** Run vitest. Expected: passes.
- [ ] **Step 5:** Commit with `feat: create new post preview`.

### Task 21: Fill the WordPress editor

**Files:**
- Create: `src-tauri/src/wordpress/mod.rs`, `src-tauri/src/wordpress/fill.js`
- Modify: `src-tauri/src/lib.rs`, `src-tauri/capabilities/browser.json` (add only `allow-wp-fill-result`), `src-tauri/build.rs` if the permission set is generated, `capabilities_test.rs`

**Interfaces:**
- `#[tauri::command] pub async fn wp_create_post(app, plan: PostPlan) -> Result<(), AppError>`, where `PostPlan` mirrors the TypeScript type (camelCase serde). It runs `tab_new("{wpSite}/wp-admin/post-new.php", false)`, waits for the load to finish, then `eval`s `fill.js` with the plan as JSON.
- `#[tauri::command] pub fn wp_fill_result(app, result: FillResult)`, the only new command a web page may call. It stores the result and emits `wp-fill-result` to `main`. `FillResult { filled: Vec<String>, missing: Vec<String>, loginNeeded: bool }`.
- **What `fill.js` does:**
  1. Wait up to 30 s for `wp.data.select('core/editor')`. If the page is the login page, report `loginNeeded`.
  2. Set the title and slug with `editPost`.
  3. Find the category ID with `wp.data.select('core').getEntityRecords('taxonomy','category',{search, per_page: 100})` and set `categories`.
  4. Set the content with `wp.data.dispatch('core/block-editor').resetBlocks(wp.blocks.pasteHandler({ plainText: plan.content, mode: 'BLOCKS' }))`.
  5. Set tags and Chapter Details as Step 1 finds out.
  6. Report back through `__TAURI_INTERNALS__.invoke('wp_fill_result', …)`.

- [ ] **Step 1: Live recon** (needs the user). With the user's OK, open the SLT editor through Claude in Chrome (the user's logged-in Chrome), read-only, and record in `docs/notes/slt-editor.md`:
  - **Chapter Details:** which plugin, the field names, and whether they're post meta in `wp.data.select('core/editor').getEditedPostAttribute('meta')` or plain inputs (their `name` and `id`)
  - **Tags:** whether they're standard `tags`
  - **Paste:** whether `pasteHandler` turns line breaks into breaks and `---` into a separator, and leaves `[mfn]` as text (run it in the console on a scratch new post, then discard it without saving)
- [ ] **Step 2: Test.** `capabilities_test.rs`: `browser_capability_allows_grab_and_wp_fill_result_only`. Update the existing `browser_capability_only_grab_result`.
- [ ] **Step 3:** Run cargo test. Expected: fails.
- [ ] **Step 4:** Implement `wp_create_post`, `wp_fill_result` and `fill.js` per the recon. If paste doesn't convert line breaks, `---` or `[mfn]` correctly, convert those three in `fill.js` before calling `pasteHandler`. The front end shows a notice from `wp-fill-result`: "Filled in: … Couldn't fill: …" or "Log in to WordPress in this tab, then press Create new post again."
- [ ] **Step 5:** Run cargo test, vitest and tsc. Expected: passes.
- [ ] **Step 6:** Live check with the user, on a scratch post they discard. Expected: title, slug, category, Chapter Details and content filled; nothing saved or published.
- [ ] **Step 7:** Commit with `feat: fill a new WordPress post from a chapter`.

## Batch 6: Audio narration

### Task 22: Read the raw text aloud with Windows voices

**Files:**
- Create: `src/features/narration/useNarration.ts`, `useNarration.test.ts`, `src/features/narration/NarrationIntro.tsx`
- Modify: `src/features/translate/ChapterView.tsx`

**Interfaces:**
- `export function voiceFor(lang: Lang, voices: SpeechSynthesisVoice[]): SpeechSynthesisVoice | null`: matches the BCP-47 prefix (`zh` → `zh-CN`/`zh-TW`, `zhHant` prefers `zh-TW`/`zh-HK`, then `ja`, `ko`).
- `export function useNarration(): { play(paragraphs: Paragraph[], lang: Lang): void; stop(): void; speakingId: number | null; missingVoice: boolean }`
- Setting `narrationIntroSeen: boolean`.

- [ ] **Step 1: Tests** with a mocked `speechSynthesis`; nothing really plays:
  - `voiceFor picks zh-CN for zh`
  - `voiceFor prefers zh-TW for zhHant`
  - `voiceFor null when no match`
  - `play speaks paragraphs in order and reports speakingId`
  - `stop cancels`
  - `missingVoice when no voice`
- [ ] **Step 2:** Run vitest. Expected: fails.
- [ ] **Step 3: Implement.**
  - A play/stop button in the chapter view reads the selected source paragraphs, or from the first selected paragraph to the end when only one is selected, or the whole chapter when none is selected. The paragraph being read is highlighted.
  - The first use shows `NarrationIntro`: how it works, and "Better voices can be downloaded in Settings → Narration".
  - When there's no voice for the language, the intro shows "Windows has no {language} voice. Add one in Windows Settings → Time & Language → Speech."
  - English drafts are never read.
- [ ] **Step 4:** Run vitest. Expected: passes.
- [ ] **Step 5:** Commit with `feat: read the raw text aloud`.

### Task 23: Optional downloadable voices

**Files:**
- Create: `docs/notes/narration-runtime.md`, `src/features/settings/NarrationTab.tsx`, and Rust under `src-tauri/src/narration/`

- [ ] **Step 1: Research.** Choose a local runtime and models that cover Mandarin, Japanese and Korean, with download size, memory and licence. Candidates: sherpa-onnx through a Rust binding running Piper and Kokoro models. Write the choice in the notes file.
  - **Constraints:** nothing bundled in the installer; downloads stored under the app data folder; no network use until the user clicks Download; licences allow redistribution by download.
  - **Size check:** if the runtime adds more than 15 MB to the installer, stop and ask the user before going on.
- [ ] **Step 2: Implement** the Settings → Narration tab:
  - a list of voices by language, each with size, Download / Remove and progress
  - a choice per language between "Windows voice" and a downloaded voice

  `useNarration` routes to the local voice through a Rust command `narrate(text, voiceId) -> Vec<u8>` (WAV), played with an `Audio` element.
- [ ] **Step 3: Tests:** pure parts (the voice list by language, download path building) in Rust and TypeScript; the download is mocked.
- [ ] **Step 4:** Run cargo test, vitest and tsc. Expected: passes.
- [ ] **Step 5:** Commit with `feat: optional downloadable narration voices`.

## Finish

- [ ] Run a whole-branch review (superpowers:requesting-code-review), then fix what it finds.
- [ ] Release `0.1.0-beta.6` with `gh workflow run release.yml -f version=0.1.0-beta.6`, then check the published `latest.json` links.
- [ ] Give the user a test list covering every batch.
