# Transtato: beta feedback batch (tabs, translate page, library, WordPress posting, audio)

Date: 2026-12-11. Builds on `2026-12-10-transtato-design.md` (Phase 1, shipped as v0.1.0-beta.5).

## Why

The user, a translator for Second Life Translations (SLT), tried beta.5 and listed what keeps it from replacing their current workflow. The browser should work like Chrome: tabs, search, and bookmarks that drag anywhere. The translate page should keep their place, give them room to type, and format text the way SLT posts need. Finished chapters should go straight into a new WordPress post with the details filled in. The app should look like one finished product in the user's colours, with the user's own potato icon.

Success: a whole chapter goes from grab, through translate and format, to a filled-in WordPress draft, without leaving Transtato and without retyping post details.

## Goals

Six batches, built and released in this order (the user agreed the order). WordPress posting depends on tabs, the formatting toolbar and the novel settings, so it comes after them.

1. **Polish**: icon, pop-up grab notice, own title bar, themed scrollbars, non-orange accents, a toggle for engine-comparison highlights, a "text only" note.
2. **Library**: show one novel's chapters, delete novels and chapters, novel status, per-novel WordPress settings, chapter parts and automatic splitting of long chapters.
3. **Browser**: Chrome-style tabs that persist, search from the address bar, left-click fixes for JJWXC and Qidian, Chrome-style bookmark drag and drop, SLT bookmark goes to `wp-admin`.
4. **Translate page**: reopen the last chapter, a draft box that isn't squished, engines-at-once only in Settings, whole-chapter quick translate, title editing at the top of the chapter, clicking a translated paragraph loads its draft, a formatting toolbar with shortcuts.
5. **WordPress posting**: a "Create new post" button that previews the details, then opens and fills a new post in a browser tab.
6. **Audio narration**: read text aloud with Windows voices; better voices are an optional download.

## Non-goals

- Webtoons, manga, manhwa or any image-based comics. Transtato handles text only. Say so in the README and on the About page.
- The WordPress REST API with an Application Password. Option 2 below; revisit only if filling in the editor proves too fragile.
- Publishing posts automatically. Transtato fills in a draft; the user reviews it and clicks Publish.
- macOS and Linux builds (Windows only for now, by the user's choice).
- Bundling voice models in the installer.

## Anti-goals (a failure even if it technically works)

- Losing work: tabs, the last open chapter, drafts or bookmarks disappearing after a restart or an update.
- Anything that freezes the window. Every Tauri command that creates or touches a webview must be `async` (see the beta.5 fix: a sync command creating a webview deadlocked the main thread on Windows). The `webview_creating_commands_are_async` test must cover each new such command.
- Orange everywhere. Buttons, placeholder icons and highlights follow the chosen colour scheme, and the default schemes aren't orange.
- WordPress posting that silently fills in wrong details. The user sees a preview first, and anything Transtato can't fill stays empty rather than guessed.

## Constraints

- Tauri 2.13 with the unstable multi-webview feature; the browser is a child webview of the main window. Windows 10 (19045) is the dev and target machine.
- On Windows 10 the system title bar can only be light or dark, so matching the colour scheme means drawing our own title bar.
- Releases stay Windows only, from `.github/workflows/release.yml`.
- Keep runs silent and follow the repo's existing rules (CLAUDE.md files, Rust 2024, React 19, Tailwind 4, zustand, vitest).
- Don't install or launch the installed app from a Claude session (the Claude app sandbox splits its files and registry). Test with `src-tauri\target\release\transtato.exe` instead; real Windows clicks on the second monitor (`\\.\DISPLAY1`, x -1920 to 0) work for UI checks.

## Approaches considered (WordPress posting)

1. **Fill WordPress's own editor in a new browser tab (chosen).** Transtato opens `post-new.php` in a new tab using the login the user already has there, and fills the title, slug, category, content and Chapter Details fields from inside the page. Content goes through the block editor's own paste handling, so Markdown becomes real blocks. No extra setup, and the user reviews it in the normal editor. Risk: it depends on the block editor's internals (`wp.data`, `wp.blocks`) and on the Chapter Details plugin's fields, so a big WordPress update could break the filling-in until it's adjusted.
2. **Create a draft through the WordPress REST API, then open it.** More stable across updates, but needs an Application Password stored in Transtato. Custom fields only work if their plugin exposes them to the API, and Markdown isn't converted.
3. **Copy to clipboard and let the user paste.** Simplest and very robust, but leaves every post detail to retype, which is the problem being solved.

The user picked option 1, with option 2 as the fallback if stability becomes a problem.

## Design

### 1. Polish

- **Icon.** Source: the user's plain potato with no text, `src-tauri/icons/source/transtato-potato.png` (2000×2000, flat black background). Every app icon (window, taskbar, installer) uses it, cut out on a transparent background; the background is flat black, so this is a simple mask. Generate the icon set with `npx tauri icon`. The full logo with "TRANSTATO" lettering, `src-tauri/icons/source/transtato-logo.png`, is used only on the About page and in the README (*my call*).
- **Grab notice.** The "Chapter N grabbed" card becomes a pop-up in the corner over the page instead of a permanent panel. It keeps its content (paragraph count, garble result, novel) and its buttons (Translate now, Keep browsing, close). It disappears after 5 seconds. *My call:* the timer pauses while the mouse is over it, so it doesn't vanish mid-click.
- **Own title bar.** Turn off native decorations and draw a title bar in the theme's colours: the app icon, "Transtato", and minimise, maximise/restore and close buttons. It must keep normal window behaviour: drag to move, double-click to maximise, Windows snap, and resizing from the edges. Close must still run the app's exit handling (the browser profile wipe when "forget logins on close" is on).
- **Scrollbars.** The app's own scrollbars follow the theme (track, thumb and hover colours from the palette). Scrollbars inside web pages in the browser belong to those sites and are left alone.
- **Colours.** Light and Dark currently use amber (`#F2B544`) as their accent. Give them a non-orange accent. *My call:* a calm violet-blue, checked for contrast against both backgrounds. Every accent use (buttons, novel placeholder icons, selection outlines, the tour, highlights) reads the palette variables; find and replace any hard-coded amber. The Orange scheme stays as an option for anyone who picks it.
- **Comparison highlights toggle.** The word-level highlights showing where engines disagree stay on by default, with an on/off switch in Settings.
- **Text-only note.** Add "Transtato works with text only: webtoons, manga and manhwa aren't supported" to the README and the About page.

### 2. Library

- **One novel's chapters.** Clicking a novel card filters the chapter list to that novel; an "All novels" control clears the filter. The status filter chips keep working inside the novel filter.
- **Delete.** Novels and chapters can be deleted from a menu on the card or row, after a confirm that names what will go. Deleting a novel deletes its chapters, drafts and engine results (the schema already cascades). Daily backups cover mistakes; the confirm says so.
- **Novel status.** Each novel has one of Pre-view, In-Progress, Complete or Inactive, shown on its card and changed from its menu. *My call:* new and existing novels start as In-Progress.
- **WordPress settings per novel.** An "Edit novel" dialog adds: acronym (used in slugs, for example `tcsay`), WordPress category (by name), default tags, and default chapter type (`Chapter`).
- **Chapter parts.** A part is a smaller piece of a chapter that was too long to post in one go. Chapters gain an optional whole-number part, so chapter 118 can be parts 1, 2 and 3. Uniqueness becomes novel + number + part. The number and part are editable at the top of the chapter (batch 4). Words like "Conclusion" aren't parts; they're just text the translator types into the English title.
- **Automatic splitting.** Most translators split a chapter once it passes about 3,000 Chinese characters. When a grabbed or imported chapter's source text is longer than the limit, Transtato splits it into parts 1, 2, … at paragraph boundaries, never inside a paragraph.
  - **The limit:** 4,000 characters by default, set in Settings, where splitting can also be turned off.
  - **What counts:** the source text's characters, not counting spaces.
  - *My call:* each part is filled up to the limit before starting the next, then the last two parts are evened out so the final part isn't tiny.
  - Each part gets its own chapter row with the same chapter number and its part number. Its English title starts empty, and the post title adds " (Part N)" (see batch 5); after that the translator handles parts by hand, changing a part number or the title as they like.
  - *My call:* a chapter short enough not to need splitting has no part at all, so its slug and title carry no part.
  - *My call:* re-grabbing a split chapter splits the new text the same way and carries drafts over paragraph by paragraph, flagging changed paragraphs as stale, the same as re-grabbing an unsplit chapter does today.
- **Database.** One new migration: novel status and the WordPress fields, chapter part, the tabs table (batch 3), and anything else these batches need. Migrations stay additive so Go back's backup restore keeps working. *My call:* the chapters table's built-in "one row per novel and number" rule can't be removed in place, so migration 2 rebuilds that one table. It keeps every row and ID and adds `part`; uniqueness becomes a unique index on novel, number and `COALESCE(part, 0)`. An older build can still open the database, because it only gains a column.

### 3. Browser

- **Tabs, like Chrome.**
  - A tab strip above the toolbar. **Opening:** `+` and `Ctrl+T` open a new tab. **Closing:** the tab's `×`, middle-clicking the tab, or `Ctrl+W`. **Switching:** `Ctrl+Tab` and `Ctrl+Shift+Tab`; tabs reorder by drag. *My call:* `Ctrl+Shift+T` reopens the last closed tab.
  - Each tab is its own child webview, sharing the one browser profile, so all tabs share logins. Only the active tab is shown; the address bar, back and forward, Grab and bookmarking act on the active tab.
  - Tabs are saved in the database (URL, title, order, which one is active) whenever they change, so they survive restarts and updates. *My call:* on launch only the active tab loads; the others load when first clicked, to save memory and start-up time.
- **New-window links.** A link that asks for a new tab opens one, like Chrome. Left-click opens a new tab in the foreground and middle-click opens one in the background. Sign-in pop-ups keep their current small-window handling. This replaces the Phase 1 rule "new-tab links open in place".
- **JJWXC and Qidian left-clicks.** On both sites left-click does nothing and only middle-click works. Treat the cause as unknown: the qidian.com same-tab script from beta.4 was a guess and isn't confirmed. Find the root cause with devtools and real clicks in a local build, then fix it generally (likely in how new-window requests or click handlers are treated) rather than per site. Remove the qidian.com script if the general fix covers it.
- **Search from the address bar.** Text with a space, or with no dot, is searched; anything else is opened as an address (`https://` added when missing). The default search engine is DuckDuckGo. Settings → Browser lets the user pick DuckDuckGo, Google, Bing or Baidu (*my call* to include Baidu, useful for Chinese raws).
- **Bookmark drag and drop, like Chrome.** Drag to reorder on the bar, drag onto a folder to put it inside, drag out of an open folder's menu onto the bar to take it out, and reorder inside folders. Dropping shows where it will land.
- **SLT bookmark.** The seeded "Second Life Translations" bookmark points to `https://secondlifetranslations.com/wp-admin/index.php`. *My call:* existing installs whose bookmark still has the old `/login/` URL get it updated by the migration; a bookmark the user has edited is left alone.

### 4. Translate page

- **Reopen the last chapter.** Clicking Translate in the sidebar reopens the chapter last worked on (*my call:* one setting for the whole app, not per novel), even after a restart or update, instead of the empty picker. Settings has a toggle, on by default. If that chapter was deleted, show the picker.
- **Draft box.** The "Your draft" box is unusable (squished to one line) when several paragraphs are selected. It should start at a comfortable height (*my call:* about 6 lines, more when more paragraphs are selected) and grow with its content.
- **Engines at once.** Remove the 1–4 control from the translate panel; it lives only in Settings → Engines.
- **Whole-chapter quick translate.** A button next to the Translate section heading translates the whole chapter with the default engine, after a confirm: "Translate the entire chapter using {engine name}?". Settings → Engines gets a "Default engine for whole chapters" choice. *My calls:*
  - the confirm also shows the paragraph count and, for paid engines, that it uses the user's key
  - it fills only paragraphs that have no draft yet, never overwriting the user's work
  - it shows progress and can be cancelled
  - it goes through the same cache and usage counting as normal translation
- **Title at the top of the chapter.** The chapter title is edited inside the chapter view as its first line, not above it: source title with an editable English title, plus the chapter number and part.
- **Clicking a translated paragraph.** When the selected paragraphs already have drafts, the draft box is filled with them (joined by blank lines, one per paragraph) so they can be edited. Inserting replaces those drafts.
- **Formatting toolbar.** A bar of buttons at the bottom of the draft box inserts Markdown around the selection (or at the cursor):
  - bold `**text**`
  - italic `*text*`
  - strikethrough `~~text~~`
  - link `[text](url)`
  - separator `---` on its own line
  - line break inside a paragraph
  - SLT's inline comment `[mfn]comment[/mfn]`

  Each button shows its shortcut in its tooltip. *My calls:* `Ctrl+B` bold, `Ctrl+I` italic, `Ctrl+Shift+X` strikethrough, `Ctrl+K` link, `Ctrl+Shift+M` comment, `Ctrl+Shift+Enter` line break, `Ctrl+Shift+-` separator. Text is stored as typed (Markdown) in drafts and exports. *My call:* the line-break button inserts a plain line break inside the paragraph (paragraphs stay separated by blank lines), and `[mfn]` is plain text. The builder checks in the live SLT editor (batch 5) that the paste step turns line breaks into breaks, `---` into a separator and leaves `[mfn]…[/mfn]` as text for the footnote plugin; if not, batch 5 converts those three itself before pasting.

### 5. WordPress posting

- **Site.** Settings → WordPress holds the site address. *My call:* prefilled with `https://secondlifetranslations.com`.
- **Button.** "Create new post" on the translate page opens a preview of what will be filled in, every field editable before going ahead:
  - **Title:** `Chapter {number}: {English title}`, with ` (Part {part})` added when the chapter has a part, for example "Chapter 118: Parents' Extra Chapter (Part 1)". The user decided Transtato adds the part by default and the translator edits it from there in the preview. Words like "(Conclusion)" come from the English title as typed.
  - **Slug:** `{acronym}-chapter-{number}`, plus `-part-{part}` when there's a part. Lower case. Volumes never go in the slug; they're set in WordPress.
  - **Category:** the novel's WordPress category.
  - **Chapter Details:** Chapter Type (the novel's default, normally `Chapter`), Chapter Number and Chapter Part. Volume Type and Volume Number are left empty.
  - **Tags:** the novel's default tags.
  - **Content:** the chapter's drafts in Markdown, one paragraph per draft. The title isn't repeated in the body.
  - Fields Transtato can't fill (missing acronym, no category set) are shown empty with a note, never guessed.
- **What happens on Go.**
  1. Switch to Browse and open a new tab at `{site}/wp-admin/post-new.php`.
  2. Wait until the block editor is ready.
  3. Fill it in from inside the page:
     - title, slug and category through `wp.data`, looking up the category's ID by name in the page
     - content through the block editor's paste handling, so Markdown becomes real blocks
     - Chapter Details and tags
  4. Leave the post as an unsaved draft for the user to review and publish.
  5. Show a short notice: what was filled, and anything that couldn't be.
  6. If the user isn't logged in, the tab simply shows WordPress's login page; the notice says to log in and try again.
- **Unknowns for the builder.**
  - **Chapter Details plugin:** which plugin provides the box (the user's screenshot shows Chapter Type, Number, Part, Volume Type and Number) is unknown. Inspect the live editor with the user logged in, then fill it through post meta if the fields are registered there, or through the inputs otherwise.
  - **Tags and categories:** the user's sidebar shows Categories; whether tags are standard WordPress tags also needs checking in the live editor.
- **Markdown.** Use Markdown, not HTML. If the block editor's conversion doesn't produce what SLT needs, switch to HTML later (the user's call).
- **Security.** The fill script is injected by Transtato (Rust `eval` into the tab), not called from the page. The browser webview's permissions stay as narrow as now; any new command a web page may call (for example, to report the fill result) only records a result and can't read or change anything else.

### 6. Audio narration

- **What's read aloud.** The raw source text only: Chinese, Korean, Japanese or whatever the novel's source language is. The English drafts are never read aloud (the user's decision). *My call:* a play/stop button in the chapter view reads the selected source paragraphs, or the whole chapter from the first selected paragraph when nothing is selected, highlighting the paragraph being read.
- **Default voices.** Read aloud uses Windows' built-in voices by default. *My call:* through the webview's Web Speech API, which uses the installed Windows voices, so no Rust or downloads are needed.
- **First use.** A pop-up explains how narration works and that better voices can be downloaded in Settings. If Windows has no voice for the novel's source language, it says how to add one (Windows Settings → Time & Language → Speech) instead of reading with the wrong voice.
- **Optional voices.** Settings → Narration lists optional voice models to download on demand, never bundled:
  - Piper (20–60 MB per voice, fast on CPU, Mandarin and English)
  - Kokoro-82M (about 80–330 MB, more natural English)

  They run locally once downloaded; the builder picks the runtime (for example sherpa-onnx) and keeps the download size and memory small. The list must be by language, because coverage varies: Piper is strong for Mandarin, Kokoro covers Mandarin and Japanese, and Korean may need another model. Offer only models that actually cover a source language Transtato supports.

## Left to the builder

- Exact layouts, spacing and copy, following the existing UI style and the house writing rules.
- Splitting each batch into tasks and commits; tests for pure logic (search-or-address detection, slug and title building, tab persistence, toolbar text insertion, bookmark drop rules).
- The local voice runtime for optional models.
- How tabs map to webview labels and how the tab strip reports layout to Rust (extend the existing `set_browser_top` bounds reporting).

## Open questions for the user

None. All of the user's decisions are recorded above.
