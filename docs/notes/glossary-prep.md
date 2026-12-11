# Glossary groundwork (from the 2026-12-11 simplify pass)

The simplify pass (commit c70dc6e) cleaned up the code the glossary will build on. These findings were left for the glossary design itself, because each one is a design choice, not a clean-up:

- **One seam for every engine.** `translate.rs` `run_engine` is the single path all engines go through. Plan: add `glossary` to `TranslateRequest`, plus a way to tell AI engines (prompt injection, via `ai::system_instruction`) from plain MT engines (protect terms with placeholders, then restore them). Prepare and restore both happen inside `run_engine`, so the engine files barely change.
- **Cache key.** `engine_results` is keyed by (paragraph, engine) only. Once a glossary exists, edited terms would keep serving stale results. The same already happens when the model changes. Add a context hash (model, target language, glossary version) to the lookup and the upsert.
- **Flag ignored terms.** Restoring placeholders is also where outputs that dropped a term can be detected. Add a field to `TranslationEvent` for this, e.g. `glossaryMisses`.
- **Request size.** Placeholders and prompt text add characters to each request. `max_chars_per_request` is a single number, but Azure also has an item cap and Google Free has a separator cost. Consider `limits() -> { chars, items, sep }` used by `pack_by_len`.
- **Usage metering** counts source characters only. Injected glossary text and retries make real spend higher.
- **A "run finished" signal.** `translate` fires and forgets. `quickTranslate.ts` rebuilds "done" from per-paragraph events and a timeout. A final per-engine event would help both quick-translate and highlighting.
- **Retryable errors.** `quickTranslate.ts` keeps its own list of error kinds that shouldn't be retried. An `EngineError::retryable()` sent in `EventError` would keep that decision in one place.
- **Novel per paragraph.** `Para` now carries `novel_id`. Load the glossary once per run and filter it to the terms present in each chunk.
- **Highlighting.** Paragraph rows are now a memoised `ParagraphRow` (ChapterView.tsx). Compute highlight segments in a `useMemo` keyed on the paragraphs and the glossary version, using one compiled pattern, not one pass per term per row.
