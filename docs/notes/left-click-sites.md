# Left-clicks doing nothing on JJWXC and Qidian

**Problem:** in the built-in browser, left-clicking a link on jjwxc.net or qidian.com did nothing. Middle-click worked.

**Root cause:** `tauri-plugin-opener` injects a click handler into every webview (`open_js_links_on_click`). On a left-click of a `target="_blank"` link, or of any link on a page with `<base target="_blank">` (JJWXC's home page), it called `preventDefault` and invoked `plugin:opener|open_url`. Browser tabs aren't allowed to call that command, so the click vanished. Middle-click doesn't go through that handler, which is why it still worked.

**Fix:** the opener plugin is built with `open_js_links_on_click(false)` (`src-tauri/src/lib.rs`). `target="_blank"` links now reach WebView2's new-window request and open as new tabs (`popup::handle_new_window`).

**Earlier attempt, removed:** a Qidian-only same-tab init script (`same_tab.js`) was added on a guess. It treated the symptom on one site and is gone.

**Not needed:** changing the user agent (WebView2 already sends the Edge token) or hiding `__TAURI_INTERNALS__` (grabbing reports through it).
