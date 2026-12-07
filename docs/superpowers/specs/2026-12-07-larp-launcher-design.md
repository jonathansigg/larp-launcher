# larp launcher: design

Date: 2026-12-07. Status: approved in chat ("jo klingt gut").

## Why
Starting the game takes a .cmd file, updating takes another one, and the settings live in two ini files that you edit by hand. The launcher puts all three in one window, so the player can see at a glance whether larp has new commits, start the game as a Series X or S, and change settings without a text editor.

## Goals
- **Update:** on open, check whether `origin/main` of larpcity/larp has commits the local build lacks. Show how many there are and their titles. One button runs the existing `bin\update-from-git.ps1` and shows its output live. The button is locked while larp runs.
- **Start:** pick Xbox Series X or S (the choice is remembered), then press "Spielen". This runs the existing `bin\launch.ps1`, with `-SeriesS` for S. While the game runs the window shows that, and it notices when the game ends.
- **Settings:**
  - Fields for the main `options.ini` keys: resolution, HDR (with max nits and paper white), display mode, radar/HUD placement, frame rate, pipeline wait.
  - Fields for the main `settings.ini` keys: upscaler, upscaler mode, frame generation, reflex.
  - "Alle Spiel-Einstellungen …": every `settings.ini` key, built from its `; Values:` comment and grouped by section, with a search box.
  - Saving changes only the value part of each `key = value` line. Comments, order and unknown lines stay as they are.

## Non-goals
Game library, clearing the cache, diagnostics, installing larp, a community release. This is a personal tool. The larp folder path is configurable, though, so it isn't tied to one install.

## Anti-goals
- **Never break the ini files:** launch.ps1 throws on any unknown key. The launcher writes only values that launch.ps1 accepts.
- **Never write settings.ini while the game runs:** the F10 menu writes it too. Saving is locked while larp runs.
- **Never duplicate launch or build logic:** the launcher only calls the existing scripts.

## Approaches considered
1. **Tauri (Rust backend plus a plain HTML/CSS/JS UI in WebView2). Chosen.** It builds to one small .exe, WebView2 is already installed (v158), Rust is already set up, and a web UI makes a nice dark design easy.
2. **WPF/WinForms through PowerShell:** rejected because the user wants something visual and not PowerShell-like, and the result is hard to make look good.
3. **Electron:** rejected as a large download and runtime for a small window.

## Decided how
- **Code:** `C:\Users\Jonat\source\larp-launcher`, a Cargo project built with plain `cargo build --release`. The tauri crate plus tauri-build, no Node bundler. The UI lives in static files under `ui/`.
- **larp folder:**
  - Default: `%LOCALAPPDATA%\CNF-Larp-v1.2.3`, resolved through the real path under `Packages\Claude_pzs8sxrjxfjjc\LocalCache\Local` if that exists, otherwise the plain path.
  - Stored with the last Series choice in a `launcher.json` next to the exe.
- **Build source for the update check:**
  - Read from the update script's `$src = '...'` line, so there is one source of truth.
  - The check runs `git fetch` there, then `git log HEAD..origin/main`.
- **Running state:** poll for a `larp.exe` process every 2 s.
- **Scripts:** run through `powershell -NoProfile -ExecutionPolicy Bypass -File` with no console window. Update output is streamed to the UI line by line. Game output keeps going to `logs\play.log` as before.

## Left to the builder
Exact layout and colours (dark, compact, about 900x700), German UI text, error display, and the window icon.
