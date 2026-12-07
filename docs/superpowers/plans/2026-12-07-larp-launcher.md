# larp launcher Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** One window that checks for new larp commits and updates, starts the game as Series X or S, and edits `options.ini` and `settings.ini`.

**Architecture:** A Tauri 2 app. The Rust backend reads and writes the ini files, keeping their lines intact, and calls the existing `update-from-git.ps1` and `launch.ps1`. The static HTML/JS UI in `ui/` talks to it through `invoke` commands and one event stream for update output.

**Tech Stack:** Rust (stable), tauri 2, tauri-build 2, serde/serde_json. No Node.

**Spec:** `docs/superpowers/specs/2026-12-07-larp-launcher-design.md`

## Global Constraints
- Build with plain `cargo build --release`. No tauri-cli and no npm.
- The UI text is in German.
- Write only values that launch.ps1 accepts:
  - frame_rate: 30, 40 or 60
  - resolution: default, 5120x1440, 3440x1440, 3840x2160, 2560x1440, 1920x1080, 1664x936 or 1280x720
  - hdr: off or on
  - hdr_max_nits: default or 200–10000
  - hdr_paper_white: default or 80–500
  - display_mode: default, borderless or windowed
  - hud_placement: default, centered or screen edges
  - pipeline_wait: off or 1–99
  - stream_budget: default or a number of MB
- Never save either ini file while `larp.exe` is running.
- Never reimplement the launch or build logic. Only call the scripts.
- The larp folder defaults to `%LOCALAPPDATA%\CNF-Larp-v1.2.3`. Prefer the real path `%LOCALAPPDATA%\Packages\Claude_pzs8sxrjxfjjc\LocalCache\Local\CNF-Larp-v1.2.3` if it exists.

## Review Focus
- **settings.ini has a key with no `; Values:` comment** (for example `language = de`): show it as a free text field, don't drop it. Test in Task 1.
- **Saving keeps every comment, the `[section]` lines, the order and CRLF line endings:** changes only the value. Test in Task 1.
- **A key that is in options.ini's defaults but missing from the file** (for example a user deletes `hdr_paper_white`): write it by appending a line. Test in Task 1.
- **The update script fails** (exit ≠ 0, for example a compile error): the UI shows "Update fehlgeschlagen" with the output, and the old build stays. Covered manually in Task 4.
- **No network or git missing during the update check:** the banner shows "Update-Check nicht möglich" and the app still works. Covered by the `Result` in Task 3.

---

### Task 1: ini model (`src/ini.rs`)

**Files:** Create `Cargo.toml`, `build.rs`, `tauri.conf.json`, `src/main.rs` (stub), `src/ini.rs`, `capabilities/default.json`, `ui/index.html` (placeholder).

**Interfaces:**
- Produces:
  - `pub struct Setting { section: String, key: String, value: String, title: String, help: String, choices: Vec<String> /* empty → free text */, range: Option<(f64,f64)> }`. Serde Serialize/Deserialize.
  - `pub fn parse(text: &str) -> Vec<Setting>`
  - `pub fn set_values(text: &str, changes: &[(String /*section*/, String /*key*/, String)]) -> String`
- Parsing rules:
  - The comment block above a key gives the title (text before the first `. ` of the first line) and help (the rest).
  - `; Values: ` gives the choices: split on `, ` up to the first `. `, and strip a ` (…)` suffix from each.
  - `A to B` gives a range.
  - `[x]` starts a section; the top section is `""`.
- options.ini uses the same functions. A missing key is appended as `key = value` at the end.

- [ ] Tests:
  - `parse_values_and_title`: the frame_generation block → title "Frame generation", choices `["default","off","2x","3x","4x"]`
  - `parse_range`: gamma → range (0,30)
  - `parse_default_paren`: `default (off), off, on` → `["default","off","on"]`
  - `key_without_comment_is_free_text`: language
  - `sections`: the key after `[untested]` has section "untested"
  - `set_values_keeps_everything_else`: change one value; the output equals the input except that line, CRLF kept
  - `set_values_appends_missing`
- [ ] Run `cargo test` → FAIL, then implement, then PASS.
- [ ] Commit `feat: ini model`.

### Task 2: paths and state (`src/paths.rs`)

**Interfaces:**
- `pub fn default_larp_dir() -> PathBuf`
- `pub fn build_src(update_script: &str) -> Option<String>`: reads the `$src = '...'` line
- `#[derive(Serialize, Deserialize, Default)] pub struct LauncherState { larp_dir: Option<String>, series: String /* "x"|"s" */ }`
- `load_state() / save_state(&LauncherState)` use `launcher.json` next to the exe.

- [ ] Tests:
  - `build_src_reads_line`: reads `$src = 'C:\Users\Jonat\source\larp-daily'`
  - `build_src_none` when the line is missing
- [ ] Run the tests, implement, PASS, commit.

### Task 3: processes (`src/procs.rs`)

**Interfaces:**
- `pub fn larp_running() -> bool`: `tasklist /FI "IMAGENAME eq larp.exe" /NH`, CREATE_NO_WINDOW (0x08000000)
- `pub fn check_updates(src: &str) -> Result<Vec<String>, String>`: `git -C src fetch --quiet origin`, then `git -C src log --format=%h %s HEAD..origin/main`
- `pub fn current_build(larp_dir) -> String`: the first line of BUILD-LOCAL.txt, otherwise "Release"
- `pub fn launch(larp_dir, series_s: bool) -> io::Result<()>`: powershell `-NoProfile -ExecutionPolicy Bypass -File bin\launch.ps1 [-SeriesS]`, no window, working directory larp_dir, detached
- `pub fn run_update(larp_dir, on_line: impl Fn(String)) -> Result<(), String>`: streams stdout and stderr line by line in two threads; `Err` on exit ≠ 0
- [ ] Unit test `parse_tasklist`: `INFO: No tasks…` → false; a line starting `larp.exe` → true. The parser is a separate fn `tasklist_has(out:&str)->bool`.
- [ ] Commit.

### Task 4: Tauri commands and UI

**Commands** in `main.rs`:
- `get_state() -> {larp_dir, series, build, running}`
- `set_series(s)`
- `set_larp_dir(p)`
- `check_updates() -> Result<Vec<String>,String>`
- `start_update()`: async; emits `update-line` and `update-done {ok, msg}`
- `play()`
- `load_settings() -> {options: Vec<Setting>, game: Vec<Setting>}`
- `save_settings(options_changes, game_changes) -> Result<(),String>`: refuses with "Spiel läuft – erst beenden" while running. options.ini choices come from the Global Constraints lists, not from comments.

**UI** (`ui/index.html`, `ui/app.js`, `ui/style.css`): dark, around 960x760.
- Header: build and update banner.
- X/S toggle and a large "SPIELEN" button, disabled while running, with a "läuft" status from a 2 s poll.
- Quick settings grid.
- "Alle Spiel-Einstellungen …" drawer with search, grouped by section.
- A save button that is active only when something changed.
- Update log panel.

- [ ] `cargo build --release` succeeds.
- [ ] Manual check:
  - The window opens and shows the build and the commit count.
  - Changing radar and saving updates only that line (verify with `git diff --no-index` against a copy).
  - Spielen starts the game (the user checks).
- [ ] Commit.
