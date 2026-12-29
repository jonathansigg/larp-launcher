<img src="icons/icon.png" alt="" width="96" align="right">

# larp Launcher

**[Website](https://larplauncher.app/)** · **[Download](https://github.com/jonathansigg/larp-launcher/releases/latest)** · **[Try the demo in your browser](https://larplauncher.app/demo/)**

larp Launcher is a free, open-source launcher for Windows and Linux that installs, updates and starts [larp](https://git.larpcity.xyz/larpcity/larp), a community project that runs a console game on PC, and manages its settings and mods. You need your own legal copy of the game; the launcher never ships or downloads game files. This is an independent community tool. It is unofficial and not affiliated with or endorsed by LarpCity or the game's publisher.

⭐ If the launcher helps you, a star on GitHub helps others find it. And if you like, you can [buy me a coffee ☕](https://buymeacoffee.com/jonathansigg) – the launcher is and stays free.

The app follows your system's language: German, Swiss German (Zurich dialect), English, Spanish, French or Brazilian Portuguese (English otherwise); you can change it at any time. Button names below are quoted as they appear in English.

![A short tour: Start page, Google Drive backup, Engine, graphics settings, Logs with the AI analysis, System](docs/images/demo.gif)

### Video tour

A 1-minute tour of the launcher with voiceover. **[Watch it on YouTube](https://youtu.be/qzuQIaUhyvw)**, also in
[German](https://youtu.be/4ZVhTLOu0Yc), [Swiss German](https://youtu.be/Ln7ZV8uwsyM), [Spanish](https://youtu.be/zhM2FBGnDPk),
[French](https://youtu.be/g-Il2qd2rwQ), [Italian](https://youtu.be/PhwCHqcKH84) and [Brazilian Portuguese](https://youtu.be/fOOukJ2jHsE).

[![Video tour on YouTube: install, update, back up](docs/images/video-tour.jpg)](https://youtu.be/qzuQIaUhyvw)

## Backup & cloud

Your saves and settings, safe in your own Google Drive – free, with no server of ours in between. Back up with one click (with an optional label such as "Before the finale"), keep 5, 10, 20, 50 or all backups, and restore any of them in two clicks. After every game session a backup can go to Google Drive or into any folder (OneDrive, Dropbox, a USB drive). **Export** and **Import** save and restore a zip with the parts you choose: settings, saves, and a backup of the shader cache. Details: [Google Drive backup](#google-drive-backup).

![Backup page: signed in to Google Drive, back up now with a label, the list of labelled backups](docs/images/backup.png)

## Screenshots

![Start page: console, input mode, Play and the last backup](docs/images/start.png)

![Engine page: the official repository, Release or Branch, extensions grouped by repository and prerequisites](docs/images/source.png)

![Controls page: key mapping for mouse and keyboard](docs/images/controls.png)

![Logs page: performance analysis of play.log with FPS, a frame-rate curve and findings](docs/images/logs.png)

![System page: system check, Resizable BAR active, page file fine](docs/images/system.png)

![Mods page: VISE with its scripts, one switched off and one hotkey that clashes with larp's menu](docs/images/vise.png)

Screenshots and the GIF are made from the real UI with demo data: `python tools/shots/make_shots.py` (see [tools/shots/README.md](tools/shots/README.md)).

## Download and install

**Step by step, for Windows and Linux:** [English](docs/install/README.md) · [Deutsch](docs/install/de.md) · [Español](docs/install/es.md) · [Français](docs/install/fr.md) · [Português (Brasil)](docs/install/pt-BR.md)

In short, on Windows (Linux: [below](#linux)):

1. Download [`larp-launcher.exe`](https://github.com/jonathansigg/larp-launcher/releases/latest/download/larp-launcher.exe) (always the newest version; also on the [Releases page](https://github.com/jonathansigg/larp-launcher/releases), with a `.sha256` file next to it). The launcher updates itself afterwards.
2. Run it. There is no installer; the exe is a single portable file.
3. On first start, open **Engine**, pick a version and click "Install larp". Then pick your game folder (the launcher looks for `game_scarlett_master.exe` in the usual places) and click "PLAY".

The first game start compiles shaders and can take 10-60 minutes. That is normal.

Windows SmartScreen may warn about an unknown publisher because the exe is not code-signed. Click "More info", then "Run anyway" if you trust the download. You can compare the file with the `.sha256` file first (`Get-FileHash .\larp-launcher.exe -Algorithm SHA256`). Both come from the same GitHub release, so a match shows the download is complete and unaltered, not who published it; the self-update uses the same check. A code signature would confirm the publisher; see the [code signing policy](#code-signing-policy).

Requirements: Windows 10 or 11 (x64) with the WebView2 runtime (already on current Windows 11 and most updated Windows 10), and the game installed on this PC. Building a branch from source additionally needs git, Rust (cargo) and the MSVC Build Tools; the Engine page links to each.

## Features

- **Start:** play, choose input mode, skip the intro, start once without mods ("Start without mods"). The game folder and crash help are here. The arrow beside PLAY prepares the shaders first, with percent, time left and a stop button, and can start the game afterwards (on Linux with KDE Plasma without a visible window). A row of dots shows what is ready: game folder, runtimes, shaders, recommended settings.
- **Engine:** choose where larp comes from, for each larp folder.
  - **Release:** a finished version from larp's releases (by default from GTA HUB's mirror), with size, release notes and a shader-cache note. Downloads are checked against size and checksum.
  - **Branch:** build a branch on your PC with git and Rust, optionally with extra branches merged in (for example fork branches). A branch that does not merge cleanly is left out with a note. You can pick Branch from the very first install; the launcher fetches the base files from the newest release and builds on top. Branch mode builds and runs the code of the repositories you choose, so only pick ones you trust.
  - Every install or build backs up what it replaces; "Restore previous version" puts it back. Your settings and the `data`, `cache`, `mods`, `mfg` and `logs` folders are never overwritten. Long jobs show a log and can be cancelled.
  - If a virus scanner removed `bin\larp.exe`, the launcher offers a repair that keeps your settings, mods and game folder.
- **Graphics & display** and **Controls:** the game's settings, in your language, split into graphics/display and controls (key mapping, mouse sensitivity, profiles). Each field shows its default and can be reset. You can edit settings before the first game start; only options that cannot be known before a first run (for example the pipeline-cache folder) stay locked until then. All output sizes your larp has are offered, ultrawide and 16:10 ones included, with a note when the picture will not fill your screen. A recommended-settings dialog suggests values for your GPU and monitor; you tick what you want and nothing is applied until you confirm. The launcher uses the same files as larp's in-game F10 menu and never writes them while the game runs.
- **larp-more-better** (new and experimental): a second engine beside larp; the Engine page has the choice between the two. The launcher installs and updates its [release](https://github.com/larp-more-better/larp-more-better/releases) in a folder of its own (checksum verified), starts it and backs up its saves and settings, also before every update. Its settings, mods, keys and backups are on the launcher's pages while it is the selected engine; setup is done in its own window, on Linux by the launcher. It can also be built from a branch, on Linux with clang and mingw-w64 instead of Microsoft's compiler. None of this has been tried much on real setups; the [changelog](CHANGELOG.md) says what is untested.
- **Mods:** see below.
- **Backup:** saves and settings as a zip, into a folder after every session, or into your own Google Drive (see below). A backup always holds `data\<title>\saves` **and** `data\<title>\storage` together, because larp needs both.
- **System:** a check of Windows, GPU, VRAM, monitor and whether the larp package is complete. **Runtimes** compares the graphics files beside larp (Direct3D 12, AMD FidelityFX, NVIDIA DLSS) with their makers' official ones and fetches missing ones from there; SDL3 (more controllers) and NVIDIA Streamline can be added. The uninstaller lives here too.
- **Logs:** larp's `logs\play.log` live, and after each session a performance analysis (FPS, frame-time spikes, pipeline waits, video memory) with suggestions. **Export diagnostics** writes one zip with the session's figures, PC, settings, screenshots and log for test reports; optional PresentMon frame-time recording adds every frame.
- **Debug mode:** starts larp with its diagnostic switches and builds a debug package for bug reports, with your user and PC names removed.
- **Updates:** one button, "Check for updates", checks larp, all installed mods and the launcher itself. The launcher can replace its own exe after you confirm; the download is checked against the `.sha256` published with the release.
- **Crash help:** after a crash it shows the exit code and any known cause and fix. It can also build a prompt for an AI chat with your user and PC name removed. You copy it yourself; nothing is sent automatically.
- **Languages:** German, Swiss German (Zurich dialect), English, Spanish, French, Brazilian Portuguese.

## Roadmap

![Roadmap: Done up to 0.8.0, Now, Next and Later](docs/images/roadmap.svg)

The full list is in [ROADMAP.md](ROADMAP.md).

## Mods

The **Mods** page shows the mods you installed on top and **Discover mods** below it. Mods install, update and delete in one click each.

- **Discover mods:** the mod directory of [PortWatch](https://portwatch-vi.xyz/mods/), a community site, with pictures, kinds and a search, joined by the mods the launcher has its own installer for: [WorldSmith Trainer VI](https://gitlab.com/WorldSmithVI/WorldSmithTrainerVI), [MFG Unlocker](https://github.com/dashdogy/MFG-Unlocker) (NVIDIA only, experimental under larp) and the [VISE](https://github.com/letilav0/VISE) script extender, which has its own on/off switch. Neither PortWatch nor the launcher reviews the mods.
- **Any other mod:** paste the address of a public Git repository, on any site (`owner/repo` alone means GitHub). The launcher offers the `.dll`, `.asi` and `.zip` files of the newest release. A zip may hold the mod at its top level or in a `mods` folder, with its data. Without releases it can read, it takes them from the repository itself, which needs git.
- **Updates:** "Check for updates" on the Mods page checks each installed mod and offers "Update" per mod. Nothing is installed automatically.

Safety:

- Mods are their authors' responsibility. Check each one yourself; the launcher does not review them.
- A checksum (sha256) proves the file you got is the one published for that release. It does not prove the mod is safe. The launcher verifies the checksum GitHub provides and the release's `SHA256SUMS.txt` when there is one. Other sites provide no checksum; there the launcher uses one the author states in the release notes, and says so.
- If an own mod has no checksum at all, the launcher says so and you must tick "I trust this mod" before it installs.
- The launcher never runs a mod's scripts or programs, and it deletes only files it wrote itself and that are unchanged. A file it did not write is replaced only after you confirm, and the old one is kept as `.bak`.
- "Start without mods" skips `mods\` for one start. It does not switch off MFG Unlocker (use its F10 option) or VISE (use its switch).

## Google Drive backup

On the **Backup** page, the **Google Drive** card backs up straight into your own Google Drive, without the Google Drive app on your PC:

- **Sign in with Google** opens Google's sign-in page in your browser (OAuth 2.0 with PKCE; the browser returns to the launcher on `127.0.0.1`). The launcher asks only for `drive.file`, so it sees only the files it created itself, no other files in your Drive, plus your email address to show which account is connected.
- **Back up to Google Drive now** uploads a backup (the same zip as **Export**) into the folder "larp Launcher Backups", with an optional **Label**. The card lists the backups in Drive (date, size, parts, automatic or manual, label); **Restore …** imports one with the usual preview, **Delete** moves one to the Drive trash. Optionally a backup goes to Drive after every game session too. **Keep** (5, 10, 20, 50 or all; default 10) sets how many stay; older ones of the launcher's go to the Drive trash, never one with a label.
- The sign-in is kept in the Windows Credential Manager (`larp-launcher/google-drive`), on Linux in the desktop's keyring (KWallet, GNOME Keyring; needs `secret-tool` from libsecret), never in `launcher.json`. **Sign out** revokes it at Google and deletes it.
- No server of ours is involved and it costs nothing. Builds without an OAuth client show the feature as unavailable; maintainers: see [docs/google-oauth-setup.md](docs/google-oauth-setup.md).

## Uninstall

On the **System** page, "Uninstall larp …" lists what larp and the launcher put on this PC, each with its path and size; you can untick items. Deletion is permanent, not the Recycle Bin.

- Your saves are moved to `Documents\larp Spielstände\<date>` first. Untick "Keep saves and backups" only if you want them gone. If moving them fails, nothing is deleted.
- The game folder is never touched, nor anything the launcher does not recognise as its own.
- In a larp folder outside `%LOCALAPPDATA%\larp` (for example one you unpacked into Downloads), only larp's own files go; your other files, and the folder with them, stay and are listed at the end. Windows folders such as Desktop, Documents, Downloads or OneDrive are never deleted.
- What the running launcher still uses, including its own exe, is removed by a small script after it closes.

## Linux

larp runs through Proton, started by its own `linux/run.sh`.

1. Install [umu-launcher](https://github.com/Open-Wine-Components/umu-launcher), winetricks, WebKitGTK 4.1 and Proton. The [guide](docs/install/README.md#linux) has the commands for Arch, Fedora, Debian and Ubuntu.
2. Download `larp-launcher-linux-x86_64.tar.gz` from the [latest release](https://github.com/jonathansigg/larp-launcher/releases/latest).
3. Unpack it and start `larp-launcher`.

**HDR** works on KDE Plasma with Wayland: switch it on for your main screen in the system settings and in the launcher (*Graphics & display*); the launcher then starts the game through Wayland.

Not there yet on Linux: building a larp branch (larp-more-better's can be built), the uninstaller, frame-time recording, the page file and Resizable BAR checks.

## Building from source

You need a stable Rust toolchain. There is no npm and no tauri-cli.

```
cargo build --release
cargo test
```

The binary is `target/release/larp-launcher.exe`. On Linux it is `target/release/larp-launcher`; building needs WebKitGTK 4.1 and GTK 3, playing needs larp's Linux build, umu-launcher and winetricks. After a larp update, regenerate the game settings' texts with `python tools/import-larp-locales.py <larp-source-folder>`, which writes `ui/larp-settings-i18n.js`.

To build and install in one step, run `./install.sh` on Linux (into `~/.local`, with a menu entry) or double-click `install.cmd` on Windows (into `%LOCALAPPDATA%\Programs`, with a Start menu entry). Run it again after `git pull` to update.

## Troubleshooting

- **Play is greyed out:** larp is not installed or the game folder is not set. Use **Engine**, then pick the game folder on **Start**.
- **larp.exe is missing:** a virus scanner probably quarantined it. Use **Repair larp** on **Engine** (the banner's "Go to Engine" leads there), and add the larp folder to your scanner's exclusions.
- **Install or build refused:** close larp, and make sure only one launcher window uses that larp folder.
- **Branch build fails:** check the prerequisites listed on **Engine**: git, Rust, MSVC Build Tools.
- **Game crashes:** open the crash help on **Start** for the exit code and known fixes.
- **Window stays blank:** install the [WebView2 runtime](https://developer.microsoft.com/microsoft-edge/webview2/).

Bug reports, translations and pull requests are welcome; see [CONTRIBUTING.md](CONTRIBUTING.md). The launcher was written with heavy help from an AI coding assistant (Claude) and reviewed and tested by a human; it backs up what it replaces, but keep your own backups of anything you care about.

## Code signing policy

Windows releases are not code-signed at the moment, so Windows SmartScreen may warn. Every release is built by the public [release workflow](.github/workflows/release.yml) from this repository and published with a `.sha256` checksum, which the launcher's self-update also checks.

- Committers and reviewers: [jonathansigg](https://github.com/jonathansigg) (pull requests from others are reviewed before merging)
- Approvers (each signing request): [jonathansigg](https://github.com/jonathansigg)
- Privacy: see the [privacy policy](https://larplauncher.app/privacy.html). The launcher only contacts GTA HUB's mirror of larp (git.gtahub.st, files from lucia.st; up to version 0.5.6 larp's own server git.larpcity.xyz), GitHub (launcher updates, mods, some runtime files, PresentMon), nuget.org (the Direct3D 12 runtime), PortWatch (the mod list on the Mods page), the sites of the mods you choose and, if you sign in, your own Google Drive; nothing else is sent unless you ask for it.

## License

[GPL-3.0-or-later](LICENSE).
