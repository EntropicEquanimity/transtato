# Glossary (v1) design

## Why
Name drift is translators' #1 complaint: the same character comes out as "Lin Fan" in one chapter and "Lin Fen" in the next. The SLT team already keeps one shared Google Sheet per novel. Transtato should use that sheet as the master copy, apply it to every engine, and show where a term appears and which engine ignored it.

## Decisions
- **The sheet is the master copy, read-only from the app** (Claude's call: reading needs only a link, while writing back needs every translator to sign in to Google). Each novel gets a sheet link. Transtato downloads it as CSV from `https://docs.google.com/spreadsheets/d/<id>/export?format=csv&gid=<gid>`. That only works when the sheet is shared as "anyone with the link can view". When Google returns a sign-in page, the error says exactly that.
- **Sync** happens with a button on the Glossary page. It also runs automatically when a novel's chapter opens in Translate and the last sync was more than 15 minutes ago (it fails silently).
- **Terms added in the app** are stored locally and marked "Not in sheet". A **Copy new terms** button copies them as tab-separated rows in the sheet's column order, so they paste straight into the sheet. A sync replaces every sheet term and keeps local ones, unless a local term's source matches a sheet term, in which case the sheet wins and the local copy is dropped.
- **Columns are auto-detected** from the header row, case-insensitive:
  - source: 中文/raw/original/source/chinese/japanese/korean/term/原文
  - English: english/translation/en/译名/tl
  - notes: notes/note/comment/备注
  - category: category/type/类别
  - gender: gender/sex/性别

  Without a recognised header, the first column containing CJK text is the source and the next non-empty column is the English. Rows with an empty source or English are skipped. The page shows which columns were used.
- **Applying to engines** happens in one place (`translate.rs` `run_engine`). Only the terms that appear in a chunk are used, longest source first.
  - **AI engines** (Gemini, Claude, OpenAI-compatible) get the terms appended to the system instruction, one per line: `源 → English (note)`.
  - **Every other engine** gets each term's English substituted into the source text before sending (`林凡说` → `Lin Fan说`). This is more robust than hidden placeholder codes, which free MT engines mangle.
- **Misses**: a term counts as missed when its source appears in the paragraph but its English (case-insensitive) is not in the engine's output. Each text event carries `glossaryMisses: string[]` (the source terms), cached results included. The engine panel shows a small "Ignored: 林凡" flag.
- **Cache**: `engine_results` gains a `gloss` column holding a hash of the terms relevant to that paragraph (empty when there are none). A cached result is used only when the hash still matches, so editing one term re-translates only the paragraphs that contain it.
- **Highlighting**: in the Translate page's source text, glossary terms are underlined in the accent colour, and hovering shows the English and notes. This uses one compiled pattern per glossary version, memoised per paragraph.
- **Glossary page** (replaces "Coming soon"):
  - a novel picker
  - the sheet link with a Sync button, last-synced time and columns used
  - a search box and a table (source, English, notes, category, gender, Sheet/Not in sheet)
  - add, edit and delete for local terms (sheet terms are edited in the sheet)
  - Copy new terms

## Not in v1
Writing back to Google Sheets, auto-extracting terms with AI, DeepL's own glossary API, pronoun/gender instructions beyond passing the gender in the AI prompt line, and glossaries shared across novels.
