# Transtato Milestone 0 — Webview Spike Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Prove, on Windows, that a Tauri v2 app can host a logged-in browser window that remembers logins, grabs chapter text, passes Cloudflare, and fills the Patreon post editor, so we can commit to Tauri (or switch to Electron) before any Phase 1 code.

**Architecture:** A throwaway Tauri v2 app in `spikes/01-webview/` of the new `transtato` repo. The main window is a tiny React page with buttons and a text area. A second `WebviewWindow` ("browser") loads remote sites with a persistent data directory; injected scripts send results back to the Rust side, which forwards them to the main window.

**Tech Stack:** Tauri 2.x, Rust stable (MSVC), React + TypeScript (Vite), npm, `@mozilla/readability` for generic extraction.

**Spec:** `docs/superpowers/specs/2026-12-10-transtato-design.md` (§3, §4, §6.1, §6.3, §8, §8a).

**Scope note:** The spec covers four separate pieces of work: this spike, Phase 1 (compare and grab, plus the updater and installers), Phase 2 (consistency and editing), and Phase 3 (publishing). Each gets its own plan. The Phase 1 plan is written after this spike's `RESULT.md` decides Tauri or Electron, because that choice changes its IPC, browser and keychain tasks.

## Global Constraints

- Tauri v2. Windows first (WebView2 158 is installed on the dev machine).
- Spike code is throwaway: it is kept in `spikes/` for reference and never imported by the real app. It needs minimal tests; its checks are mostly manual.
- The browser webview never gets general IPC access. At most one narrowly scoped command is exposed to remote pages.
- The app never extracts or copies cookies. Logged-in work runs inside the browser webview.
- No decoding of scrambled or obfuscated text (VIP font obfuscation). Only observe and record it.
- Never press Publish on Patreon or anywhere else. The fill test stops at a filled, unsaved editor.
- Silent runs: the browser webview is muted (`ICoreWebView2_8::put_IsMuted(true)`). No sound from agent or test runs.
- The user logs into sites themselves. Claude never types passwords.
- Grabbed chapter text and saved pages are copyrighted and are never committed: `spikes/01-webview/samples/` is gitignored.
- Repo: public `EntropicEquanimity/transtato`, GPL-3.0, local folder `D:\transtato`.

## Review Focus

1. **Grabbed chapter text leaking into the public repo.** Samples must stay local. Task 1 adds the ignore rule; Task 3 checks it with `git check-ignore`.
2. **A remote page calling app commands.** Only `grab_result` may be callable from the browser window. Task 3 checks that a page calling any other command is refused.
3. **Login survives restart, and the "forget" switch really forgets.** Task 2 checks both directions.
4. **Sound from sites (video ads, autoplay).** Task 2 mutes the webview and checks it on a page with autoplaying audio.
5. **The grab silently returns the wrong text** (nav menus, a comment section, or garbled VIP text that looks plausible). Task 3 records the paragraph count, the first and last paragraph, and the private-use-area character ratio for every sample, so a wrong grab is visible.

---

### Task 1: Toolchain, repo and blank Tauri app

**Files:**
- Create: `D:\transtato\` repo with `LICENSE` (GPL-3.0), `README.md` (one paragraph, "in early development"), `.gitignore`
- Move: `docs/superpowers/specs/2026-12-10-transtato-design.md`, `docs/superpowers/plans/2026-12-10-transtato-m0-webview-spike.md` from the session folder into the repo
- Create: `spikes/01-webview/` (output of `create-tauri-app`)

**Interfaces:**
- Produces: a Tauri app that opens a main window titled "Transtato spike"; `npm run tauri dev` from `spikes/01-webview/`.

- [ ] **Step 1: Install the Rust toolchain and C++ build tools** (both are missing; ask the user before downloading). Run `winget install --id Rustlang.Rustup -e`, then `winget install --id Microsoft.VisualStudio.2022.BuildTools -e --override "--quiet --wait --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"`, then `rustup default stable-msvc`.
- [ ] **Step 2: Verify** with `cargo --version` and `rustc --version`. Expected: both print a version (1.9x or newer).
- [ ] **Step 3: Create the repo.** Run `gh repo create EntropicEquanimity/transtato --public --license gpl-3.0 --clone` inside `D:\`. Add the README, and a `.gitignore` containing `node_modules/`, `target/`, `dist/` and `spikes/*/samples/`. Move the spec and this plan into `docs/superpowers/`.
- [ ] **Step 4: Scaffold the spike.** In `D:\transtato\spikes`, run `npm create tauri-app@latest 01-webview -- --template react-ts --manager npm --yes`, then `npm install`. Set the window title to "Transtato spike" in `src-tauri/tauri.conf.json`.
- [ ] **Step 5: Verify.** Run `npm run tauri dev` in `spikes/01-webview`. Expected: a window titled "Transtato spike" opens with no errors in the terminal. Close it.
- [ ] **Step 6: Commit** with the message `chore: repo, design doc, plan and blank Tauri spike`, then push.

### Task 2: Browser window with persistent, muted profile

**Files:**
- Create: `spikes/01-webview/src-tauri/src/browser.rs`
- Modify: `spikes/01-webview/src-tauri/src/lib.rs` (register commands), `spikes/01-webview/src/App.tsx` (URL box, Open browser and Forget logins buttons)

**Interfaces:**
- Produces (Tauri commands):
  - `open_browser(url: String) -> Result<(), String>` creates or reuses the `WebviewWindow` labelled `"browser"` with `.data_directory(app_data_dir/"browser-profile")`, then navigates to `url`.
  - `forget_logins() -> Result<(), String>` closes the browser window and deletes `browser-profile`.
  - `fn browser_profile_dir(app: &AppHandle) -> PathBuf`

- [ ] **Step 1: Write the failing test.** In `browser.rs`, add the test `profile_dir_is_under_app_data`. It asserts that `browser_profile_dir` ends with `browser-profile` and starts with the app's `app_data_dir()`. Use `tauri::test::mock_app()`.
- [ ] **Step 2: Run** `cargo test profile_dir` in `src-tauri`. Expected: it fails because `browser_profile_dir` is not defined.
- [ ] **Step 3: Implement** `browser_profile_dir`, `open_browser` and `forget_logins`. Mute the browser webview after creation with `webview.with_webview(|w| { let core: ICoreWebView2_8 = w.controller().CoreWebView2()?.cast()?; core.SetIsMuted(true) })`, using the `webview2-com` crate at the version Tauri uses. Add the URL box and both buttons to `App.tsx`.
- [ ] **Step 4: Run** `cargo test profile_dir`. Expected: PASS.
- [ ] **Step 5: Check login persistence (manual, with the user).** Open `https://www.qidian.com`. The user logs in, then quits the app completely. Relaunch the app and open the browser again. Expected: still logged in. Repeat for `https://www.jjwxc.net`.
- [ ] **Step 6: Check Forget logins (manual).** Press Forget logins, then reopen Qidian. Expected: logged out.
- [ ] **Step 7: Check mute (manual).** Open a page with autoplaying audio, such as a YouTube video. Expected: no sound.
- [ ] **Step 8: Commit** with the message `spike: persistent muted browser window`.

### Task 3: Grab chapter text from the logged-in page

**Files:**
- Create: `spikes/01-webview/src-tauri/src/grab.rs`, `spikes/01-webview/src-tauri/capabilities/browser.json`, `spikes/01-webview/grab/extract.js` (bundled with Readability as a string through `include_str!`)
- Modify: `lib.rs`, `App.tsx` (Grab button, result text area, stats line)

**Interfaces:**
- Consumes: the `"browser"` window from Task 2.
- Produces:
  - `struct GrabResult { url: String, title: String, paragraphs: Vec<String>, next_url: Option<String> }` (serde, camelCase)
  - `grab() -> Result<(), String>` (called from the main UI) runs `extract.js` in the browser window via `webview.eval`.
  - `grab_result(result: GrabResult)` is the **only** command allowed by `capabilities/browser.json` (`"windows": ["browser"]`, `"remote": { "urls": ["https://*"] }`, permissions: only `allow-grab-result`). It saves to `samples/<host>-<timestamp>.json` and emits the `grab-done` event to the main window.
  - `fn pua_ratio(text: &str) -> f64` returns the share of characters in U+E000–U+F8FF, U+F0000–U+FFFFD and U+100000–U+10FFFD.
- If remote IPC through a capability fails or is refused, use the fallback: `extract.js` sets `location.href = "transtato-grab://" + encodeURIComponent(JSON.stringify(result))`, and `on_navigation` on the browser window intercepts that scheme and cancels the navigation. Record in `RESULT.md` which method worked.

- [ ] **Step 1: Write the failing tests** in `grab.rs`:
  - `pua_ratio("abc") == 0.0`
  - `pua_ratio("\u{E000}a") == 0.5`
  - `pua_ratio("") == 0.0`
  - `GrabResult` round-trips through `serde_json` with the camelCase key `nextUrl`.
- [ ] **Step 2: Run** `cargo test grab`. Expected: it fails because the items are not defined.
- [ ] **Step 3: Implement.** `extract.js` runs Readability on a clone of the document. It splits the content into paragraphs on `<p>` and `<br>` and drops empty ones. For `next_url`, it looks for an `<a>` whose text matches `/下一章|下一页|next/i`. It then calls `__TAURI_INTERNALS__.invoke('grab_result', {result})`. The stats line in `App.tsx` shows the paragraph count, the first and last paragraph, and `pua_ratio`.
- [ ] **Step 4: Run** `cargo test grab`. Expected: PASS.
- [ ] **Step 5: Check that the browser window can call nothing else (manual).** In the browser window's devtools console on any https page, run `__TAURI_INTERNALS__.invoke('open_browser', {url:'https://example.com'})`. Expected: a rejected promise that names a permission or capability error.
- [ ] **Step 6: Grab real chapters (manual, with the user).** Grab one free chapter on Qidian, one free chapter on JJWXC, and one VIP chapter on each site that the user owns. Expected: free chapters show the correct first and last paragraph with `pua_ratio` near 0. Write down what the VIP chapters look like (ratio, sample characters).
- [ ] **Step 7: Check that the samples are ignored.** Run `git check-ignore spikes/01-webview/samples/x.json`. Expected: it prints the path.
- [ ] **Step 8: Commit** with the message `spike: grab chapter text via scoped IPC` (no samples).

### Task 4: Cloudflare, Patreon editor fill, and the verdict

**Files:**
- Create: `spikes/01-webview/grab/fill-patreon.js`, `spikes/01-webview/RESULT.md`
- Modify: `lib.rs` (`fill_post`), `App.tsx` (title and body boxes, Fill Patreon button)

**Interfaces:**
- Produces: `fill_post(title: String, body_html: String) -> Result<(), String>` navigates the browser window to `https://www.patreon.com/posts/new` and runs `fill-patreon.js` once the page has loaded.

- [ ] **Step 1: Check Cloudflare (manual).** Open a Cloudflare-protected site, for example `https://www.novelupdates.com`. Expected: the page loads, and any challenge passes after at most one click from the user.
- [ ] **Step 2: Implement `fill_post` and `fill-patreon.js`.** The script waits up to 15 s for the title field and the rich-text editor. It sets the title through the native value setter and an `input` event. It inserts the body with a `paste` event that carries a `DataTransfer` with `text/html`, so the editor's own handlers run. It never clicks Publish or Save.
- [ ] **Step 3: Check the fill (manual, with the user logged into Patreon).** Run Fill with the title "Spike test" and a body of two paragraphs. Expected: the editor shows both. The user discards the draft. If it fails, record why. A failure affects only Phase 3, which falls back to clipboard plus opening the editor.
- [ ] **Step 4: Write `RESULT.md`.** Give pass or fail and notes for spec §8 items 1–4. Record which IPC method worked for grabbing, what VIP chapter text looks like, and the garble thresholds this suggests for §8a. End with the verdict: **Tauri** (items 1–3 pass) or **Electron** (any of 1–3 unfixable within the two-day time box).
- [ ] **Step 5: Commit and push** with the message `spike: Cloudflare and Patreon fill checks, result`.
- [ ] **Step 6: Hand off.** Tell the user the verdict. The next step is writing the Phase 1 plan from the spec plus `RESULT.md`.
