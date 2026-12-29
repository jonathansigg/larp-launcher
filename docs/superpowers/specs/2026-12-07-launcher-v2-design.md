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
Game library, a mod download catalog, editing larp's own scripts, a cloud service or account, auto-updating the launcher itself (later, maybe).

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

**One source of truth (decided with the user): the launcher and larp's F10 menu share the same files.**
Whatever is changed in F10 shows up in the launcher, and the other way round. The launcher writes each option into the file larp itself reads, and it passes environment variables only for paths and for options that larp has no file for. That way no F10 row gets locked by the launcher.

| Option | Stored in (larp's own store) | How larp reads it |
|---|---|---|
| Series X / S | `data\7952987A\menu_style.ini` `console` | `larp run` reads it when `--console` is absent |
| input mode: `controls`, `prompts`, `ds_triggers` | `menu_style.ini` | F10 start options (`extra.rs` `Store::Menu`) |
| display_mode, stream_budget | `menu_style.ini` | same |
| resolution, hud_placement, frame_rate, upscaler, … | `data\7952987A\settings.ini` | settings file |
| sensitivity, invert_y, wheel_invert, vehicle_auto_center, keyboard_driving, bindings | `controls.ini` | `Store::Controls` |
| hdr, hdr_max_nits, hdr_paper_white, pipeline_wait, intro | `<install>\launcher-options.ini` (larp has no file for these) | env at start |

The builder verifies each key and value against larp main's `extra.rs` and `settings.rs`, writes with the line-preserving ini writer, creates `menu_style.ini` if it is missing (`key = value` lines), and never writes while larp runs.

Arguments:
```
run "<game_dir>\game_scarlett_master.exe" --execute -- [-skipToIIS]
```
- No `--console` or `--stream-budget` arguments: larp reads both from `menu_style.ini`.
- `-skipToIIS` is passed unless "Intro zeigen" is on (default off).
- stdout and stderr go to `<install>\logs\play.log`, which is written fresh each launch. The last 20 stderr lines feed `play-failed` when the exit code is not 0.
- Before starting, check that `game-dir.txt` names a folder that contains `game_scarlett_master.exe`. If not, show a clear message that points to the game folder field.

Environment:
1. Start from the launcher's own environment with every `LARP_*` variable removed.
2. Always set the paths (the same as stock): `LARP_CACHE_DIR`, `LARP_DATA_DIR`, `LARP_DLSS_PATH`, `LARP_FSR_PATH`. Also set `LARP_TRAINER=1`, as stock does.
   - `LARP_FRAME_RATE` is not set, because frame_rate lives in `settings.ini`.
   - `LARP_PRELOAD_THREADS` is not set, so larp's RAM-based default stays.
   - `LARP_PROMPTS` and `LARP_DS_TRIGGERS` are not set either. They come from `menu_style.ini`, so the F10 rows stay free.
3. From `launcher-options.ini`:
   - hdr on: `LARP_HDR=1`, plus `LARP_HDR_MAX_NITS` and `LARP_HDR_PAPER_WHITE` when they are not default
   - pipeline_wait: `LARP_PIPELINE_WAIT_MS` when it is not off

**Input mode UI → menu_style.ini:**

| Mode | Values written |
|---|---|
| Automatisch (default) | `controls = auto`, `prompts = auto` |
| Xbox-Controller | `controls = pad`, `prompts = xbox` |
| PlayStation-Controller | `controls = pad`, `prompts = playstation`, `ds_triggers` on |
| Maus & Tastatur | `controls = mnk`, `prompts = keys` |

The exact value words come from `extra.rs`.

**Migration for this user's install:**
- `options.ini` contains resolution, display_mode, hud_placement, hdr*, pipeline_wait and frame_rate/stream_budget. Their values are moved once into the stores above.
- `options.ini` is first backed up to `options.ini.bak`, then reduced to its stock keys (`frame_rate`, `stream_budget`), so the stock `launch.ps1` still runs it.
- A short note in the UI says this happened.

**Stock `.cmd` files:** they still work. They pick up console, input, display and resolution from the same larp files. Only HDR and pipeline wait are launcher-only.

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

### "Empfohlene Einstellungen" button (user request)
The button analyses the PC, shows a preview of the proposed changes (old → new per setting), and applies them only after the user confirms. Nothing is written while larp runs.

Inputs:
- GPU vendor, model and dedicated VRAM (DXGI)
- system RAM
- logical CPU cores
- primary monitor: native resolution, refresh rate, and whether Windows HDR is on (DXGI output / `IDXGIOutput6::GetDesc1` colour space)

Rules: a pure function `recommend(hw) -> Vec<(file, key, value)>`, unit-tested. The values follow larp's own VRAM table in `docs/setup-and-quickstart.md`.

| VRAM | Series | stream_budget | upscaler_mode | frame_generation | texture_detail |
|---|---|---|---|---|---|
| ≥ 16 GB | X | default | quality | 2x | default |
| 12 GB | S | default | quality | 2x | default |
| 8–10 GB | S | 2500 | balanced | 2x | default |
| < 8 GB | S | 1500 | performance | 2x | 2 levels down |

On top of the table:
- **Upscaler and frame generation by vendor:**
  - NVIDIA RTX: upscaler `dlss`, reflex `on`. RTX 40/50 also get frame generator `dlss`. Older RTX gets frame generator `fsr`.
  - AMD: upscaler `fsr`, frame generator `fsr`.
  - Other or unknown vendor: leave both untouched.
- **Resolution:** the monitor's native resolution if larp supports it (5120x1440, 3440x1440, 3840x2160, 2560x1440, 1920x1080), otherwise default. Display mode `borderless`. HUD `centered` for wider than 16:9.
- **HDR:** on if Windows HDR is active on that monitor, otherwise off.
- **Pipelines:** `keep_graphics_pipelines = on` only with 64 GB RAM or more, otherwise default.
- **Frame rate:** 60.

All other settings are left as they are. The builder must check each `settings.ini` value it writes against the real `Values:` list, so the code can never write an invalid value.

### Crash help: "Mit KI beheben" (user request)
When larp exits with a code other than 0, the existing failure toast becomes a crash panel:
- **Known cause first:**
  - Match the exit code and the `crashes.log` offset against larp's troubleshooting table (`docs/troubleshooting-and-crashes.md` and the README self-diagnosis table): `-1073740791` WaterTarget/VRAM, `-2147483645` with `+0x3e42541`, `-2005270523`, `-1073741819` on AMD, and so on.
  - On a match, show the documented fix in plain words.
  - The table is bundled data, a JSON file in `ui/` or `src/`, so it can grow.
- **"Mit KI beheben" button:**
  - Builds one ready-to-paste prompt and copies it to the clipboard. Nothing is sent anywhere automatically.
  - The prompt contains:
    - a short instruction: "I play the game through the larp compatibility layer on PC, it crashed, help me find the cause and a fix step by step"
    - larp build and version, Series X/S, input mode
    - GPU, driver, VRAM, RAM and Windows version
    - the non-default launcher options and `settings.ini` values
    - the exit code
    - the last 150 lines of `logs\play.log`
    - the newest entry of `crashes.log` if present
    - the matched known cause if any
  - A second button "Öffnen in …" opens the chosen chat site in the browser (ChatGPT, Claude, Gemini; a setting, default Claude). The user pastes there. URLs are not used to carry the prompt because of length limits.
- **Privacy:**
  - Before copying, replace the Windows user name in paths with `<user>`, and the computer name with `<pc>`.
  - Show the prompt in a read-only box first, so the user sees exactly what they share.
- **Repeat access:** a "Letzter Absturz" link keeps the panel available after it is dismissed, until the next successful start.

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

## Decisions from the builder check (my calls; the user said "mach so, dass es am besten ist")
- **VRAM tiers:** use DXGI dedicated memory in GiB, rounded to the nearest whole number.
  - ≥ 15: X tier
  - 11–14: 12 GB tier
  - 7–10: 8–10 GB tier
  - < 7: low tier
  - The X/S badge and `recommend()` share this function.
- **Recommendations when the vendor is unknown:** leave upscaler, frame generator and frame_generation untouched, because frame generation needs DLSS or FSR.
- **Recommendations before the first start:** `settings.ini` does not exist until larp's first start. The button then applies only the values that go to the other stores and notes that game settings follow after the first start. The launcher never creates `settings.ini` itself.
- **Recommendation targets:**
  - The series goes to `menu_style.ini` `console`, and stream_budget to `menu_style.ini`.
  - Resolution, hud_placement and frame_rate go to `settings.ini`.
  - display_mode goes to `menu_style.ini`, and hdr to `launcher-options.ini`.
  - `recommend()` returns (store, key, value), with store being one of Settings, Menu, Controls or Launcher.
- **Controls editor:**
  - Capturing a key replaces the action's whole binding list. An "Entfernen" button writes `none`.
  - Choosing Modern removes the binding keys, the same as F10 does. Classic writes the classic preset.
  - Action list, order, defaults, classic preset and accepted key names are a hard-coded table copied from larp main (`crates/larp-hle/src/modules/gameinput/mouse.rs`, pinned to the commit in a comment). Groups follow the comment headings of `controls.example.ini`.
  - Capture turns LShift and RShift into Shift, and the same for Ctrl and Alt, as F10 does.
  - vehicle_auto_center is a 3-way select (an / auto / aus). Sensitivity ranges 0.05–10.
- **Env:** `LARP_SHADER_REPLACE`, `LARP_CONTROLS_INI` and `LARP_PRELOAD_THREADS` are not set; larp's own defaults apply.
- **Launcher state:** moves from beside the exe to `%APPDATA%\larp-launcher\launcher.json`, so the exe can sit in Program Files without admin rights. An existing `launcher.json` beside the exe is migrated once.
- **Folder check:** a larp folder is valid when it has `bin\larp.exe` (no longer `bin\launch.ps1`).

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
- **Export and import (backups), user request:**
  - "Exportieren" writes one `.zip` chosen with a save dialog. It contains a small `manifest.json` (launcher version, date, larp build, which parts are included) and the parts the user ticks:
    - settings: `options.ini`, `launcher-options.ini`, `data\7952987A\settings.ini`, `controls.ini`
    - saves: `data\7952987A\saves\`, `data\7952987A\storage\`
  - "Importieren" reads such a zip, shows what it contains and lets the user pick the parts.
    - Before overwriting, it automatically writes a backup zip of the current state to `<install>\backups\`.
    - It refuses while larp runs.
    - Paths in the zip are checked: no `..`, no absolute paths, only the known files and folders.
  - This uses the same copy logic as "copy from another installation", which is why it lives in package 2.
- **Mods (user request):** larp loads `.dll` and `.asi` files from `<install>\mods\` at start (docs/controls-and-input.md §4; `LARP_NO_MODS=1` skips them).
  - A "Mods" section lists every `.dll`/`.asi` in `mods\` with an on/off switch. Switching off moves the file to `mods\disabled\`; the builder verifies that larp does not load subfolders.
  - "Mod hinzufügen" takes a `.dll`, `.asi` or `.zip` via a file dialog or drag and drop. A zip is extracted safely (no `..`, no absolute paths) and only its `.dll`/`.asi` and their config folders are kept.
  - "Entfernen" moves the file to the recycle bin.
  - "Ohne Mods starten" is a one-time start switch that sets `LARP_NO_MODS=1`.
  - A mod's own settings folder, such as `mods\worldsmith\`, stays with it.
  - **Safety:** mods are native code. When adding one, the launcher shows a one-line warning ("Nur Mods aus vertrauenswürdigen Quellen") and the file's name, size and SHA-256. There is no built-in download catalog.
  - Locked while larp runs.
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

## Package 1 carry-over (from the build ledger, 2026-12-07)

Deferred minor findings, to triage in package 2:

- Task 1: minor (deferred): partial writes on IO error (no tmp+rename)
- Task 1: minor (deferred): MIGRATED mixes folders across set_larp_dir
- Task 1: minor (deferred): remove_keys may take a header comment directly above a key
- Task 1: minor (deferred): larp_running() returns false on tasklist error — write paths should treat as running
- Task 2: minor (deferred): game-dir.txt UTF-16 not handled; no tests for env removal case / missing larp.exe
- Task 3+4: minor (deferred): duplicate-key lookup first vs last inconsistency; .gitattributes for fixtures
- Task 3+4: minor (deferred): GTX cards get no upscaler (no DLSS) — could get fsr
- Task 5+6: minor (deferred): GPU driver version missing in prompt; offset scan whole entry; older crash entries ignored; cross-layer conflicts; alias precedence; redaction over-match for short names / escaped paths
- Task 5+6: minor (deferred): prepare() on older Classic example may add PRESET_ADDITIONS on first save; raw newline literals
- Task 7: minor (deferred): migration error forced to English (stores.rs:299); lang button aria-label hides current language, console-pop dialog unnamed, no typeahead; hidden save bar stays in tab order; syscheck stuck "Wird geprüft" if hardware_info fails; crash clean-exit detection timing-based (2.5 s)
- Task 7: minor (deferred): keep_graphics_pipelines drawer label raw (reuse rec.keep_graphics_pipelines); pick during drawer save dropped silently; arrow onto disabled button leaves no tabbable segment; no test for set_values creating [layer]; no JS test harness (UI checked only in mock)
- Task 8: minor (deferred): keyboard-only cannot bind Esc; profile dialog focus trap escapable via click; pending ctl edits invisible after switch to pad mode; conflict role=status re-announced
- Task 8: minor (deferred): mouse held >5 s before release leaks contextmenu; option revert during in-flight save lost
- Final fix wave: complete (133cb18..cea2ef4, 6 addressed, re-review clean). Deferred: fg with other generator still shows 2x row; weakens_switch Launcher-only; rec_stale all-or-nothing; empty resolution value.

Rulings made during package 1:

- Ruling: T1 exposes `pub struct LauncherOptions{hdr,hdr_max_nits,hdr_paper_white,pipeline_wait,intro}` + `load_launcher_options(install)` — T2 consumes it — cost: none.
- Ruling: proceed without pausing for plan review — user said "leg los" / "mach so, dass es am besten ist" and earlier chose subagent-driven — cost if wrong: user reworks plan later.
- Ruling: T2 keeps play(series) param accepted but ignored until T7 — avoids breaking UI between tasks — cost: trivial.
- Ruling: Important #2 — no build is copied to the user's real install until package 1 is complete (dev runs use LARP_LAUNCHER_DIR) — sequencing, no code change — cost if wrong: none while rule holds.
- Ruling: keep_graphics_pipelines — look up in "" or "layer", write where found; if absent, append under [layer] (larp reads any section, last wins) — overrides earlier "top section" decision — cost if wrong: one extra line.
- Ruling: hud_placement missing from file → may be appended under [picture] (key exists since v1.2.3 eb85fe3) — so the HUD rule works on older files — cost if wrong: unknown key logged+ignored by larp.
- Ruling: RAM via GetPhysicallyInstalledSystemMemory (fallback GlobalMemoryStatusEx) — exact for 64 GB machines — cost: none.
- Ruling: spec "pipelines otherwise default" vs brief "only emit when ≥64": keep brief (never turn a user's explicit on off) — cost: low-RAM users keep their own choice.
- Ruling: new controls.ini = install's controls.example.ini copied verbatim (each release's example matches that release's no-file default: v1.2.3 Modern, main Classic) — no conversion — cost if wrong: first-save layout differs for odd packages.
- Ruling: also fix M1 (prompt cap ~500 chars/line, 64 KB total), M2 (first_key_only enforced in set_binding), M5 (water_target needs "WaterTarget" in log; amd_shader needs amdxc64.dll in crashes.log) in same round — cheap, user-facing.
- Ruling: the 2 spec gaps enter the fix loop with the Importants — spec is binding — cheap fixes.
- Ruling: event.key for Latin letters (QWERTZ Z/Y), event.code otherwise — larp reads Windows VKs, which follow the layout for letters — if wrong, letters bind by label not position (matches larp in-game capture anyway).
- Ruling: punctuation/OEM keys on non-US layouts, AltGr→Ctrl, NumLock-off numpad: accepted limitation for package 1 (browser cannot expose Windows VK) — final review triages; possible later fix: native capture via backend.
- Ruling: UI-side conflict computation over pending state accepted (control_conflicts unused — final review may remove it).
- Ruling: also fix 3 Minors in round 1 (discard leaves save bar up; edits during save lost; invalid sensitivity re-render) — cheap, data-loss-adjacent.
- Ruling: fix wave includes Important 1 (with per-row checkboxes) + Minors 1-4 + raw keep_graphics_pipelines label — all cheap, user-facing.
- Ruling: controls.example.ini basis for new files revisited in package 2 (installs/branches) — no effect on this user (controls.ini exists).
