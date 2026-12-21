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
Measured 2026-12-22: 15 passages (3976 characters), judge claude-sonnet-5-5, judge-human agreement 61% (11/18 pairs, 0 judge ties).

| Engine | Model | Passages ok | Glossary kept | Accuracy | Fluency | Consistency | Median latency | Cost (USD) |
|---|---|---|---|---|---|---|---|---|
| google_free | unofficial web endpoint | 15/15 | 149/156 (96%) | 2.47 | 2.07 | 2.73 | 0.05 s | 0.0000 |
| gemini | gemini-3.5-flash-lite | 15/15 | 156/156 (100%) | 4.07 | 4.13 | 4.47 | 4.9 s | 0.0125 |
| local | qwen4-35b-a3b | 14/15 | 146/146 (100%) | 4.29 | 4.71 | 4.57 | 40.6 s | 0.0000 |
<!-- bench:end -->

**Read this table with care.** Only free engines were run, by choice: Google's unofficial web endpoint, Gemini on a free key, and a local model on one consumer PC (RTX 3060 Ti). The 15 passages were drafted by an AI model and revised by another (Claude Opus 5.5) for continuity and wording. A fluent reader (the owner) then read them and found them natural; they were not corrected line by line. Accuracy, fluency and consistency come from one AI judge (Claude Sonnet 5.5) following [the rubric](bench/rubric.md). Checked against one human rater on a blind sample of 20 outputs, the judge ordered 11 of 18 pairs the same way (61%), which this small sample can't tell apart from chance (95% interval 39–80%). The human rated the Google endpoint much higher than the judge did (3.5 against 2.4 on the same outputs), and put Gemini slightly above the local model, where the judge puts it slightly below. The local model failed one passage (12-auction) by passing the app's 60-second request limit. Google's 0.05 s latency is for text the service had seen before and likely cached; Gemini's free tier rate-limited some requests. Glossary kept is the app's own text check, not a judge. Full method and the raw results: [bench/README.md](bench/README.md), [bench/results/2026-12-22.json](bench/results/2026-12-22.json).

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
