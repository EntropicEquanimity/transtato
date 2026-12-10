# Qidian left-clicks in the built-in browser

**Problem:** on qidian.com, left-clicking a chapter or book link in the built-in browser does nothing. Middle-click works.

**Status:** fix added but not yet confirmed on the live site.

## What was tried

The plan's step-by-step investigation (reproduce with devtools, compare with Edge, try one fix at a time) was skipped. That needs someone clicking on live Qidian pages. Instead, the likeliest fix went straight in, to be checked in the hands-on pass of the beta.

| Candidate fix | Decision |
|---|---|
| **Same-tab links** (`src-tauri/src/browser/same_tab.js`) | **Added.** An initialization script, active only on `qidian.com` and its subdomains. It catches plain left-clicks on `target="_blank"` links in the capture phase, before Qidian's own handlers run, and opens them in the same view. Tests: `src/features/browse/sameTab.test.ts`. |
| **Edge user agent** | **Not done.** WebView2's default user agent already includes Edge's `Edg/` token, so changing it is unlikely to matter. |
| **Hide `__TAURI_INTERNALS__`** | **Not done.** Grabbing reports its result through it, and there is no `transtato-grab://` fallback, so hiding it would break grabbing on Qidian. |

## If it still fails

Open devtools (Browse → devtools), then:

1. Add a capture-phase `click` listener on `document` and read the stack of Qidian's handler.
2. Check whether the click calls `window.open` with size features. In that case `popup::is_signin_popup` would treat it as a sign-in popup and open a small window.

Until it's fixed, middle-click remains the workaround.
