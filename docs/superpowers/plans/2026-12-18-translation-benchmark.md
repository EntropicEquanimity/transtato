# Translation benchmark Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A reproducible benchmark showing how each Transtato engine does on web-novel text.

**Architecture:** `src-tauri/src/bench/` (cargo feature `bench`, never in the shipped app) seeds an in-memory database with the passages and glossary and calls the app's own `translate::run_translate`. `src-tauri/examples/bench.rs` is the CLI. An example target is used because Tauri bundles extra `src/bin` binaries but never examples.

**Tech Stack:** Rust, existing crates only (rusqlite, serde_json, tokio, reqwest, chrono, wiremock for tests).

**Spec:** the approved brief (summarised in Global Constraints and the tasks).

## Global Constraints

- Branch `bench/translation-benchmark`; open a PR; never push to main.
- Every number is real. Each results table states date, engine and model IDs, sample size.
- Keys come from `crate::keys::get(engine_id)` or env `TRANSTATO_BENCH_KEY_<ENGINE>`; they are never written to files, logs, results or commits. No URL or local path goes into results.
- Passages are original text only.
- Full run stays under US$5 (`--max-usd`, default 5).
- No new dependencies. No change to app behaviour in a build without the `bench` feature.

## Review Focus

- An engine that fails or returns an empty translation must count as failed, never as "no glossary misses".
- A judge reply that is not valid JSON, or scores the wrong labels, must not produce invented scores.
- A mock run must never write into README.md.
- A rating sheet with blank scores must be reported as unrated, not as zero.
- A model ID that is a local file path (llama.cpp `/models`) must be reduced to the file name.

---

### Task 1: Passages and glossary
**Files:** `bench/passages/01-*.txt` … `15-*.txt`, `bench/glossary.csv`, `bench/README.md`
- [ ] 15 original passages, 200–600 characters each, one paragraph per line.
- [ ] Glossary CSV in the app's export layout (`Category,Original Term,English,Other English,Notes,Details,Chapters,Gender,Swap`).
- [ ] Owner corrects them (30–60 minutes) before the published run.

### Task 2: Runner and deterministic scores
**Files:** `src-tauri/src/bench/{mod,corpus,run,mock,usage}.rs`, `src-tauri/examples/bench.rs`, `Cargo.toml` (feature + example), `lib.rs`
**Produces:** `run::run(&Plan) -> Results`; `Results` serialises to `bench/results/<date>.json`.
- [ ] Tests first: corpus loads and lengths are 200–600; mock run end to end; adherence counts `glossary_misses` from the app's events; a failing and an empty-output engine are counted as failed.
- [ ] Implement; `cargo test --features bench bench` passes; commit.

### Task 3: Judge, rating sheet, agreement
**Files:** `src-tauri/src/bench/{judge,agreement}.rs`, `bench/rubric.md`
**Produces:** `judge::judge_passage(..)`, `agreement::write_sheet(..)`, `agreement::score(sheet, key) -> Agreement`
- [ ] Judge is `claude-cli` or an OpenAI-compatible endpoint; refuses to run when its model equals a judged engine's model. Outputs are labelled A, B, C in shuffled order with no engine names.
- [ ] Sheet: about 20 outputs, whole passages at a time, CSV with BOM; the label-to-engine key is a separate file.
- [ ] Agreement: over pairs from the same passage that the human did not tie, the share the judge orders the same way.
- [ ] Tests for each Review Focus line; commit.

### Task 4: Cost, report, docs, PR
**Files:** `src-tauri/src/bench/{cost,report}.rs`, `bench/prices.json`, `README.md`, `bench/README.md`
- [ ] Cost from token counts in the provider's reply (characters for DeepL / Google Cloud), times `bench/prices.json`; free engines are 0; latency is wall time per passage (median, total).
- [ ] README table between `<!-- bench:start -->` / `<!-- bench:end -->`, written by `--update-readme`; placeholders until the real run.
- [ ] Real end-to-end run on `google_free` and `mock`; push; open PR with owner run steps.
