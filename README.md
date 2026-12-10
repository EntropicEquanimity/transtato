# Transtato

A desktop helper for web novel translators. It runs entirely on your own computer, with no account and no server of ours.

- Compare several machine translators side by side (DeepL, Google, Gemini, Claude, local models and more), with the differences highlighted.
- Grab raw chapters from the page you have open, including sites you log into.
- Keep names and terms consistent with a glossary for each novel.
- Later: edit, proofread and publish to WordPress, Patreon and Ko-fi from the same app.

**Status:** early development; the first test releases are beta versions. See [the design](docs/superpowers/specs/2026-12-10-transtato-design.md).

## Install

1. Open the [latest release](https://github.com/EntropicEquanimity/transtato/releases/latest) and download the installer for your system.
2. **Windows:** run `Transtato_x.y.z_x64-setup.exe`. It installs just for you and needs no admin rights. Windows may show "Windows protected your PC" because the app isn't signed with a paid certificate. Click **More info**, then **Run anyway**.
3. **macOS:** open the `.dmg` and drag Transtato to Applications. The first time, right-click the app and choose **Open**, then confirm.
4. **Linux (best effort):** use the `.AppImage` (make it executable, then run it) or the `.deb`.

Transtato checks for updates by itself and asks before installing. You can change that, or go back to the previous version, in Settings, Updates.

<!-- Screenshots: to be added, taken from the running app. -->

<!-- TODO(release setup): `plugins.updater.pubkey` in src-tauri/tauri.conf.json is the placeholder
     REPLACE_WITH_UPDATER_PUBLIC_KEY. Generate a key with `npx tauri signer generate -w ~/.tauri/transtato.key`,
     paste the public key there, and add the repo secrets TAURI_SIGNING_PRIVATE_KEY and
     TAURI_SIGNING_PRIVATE_KEY_PASSWORD (plan Task 15, Step 5). Updates and releases do not work until then. -->

Licence: GPL-3.0.
