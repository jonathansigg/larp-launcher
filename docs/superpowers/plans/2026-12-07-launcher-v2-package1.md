# Launcher v2, Package 1 (Play) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** When the user presses Play, the launcher starts larp itself. The launcher and the F10 menu share their settings. It adds an input mode, PC key mapping, Series X/S guidance from VRAM, a system check, one-click recommended settings, crash help with an AI prompt, and a flag language picker.

**Architecture:**
- **Rust:** new focused modules:
  - `stores` (where each option lives, and the migration)
  - `launch` (pure env/args builder plus the process start)
  - `hardware` (DXGI, RAM, monitor)
  - `recommend` (pure rules)
  - `controls` (the controls.ini model)
  - `crash` (known causes and the prompt builder)
- **Wiring:** `main.rs` only wires Tauri commands.
- **UI:** stays plain JS. New sections get their own files `ui/*.js`, loaded in order.

**Tech Stack:** Rust stable, tauri 2, serde, `windows` crate (DXGI, GlobalMemoryStatusEx, display settings), `sha2` is not needed in package 1. No npm.

**Spec:** `docs/superpowers/specs/2026-12-07-launcher-v2-design.md` (package 1 and "Decisions from the builder check"). v1 code is on branch `feat/launcher`.

## Global Constraints
- **Build:** plain `cargo build --release`. No tauri-cli, no npm, no UI framework.
- **Text:** every user-visible text exists in de, en, es, fr and pt-BR.
  - UI text lives in `ui/i18n.js` and backend text in `src/i18n.rs`.
  - The existing parity tests must stay green and cover the new keys.
- **Running game:** never write `settings.ini`, `menu_style.ini`, `controls.ini`, `launcher-options.ini` or `options.ini` while larp runs (`procs::larp_running()`).
- **Writing files:**
  - Every write goes through `ini::set_values`, which keeps comments, order and line endings.
  - A file that would not change is not rewritten.
  - Values containing `\r` or `\n` are rejected.
- **Valid values:**
  - Option values come from larp main.
  - For `menu_style.ini` and `controls.ini` keys, the source is `C:\Users\Jonat\source\larp-daily\crates\larp-hle\src\settings\extra.rs` (`STARTS`).
  - For key names and actions, it is `crates\larp-hle\src\modules\gameinput\mouse.rs`.
  - Copy them and cite the file and the commit (`git -C C:\Users\Jonat\source\larp-daily rev-parse --short HEAD`) in a comment.
- **Paths, relative to the larp folder `<install>`:**
  - `data\7952987A\settings.ini`
  - `data\7952987A\menu_style.ini`
  - `controls.ini`
  - `launcher-options.ini`
  - `options.ini`
  - `game-dir.txt`
  - `logs\play.log`
- **Launcher state:** stored at `%APPDATA%\larp-launcher\launcher.json`. An existing `launcher.json` beside the exe is migrated once.
- **A larp folder is valid** when `bin\larp.exe` exists.
- **No admin rights.** No network access in package 1, except the existing update check.
- **Never write under** `C:\Users\Jonat\AppData\Local\CNF-Larp-v1.2.3` during development or tests. Use temp copies.
- **Commits** end with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.

## Review Focus
1. **Migration on the user's real install:** options.ini has `resolution`, `display_mode`, `hud_placement`, `hdr`, `hdr_max_nits`, `hdr_paper_white`, `pipeline_wait`, `frame_rate` and `stream_budget`. After migration:
   - every value sits in its new store
   - `options.ini.bak` exists
   - `options.ini` keeps only `frame_rate` and `stream_budget`
   - a second run changes nothing

   Owned by Task 1 (temp-copy test with the real file contents).
2. **`menu_style.ini` missing or holding unknown keys** (`style = classic` exists today): unknown keys are kept, and a missing file is created only on save. Owned by Task 1.
3. **`settings.ini` missing on a fresh install:** load shows the game section as "available after the first start" instead of failing. Recommendations skip Settings-store values. Owned by Tasks 1 and 4.
4. **Game folder missing or wrong:** Play shows a clear translated error and does not spawn. Owned by Task 2.
5. **DXGI reports 15.9 GiB on a 16 GB card, or several adapters such as an iGPU plus a dGPU:** the tier is X, and the biggest non-software adapter wins. Owned by Task 3.

---

### Task 1: Stores, migration, state location (`src/stores.rs`, `src/paths.rs`, `src/options.rs`, `src/settings.rs`)

**Interfaces (produces):**
- `pub enum Store { Settings, Menu, Controls, Launcher }` (serde, lowercase)
- `pub fn store_path(install:&Path, s:Store) -> PathBuf`
- `pub struct StartOption { key:&'static str, store:Store, values:&'static [&'static str] /* empty = numeric */, default:&'static str }`
- `pub const START_OPTIONS: &[StartOption]`. It covers:
  - Menu: `console` (series-x, series-s), `controls`, `prompts`, `ds_triggers`, `display_mode`, `stream_budget`
  - Launcher: `hdr`, `hdr_max_nits`, `hdr_paper_white`, `pipeline_wait`, `intro`
  - Values come verbatim from extra.rs. Launcher values come from the existing options.rs rules.
- `pub fn validate_start(lang, key, value) -> Result<(),String>`
- `pub fn load_all(lang, install) -> Result<AllSettings, String>`. `AllSettings` gains `start: Vec<Setting>` and `game_available: bool`. `options` goes away.
- `pub struct Change { store: Store, section, key, value }`, replacing the options/game split. `save(lang, install, changes)` validates everything first, then writes each touched store.
- `pub fn migrate_options(install:&Path) -> Result<Option<Vec<String>>, String>`. Returns the moved keys or None.
  - Map: resolution, hud_placement and frame_rate go to Settings `[picture]`. display_mode and stream_budget go to Menu. hdr*, pipeline_wait go to Launcher.
  - Backs up to `options.ini.bak` and keeps only frame_rate and stream_budget in options.ini.
- `paths`:
  - state file at `%APPDATA%\larp-launcher\launcher.json`, migrating from beside the exe
  - `is_larp_dir(p) = p\bin\larp.exe exists`

- [ ] Tests:
  - `start_values_match_extra_rs`: spot-check `controls`=[auto,mnk,pad] and `console`
  - `validate_start_rejects_unknown_value`
  - `menu_style_unknown_key_kept`: save into text containing `style = classic` keeps that line
  - `menu_style_missing_created_on_save`
  - `migrate_real_options` (temp copy of the user's options.ini content inlined): checks the target values, the .bak, the reduced options.ini, and that a second run returns None
  - `load_without_settings_ini` gives `game_available=false`
  - `state_migrates_from_exe_dir`
  - all existing tests are adapted and green
- [ ] Remove the now-dead v1 options.ini editing paths. Keep `validate_option`'s rules for the Launcher-store HDR and pipeline keys.
- [ ] Commit `feat: shared stores with F10, options migration, state in APPDATA`

### Task 2: Start larp directly (`src/launch.rs`, replaces `procs::launch`)

**Interfaces:**
- Consumes Task 1 stores.
- `pub fn build_env(install:&Path, launcher:&LauncherOptions, no_mods:bool) -> Vec<(String,String)>`: pure.
  - Always sets `LARP_CACHE_DIR`, `LARP_DATA_DIR`, `LARP_DLSS_PATH`, `LARP_FSR_PATH` and `LARP_TRAINER=1`.
  - hdr on adds `LARP_HDR=1` and, when not default, the nits and paper-white values.
  - pipeline_wait other than off adds `LARP_PIPELINE_WAIT_MS`.
  - `no_mods` is reserved for package 2 and always false now.
- `pub fn build_args(game_exe:&Path, intro:bool) -> Vec<String>`: `run <exe> --execute --` plus `-skipToIIS` unless intro.
- `pub fn game_exe(install) -> Result<PathBuf, String>`: reads `game-dir.txt`, strips a BOM and quotes, and requires `game_scarlett_master.exe` (translated errors `err.no_game_dir` / `err.game_missing`).
- `pub fn start(lang, install, on_failure)`:
  - Removes every inherited `LARP_*` variable, sets the env, sets cwd to `install`, uses CREATE_NO_WINDOW.
  - stdout goes to `logs\play.log` (truncated). stderr is teed to the log plus the 20-line tail.
  - Keeps the existing `play-failed` behaviour.
- [ ] Tests:
  - `env_has_paths_and_trainer`
  - `env_hdr_on_with_nits` / `env_hdr_off_sets_nothing`
  - `env_never_sets_controls_or_prompts`
  - `args_skip_intro_default` / `args_intro_on`
  - `game_exe_missing_file_errors` / `game_exe_bom_and_quotes`
- [ ] Wire `play` in main.rs to `launch::start`. `play` no longer takes a series; the console comes from menu_style. The update script path stays for now.
- [ ] Commit `feat: launcher starts larp.exe itself`

### Task 3: Hardware facts (`src/hardware.rs`)

**Interfaces:**
- `pub struct Hardware { gpu_name:String, vendor:Vendor /* Nvidia|Amd|Intel|Other */, vram_gib:f64, gpu_gen: Option<u32> /* NVIDIA RTX series 20/30/40/50 parsed from name */, ram_gib:f64, cores:u32, windows: String /* "Windows 11 Pro 10.0.26300" */, x64:bool, monitor: Option<Monitor{width,height,refresh_hz,hdr_on:bool}> }` (serde)
- `pub fn detect() -> Hardware`:
  - DXGI factory1. Enumerate adapters, skip `DXGI_ADAPTER_FLAG_SOFTWARE`, pick the one with the most `DedicatedVideoMemory`. Vendor id 0x10DE / 0x1002 / 0x8086.
  - Monitor: that adapter's first output, `IDXGIOutput6::GetDesc1`. Resolution from DesktopCoordinates, `hdr_on = ColorSpace == DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020`, refresh from `EnumDisplaySettingsW`.
  - RAM via `GlobalMemoryStatusEx`. Never panic; fall back to defaults.
- `pub enum VramTier { X, Twelve, Eight, Low }` and `pub fn vram_tier(gib:f64) -> VramTier`: rounds to the nearest whole GiB. ≥15 → X, 11–14 → Twelve, 7–10 → Eight, <7 → Low.
- `pub fn rtx_gen(name:&str) -> Option<u32>`
- [ ] Tests:
  - `tier_15_9_is_x`, `tier_12_is_twelve`, `tier_10_is_eight`, `tier_6_is_low`, `tier_14_4_is_twelve`
  - `rtx_gen_parses` ("NVIDIA GeForce RTX 5080" → 50, "RTX 3060 Ti" → 30, "GTX 1080" → None)
  - `detect_does_not_panic`: real call; assert vram_gib > 0 or vendor Other
- [ ] Add the `windows` crate with the minimal features. Commit `feat: hardware detection`.

### Task 4: Recommendations (`src/recommend.rs`)

**Interfaces:**
- Consumes `Hardware`, `VramTier` and `Store`.
- `pub struct Rec { store:Store, section:String, key:String, value:String }`
- `pub fn recommend(hw:&Hardware, game_available:bool) -> Vec<Rec>`: pure, following the spec table and rules exactly.
  - Series goes to Menu `console`. stream_budget goes to Menu (`default` / 2500 / 1500).
  - upscaler_mode, frame_generation, texture_detail, upscaler, frame_generator and reflex go to Settings `[picture]`.
  - resolution, hud_placement (`centered` when the aspect ratio is wider than 16:9) and frame_rate 60 go to Settings `[picture]`. display_mode `borderless` goes to Menu. hdr goes to Launcher.
  - keep_graphics_pipelines goes to Settings, top section, only when `ram_gib >= 63.5`.
  - Unknown vendor: no upscaler, frame_generator or frame_generation entries.
  - When `game_available` is false, every Settings entry is dropped.
- A Tauri command `preview_recommendations()` returns `[{rec, current, label_key}]`. Entries whose current value already equals the recommendation are left out.
- `apply_recommendations(recs)` goes through `stores::save` with full validation.
- [ ] Tests:
  - `rtx5080_16gb_ultrawide`: the expected list, the user's own PC
  - `rtx3070_8gb_1440p`
  - `amd_12gb` (fsr/fsr)
  - `intel_unknown_no_fg`
  - `no_settings_file_drops_settings_recs`
  - `ram_64_keeps_pipelines`
  - `unsupported_resolution_default`
  - `every_settings_rec_is_valid_against_real_values`: parse a copy of the real settings.ini and validate each rec
- [ ] Commit `feat: recommended settings`

### Task 5: Controls model (`src/controls.rs`)

**Interfaces:**
- `pub struct Action { key:&'static str, group:&'static str /* i18n key ctl.group.* */, default:&'static str, first_key_only:bool }`
- `pub const ACTIONS: &[Action]`: the 41 actions in mouse.rs `CONTROLS` order, with defaults verbatim.
- `pub const CLASSIC: &[(&str,&str)]`
- `pub const KEY_NAMES: &[&str]`: the canonical names from `vk_name`.
- `pub fn normalize_key(name:&str) -> Option<String>`: LShift and RShift become Shift, the same for Ctrl and Alt; the name is case-folded to canonical.
- `pub fn load(text) -> ControlsView { profile, sensitivity, invert_y, wheel_invert, vehicle_auto_center, keyboard_driving, bindings: Vec<(action, Vec<String>)> }`
- `pub fn apply_profile(text, profile) -> String`:
  - modern removes the binding lines and sets `profile = modern`
  - classic writes CLASSIC and sets `profile = classic`
- `pub fn set_binding(text, action, keys:&[String]) -> Result<String,String>`:
  - an empty list writes `none`
  - sets `profile = custom`
  - validates the names
- `pub fn conflicts(view, action, key) -> Vec<&str>`
- The ranges and values come from extra.rs: sensitivity 0.05–10, vehicle_auto_center 1/auto/0, plus invert_y, wheel_invert and keyboard_driving.
- [ ] Tests:
  - `actions_count_41_and_defaults_match`: spot-check `move_up = W`, `jump = SPACE` against the canonical spelling in mouse.rs
  - `normalize_lshift`
  - `set_binding_marks_custom`
  - `unbind_writes_none`
  - `modern_removes_bindings_keeps_comments`
  - `classic_writes_preset`
  - `conflict_detected`
  - `invalid_key_rejected`
- [ ] Tauri commands `load_controls`, `save_controls(ops)` (locked while running; the file is created from `controls.example.ini` if present, else empty). Commit.

### Task 6: Crash help (`src/crash.rs`, `ui/known-crashes.json` embedded via `include_str!`)

**Interfaces:**
- `pub struct KnownCause { code:Option<i64>, offset:Option<String>, vendor:Option<String>, title_key:String, fix_key:String }`. Load the table from larp main's `docs/troubleshooting-and-crashes.md` and the README self-diagnosis rows: at least -1073740791, -2147483645 + `0x3e42541`, -2147483645 + `0x247af2d`, -2005270523, and -1073741819 on AMD. The texts are i18n keys.
- `pub fn match_cause(code:i64, crashes_log:&str, vendor) -> Option<&KnownCause>`
- `pub fn redact(text, user, pc) -> String`: replaces the user name in paths with `<user>` and the computer name with `<pc>`, case-insensitively.
- `pub fn build_prompt(lang, ctx:&CrashContext) -> String`. The intro sentence is in the UI language. The context covers:
  - build, console, input mode
  - hardware
  - non-default start and launcher options, and changed settings.ini values
  - exit code
  - the last 150 lines of play.log
  - the newest crashes.log block
  - the matched cause
- The command `crash_report()` returns `{cause, prompt}` for the last failed run; the context is captured when `play-failed` fires. `open_chat(site)` opens Claude, ChatGPT or Gemini through the default browser (`tauri-plugin-opener` or `ShellExecuteW`).
- [ ] Tests:
  - `matches_water_target`
  - `matches_offset_variant`
  - `no_match_returns_none`
  - `redact_user_and_pc`
  - `prompt_contains_sections_and_tail_150`
  - `prompt_has_no_raw_username`
- [ ] Commit.

### Task 7: UI, main view (`ui/index.html`, `ui/app.js`, new `ui/flags.js`, `ui/sections/*.js` as needed, `ui/i18n.js`, `ui/style.css`)
- **Header:**
  - flag language picker at the top right: a button with an inline-SVG flag and code, and a menu with flag and native name. de DE, en GB, es ES, fr FR, pt-BR BR flags. Remove the footer select.
  - build label
  - "Empfohlene Einstellungen" button
- **Start card:**
  - X/S segmented toggle bound to Menu `console`, with an "Empfohlen" badge from `vram_tier` and an ⓘ popover explaining X and S
  - a soft warning when X is picked with less than 12 GiB
  - input mode segmented control (Automatisch / Xbox / PlayStation / Maus & Tastatur), writing the spec's values to Menu
  - "Intro zeigen" checkbox
  - SPIELEN
- **Display and HDR card:** resolution, display_mode, hud_placement and frame_rate (Settings/Menu), HDR plus nits and paper white (Launcher), pipeline_wait. All go through the unified `Change{store,…}` save.
- **System check panel:** rows with ✓/!/✗ for Windows x64, GPU vendor, VRAM tier, game folder, and package completeness (`bin\larp.exe`, `bin\shader-replace`, `bin\dlss`, `bin\fsr`), plus the first-start shader note.
- **Recommendations dialog:** list of label, current → new, then [Übernehmen] [Abbrechen]. Disabled while running.
- **Crash panel:** replaces the error toast on a non-zero exit. It has:
  - the known cause (if any)
  - a read-only prompt box
  - [Prompt kopieren]
  - a site select plus [Öffnen]
  - a "Letzter Absturz" link that stays until the next clean start
- **Migration note:** shown once when `migrate_options` moved keys.
- **The game-settings drawer** shows "nach dem ersten Start verfügbar" when `game_available` is false.
- [ ] Every new text gets all 5 languages, and the parity tests stay green.
- [ ] `cargo build --release`, then a startup check. Commit.

### Task 8: UI, controls editor (`ui/controls.js`, `ui/i18n.js`, `ui/style.css`)
- **Placement:** a "Steuerung" card, visible when the input mode is Automatisch or Maus & Tastatur.
- **Fields:** profile select (Modern / Classic / Eigene), sensitivity, invert_y, wheel_invert, vehicle_auto_center (3-way), keyboard_driving.
- **Bindings:** grouped binding grid.
  - Clicking a binding opens a capture overlay: press a key or mouse button 1–5, or Esc to cancel.
  - The browser key code maps to larp's canonical name in a JS table that mirrors `KEY_NAMES`. A test checks that both lists match.
  - A conflict warning appears inline.
  - "Entfernen" unbinds.
  - Changing the profile asks for confirmation.
- **Saving:** goes through `save_controls`, locked while the game runs.
- [ ] Tests: a Rust test that parses `ui/controls.js`'s name table and compares it with `controls::KEY_NAMES`. Commit.
