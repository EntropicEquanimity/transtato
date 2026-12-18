# Transtato

<img src="src-tauri/icons/source/transtato-logo.png" alt="Transtato" width="220">

A desktop helper for web novel translators. It runs entirely on your own computer, with no account and no server of ours.

- Compare several machine translators side by side (DeepL, Google, Gemini, Claude, local models and more), with the differences highlighted.
- Grab raw chapters from the page you have open, including sites you log into.
- Keep names and terms consistent with a glossary for each novel.
- Works with text only: webtoons, manga and manhwa aren't supported.
- Later: edit, proofread and publish to WordPress, Patreon and Ko-fi from the same app.

**Status:** early development; the first test releases are beta versions. See [the design](docs/superpowers/specs/2026-12-10-transtato-design.md).

## Quality, measured

A benchmark runs each engine through the app's own translation pipeline on 15 original cultivation-novel passages. [How it works and how to run it](bench/README.md).

<!-- bench:start -->
**PLACEHOLDER: no results yet.** The test passages are still being checked by a fluent reader, and this table will be filled in by a real run.

| Engine | Model | Passages ok | Glossary kept | Accuracy | Fluency | Consistency | Median latency | Cost (USD) |
|---|---|---|---|---|---|---|---|---|
| Google Translate (unofficial) | pending | pending | pending | pending | pending | pending | pending | pending |
| Gemini | pending | pending | pending | pending | pending | pending | pending | pending |
| Local model | pending | pending | pending | pending | pending | pending | pending | pending |
<!-- bench:end -->

## Known issues

- **Some links and buttons in the built-in browser don't respond to a left click** (for example the Preview button in the WordPress editor). Click them with the **middle mouse button** instead, which opens them in a new tab. These are mostly links that open a new window.

## Install

1. Open the [latest release](https://github.com/EntropicEquanimity/transtato/releases/latest) and download the installer for your system.
2. **Windows:** run `Transtato_x.y.z_x64-setup.exe`. It installs just for you and needs no admin rights. Windows may show "Windows protected your PC" because the app isn't signed with a paid certificate. Click **More info**, then **Run anyway**.
3. **macOS:** open the `.dmg` and drag Transtato to Applications. The first time, right-click the app and choose **Open**, then confirm.
4. **Linux (best effort):** use the `.AppImage` (make it executable, then run it) or the `.deb`.

Transtato checks for updates by itself and asks before installing. You can change that, or go back to the previous version, in Settings, Updates.

<!-- Screenshots: to be added, taken from the running app. -->

Licence: GPL-3.0.
