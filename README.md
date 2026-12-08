# larp Launcher

A small Windows desktop launcher for [larp](https://github.com/larpcity/larp), a community compatibility layer.

> **Community tool.** This is an independent community project. It is not official, and it is not affiliated with or endorsed by LarpCity.

## What it does

- **Update check.** Shows whether your larp build is behind its upstream (via `git fetch`), lists the new commits, and runs the package's own `update-from-git.ps1` when you press Update. This needs `git` on your PATH and a larp install that was built from git.
- **Play.** Starts `larp.exe` from your install. Series X / S (with a VRAM-based explanation), input mode and intro skip are one click away.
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
- An existing larp install. The launcher cannot install larp yet.

## Build from source

You need a stable Rust toolchain. There is no npm and no tauri-cli.

```
cargo build --release
```

The binary is `target/release/larp-launcher.exe`. Run the tests with `cargo test`.

The game settings' texts and defaults come from larp itself: after a larp update, regenerate `ui/larp-settings-i18n.js` with `python tools/import-larp-locales.py <larp-source-folder>`.

## Roadmap

Not built yet:

- Install sources: releases or branches, including your own fork URL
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

Der larp Launcher ist ein inoffizielles Community-Werkzeug für [larp](https://github.com/larpcity/larp) und steht in keiner Verbindung zu LarpCity. Er prüft auf Updates, startet das Spiel, übernimmt empfohlene Einstellungen mit einem Klick, prüft dein System, hilft nach Abstürzen (Prompt für einen KI-Chat, der nie automatisch gesendet wird) und enthält einen Editor für die Steuerung. Er nutzt dieselben Einstellungsdateien wie das F10-Menü im Spiel und ist auf Deutsch, Englisch, Spanisch, Französisch und brasilianischem Portugiesisch verfügbar.

Download: [Releases](https://github.com/jonathansigg/larp-launcher/releases). Voraussetzung: Windows 10/11 (x64) mit WebView2 und eine vorhandene larp-Installation (Installation über den Launcher folgt später). Selbst bauen: `cargo build --release`. Lizenz: GPL-3.0-or-later.

**KI-Hinweis:** Der Launcher wurde mit starker Unterstützung eines KI-Programmierassistenten (Claude von Anthropic) geschrieben. Ein Mensch hat entschieden, was gebaut wird, die Änderungen geprüft und an einer echten larp-Installation getestet; dazu kommen automatische Tests und KI-Code-Reviews. Fehler sind trotzdem möglich, also sichere wichtige Dateien selbst. Beiträge sind willkommen, siehe [CONTRIBUTING.md](CONTRIBUTING.md).
