<img src="icons/icon.png" alt="" width="96" align="right">

# larp Launcher

A Windows app that installs, updates and starts [larp](https://github.com/larpcity/larp), a community project that runs a console game on PC, and manages its settings and mods. You need your own legal copy of the game; the launcher does not provide it. This is an independent community tool. It is unofficial and not affiliated with or endorsed by LarpCity or the game's publisher.

⭐ If the launcher helps you, a star on GitHub helps others find it. And if you like, you can [buy me a coffee ☕](https://buymeacoffee.com/jonathansigg) – the launcher is and stays free.

The app is in German by default and also speaks English, Spanish, French and Brazilian Portuguese. Button names below are quoted as they appear in German.

![A short tour: Start page, Google Drive backup, Source, graphics settings, Logs with the AI analysis, System](docs/images/demo.gif)

## Backup & cloud

Your saves and settings, safe in your own Google Drive – free, with no server of ours in between. Back up with one click (with an optional label such as "Before the finale"), keep 5, 10, 20, 50 or all backups, and restore any of them in two clicks. After every game session a backup can go to Google Drive or into any folder (OneDrive, Dropbox, a USB drive). **Exportieren** and **Importieren** save and restore a zip with the parts you choose: settings, saves, and a backup of the shader cache. Details: [Google Drive backup](#google-drive-backup).

![Backup page: signed in to Google Drive, back up now with a label, the list of labelled backups](docs/images/backup.png)

## Screenshots

![Start page: console, input mode, Play and the last backup](docs/images/start.png)

![Source page: the official repository, Release or Branch, extensions grouped by repository and prerequisites](docs/images/source.png)

![Controls page: key mapping for mouse and keyboard](docs/images/controls.png)

![Logs page: performance analysis of play.log with FPS, a frame-rate curve and findings](docs/images/logs.png)

![System page: system check, Resizable BAR active, page file fine](docs/images/system.png)

![Mods page: VISE with its scripts, one switched off and one hotkey that clashes with larp's menu](docs/images/vise.png)

Screenshots and the GIF are made from the real UI with demo data: `python tools/shots/make_shots.py` (see [tools/shots/README.md](tools/shots/README.md)).

## Download and install

1. Download [`larp-launcher.exe`](https://github.com/jonathansigg/larp-launcher/releases/latest/download/larp-launcher.exe) (always the newest version; also on the [Releases page](https://github.com/jonathansigg/larp-launcher/releases), with a `.sha256` file next to it). The launcher updates itself afterwards.
2. Run it. There is no installer; the exe is a single portable file.
3. On first start, open **Quelle** (Source), pick a version and click "larp installieren". Then pick your game folder (the launcher looks for `game_scarlett_master.exe` in the usual places) and click "SPIELEN".

The first game start compiles shaders and can take 10-60 minutes. That is normal.

Windows SmartScreen may warn about an unknown publisher because the exe is not code-signed. Click "More info", then "Run anyway" if you trust the download. You can compare the file with the `.sha256` file first.

Requirements: Windows 10 or 11 (x64) with the WebView2 runtime (already on current Windows 11 and most updated Windows 10), and the game installed on this PC. Building a branch from source additionally needs git, Rust (cargo) and the MSVC Build Tools; the Source page links to each.

## Features

- **Start:** play, choose input mode, skip the intro, start once without mods ("Ohne Mods starten"). The game folder and crash help are here.
- **Quelle (Source):** choose where larp comes from, for each larp folder.
  - **Release:** a finished version from GitHub, with size, release notes and a shader-cache note. Downloads are checked against size and checksum.
  - **Branch:** build a branch on your PC with git and Rust, optionally with extra branches merged in (for example fork branches). A branch that does not merge cleanly is left out with a note. You can pick Branch from the very first install; the launcher fetches the base files from the newest release and builds on top. Branch mode builds and runs the code of the repositories you choose, so only pick ones you trust.
  - Every install or build backs up what it replaces; "Vorherige Version wiederherstellen" puts it back. Your settings and the `data`, `cache`, `mods`, `mfg` and `logs` folders are never overwritten. Long jobs show a log and can be cancelled.
  - If a virus scanner removed `bin\larp.exe`, the launcher offers a repair that keeps your settings, mods and game folder.
- **Grafik & Anzeige** and **Steuerung:** the game's settings, in your language, split into graphics/display and controls (key mapping, mouse sensitivity, profiles). Each field shows its default and can be reset. You can edit settings before the first game start; only options that cannot be known before a first run (for example the pipeline-cache folder) stay locked until then. A recommended-settings dialog suggests values for your GPU; you tick what you want and nothing is applied until you confirm. The launcher uses the same files as larp's in-game F10 menu and never writes them while the game runs.
- **Mods:** see below.
- **System:** a check of Windows, GPU, VRAM, monitor and whether the larp package is complete. The uninstaller lives here too.
- **Updates:** one button, "Nach Updates suchen", checks larp, all installed mods and the launcher itself. The launcher can replace its own exe after you confirm; the download is checked against the `.sha256` published with the release.
- **Crash help:** after a crash it shows the exit code and any known cause and fix. It can also build a prompt for an AI chat with your user and PC name removed. You copy it yourself; nothing is sent automatically.
- **Languages:** German, English, Spanish, French, Brazilian Portuguese.

## Roadmap

![Roadmap: Done in 0.3.2, Now, Next and Later](docs/images/roadmap.svg)

The full list is in [ROADMAP.md](ROADMAP.md).

## Mods

The **Mods** page installs, updates and deletes mods in one click each; the curated single-file mods can also step back to an older version.

- **Curated mods:** [WorldSmith Trainer VI](https://github.com/worldsmithh/WorldSmithTrainerVI), [MFG Unlocker](https://github.com/dashdogy/MFG-Unlocker) (NVIDIA only, experimental under larp) and the [VISE](https://github.com/letilav0/VISE) script extender, which is installed as a bundle (its several files, next to `larp.exe`) and has its own on/off switch.
- **Own mods:** under "Eigenen Mod hinzufügen" enter a GitHub repository (`owner/repo` or its URL). The launcher lists the newest release's `.dll`, `.asi` or `.zip` files, and you pick one. Own mods appear in the list with an "Eigener Mod" badge and are included in update checks.
- **Updates:** "Nach Updates suchen" on the Mods page checks each installed mod and offers "Aktualisieren" per mod. Nothing is installed automatically.

Safety:

- Mods are their authors' responsibility. Check each one yourself; the launcher does not review them.
- A checksum (sha256) proves the file you got is the one GitHub published for that release. It does not prove the mod is safe. The launcher verifies the checksum GitHub provides and the release's `SHA256SUMS.txt` when there is one.
- If an own mod has no checksum at all, the launcher says so and you must tick "Ich vertraue diesem Mod" before it installs.
- The launcher never runs a mod's scripts or programs, and it deletes only files it wrote itself and that are unchanged. A file it did not write is replaced only after you confirm, and the old one is kept as `.bak`.
- "Ohne Mods starten" skips `mods\` for one start. It does not switch off MFG Unlocker (use its F10 option) or VISE (use its switch).

## Google Drive backup

On the **Sicherung** page, the **Google Drive** card backs up straight into your own Google Drive, without the Google Drive app on your PC:

- **Mit Google anmelden** opens Google's sign-in page in your browser (OAuth 2.0 with PKCE; the browser returns to the launcher on `127.0.0.1`). The launcher asks only for `drive.file`, so it sees only the files it created itself, no other files in your Drive, plus your email address to show which account is connected.
- **Jetzt in Google Drive sichern** uploads a backup (the same zip as **Exportieren**) into the folder "larp Launcher Backups", with an optional **Bezeichnung** (label). The card lists the backups in Drive (date, size, parts, automatic or manual, label); **Wiederherstellen …** imports one with the usual preview, **Löschen** moves one to the Drive trash. Optionally a backup goes to Drive after every game session too. **Behalten** (5, 10, 20, 50 or all; default 10) sets how many stay; older ones of the launcher's go to the Drive trash, never one with a label.
- The sign-in is kept in the Windows Credential Manager (`larp-launcher/google-drive`), never in `launcher.json`. **Abmelden** revokes it at Google and deletes it.
- No server of ours is involved and it costs nothing. Builds without an OAuth client show the feature as unavailable; maintainers: see [docs/google-oauth-setup.md](docs/google-oauth-setup.md).

## Uninstall

On the **System** page, "larp deinstallieren …" lists what larp and the launcher put on this PC, each with its path and size; you can untick items. Deletion is permanent, not the Recycle Bin.

- Your saves are moved to `Documents\larp Spielstände\<date>` first. Untick "Spielstände behalten" only if you want them gone. If moving them fails, nothing is deleted.
- The game folder is never touched, nor anything the launcher does not recognise as its own.
- In a larp folder outside `%LOCALAPPDATA%\larp` (for example one you unpacked into Downloads), only larp's own files go; your other files, and the folder with them, stay and are listed at the end. Windows folders such as Desktop, Documents, Downloads or OneDrive are never deleted.
- What the running launcher still uses, including its own exe, is removed by a small script after it closes.

## Building from source

You need a stable Rust toolchain. There is no npm and no tauri-cli.

```
cargo build --release
cargo test
```

The binary is `target/release/larp-launcher.exe`. After a larp update, regenerate the game settings' texts with `python tools/import-larp-locales.py <larp-source-folder>`, which writes `ui/larp-settings-i18n.js`.

## Troubleshooting

- **Play is greyed out:** larp is not installed or the game folder is not set. Use **Quelle**, then pick the game folder on **Start**.
- **larp.exe is missing:** a virus scanner probably quarantined it. Use **larp reparieren** on **Quelle** (the banner's "Zur Quelle" leads there), and add the larp folder to your scanner's exclusions.
- **Install or build refused:** close larp, and make sure only one launcher window uses that larp folder.
- **Branch build fails:** check the prerequisites listed on **Quelle**: git, Rust, MSVC Build Tools.
- **Game crashes:** open the crash help on **Start** for the exit code and known fixes.
- **Window stays blank:** install the [WebView2 runtime](https://developer.microsoft.com/microsoft-edge/webview2/).

Bug reports, translations and pull requests are welcome; see [CONTRIBUTING.md](CONTRIBUTING.md). The launcher was written with heavy help from an AI coding assistant (Claude) and reviewed and tested by a human; it backs up what it replaces, but keep your own backups of anything you care about.

## Code signing policy

Windows releases are meant to be signed with free code signing provided by [SignPath.io](https://about.signpath.io/), certificate by [SignPath Foundation](https://signpath.org/). The application is pending; until it is approved, releases are unsigned and Windows SmartScreen may warn. Every release is built by the public [release workflow](.github/workflows/release.yml) from this repository and published with a `.sha256` checksum, which the launcher's self-update also checks.

- Committers and reviewers: [jonathansigg](https://github.com/jonathansigg) (pull requests from others are reviewed before merging)
- Approvers (each signing request): [jonathansigg](https://github.com/jonathansigg)
- Privacy: see the [privacy policy](https://jonathansigg.github.io/larp-launcher/privacy.html). The launcher only contacts GitHub (updates, mods) and, if you sign in, your own Google Drive; nothing else is sent unless you ask for it.

## License

[GPL-3.0-or-later](LICENSE).
