# Transtato — Design

Date: 2026-12-10 · Status: draft, awaiting approval
App name: **Transtato** · Repo: public, `EntropicEquanimity/transtato` on GitHub · Licence: GPL-3.0

## 1. Intent and why

Web novel translators (mainly Chinese, Japanese, Korean → English) bounce between many sites for every chapter: the raw site to copy the chapter, two or three machine translators to compare renderings, a dictionary, a glossary file, and finally their own site to publish. The main pain is the manual trips between sites.

Transtato is a desktop app that puts that whole loop in one window:

1. Grab the raw chapter from the page the user is looking at.
2. Send it to every translator the user has turned on, and show the results side by side with the differences highlighted, so the user can pick and blend the best wording.
3. Keep names and terms consistent with a per-novel glossary.
4. (Later) Edit, proofread, and publish to the user's own sites from the same app.

The side-by-side, per-paragraph engine comparison while editing is the hook: research found no existing tool that does it (tools show bilingual output, or let you switch engines, but not compare them in the editor).

Primary users are non-technical. Everything must work from a normal installer with no terminal, no Python, no Docker.

## 2. Goals, non-goals, anti-goals

**Goals**
- Runs entirely on the user's machine. No server of ours, no accounts with us, no telemetry. The app only talks to the translators the user enables, the pages the user opens, the sites the user publishes to, and GitHub Releases for updates.
- Real-time side-by-side comparison of multiple engines with difference highlighting.
- Minimal-friction chapter grabbing from any page the user points it at, including sites that need a login.
- Logins remembered between app restarts.
- Installer and release builds published in the repo's GitHub Releases.
- Automatic updates: the app checks the repo's releases for a newer version (§6.5).
- Copy the features translators value most (see §5).
- In-app tutorials for the less obvious features.

**Non-goals (for now)**
- Scanlation / manga / image OCR (possible future).
- Unattended crawling of whole sites, or site-specific mass downloaders. Grabbing is always started by the user on a page they opened (batch "keep going to the next chapter" is fine, see §6.3).
- Team collaboration / shared projects.
- Mobile.

**Anti-goals (failure even if it "works")**
- Any step that needs a terminal or technical setup.
- Losing a translator's work (drafts, glossary, chosen wordings).
- Leaking API keys or login sessions, or shipping our own API keys inside the app.
- Defeating copy protection: if a site deliberately scrambles text (e.g. font obfuscation on paid/VIP chapters on Qidian and JJWXC), the app does not decode it. It detects the garbling and warns the user instead of saving nonsense.

## 3. Constraints

- Tauri v2 (decided with the user). Small installer, auto-update, native feel.
- Logged-in browsing happens in Tauri webview windows/panes inside the app, with a persistent profile so logins survive restarts. On Windows this is WebView2 (Chromium/Edge engine).
- Platforms: Windows first (user base and dev machine), macOS second, Linux best-effort.
- Bring-your-own-key for every engine; keys stored in the OS credential store (Windows Credential Manager / macOS Keychain), never in plain files.
- Engines' and sites' terms change; every engine and site connector is a separate, replaceable module.

## 4. Approaches considered

| Approach | Trade-off | Outcome |
|---|---|---|
| **Tauri v2 + in-app webviews** | ~10 MB installer, native; multi-webview support is newer and less proven than Electron's | **Chosen**, gated by a spike (§8) |
| Electron | Full bundled Chromium, most mature embedded browser; ~100 MB installer, heavier RAM | Fallback if the spike fails |
| Python + Qt | Easiest local-model integration; clunky installers, dated look | Rejected |

How Tauri gets "the best of both": the app never extracts or copies cookies. Work that needs the user's login runs *inside* the logged-in webview — a small injected script reads the chapter (grab) or fills the site's own editor (publish) — and passes results to the app over Tauri's IPC. Where a site has a real API (WordPress), the app calls it directly instead.

## 5. Features, by phase

Research summary (subagent sweep of tools, GitHub projects, vendor guides; Reddit/NovelUpdates were not reachable, so ranking is "what tools build", not measured demand):

1. Per-novel glossary for names and cultivation terms, applied to every engine — top item by far; name drift is the #1 complaint.
2. Auto-extracted glossary the user reviews; per-character gender so pronouns stay right.
3. Cross-chapter context (previous chapters / character notes) for AI engines.
4. Batch chapter grabbing; EPUB export.
5. Bring-your-own-key and offline/local models.
6. Clean-up rules (find/replace fixes for recurring MT mistakes).
7. Dictionary lookup with word segmentation and pinyin (thinner evidence).

### Phase 1 — Compare and grab (first release)
- **Library**: novels → chapters. Each chapter stores raw text split into paragraphs (segments), engine outputs per segment, and the user's draft.
- **Engine connectors** (user enables any subset, each with a setup wizard: what it is, cost, signup link, paste-key field, "test" button):
  - Classic MT: DeepL (Free/Pro), Google Cloud Translation, Microsoft/Azure Translator, Papago (Naver Cloud), Tencent TMT, Baidu, Alibaba.
  - AI: Google Gemini (recommended free starting point — free key, no card), OpenAI, Anthropic Claude, DeepSeek, OpenRouter.
  - Local: any OpenAI-compatible local server (Ollama, llama.cpp, LM Studio) — user points the app at it; app does not bundle models.
  - Unofficial free endpoints (Google/Bing web): **Google Translate (free web) is on by default** as the single default engine, so the app translates the moment it is installed (user decision, 2026-12-10). On first use a one-time notice explains that it is unofficial, may stop working, and is against Google's terms, and offers one-click setup of DeepL or Gemini (free and official). When it fails, the panel says so and offers the same. Bing stays off by default. Signing into a Google/Microsoft account does not make them official; the official route is the Google Cloud / Azure key.
  - **First release ships**: Gemini, DeepL, Google Cloud, Azure, OpenAI-compatible (covers OpenAI, DeepSeek, OpenRouter), Claude, local models, unofficial Google/Bing. **Later update**: Papago, Tencent, Baidu, Alibaba.
- **Translate view** (revised with the user after the first mockups): the whole chapter is shown as one continuous text, with existing drafts shown under their source paragraphs (toggle to hide). The user clicks a paragraph (Shift-click for a range) and presses **Translate selection**; a **side panel on the right** shows the engine results for that selection, a draft box, and **Insert into chapter**. The panel shows **1 engine by default (Google Translate)**; the user can show 2, 3 or 4 at once, and word-level difference highlighting appears only when 2 or more are shown. "Use" on an engine copies its wording into the draft. Glossary terms are highlighted in the source, and engines that ignored the glossary are flagged.
- **Engines shown at once**: a setting (default 1) plus a quick switch in the panel; the engine order in Settings decides which engines fill the slots.
- **Cache** every engine result locally so re-opening a chapter never re-spends quota.
- **In-app browser**: built into the main window (never a separate popup window), shown one view at a time — the user switches between Browse and Translate. No side-by-side panels for now; revisit once Tauri multi-webview is stable. Sign-in popups (Google/Apple/Facebook logins) are the one exception: they open briefly as small windows sharing the browser's profile, because those sign-in flows require it. Tabbed browser with persistent logins, address bar, back/forward. "Grab this chapter" button extracts title + body (generic readable-content extraction, plus small per-site helpers for Qidian and JJWXC first). Detect garbled/obfuscated text and warn.
- **Bookmarks**: a bookmarks bar in the browser, like Chrome's. Ships with common defaults, first **Second Life Translations** (https://secondlifetranslations.com/login/, the main site the users translate for), then a "Raw sites" folder (Qidian, JJWXC, NovelUpdates, Syosetu, Kakuyomu, Naver Series, Kakao Page, Patreon, Ko-fi, WordPress login); users add (Ctrl+D or star button), rename, reorder and delete their own, and make **folders by dragging one bookmark onto another**; a folder opens as a drop-down. Stored locally. (User request after the second spike run.)
- **Links**: normal links that open in a new tab navigate the built-in browser (tabs later); only sign-in popups open as small windows, and they close themselves when sign-in finishes.
- **Next-chapter batch grab**: from a grabbed chapter, follow the site's "next" link N times (user-chosen N, polite delay), each step in the logged-in webview.
- **Import**: paste text, or open .txt / .docx / .epub.
- **Export**, with two modes the user picks in Settings: **everything in one file** (raw chapter plus every translation in a single file) or **separate files** (one file per translation, and the raw chapter in its own file). Formats: .docx, .txt, .md, .epub (EPUB may arrive with Phase 2's range export). Also copy to clipboard.
- **Themes**: Light, Dark (default), High contrast, Green, Blue, Orange, chosen in Settings → Appearance, applied app-wide.
- **About and credits page**: version and update check; "Sponsored by Build with Liann" with a link to https://www.instagram.com/buildwithliann/; open-source credits (Tauri, Readability, CC-CEDICT, JMdict, fonts); GPL-3.0 and a source link.
- **Look**: dark, modern, sidebar layout as in the approved mockups canvas (https://claude.ai/artifact/EVASDoRrLzMaVtqbzRqXtf): Inter + Noto Sans SC, amber accent, one colour per engine.
- **Usage meter**: characters/tokens used per engine this month vs. its free tier, so users don't get surprise bills.
- **Tutorials**: first-run tour plus short guided walkthroughs for less obvious features (engine key setup, batch grab, difference highlighting, glossary auto-extract, clean-up rules, WordPress application passwords). No tutorial needed for logins (they're remembered).
- **Settings**: "Forget my logins when I close the app" switch (off by default); auto-update on/off.

### Phase 2 — Consistency and editing
- **Glossary** per novel: source term → chosen English, notes, category (character/place/technique/rank), character gender. Applied to engines: injected into the prompt for AI engines; DeepL's glossary feature where available; placeholder substitution (protect term, translate, restore) for other MT engines. Highlight glossary terms in source and flag outputs that ignored them.
- **Auto glossary**: AI pass over the first chapters proposes terms; user approves/edits.
- **Context carry-over** for AI engines: previous chapter summary + character notes sent with each request (user-adjustable to control cost).
- **Editor**: full bilingual draft editor (source/draft aligned), find/replace, notes, chapter status (raw → drafted → edited → proofread → ready).
- **Clean-up rules**: user-defined find/replace (plain or regex) applied to engine outputs or drafts.
- **Dictionary lookup**: hover/click a source word → definitions and pinyin from bundled offline dictionaries (CC-CEDICT for Chinese, JMdict for Japanese; Korean source TBD by builder).
- **EPUB export** of a range of chapters.

### Phase 3 — Publish
- **WordPress** via its REST API using an Application Password (no browser needed): create draft / schedule / publish, categories and tags, per-novel default settings.
- **Patreon and Ko-fi** via the in-app browser: open the site's post editor, fill title/body, user reviews and presses publish themselves. (Neither offers a public post-creation API as far as known — builder to confirm.)
- Publishing status tracked per chapter (draft posted, scheduled, published, link).

## 6. How it works (decided parts)

### 6.1 Architecture
- **Rust core (Tauri backend)**: engine HTTP calls (keys never touch the web UI), local database, OS keychain, file import/export, publishing APIs, update checks.
- **Web UI** (TypeScript; framework is builder's call): library, compare view, editor, settings, tutorials.
- **Browser**: a child Tauri webview inside the main window (label `browser`), shown in place of the main UI below a toolbar that stays visible; never side by side in v1. Capabilities are scoped by webview label, not window label, so the browser never inherits the main UI's permissions, with a persistent data directory; injected scripts for grab/publish talk to the core over IPC. The main UI webview never loads remote pages.
- **Storage**: one local SQLite database in the user's app-data folder; automatic backups; "export my whole library" to a single file.

### 6.2 Engine connectors
Common interface: `translate(segments[], source_lang, target_lang, glossary?, context?) → stream of segment results`, plus `test_key()`, `usage()`. Paragraph IDs are preserved so columns stay aligned (AI engines get numbered paragraphs and must return them numbered; mismatches are retried per paragraph).

### 6.3 Grabbing
- User navigates in the browser pane, presses Grab → injected extractor returns `{title, paragraphs[], next_url?}`.
- Per-site helper modules override the generic extractor where needed.
- Garble detection: high rate of private-use-area / unexpected characters → warn, don't save.
- Batch: follow `next_url`, with a delay between pages, stop on error/garble/login wall.

### 6.4 Distribution
- Tauri bundler: Windows NSIS installer (.exe) and MSI; macOS .dmg; Linux AppImage/.deb.
- Unsigned at first. README shows how to get past Windows SmartScreen (More info → Run anyway) and macOS Gatekeeper (right-click → Open). Code signing added once there are real users. (The updater's own signature, below, is separate and always on.)
- GitHub Actions builds all platforms on tag push and attaches installers to a GitHub Release; Tauri updater reads that release.
- README with plain-language install steps and screenshots.

### 6.5 Automatic updates (modelled on antro's updater)
- Releases are published to the same public repo (`EntropicEquanimity/transtato`), so no token is needed.
- Uses Tauri's updater plugin: each release carries a signed update manifest (`latest.json`) and signed installers; the app refuses any update whose signature doesn't match the public key built into it. Signing key lives only in a GitHub Actions secret.
- Checks when the app starts and every 6 hours, in the background; never blocks the user.
- Modes in Settings: **Tell me** (default: a small "Update ready: Transtato 0.3.0 (you have 0.2.0)" banner with Install), **Install automatically** (installs on next quiet restart), **Off**. Optional "Get beta versions" switch (versions with a dash, e.g. `0.3.0-beta.1`, are pre-releases).
- Settings also has **Check now** and shows the release notes before installing.
- Before installing: back up the database (keep the last 3 pre-update backups). After installing: run data migrations on first launch.
- **Go back**: Settings offers reinstalling the previous version from its GitHub release and restoring the pre-update backup if a migration ran. A version the user went back from isn't offered again until they press Check now.
- Release workflow: GitHub Actions → Run workflow with a version (or push a `v0.2.0` tag) → test, build all platforms, sign, publish the release with installers and `latest.json`.

## 7. Left to the builder
- UI framework, component library, diff library, readable-content extractor.
- Database schema details and migration tooling.
- Exact tutorial tooling (custom overlay or a tour library).
- Rate-limit/retry policy per engine.
- Which Korean dictionary to bundle (licence permitting).
- Code layout, test strategy, CI details beyond §6.4.

## 8. First step: spike (throwaway)
Before Phase 1, a throwaway Tauri v2 build that proves, on Windows:
1. A webview pane with a persistent profile: log into Qidian (or JJWXC), restart the app, still logged in.
2. Grab a free chapter's text via an injected script → shown in the main UI.
3. Pass a Cloudflare-protected page.
4. Open Patreon's post editor and fill title/body from the app.
If 1–3 fail in ways that can't be fixed, switch to Electron and keep the rest of this design.

*Claude's calls on the spike:* it is a blocking Milestone 0, time-boxed to about two working days; no Phase 1 code is written until it passes. Items 1–3 are the go/no-go gate; item 4 failing only affects Phase 3 (Patreon falls back to "copy formatted post to clipboard + open editor"). The spike also collects sample pages (free and VIP) for garble-detection tests.

## 8a. Builder-check decisions (Claude's calls, user may override)
- **Garble detection**: flag when a chapter has more than ~2% private-use-area characters, any run of U+FFFD replacement characters, or an unusually high share of rare CJK characters versus a common-character list. Thresholds tuned against the spike's sample pages. No attempt to decode.
- **Usage meter**: counts come from the app's own local tracking; free-tier limits come from a built-in table the user can edit. Where a vendor offers a usage API (DeepL), show its number too. No other vendor APIs are queried.
- **When translation runs**: opening a chapter translates the whole chapter with engines the user has marked "auto"; other enabled engines run only when the user clicks them (per chapter or per paragraph). Nothing re-runs automatically. Results stream in paragraph by paragraph; the compare view is virtualized for long chapters.
- **Never losing work**: re-grabbing a chapter creates a new raw version; the existing draft is kept and tied to the old version, and paragraphs that no longer match are flagged rather than dropped. Drafts autosave. Daily automatic local backup of the database, keeping the last 14.

## 9. Open questions
- (Builder) Check which platform Second Life Translations runs on (WordPress or other), since it is likely the main Phase 3 publishing target.

## 10. Decisions from the user (2026-12-10)
- Tauri v2, with an Electron fallback gated by the spike.
- Logins remembered; "forget logins" switch off by default; no login tutorial.
- Browser shown one at a time, not side by side, for now — and inside the main window, not as a popup (user, after the first spike run).
- First-release engines as listed in Phase 1; Chinese-cloud engines and Papago later.
- Unofficial Google Translate endpoint is the default engine, on from install, with a one-time notice (revised from "off by default" after the mockups); Bing off by default.
- Unsigned installers at first, with README instructions.
- Name Transtato, public repo under EntropicEquanimity, GPL-3.0.
- Automatic updates from the repo's releases, like antro.
- After the mockups: full-chapter Translate view with a right-hand panel; 1 engine shown by default (Google Translate); six themes; two export modes; bookmark folders; About and credits page with the sponsor; Second Life Translations as the first bookmark.
