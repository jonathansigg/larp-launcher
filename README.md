<img src="icons/icon.png" alt="" width="96" align="right">

# larp Launcher

A small Windows desktop launcher for [larp](https://github.com/larpcity/larp), a community compatibility layer.

> **Community tool.** This is an independent community project. It is not official, and it is not affiliated with or endorsed by LarpCity.

## Screenshots

![Start page: console, input mode and Play](docs/images/start.png)

![Source page: larp folder, Release or Branch, extensions and prerequisites](docs/images/source.png)

![Controls page: key mapping for mouse and keyboard](docs/images/controls.png)

## What it does

- **First install.** No larp yet? Start the launcher, pick a version and click **Install larp**. It downloads the full package into a new folder (`%LOCALAPPDATA%\Larp` unless you choose another empty one), finds your game folder for you and is ready to play. If a virus scanner removed `bin\larp.exe` from an existing larp folder, the launcher says so and offers **Repair larp** (the full package into that folder; settings, mods and the game folder stay).

- **Install source: Release or Branch.** In the Source card you pick where larp comes from.
  - **Release** downloads a finished version from GitHub (larpcity/larp or a fork with releases). You see the size, the release notes and whether the shader cache is rebuilt, and install with one click. The download is checked against the size and the checksum GitHub gives.
  - **Branch** builds a branch on this PC with git and Rust (cargo and the MSVC Build Tools), optionally with extra branches (extensions) merged in. A branch that does not merge cleanly is left out with a note. Branch mode builds and runs the code of the repos you choose, so only pick repos you trust.
  - Every install or build first backs up what it replaces. **Restore previous version** puts it back. Your settings files and the `data\`, `cache\`, `mods\`, `mfg\` and `logs\` folders are never overwritten (a full release package only adds files that are missing there).
  - The update banner tells you when a newer release or new commits on your branch are available. A long download, clone or build can be cancelled.
- **Mods.** Two mods can be installed with one click, if you want them: [WorldSmith Trainer VI](https://github.com/worldsmithh/WorldSmithTrainerVI) (GPL-3.0) and [MFG Unlocker](https://github.com/dashdogy/MFG-Unlocker) (MIT, NVIDIA only, experimental under larp). The launcher downloads the release file from GitHub, checks it against GitHub's sha256 (and the release's `SHA256SUMS.txt` when there is one), and writes one DLL: `mods\worldsmith.dll`, or MFG Unlocker's DLL as `mfg\winmm.dll`, where larp loads it while its MFG Unlocker option is on (the first install turns on F10 → Start → MFG Unlocker in `menu_style.ini`; updates leave the option as you set it). On RTX 40/50 larp already has that unlocker built in and the external DLL replaces it, so the external DLL is mainly for RTX 20/30 and the card asks before installing it there. It never runs a mod's scripts or programs and never deletes a file it did not write: **Delete** removes only its own files, while they are unchanged. A file under the mod's name that it did not write, or one of its files that was changed since, is replaced only after you confirm (**Replace …** / **Reinstall**), and the old file is kept next to it as `.bak`. You can update, step back to an older version, or open each mod's GitHub page. Mods are their authors' responsibility: check each one yourself. **Start without mods** on the start card skips `mods\` for one start; it does not turn MFG Unlocker off (the F10 option does).
- **Play.** Starts `larp.exe` from your install. Series X / S (with a VRAM-based explanation), input mode and intro skip are one click away.
- **Settings in your language.** The game's settings use larp's own translations. Each field shows its default value and has a reset button, and each card has **All to default**. Nothing is written until you save.
- **One-click recommended settings.** Looks at your GPU and VRAM and proposes settings (upscaler, frame generation, frame rate and more). You see each row, tick what you want, and nothing is applied until you confirm. It never weakens a choice you made yourself.
- **System check.** Windows 10/11 64-bit, GPU, VRAM, monitor, and whether the larp package is complete.
- **Crash help ("Fix with AI").** After a crash it shows the exit code and any known cause with its fix. It also builds a prompt for an AI chat, with your user name and PC name redacted. You copy it and open Claude, ChatGPT or Gemini yourself; nothing is ever sent automatically.
- **Controls editor.** Key mapping, mouse sensitivity and the other controls options, with a capture dialog and profiles.
- **Uninstall.** System → **Uninstall larp …** lists what larp and the launcher put on this PC (the larp folder, larp's data folder `%LOCALAPPDATA%\larp`, the launcher's build, settings and browser-data folders, its shortcut and the launcher itself), each with its size. What you tick is deleted permanently. Your saves are moved to `Documents\larp Spielstände\<date>` first unless you untick **Keep saves**. The game folder, and anything that is not recognised as larp's or the launcher's own, is never touched. In a larp folder outside `%LOCALAPPDATA%\larp` only larp's own files go; your other files, and the folder with them, stay and are listed at the end.
- **5 languages.** German, English, Spanish, French and Brazilian Portuguese.

The launcher reads and writes the same settings files as larp's in-game **F10** menu (`settings.ini`, `menu_style.ini`, `controls.ini`). Whatever you change in one shows up in the other. It never writes them while the game is running.

## Download

Get the latest `larp-launcher-vX.Y.Z.exe` from the [Releases page](https://github.com/jonathansigg/larp-launcher/releases). A `.sha256` file sits next to each build. The exe is a single portable file.

## Requirements

- Windows 10 or 11, x64, with the WebView2 runtime (preinstalled on current Windows 11 and most up-to-date Windows 10)
- The game installed on this PC (the folder with `game_scarlett_master.exe`). larp itself is not needed: the launcher installs it.
- For Branch mode only: git, Rust (cargo) and the MSVC Build Tools. The Source card links to each download.

## First start

1. Download `larp-launcher-vX.Y.Z.exe` from the [Releases page](https://github.com/jonathansigg/larp-launcher/releases) and start it.
2. The banner says that larp is not installed yet. In the **Source** card, check the larp folder (the default is `%LOCALAPPDATA%\Larp`; **Choose folder …** picks another one, which must be new or empty).
3. Pick a version (the newest one is preselected) and click **Install larp**. The full package is downloaded, checked and unpacked.
4. Pick the game folder: the launcher looks for `game_scarlett_master.exe` in the usual places and offers what it finds. Click **Apply**, or **Choose folder …** if it found nothing.
5. Click **Play**. The first start compiles the shaders and can take 10–60 minutes; later starts are quick.

Branch mode becomes available once a release is installed.

## Build from source

You need a stable Rust toolchain. There is no npm and no tauri-cli.

```
cargo build --release
```

The binary is `target/release/larp-launcher.exe`. Run the tests with `cargo test`.

The game settings' texts and defaults come from larp itself: after a larp update, regenerate `ui/larp-settings-i18n.js` with `python tools/import-larp-locales.py <larp-source-folder>`.

## Roadmap

Not built yet:

- Multiple installs
- Export and import of settings

## AI disclosure

This launcher was written with heavy help from an AI coding assistant (Anthropic's Claude, via Claude Code). A human chose what to build, reviewed the changes and tested them on a real larp install, and every change also went through automated tests and AI code review. Still, treat it like any community tool: bugs are possible. It backs up what it replaces and never writes settings while the game runs, but keep your own backups of anything you care about. Commits made with AI help carry a `Co-Authored-By` line.

## Contributing

Bug reports, translations and pull requests are welcome. See [CONTRIBUTING.md](CONTRIBUTING.md).

## License

[GPL-3.0-or-later](LICENSE), the same as larp.

## Deutsch

Der larp Launcher ist ein inoffizielles Community-Werkzeug für [larp](https://github.com/larpcity/larp) und steht in keiner Verbindung zu LarpCity. Unter „Quelle“ wählst du, woher larp kommt: ein fertiges Release von GitHub oder ein Branch, den der Launcher mit git und Rust auf deinem PC baut (auf Wunsch mit zusätzlichen Branches). Im Branch-Modus wird der Code der gewählten Repos gebaut und ausgeführt, wähle also nur Repos, denen du vertraust. Vor jeder Installation sichert er, was er ersetzt; „Vorherige Version wiederherstellen“ holt es zurück. Deine Einstellungsdateien und die Ordner `data`, `cache`, `mods`, `mfg` und `logs` werden nie überschrieben. Ein Hinweis meldet neue Releases oder neue Commits; lange Downloads und Builds lassen sich abbrechen. Unter „Mods“ lassen sich auf Wunsch zwei Mods mit einem Klick installieren, aktualisieren oder löschen: WorldSmith Trainer VI und MFG Unlocker (nur NVIDIA, unter larp experimentell). Der Launcher lädt die Datei von GitHub, prüft sie per sha256 und schreibt nur eine DLL: `mods\worldsmith.dll` oder `mfg\winmm.dll` (MFG Unlocker; die erste Installation schaltet F10 → Start → MFG Unlocker ein, Updates lassen die Option, wie du sie gesetzt hast; auf RTX 40/50 hat larp diesen Unlocker schon eingebaut, die DLL ersetzt ihn dann, daher fragt der Launcher dort vorher). Er führt nie Skripte eines Mods aus und löscht nur eigene, unveränderte Dateien. Eine Datei, die er nicht geschrieben hat oder die seither geändert wurde, ersetzt er nur nach Rückfrage und behält die alte als `.bak`. Mods sind Sache ihrer Autoren, prüfe sie selbst. „Ohne Mods starten“ lässt `mods\` für einen Start weg, MFG Unlocker aber nicht (dafür gilt die F10-Option). Außerdem startet er das Spiel, zeigt die Spieleinstellungen in deiner Sprache mit ihrem Standardwert und einem Knopf zum Zurücksetzen, übernimmt empfohlene Einstellungen mit einem Klick, prüft dein System, hilft nach Abstürzen (Prompt für einen KI-Chat, der nie automatisch gesendet wird) und enthält einen Editor für die Steuerung. Unter System → „larp deinstallieren …“ entfernt er larp und sich selbst wieder; deine Spielstände verschiebt er vorher nach `Dokumente\larp Spielstände`, der Spielordner und eigene Dateien im larp-Ordner bleiben unangetastet. Er nutzt dieselben Einstellungsdateien wie das F10-Menü im Spiel und ist auf Deutsch, Englisch, Spanisch, Französisch und brasilianischem Portugiesisch verfügbar.

Screenshots: siehe [oben](#screenshots).

Download: [Releases](https://github.com/jonathansigg/larp-launcher/releases). Voraussetzung: Windows 10/11 (x64) mit WebView2 und das installierte Spiel; larp selbst installiert der Launcher beim ersten Start (Version wählen, „larp installieren“, Spielordner übernehmen, spielen – der erste Start kompiliert die Shader und kann 10–60 Minuten dauern). Für den Branch-Modus zusätzlich git, Rust und die MSVC Build Tools. Selbst bauen: `cargo build --release`. Lizenz: GPL-3.0-or-later.

**KI-Hinweis:** Der Launcher wurde mit starker Unterstützung eines KI-Programmierassistenten (Claude von Anthropic) geschrieben. Ein Mensch hat entschieden, was gebaut wird, die Änderungen geprüft und an einer echten larp-Installation getestet; dazu kommen automatische Tests und KI-Code-Reviews. Fehler sind trotzdem möglich, also sichere wichtige Dateien selbst. Beiträge sind willkommen, siehe [CONTRIBUTING.md](CONTRIBUTING.md).
