# larp Launcher

A small Windows desktop launcher for [larp](https://github.com/larpcity/larp), a community compatibility layer.

> **Community tool.** This is an independent community project. It is not official, and it is not affiliated with or endorsed by LarpCity.

## What it does

- **Install source: Release or Branch.** In the Source card you pick where larp comes from.
  - **Release** downloads a finished version from GitHub (larpcity/larp or a fork with releases). You see the size, the release notes and whether the shader cache is rebuilt, and install with one click. The download is checked against the size and the checksum GitHub gives.
  - **Branch** builds a branch on this PC with git and Rust (cargo and the MSVC Build Tools), optionally with extra branches (extensions) merged in. A branch that does not merge cleanly is left out with a note. Branch mode builds and runs the code of the repos you choose, so only pick repos you trust.
  - Every install or build first backs up what it replaces. **Restore previous version** puts it back. Your settings files and the `data\`, `cache\`, `mods\` and `logs\` folders are never overwritten (a full release package only adds files that are missing there).
  - The update banner tells you when a newer release or new commits on your branch are available. A long download, clone or build can be cancelled.
- **Play.** Starts `larp.exe` from your install. Series X / S (with a VRAM-based explanation), input mode and intro skip are one click away.
- **Settings in your language.** The game's settings use larp's own translations. Each field shows its default value and has a reset button, and each card has **All to default**. Nothing is written until you save.
- **One-click recommended settings.** Looks at your GPU and VRAM and proposes settings (upscaler, frame generation, frame rate and more). You see each row, tick what you want, and nothing is applied until you confirm. It never weakens a choice you made yourself.
- **System check.** Windows 10/11 64-bit, GPU, VRAM, monitor, and whether the larp package is complete.
- **Crash help ("Fix with AI").** After a crash it shows the exit code and any known cause with its fix. It also builds a prompt for an AI chat, with your user name and PC name redacted. You copy it and open Claude, ChatGPT or Gemini yourself; nothing is ever sent automatically.
- **Controls editor.** Key mapping, mouse sensitivity and the other controls options, with a capture dialog and profiles.
- **5 languages.** German, English, Spanish, French and Brazilian Portuguese.

The launcher reads and writes the same settings files as larp's in-game **F10** menu (`settings.ini`, `menu_style.ini`, `controls.ini`). Whatever you change in one shows up in the other. It never writes them while the game is running.

## Download

Get the latest `larp-launcher-vX.Y.Z.exe` from the [Releases page](https://github.com/jonathansigg/larp-launcher/releases). A `.sha256` file sits next to each build. The exe is a single portable file.

## Requirements

- Windows 10 or 11, x64, with the WebView2 runtime (preinstalled on current Windows 11 and most up-to-date Windows 10)
- An existing larp install. The launcher updates it but does not create a new one.
- For Branch mode only: git, Rust (cargo) and the MSVC Build Tools. The Source card links to each download.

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
- Mods

## AI disclosure

This launcher was written with heavy help from an AI coding assistant (Anthropic's Claude, via Claude Code). A human chose what to build, reviewed the changes and tested them on a real larp install, and every change also went through automated tests and AI code review. Still, treat it like any community tool: bugs are possible. It backs up what it replaces and never writes settings while the game runs, but keep your own backups of anything you care about. Commits made with AI help carry a `Co-Authored-By` line.

## Contributing

Bug reports, translations and pull requests are welcome. See [CONTRIBUTING.md](CONTRIBUTING.md).

## License

[GPL-3.0-or-later](LICENSE), the same as larp.

## Deutsch

Der larp Launcher ist ein inoffizielles Community-Werkzeug für [larp](https://github.com/larpcity/larp) und steht in keiner Verbindung zu LarpCity. Unter „Quelle“ wählst du, woher larp kommt: ein fertiges Release von GitHub oder ein Branch, den der Launcher mit git und Rust auf deinem PC baut (auf Wunsch mit zusätzlichen Branches). Im Branch-Modus wird der Code der gewählten Repos gebaut und ausgeführt, wähle also nur Repos, denen du vertraust. Vor jeder Installation sichert er, was er ersetzt; „Vorherige Version wiederherstellen“ holt es zurück. Deine Einstellungsdateien und die Ordner `data`, `cache`, `mods` und `logs` werden nie überschrieben. Ein Hinweis meldet neue Releases oder neue Commits; lange Downloads und Builds lassen sich abbrechen. Außerdem startet er das Spiel, zeigt die Spieleinstellungen in deiner Sprache mit ihrem Standardwert und einem Knopf zum Zurücksetzen, übernimmt empfohlene Einstellungen mit einem Klick, prüft dein System, hilft nach Abstürzen (Prompt für einen KI-Chat, der nie automatisch gesendet wird) und enthält einen Editor für die Steuerung. Er nutzt dieselben Einstellungsdateien wie das F10-Menü im Spiel und ist auf Deutsch, Englisch, Spanisch, Französisch und brasilianischem Portugiesisch verfügbar.

Download: [Releases](https://github.com/jonathansigg/larp-launcher/releases). Voraussetzung: Windows 10/11 (x64) mit WebView2 und eine vorhandene larp-Installation; für den Branch-Modus zusätzlich git, Rust und die MSVC Build Tools. Selbst bauen: `cargo build --release`. Lizenz: GPL-3.0-or-later.

**KI-Hinweis:** Der Launcher wurde mit starker Unterstützung eines KI-Programmierassistenten (Claude von Anthropic) geschrieben. Ein Mensch hat entschieden, was gebaut wird, die Änderungen geprüft und an einer echten larp-Installation getestet; dazu kommen automatische Tests und KI-Code-Reviews. Fehler sind trotzdem möglich, also sichere wichtige Dateien selbst. Beiträge sind willkommen, siehe [CONTRIBUTING.md](CONTRIBUTING.md).
