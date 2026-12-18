# Novel summary page Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Each novel can have one summary page (description plus author's notes) that has every chapter translation feature but is not a numbered chapter.

**Architecture:** A `kind` column on `chapters` (`'chapter'` | `'summary'`). The summary is a chapter row with `kind = 'summary'` and `number = 0`, so the translate pipeline, glossary, drafts and status work unchanged. Exceptions are limited to: unique indexes, counts, next number, list order, number editing, delete/label text, export file name and the WordPress plan.

**Tech Stack:** Rust (rusqlite, rusqlite_migration, Tauri 2), React + TypeScript, vitest.

**Spec:** `docs/superpowers/specs/2026-12-18-novel-summary-page-design.md`

## Global Constraints

- Branch `feat/novel-summary-page`; open a PR; never push to main.
- Exactly one summary per novel. Summary rows store `number = 0`, `part = NULL`.
- Existing databases migrate untouched: chapter ids, numbers, parts, drafts stay as they are. A real chapter 0 (prologue) must coexist with a summary.
- Summary is never counted in `chapters_total` / `chapters_done` and never affects `next_chapter_number`.
- Summary is not split into parts and cannot be given a number or part.
- No new dependencies. Shared Qwen/other-agent rules in CLAUDE.md apply to any model runs.
- Release is a separate step after merge; do not run the installer or installed app from a session.

## Review Focus

- A real chapter 0 saved before or after the summary must not collide with it or overwrite it.
- Saving a summary twice replaces its text and keeps its drafts (stale when changed), never creates a second row.
- Deleting the summary leaves chapters and counts untouched; deleting a novel deletes its summary (cascade already).
- A novel with a summary and no chapters: library shows 0 chapters, next chapter number is 1.
- An old database (schema 6) with chapters opens and migrates; the new indexes do not reject existing rows.
- WordPress plan for a summary has no "Chapter N" text, no number in the slug and still warns when acronym or category is missing.

---

### Task 1: Backend data layer (migration, kind, counts, save/get summary)

**Files:**
- Modify: `src-tauri/src/db/migrations.rs` (add migration 7, `SCHEMA_VERSION = 7`, tests)
- Modify: `src-tauri/src/db/library.rs`
- Test: same two files (existing `#[cfg(test)]` modules)

**Interfaces:**
- Produces:
  - `pub enum ChapterKind { Chapter, Summary }` via the file's `str_enum!` macro (`"chapter"`, `"summary"`), serde camelCase like `ChapterStatus`.
  - `Chapter` gains `pub kind: ChapterKind` (serialises as `"kind"`); `CHAPTER_COLS` and `chapter_from_row` read it as the last column (index `o + 10`).
  - `pub fn save_summary(conn: &mut Connection, novel_id: i64, title_src: &str, paragraphs: &[String]) -> AppResult<Chapter>`
  - `pub fn get_summary(conn: &Connection, novel_id: i64) -> AppResult<Option<Chapter>>`
  - Changed behaviour: `list_novels` counts, `next_chapter_number`, `list_chapters` order, `update_chapter_meta`, `save_raw_in` lookup.

- [ ] **Step 1: Write failing migration tests** in `migrations.rs`: `migration_7_adds_kind_and_keeps_chapters` (build a schema-6 database with two chapters and a draft as `migration_2_keeps_chapters_and_drafts` does, migrate, assert both rows have `kind = 'chapter'`, ids and drafts unchanged) and `migration_7_allows_chapter_zero_next_to_one_summary` (insert chapter number 0 kind chapter, then a summary number 0 for the same novel: ok; a second summary for that novel: constraint error; a second chapter 0 with the same part: constraint error).
- [ ] **Step 2: Run** `cargo test --features bench migration_7` in `src-tauri`. Expect FAIL (no column).
- [ ] **Step 3: Add migration 7** after the starter-terms migration: `ALTER TABLE chapters ADD COLUMN kind TEXT NOT NULL DEFAULT 'chapter'`; `DROP INDEX chapters_novel_number_part`; recreate it as `CREATE UNIQUE INDEX chapters_novel_number_part ON chapters(novel_id, number, COALESCE(part, 0)) WHERE kind = 'chapter'`; `CREATE UNIQUE INDEX chapters_one_summary ON chapters(novel_id) WHERE kind = 'summary'`. Use plain `M::up(...)` with `.foreign_key_check()` like migration 2. Set `SCHEMA_VERSION` to 7. Update `migrations_create_all_tables` if it lists indexes.
- [ ] **Step 4: Run** `cargo test --features bench migration` — PASS.
- [ ] **Step 5: Write failing library tests** in `library.rs` tests (use the file's existing `novel(conn)` helper): `summary_counts_and_numbering` (save chapters 1 and 2, save a summary: `list_novels` shows total 2; `next_chapter_number` is 3), `summary_and_chapter_zero_coexist` (save chapter 0 via `save_raw_chapter` and a summary: two rows, different ids; re-saving chapter 0 text does not touch the summary), `save_summary_twice_replaces_text_keeps_row` (second call with different paragraphs: same id, `raw_version` bumped, a draft on an unchanged paragraph index is carried, stale when its text changed), `summary_lists_first` (`list_chapters(Some(novel), None)` returns the summary first regardless of `updated_at`), `summary_meta_is_locked` (`update_chapter_meta` with `number: Some(5)` or `part: Some(Some(2))` on the summary returns `AppError::Invalid`; a `title_en` change succeeds), `get_summary_none_then_some`, `deleting_summary_keeps_chapters`.
- [ ] **Step 6: Run** `cargo test --features bench summary` — FAIL (not defined).
- [ ] **Step 7: Implement** in `library.rs`: add `ChapterKind` and the `kind` field and column. Give `save_raw_in` a `kind: ChapterKind` parameter; its existing-row lookup and INSERT include `kind` so a chapter-0 save never matches a summary and vice versa (existing callers pass `Chapter`). `save_summary` calls it with `number = 0`, `part = None`, `url = None`, `kind = Summary`, carry drafts, in one transaction, and does not split. `list_novels` counts and `next_chapter_number` add `AND kind = 'chapter'`. `list_chapters` orders `(chapters.kind = 'summary') DESC, chapters.updated_at DESC, chapters.id DESC`. `update_chapter_meta` rejects `number`/`part` changes when the row is a summary ("The summary page has no number or part.").
- [ ] **Step 8: Run** `cargo test --features bench` (whole suite, filter output to failures and totals) — all PASS; fix any test that builds `Chapter { .. }` literals by adding `kind: ChapterKind::Chapter`.
- [ ] **Step 9: Commit** `feat: summary kind for chapters (schema 7) with save and get`.

### Task 2: Commands and export

**Files:**
- Modify: `src-tauri/src/db/library.rs` (`commands` module), `src-tauri/src/lib.rs` (register), `src-tauri/src/io/export.rs`
- Test: `export.rs` tests, `library.rs` tests

**Interfaces:**
- Consumes: `save_summary`, `get_summary`, `Chapter.kind` from Task 1.
- Produces: Tauri commands `save_summary(novel_id: i64, title_src: String, paragraphs: Vec<String>) -> Chapter` and `get_summary(novel_id: i64) -> Option<Chapter>`; `ExportDoc` gains `pub kind: ChapterKind`.

- [ ] **Step 1: Write failing test** in `export.rs`: `summary_export_file_is_named_summary` — export a summary chapter with `write_export` to a temp dir and assert the file name starts with `Summary` and does not contain `Ch0`; a normal chapter still starts `Ch3 - `.
- [ ] **Step 2: Run** `cargo test --features bench summary_export` — FAIL.
- [ ] **Step 3: Implement** `ExportDoc.kind` filled by `load_export_doc`; in `write_export` the base is `Summary - {title}` (or `Summary` when the title is empty) for summaries. Add the two commands in `library::commands` and register them next to `save_raw_chapter_split` in `lib.rs`.
- [ ] **Step 4: Run** `cargo test --features bench` and `cargo test` (no feature) — PASS; `cargo clippy --features bench` has no new warnings.
- [ ] **Step 5: Commit** `feat: summary commands and export name`.

### Task 3: Library UI (types, list, add dialog, delete text)

**Files:**
- Modify: `src/lib/ipc.ts`, `src/features/library/ChapterTable.tsx`, `src/features/library/LibraryPage.tsx`
- Create: `src/features/library/AddSummaryDialog.tsx`
- Test: `src/features/library/LibraryPage.test.tsx` (existing), `src/features/library/AddSummaryDialog.test.tsx`

**Interfaces:**
- Consumes: commands from Task 2.
- Produces: in `ipc.ts`: `export type ChapterKind = "chapter" | "summary"`; `Chapter.kind: ChapterKind`; `saveSummary(novelId: number, titleSrc: string, paragraphs: string[]): Promise<Chapter>`; `getSummary(novelId: number): Promise<Chapter | null>`. `AddSummaryDialog` props: `{ novelId: number; hasSummary: boolean; onDone: () => void; onCancel: () => void }`.

- [ ] **Step 1: Write failing tests.** `ChapterTable` row with `kind: "summary"` shows the text "Summary" (no number, no "· Part"), its select checkbox label is "Select summary", its menu label "summary". `LibraryPage`: with a selected novel and no summary row, an "Add summary" button is visible; with a summary row it reads "Edit summary text". `AddSummaryDialog`: pasting text with blank-line separated blocks and pressing Save calls `saveSummary(novelId, title, paragraphs)` with `splitParagraphs` output and then `onDone`; Save is disabled while the text is empty.
- [ ] **Step 2: Run** `npx vitest run src/features/library` — FAIL.
- [ ] **Step 3: Implement.** `ipc.ts` types and two invoke wrappers. `ChapterTable`: render `Summary` for summary rows (title shown after a ` · ` only if set), summary aria/menu labels. `LibraryPage`: when a novel is selected, show an "Add summary" / "Edit summary text" button next to the chapter filters (hidden on "All novels"); it opens `AddSummaryDialog`; delete confirmation text for a summary is "Delete the summary page? Daily backups can bring it back." (single and bulk wording unchanged for chapters). `AddSummaryDialog`: modal using `Modal`, `Field`, `ModalActions` like `ImportDialog`'s paste tab, a multi-line textarea with the hint "Describe the novel, then add the author's notes below it, separated by a line of your own.", optional source title input; uses `splitParagraphs` from `./split`. When `hasSummary`, say that saving replaces the text and keeps matching drafts.
- [ ] **Step 4: Run** `npx vitest run` and `npx tsc --noEmit` — PASS.
- [ ] **Step 5: Commit** `feat: summary row and add-summary dialog in the library`.

### Task 4: Translate view and WordPress plan

**Files:**
- Modify: `src/features/translate/ChapterView.tsx`, `src/features/translate/TranslatePage.tsx`, `src/features/wordpress/post.ts`, `src/features/wordpress/PostPreviewDialog.tsx`
- Test: `src/features/wordpress/post.test.ts` (create or extend), `src/features/translate/ChapterView.test.tsx`, `src/features/translate/TranslatePage.test.tsx`

**Interfaces:**
- Consumes: `Chapter.kind` from Task 3.
- Produces: `PostPlan.chapterNumber: number | null`; `buildPostPlan` unchanged signature.

- [ ] **Step 1: Write failing tests.** `buildPostPlan` for a summary: title `Summary` (or `Summary: <titleEn>` when set), slug `<acr>-summary`, `chapterNumber` null, `chapterPart` null, content from drafts, note "Set the novel's acronym to fill in the slug." when acronym is empty and the category note when category is empty. `ChapterView` with a summary: no "Chapter number" or "Part" inputs, a "Summary" label is shown. `TranslatePage`: sr-only heading reads "Summary". A normal chapter test still shows both inputs.
- [ ] **Step 2: Run** `npx vitest run src/features/wordpress src/features/translate` — FAIL.
- [ ] **Step 3: Implement.** In `buildPostPlan` branch on `chapter.kind === "summary"` (title/slug as above, `chapterNumber: null`, `chapterPart: null`). `PostPreviewDialog` hides the number/part fields when `plan.chapterNumber === null` and submits `chapterNumber` null; check that the code that creates the post (find its use of `chapterNumber`) tolerates null and does not print "Chapter" text for a summary. `ChapterView` `TitleRow` renders a plain "Summary" label instead of the number and part inputs for summaries. `TranslatePage` heading uses "Summary" for summaries. Leave previous/next chapter behaviour as is unless it lists the summary as "chapter 0"; if it does, skip summary rows there.
- [ ] **Step 4: Run** `npx vitest run`, `npx tsc --noEmit`, `cd src-tauri && cargo test --features bench` — all PASS.
- [ ] **Step 5: Manual check list for the owner** (write into the PR body, not run by the agent): add a summary, translate it with two engines, edit a draft, change status, post it to WordPress as a draft, delete it, confirm chapter counts never moved.
- [ ] **Step 6: Commit** `feat: summary in the translate view and WordPress plan`; open the PR with the spec and this plan linked.
