# Milestone 0 spike — result

Date: 2026-12-10 · Windows 10, WebView2 158, Tauri 2.13 (`unstable` feature for child webviews)

## Verdict: **Tauri.** Spec §8 items 1–3 pass; item 4 passes too.

| # | Check | Result | Notes |
|---|---|---|---|
| 1 | Login survives restart | ✅ | Tested with sites the user has accounts on (Patreon via Google). Qidian (needs WeChat) and JJWXC (login fails with `120007:验证错误` in Chrome as well) could not be tested; both are account or site problems, not app problems. |
| 1b | Forget logins | ✅ | Profile folder deleted; logged out afterwards. |
| 2 | Grab free chapter | ✅ | Qidian and JJWXC free chapters. Qidian's paragraph-comment counts are stripped (only elements *inside* `<p>`; stripping matching containers removed the whole chapter). |
| 2b | VIP chapters | ⏸ | No VIP chapters available. Garble thresholds in spec §8a stay as written; tune them when samples exist. |
| 3 | Cloudflare | ✅ | NovelUpdates loaded with no challenge. |
| 4 | Patreon | ✅ | Google sign-in popup works and closes itself; the post editor fills title and body; nothing is published. |
| — | Mute | ✅ | YouTube silent. |
| — | Lock-down | ✅ | A remote page calling `open_browser` is refused: "not allowed on window main, webview browser". |

Grab path used: Tauri IPC through the scoped `browser` capability (`__TAURI_INTERNALS__` is present in remote pages and per-command checks are enforced). The `transtato-grab://` navigation fallback exists but was not needed.

Performance: Qidian is slow to load in Edge too; the app adds no noticeable lag.

## Known issue carried into Phase 1
- **Qidian left-clicks do nothing**; middle-click (new tab) works. The navigation log shows no navigation or new-window event on left-click, so Qidian's own scripts swallow the click (likely an environment or bot check). Investigate in Phase 1: compare the user agent and `navigator` properties with Edge, and check the console on click.

## Lessons for Phase 1
- The browser is a **child webview inside the main window** (`Window::add_child`), shown one view at a time below a fixed toolbar, and kept sized on `Resized` / `ScaleFactorChanged`.
- **Capabilities must use `webviews: [...]`, never `windows: [...]`**: the browser lives inside window `main`, so a window-scoped capability would hand it every main permission. A unit test pins this.
- Look up the browser with `get_webview("browser")`, not `get_webview_window` (that returns None for a child webview; this caused a bug).
- New-window policy: sign-in hosts or sized popups get a small popup window sharing the browser's data directory, muted, and closed on `WindowCloseRequested`. Every other new-tab link navigates the browser in place, after the handler returns.
- Scripts injected right after a navigation can run on the old page. Re-inject with a once-per-page guard (as `fill_post` does), or wait for page-load events.
- Grabbed samples stay in the gitignored `samples/` folder.
