# Novel summary page: design

Status: awaiting approval (2026-12-18)

## Intent and why
A translator needs a page for the whole novel, not one chapter: a description of the novel plus whatever
the author wrote about it. Today a novel holds only titles and WordPress settings, and everything
translatable is a numbered chapter that walks Raw → Drafted → Edited → Proofread → Ready. The summary page
needs the same translation tools as a chapter (engine comparison, glossary, drafts, editing, status,
WordPress posting) without pretending to be chapter N.

## Goals
- Each novel can have exactly one summary page.
- It opens in the normal translate view and gets every chapter feature, including the glossary and status.
- It shows in the novel's chapter list as "Summary", pinned above the chapters, with no number.
- It never counts as a chapter: not in total or done counts, not in "next chapter number", not in numbering.
- It can be posted to WordPress.

## Non-goals
- More than one summary per novel, a separate author's-note page, or a cover image.
- Grabbing a summary from the built-in browser (v1 is paste or type only).
- Splitting a summary into parts.

## Constraints
- Existing data must migrate untouched; existing chapters keep their numbers, parts and ids.
- Chapter number 0 and a normal chapter 0 (a prologue) must not collide.
- The release workflow, updater and glossary behave as today.

## Approaches considered
- **A. Special chapter row, shown as an ordinary chapter.** Cheapest, but needs exceptions everywhere
  that assume a number, and leaves the summary looking like a chapter in the list.
- **B. Separate page type with its own tables.** Cleanest model, but the translate pipeline, glossary
  checks, engines and editor all assume a chapter, so they would be duplicated or generalised. Largest and riskiest.
- **C. A chapter row with a `kind`, presented as a novel-level page. (Chosen by the user.)** Full feature
  set for free; exceptions are limited to the list, the counts, the numbering, export names and WordPress.

## Design (as decided)
- Add `kind TEXT NOT NULL DEFAULT 'chapter'` to `chapters` (values `chapter` or `summary`). The summary row
  stores `number = 0`. A new migration replaces the unique index with one over `kind = 'chapter'` rows
  (as today) plus a unique index so a novel has at most one `kind = 'summary'` row.
- The novel's chapter list shows the summary first, labelled "Summary", with its normal status chip. If the
  novel has none, an "Add summary" button opens a paste/type dialog (reusing the import dialog's text path).
- Chapter counts and `next_chapter_number` ignore summary rows.
- Opening it uses the existing translate view unchanged.
- WordPress: title "Summary", slug `<acronym>-summary`, same category and tags, content from the drafts.

## My calls (change any of these)
- One text body, not separate "description" and "author's notes" blocks. Write both in the same page and
  separate them with a line of your own. (Separate blocks would mean extra tables for little gain.)
- The summary is posted to WordPress as a normal post in the novel's category, like a chapter.
- Export names use "Summary" instead of "Ch0".

## Left to the builder
Where exactly the summary is skipped by previous/next chapter navigation and any carry-over of earlier
chapters to AI engines; the dialog's wording; test layout. Tests must cover: migration of an existing
database, chapter 0 alongside a summary, counts, next number, deleting the summary, and the WordPress plan.
