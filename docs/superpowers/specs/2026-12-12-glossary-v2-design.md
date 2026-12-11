# Glossary v2: global terms and smart swap

Builds on `2026-12-12-glossary-design.md` (v1, commit 85376f1). The user approved building it on 2026-12-12.

> **Update (2026-12-12): local only.** The user decided the glossary lives only in the app's local database for now; Google Drive syncing may come later. Sheet links and Sync are removed. Terms come in through **Import file** (CSV/TSV downloaded from Google Sheets or Excel) or **Paste from spreadsheet**, which read the same three layouts below once into local terms. Imports merge into existing terms without losing data: empty fields are filled, differing values are appended, and spellings and options are merged. **Export CSV** writes the standard layout as a backup, and it imports back unchanged. Every term is editable. Wherever this document says "sheet" below, read "imported file".

## Why
- **Global terms.** Every novel has its own glossary, but genre terms (轻功 Qinggong, 内力 Internal Energy, 系统 System, 宿主 Host, idioms, talismans, common monsters) recur across novels. Translators shouldn't have to re-enter them for each one. So there is one **global** glossary, and every novel's effective glossary is global + novel. A novel's term overrides a global term with the same source.
- **Smart swap.** Swap terms into the source before a non-AI engine translates, without being intrusive.
- **Read the user's real sheets** without reformatting them. The two sample sheets have different layouts:
  - **Sectioned (sheet 1).** Section header rows like `Characters | Chapters | Characteristics | Chinese Name` repeat down the sheet. The first header cell is both the section name (the category) and the English column. System Messages sections use a `Message` column as the English.
  - **Flat (sheet 2).** `Category | Original Term | English Translation | Notes | <unnamed details>`.
  - **Standard.** The combined layout Claude produced: `Category | Original Term | English | Other English | Notes | Details | Chapters | Gender | Swap`.

## Data
- **A scope on every term and sheet link.** Scope is `global`, or a novel id. Each scope has at most one Google Sheet link and its own local terms.
- **Fields per term:**
  - category
  - source (the first spelling) and aliases (the other spellings)
  - target (the main English) and other_targets
  - notes, details, chapters, gender
  - origin (sheet or local)
  - swap (`auto` | `on` | `off`)
- **Swap overrides survive re-syncs.** The user's swap choice for a sheet term is stored separately, keyed by (scope, normalised source). A sheet `Swap` column (Yes/No) sets the default.
- **Spellings are split** on ` / `, `／`, `、` and `, later becomes `. English is split on ` / `: the first part is the main target and the rest are other_targets.

## Matching
- **Traditional and Simplified match each other.** Matching runs on a character-by-character Traditional→Simplified mapping of both term spellings and paragraph text. Positions line up because the mapping is per character. Substitution then replaces the original characters.
- **Longest match first, scanning once left to right.** Swapped text is never matched again. A short term found only inside a longer one isn't counted.
- **The effective list** for a novel is global terms plus novel terms. Where both have the same normalised source, the novel's term wins.

## Swap rule
A term is swapped into the source for non-AI engines only when all of these hold:
- the global setting `glossarySwap` is on (default on)
- the term's swap is `on`, or it's `auto` and all of these hold:
  - category isn't "System Message"
  - no other_targets
  - every spelling is ≥ 2 characters
  - the source isn't a common word (stop list: 妻子 娘娘 老爷 老爺 夫人 公子 姑娘 大人 少爷 小姐 师父 师傅 师兄 师姐 哥哥 姐姐)
  - the term isn't in conflict
- `on` always swaps, even for a term in conflict.

AI engines get every relevant term in the prompt, whether swapped or not. Each line carries the other options, gender and notes.

## Checks (shown on the Glossary page, not swapped while they're conflicts)
- **Conflict:** the same normalised source has two different main English targets within one scope (compared case-insensitively).
- **No Chinese** or **No English:** the row is kept for reference and never matched.
- **Common word** (from the stop list above).
- A novel term overriding a global term isn't a conflict. It's shown as "Overrides global".

## Results
- A text event carries `glossaryMisses`: a relevant term counts as missed when neither its target nor any of its other_targets appears in the output (case-insensitive).
- It also carries `glossaryUsed`: the targets of swapped terms that appear in the output. The engine panel puts a faint dotted underline under those, so the user sees what was forced in.

## Glossary page
- **Scope picker:** "All novels (global)" first, then each novel.
- **For a novel**, the table shows the novel's terms plus the global terms (marked "Global", greyed, read-only from that view). A novel term that overrides a global term says "Overrides global".
- **Each row has a swap control:** Auto (showing what Auto resolves to), On or Off. It works for sheet terms too.
- **Each local term** can be moved: "Make global" on a novel's term, "Move to <novel>" on a global one.
- **A "Needs a look" filter** shows conflicts, missing Chinese or English, and common words, with the reason.
- **A page-level switch** "Swap terms into the text before translating", for the `glossarySwap` setting.
- **Import file…**, **Paste from spreadsheet** and **Export CSV…** replace the sheet link, Sync and Copy new terms. The swap choice is stored on the term itself (migration 5 folds the old per-sheet overrides into it).

## Not in v2
Writing back to Google Sheets, auto-extracting terms with AI, and DeepL's glossary API.
