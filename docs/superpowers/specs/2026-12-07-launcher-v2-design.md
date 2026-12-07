# larp Launcher v2: a launcher for the community

Date: 2026-12-07. Status: draft, awaiting approval.
Builds on: `2026-12-07-larp-launcher-design.md` (v1, personal launcher, built on branch `feat/launcher`).

## Why
v1 is a personal tool. It calls the user's modified `launch.ps1` and his own update script with hard-coded paths. The user wants other larp players to download the launcher and use it from scratch:
- install larp
- choose between safe releases and experimental branches, including their own fork
- pick Series X or S with an explanation
- see the minimum requirements
- set controller, key mapping and display options
- press Play

## Goals (whole project, delivered in three packages)
1. **Play package (this document, detailed):**
   - the launcher starts larp itself when the user presses Play
   - input mode
   - PC key mapping
   - Series X/S explanation with a VRAM recommendation
   - minimum requirements check
2. **Install package (outline, designed after package 1):**
   - several installations
   - install or switch releases from GitHub
   - game folder picker
   - copy saves and settings from another installation
   - repo URL per installation, default `https://github.com/larpcity/larp`
3. **Branch package (outline):**
   - build a branch of the repo (or a fork) from source on top of a release base
   - detect missing tools (git, Rust, VS Build Tools) and explain them

## Non-goals
Game library, mod management, editing larp's own scripts, a cloud service or account, auto-updating the launcher itself (later, maybe).

## Anti-goals
- **Never break a stock larp package.** A user can still start a package with its own `series-x.cmd`. So the launcher must not write keys into `options.ini` that the stock `launch.ps1` rejects.
- **Never write `settings.ini` or `controls.ini` while larp runs.** The F10 menu writes them live.
- **Never require admin rights** for normal use.
- **Never touch files outside the chosen installation and game folders.**

## Approaches considered (who starts the game)
- **A) The launcher starts `larp.exe` itself.** Chosen by the user. It sets the `LARP_*` environment and arguments that the package scripts set today, plus the options the launcher offers. Resolution, HDR, input mode and the rest then work on every package. Cost: when larp changes its start scripts, the launcher has to follow.
- **B) Call the package's `launch.ps1`.** Rejected. The stock script knows only `frame_rate` and `stream_budget`, throws on any other `options.ini` key, and clears every `LARP_*` variable passed in. So the launcher's options would work for nobody except this one user.

## Package 1: Play, as decided

### Start sequence (replaces calling `launch.ps1`)
The launcher runs `<install>\bin\larp.exe` directly. There is no console window, and the working directory is the installation root.

Arguments, taken from the stock `launch.ps1`:
```
run "<game_dir>\game_scarlett_master.exe" --execute [--console series-s] [--stream-budget N] -- [-skipToIIS]
```
- `-skipToIIS` is passed unless the user turns the intro on (new checkbox "Intro zeigen", default off, the same as today).
- stdout and stderr are appended to `<install>\logs\play.log`, which is written fresh each launch.
- The last 20 stderr lines feed the existing `play-failed` event when the exit code is not 0.

Environment:
1. Start from the launcher's own environment with every `LARP_*` variable removed.
2. Always set:
   - `LARP_CACHE_DIR=<install>\cache`
   - `LARP_DATA_DIR=<install>\data`
   - `LARP_DLSS_PATH=<install>\bin\dlss`
   - `LARP_FSR_PATH=<install>\bin\fsr`
   - `LARP_SHADER_REPLACE=<install>\bin\shader-replace`
   - `LARP_CONTROLS_INI=<install>\controls.ini`
   - `LARP_FRAME_RATE=<frame_rate>`
   - `LARP_TRAINER=1`
   - `LARP_PRELOAD_THREADS=high`
3. Launcher options (stored by the launcher, see below), each set only when it is not "default":
   - `LARP_RESOLUTION`
   - `LARP_DISPLAY_MODE`
   - `LARP_HUD_PLACEMENT`
   - `LARP_PIPELINE_WAIT_MS`
   - `LARP_HDR=1`, with `LARP_HDR_MAX_NITS` and `LARP_HDR_PAPER_WHITE`
4. Input mode (new):

   | Mode | Variables |
   |---|---|
   | Automatisch (default) | `LARP_CONTROLS=auto`, `LARP_PROMPTS=auto`, `LARP_DS_TRIGGERS=1` |
   | Xbox-Controller | `LARP_CONTROLS=pad`, `LARP_PROMPTS=xbox` |
   | PlayStation-Controller | `LARP_CONTROLS=pad`, `LARP_PROMPTS=playstation`, `LARP_DS_TRIGGERS=1` |
   | Maus & Tastatur | `LARP_CONTROLS=mnk`, `LARP_PROMPTS=keys`, `LARP_MOUSE_CAMERA=direct` |

   `LARP_KEYBOARD_DRIVING` and `LARP_VEHICLE_AUTO_CENTER` are not set as env variables. They come from `controls.ini`, so the key mapping editor stays in charge of them.

- Before starting, check that `game-dir.txt` names a folder containing `game_scarlett_master.exe`. If not, show a clear message and point to the game folder field.

### Where options live
- `options.ini` keeps only the keys the stock script knows, `frame_rate` and `stream_budget`, so the package's own `.cmd` files keep working.
- The launcher's extra options go to `<install>\launcher-options.ini`, using the same `key = value` format and the same ini module:
  - resolution
  - display_mode
  - hud_placement
  - pipeline_wait
  - hdr, hdr_max_nits, hdr_paper_white
  - input_mode
  - intro
- **Migration:** if `options.ini` already contains launcher keys (this user's install), the launcher moves them into `launcher-options.ini` once and removes them from `options.ini`. It shows a short note, and `options.ini` is backed up to `options.ini.bak` first.

### Series X / S explanation and VRAM
- Detect the main GPU's name and dedicated VRAM through DXGI (`IDXGIAdapter1::GetDesc1`, the adapter with the most dedicated memory, skipping software adapters).
- Recommendation, from larp's `docs/setup-and-quickstart.md`:
  - ≥ 16 GB VRAM: Series X
  - 12 GB: Series S, or X with `stream_budget = 3000`
  - 8–10 GB: Series S
  - 6 GB: Series S, marked as tight
- The X/S toggle shows a "Empfohlen" badge on the recommended choice, plus an info line or popover:
  - **Series X:** higher-resolution textures and more VRAM. For 16 GB and more.
  - **Series S:** the lean profile. For 6–12 GB.
- Choosing X on a card with less than 12 GB shows a soft warning, never a block.

### Minimum requirements check
- **Shown:** a small panel "Systemcheck" with a green, yellow or red mark per row:
  - Windows 10/11 64-bit
  - GPU vendor (NVIDIA is the main path; AMD shows "Test-Version, siehe Releases")
  - VRAM: red below 6 GB, yellow below 8 GB
  - game folder found
  - larp package complete: `bin\larp.exe`, `bin\shader-replace`, `bin\dlss`, `bin\fsr`
- **A first-start note** says shader compilation takes a long time the first time.
- **Nothing is blocked:** a red row only warns.

### PC key mapping (`controls.ini`)
- A "Steuerung" tab or section, available when the input mode is Automatisch or Maus & Tastatur. It is hidden for pure controller modes.
- **File:**
  - The editor works on `<install>\controls.ini`. If the file is missing, it is created from the profile's defaults on the first save.
  - Writes go through the same line-preserving ini writer as `settings.ini`.
  - Editing is locked while larp runs.
- **Fields:**
  - profile (modern / classic / custom)
  - sensitivity (0.1–5.0)
  - invert_y
  - wheel_invert
  - vehicle_auto_center
  - keyboard_driving
  - all action bindings, grouped as in `controls.example.ini`: movement, actions, vehicle, camera, menus, and so on
- **Capture:**
  - Click a binding, then press a key or mouse button (Mouse1–5), or Esc to cancel.
  - Show a conflict warning when a key is already bound.
  - The key names must be the exact names larp accepts. The builder takes the list from larp's source, `crates/…` (controls parser), not from guesses.
- **Profiles:**
  - Changing the profile to modern or classic resets every binding to that profile's defaults, the same as the F10 behaviour. The defaults come from larp's source.
  - Changing any binding sets `profile = custom`.

### Language picker (user request)
- **Placement:** the language picker moves from the footer to the top right of the header.
- **Button:** a compact button showing the current language's flag and its short code (for example "🇩🇪 DE").
- **Menu:** a click opens a list of all 5 languages, each with flag and native name.
- **Flags:**
  - Use small inline SVGs bundled in `ui/`. Windows does not draw emoji flags; it shows letters instead.
  - de → Germany, en → United Kingdom, es → Spain, fr → France, pt-BR → Brazil.
- **Behaviour:** the same as now (instant relabel, kept in `launcher.json`).

### Unchanged from v1
- The update banner and the update flow stay as they are for now (package 3 replaces them).
- The settings.ini editor stays as it is.
- The i18n system, five languages: every new text needs all 5 languages.
- The running-state lock stays as it is.

## Package 2 (outline, designed later)
- **Installations list:** name, folder, source (release tag or branch), repo URL (default `https://github.com/larpcity/larp`), shared game folder.
- **"Neue Installation":**
  - pick a folder
  - pick a release (from the GitHub Releases API: stable, plus pre-releases marked "Test")
  - download the `…-windows-FULL.zip` with progress
  - extract safely
  - write `game-dir.txt`
  - optionally copy `data\` (saves and settings), `controls.ini` and `options.ini` from another installation
- **Switching release** inside an installation uses the UPDATE zip when one exists for that step, otherwise the FULL zip, and keeps `cache\` only if the release notes mark cache impact NONE (otherwise asks).
- **Cache size per installation** is shown, with a "Cache leeren" option.
- **Forks without releases** use the release base from `larpcity/larp`.

## Package 3 (outline)
- **Branch install:**
  - a release base first
  - then `git clone` or `fetch` of the chosen repo and branch into `<install>\.source`
  - `cargo build --release -p larp`
  - copy `larp.exe` and `target\shader-replace` over the base (the logic of today's `update-from-git.ps1`, generalised)
- **Tool detection:**
  - git, cargo or rustup, and MSVC Build Tools; a missing tool greys out "Branch" with install hints
  - the toolchain pinned by `rust-toolchain.toml` is honoured
- **The update banner** compares the installation's built commit with the remote branch head.

## Constraints
- **Build and stack:** plain `cargo build --release`. Tauri 2, no npm. A dialog plugin (`tauri-plugin-dialog`) is allowed for folder pickers in package 2. A `windows` crate is allowed for DXGI.
- **Translations:** every text in all 5 languages (de, en, es, fr, pt-BR).
- **Tests:** keep the existing tests green. New logic gets unit tests. Start-environment building is a pure function, tested per input mode and option.

## Left to the builder
- The layout of the new sections (tabs or collapsible cards) and the badge and popover visuals.
- How to render the key capture overlay.
- The exact DXGI code.
- The wording of the new texts.
