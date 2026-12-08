# larp launcher: install source — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Per larp folder, the user chooses where larp comes from: a GitHub release (downloaded and installed) or a branch of any repo (built on this PC, with extra branches merged in). The launcher installs or builds from that source, shows updates for it, and can restore the previous version.

**Architecture:**
- Four new Rust modules:
  - `source.rs`: the model, persistence, migration and the BUILD files.
  - `releases.rs`: the GitHub releases API and asset choice.
  - `install.rs`: download, verify, staged extract, back-out.
  - `build.rs`: git, cargo and the copy step.
- `main.rs` gets new Tauri commands with progress events. The old `run_update` / `check_updates` path goes away.
- The UI gets a "Quelle" card (`ui/source.js`), and the existing update banner and log panel are rewired to it.

**Tech Stack:**
- Rust and Tauri 2, as before.
- New crates: `ureq` 2.x (rustls, json), `zip` 2.x (deflate only), `sha2`, `tauri-plugin-dialog` 2.
- Plain JS UI.

**Spec:** `docs/superpowers/specs/2026-12-07-launcher-source-design.md`. Its "Decisions from the builder check" section is binding.

## Global Constraints
- **Build:** plain `cargo build --release`. No tauri-cli, no npm. `cargo test` and `cargo build --release` must finish with 0 warnings. CI runs on windows-latest with no larp install and no GPU (`.github/workflows/ci.yml`). Tests must not need network access; use fixtures and local temp git repos.
- **Text:** every user-visible text exists in de, en, es, fr and pt-BR. UI text goes in `ui/i18n.js`, backend text in `src/i18n.rs`. The existing parity tests cover the new keys.
- **Running game:** nothing is written into the larp folder while `procs::larp_running_strict()` is true. An install or build is refused before any download or build starts, and checked again right before the copy or extract step.
- **Protected paths:** never written by an install or build. Paths are relative to the larp folder and case-insensitive.
  - Files: `options.ini`, `controls.ini`, `launcher-options.ini`, `game-dir.txt`, `launcher.json`, `BUILD-LOCAL.txt`, `bin\update-from-git.ps1`, `Update-larp.cmd`, `larp Launcher*.exe`, and the running launcher's own file name.
  - Folders: `data\`, `cache\`, `mods\`, `logs\`, `launcher-v1-backup\`, `bin\previous\`, `bin\release-*\`.
  - Exception: from a FULL zip, a file under `data\`, `cache\`, `mods\` or `logs\` is written only if it does not exist yet.
- **Network:**
  - `https://api.github.com/repos/<owner>/<repo>/releases`.
  - Asset downloads from the `browser_download_url` that API returns. Follow redirects only to `github.com`, `objects.githubusercontent.com` and `release-assets.githubusercontent.com`.
  - `git` against the user's chosen https repo URLs.
  - User-Agent `larp-launcher/<CARGO_PKG_VERSION>`. No token, no personal data.
- **Repo URLs:**
  - Branch mode accepts `https://` only.
  - Release mode accepts `https://github.com/<owner>/<repo>` with an optional `.git` or trailing `/`.
  - The default is `https://github.com/larpcity/larp`.
- **git safety:** never `reset --hard` or `checkout` in a work tree with uncommitted changes (`git status --porcelain` non-empty). Refuse with a translated error. Builds run on a detached HEAD. Never delete, move or rename branches.
- **State:**
  - The source config lives in `%APPDATA%\larp-launcher\launcher.json` under `sources`, a map keyed by the canonical larp folder path.
  - Caches live in `%APPDATA%\larp-launcher\cache\`.
  - The managed build clones live in `%LOCALAPPDATA%\larp-launcher\build\<first 12 hex of sha256(repo url, lowercased, without .git and trailing /)>`.
- **Never write under the user's real install during development or tests.** Use `LARP_LAUNCHER_DIR` and temp copies.
- **Commits** end with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.

## Review Focus
1. **An interrupted or failed install** (network drop mid-download, a bad checksum, a write error mid-extract) leaves the larp folder exactly as before. Owned by Task 3: `failed_extract_restores_everything`, `bad_checksum_writes_nothing`.
2. **A zip containing protected files**, such as `options.ini`, `controls.ini`, a `larp Launcher.exe` or `data\...`: none of them overwrite an existing file. Owned by Task 3: `protected_paths_never_overwritten`.
3. **The migrated user's first update check.** BUILD-LOCAL.txt holds only `Gebaut aus git: 122f313 Merge branch ...`. The check finds the base and extra tips from the merge parents, or it says "after the first build". It never claims "up to date" without knowing. Owned by Tasks 1 and 5: `migrate_from_script_and_merge_parents`, `branch_check_unknown_without_tips`.
4. **A dirty build folder:** the user has uncommitted edits in `larp-daily`. The build is refused before any git command that changes files. Owned by Task 4: `dirty_worktree_refused`.
5. **AMD users and test versions:** an AMD GPU with "show test versions" off still lists the `-amd` releases, marked Test. NVIDIA users don't see pre-releases unless the switch is on. Owned by Task 2: `amd_line_ignores_test_switch`.

---

### Task 1: Source model, persistence, BUILD files, migration (`src/source.rs`, `src/paths.rs`)

**Interfaces (produces):**
- Types:
  - `#[serde(rename_all="lowercase")] pub enum Mode { Release, Branch }`
  - `pub enum Line { Nvidia, Amd }`, also lowercase
- `pub struct Extra { pub repo: String, pub branch: String }`
- `pub struct Source`, with serde derives and Default via `Source::default_for(vendor)`. Fields:
  - `repo: String`
  - `mode: Mode`
  - `release_tag: Option<String>`
  - `show_test: bool`
  - `line: Option<Line>`. `None` means automatic, chosen from the GPU vendor.
  - `branch: String`. Default `"main"`.
  - `extras: Vec<Extra>`
  - `build_dir: Option<String>`. `None` means the managed clone.
- `pub fn validate_repo(lang, url:&str, mode:Mode) -> Result<String /*normalized*/, String>`
- `pub fn github_owner_repo(url:&str) -> Option<(String,String)>`
- `pub fn managed_build_dir(repo:&str) -> PathBuf`
- `LauncherState` gains `#[serde(default)] pub sources: BTreeMap<String, Source>`. Add `pub fn source_for(state:&LauncherState, install:&Path) -> Option<Source>` and `pub fn set_source(state:&mut LauncherState, install:&Path, s:Source)`. The key is the canonicalized path, lowercased.
- `pub struct ReleaseBuild { tag: String /*e.g. "v1.2.3"*/, commit: Option<String> }`
- `pub fn parse_build_txt(text) -> Option<ReleaseBuild>`. It reads the tag from the first line (`LARP v1.2.3 (…)` or `LarpCity v1.2.4 (…)`) and the `Commit:` line.
- `pub struct LocalBuild { short: String, subject: String, commit: Option<String>, repo: Option<String>, branch: Option<String>, base: Option<String>, extras: Vec<(String /*repo*/, String /*branch*/, String /*tip*/)> }`
- `pub fn parse_build_local(text) -> Option<LocalBuild>` and `pub fn format_build_local(b:&LocalBuild, built_at:&str) -> String`.
  - The first line is always `Gebaut aus git: <short> <subject>`.
  - Then `Commit: `, `Repo: `, `Branch: `, `Base: `, and one `Extra: <repo> <branch> <tip>` line per extra.
  - Then `Am: <built_at>`.
  - Lines end in CRLF and the file starts with a UTF-8 BOM, as the script writes it.
- `pub trait Git { fn run(&self, dir:&Path, args:&[&str]) -> Result<String,String>; }` and `pub struct SystemGit;`. SystemGit uses CREATE_NO_WINDOW and `-c core.quotepath=off`. Task 4 reuses both.
- `pub fn migrate(lang, install:&Path, git:&dyn Git, vendor) -> Source`. It is called only when no source exists yet for that install.
  - If `bin\update-from-git.ps1` has `$src` (reuse `paths::build_src`), that folder is a git work tree, and `BUILD-LOCAL.txt` exists:
    - `mode=Branch`, `branch="main"`
    - `repo` = `git remote get-url origin`, normalized
    - `build_dir=$src`
    - If the script has `$fix = '<name>'`: one Extra, with branch `<name>` and repo = the URL of the remote that `<name>@{upstream}` belongs to. If there is no upstream, skip the Extra.
  - Otherwise: `mode=Release`, `release_tag` from `BUILD.txt`, default repo.
- `pub fn tips_from_merge(git, build_dir, short:&str) -> Option<(String /*base*/, Vec<String> /*extra tips*/)>`: `git rev-list --parents -n1 <short>`. If the commit has 2 or more parents, parent 1 is the base and the others are the extra tips, in order.

- [ ] **Step 1: Write the failing tests** in `src/source.rs`:
  - `validate_repo_rules`:
    - `https://github.com/larpcity/larp.git/` with Release gives `https://github.com/larpcity/larp`.
    - `http://…`, `git@github.com:…` and `file://…` give Err in both modes.
    - `https://gitlab.com/a/b` gives Ok for Branch and Err for Release.
  - `build_txt_parses_real_file`: the user's BUILD.txt content (copy the 6 lines verbatim from the design's "Facts" section, as a fixture) gives tag `v1.2.3` and commit `eb85fe36…`. `LarpCity v1.2.4 (FULL - Windows NVIDIA (main))` gives `v1.2.4`.
  - `build_local_roundtrip_and_old_format`:
    - The old 3-line script file (BOM, `Gebaut aus git: 122f313 Merge branch 'fix/ultrawide-cinematic-bars' into local/daily`, `Am: …`, `Quelle: …`) parses with short `122f313` and base None.
    - format → parse round-trips every field.
    - The output starts with BOM plus `Gebaut aus git: `.
  - `migrate_from_script_and_merge_parents`:
    - Uses a fake `Git` returning canned output, plus a temp install with the script (contents copied from the design's facts) and BUILD-LOCAL.
    - Expect Branch, the origin URL, `build_dir`, and one Extra with the fork URL and `fix/ultrawide-cinematic-bars`.
    - `tips_from_merge` with a canned `rev-list` line `M P1 P2` gives `(P1, [P2])`.
  - `migrate_without_script_is_release`.
  - `sources_keyed_per_install`: two installs keep separate sources. An old `launcher.json` without `sources` still loads.
- [ ] **Step 2:** `cargo test source` fails.
- [ ] **Step 3:** Implement. Add `mod source;` in main.rs. No new commands yet.
- [ ] **Step 4:** `cargo test` passes with 0 warnings.
- [ ] **Step 5:** Commit `feat: source model, BUILD files, migration`.

### Task 2: GitHub releases (`src/releases.rs`, `tests/fixtures/releases-larpcity.json`)

**Interfaces:**
- **Consumes:** `Source`, `Line`, `github_owner_repo`, `ReleaseBuild` (Task 1); `hardware::Vendor`.
- **Produces:**
  - `pub struct Asset { name, url, size: u64, sha256: Option<String> /*from "digest":"sha256:…"*/ }`
  - `pub struct Release { tag, name, prerelease: bool, published: String, notes: String, full: Option<Asset>, update: Option<Asset>, line: Line, cache_impact: Option<CacheImpact> }`
  - `pub enum CacheImpact { None, Full }`
  - `pub fn parse_releases(json:&str) -> Vec<Release>`:
    - The asset match is `larp-<tag>-windows-FULL.zip` / `-UPDATE.zip` for the NVIDIA line, and `larp-<tag>-windows-amd-FULL.zip` / `-UPDATE.zip` for the AMD line, where `<tag>` is the tag without its leading `v`.
    - Releases with no FULL match are dropped. Linux assets are never matched.
    - `cache_impact` comes from the notes text `Shader cache impact: FULL` or `NONE` (case-insensitive, `**` tolerated). The BUILD.txt form `Shader Cache Impact vs vX: NONE` is not needed here.
  - `pub fn visible(releases:&[Release], line:Line, show_test:bool) -> Vec<&Release>`, newest first:
    - AMD line: every release of that line.
    - NVIDIA line: non-pre-releases, plus pre-releases only when `show_test` is on.
  - `pub fn effective_line(src:&Source, vendor) -> Line`
  - `pub enum Package { Update, Full }`
  - `pub fn choose_package(installed:Option<&str>, target:&Release, visible:&[&Release]) -> Package`: Update only when `installed` is the release directly older than `target` in `visible`'s order **and** `target.update` is Some. Otherwise Full.
  - `pub fn path_cache_impact(installed:Option<&str>, target:&Release, all:&[&Release], local_build:bool) -> (CacheImpact, bool /*certain*/)`:
    - A direct step gives `(target's impact, true)`.
    - An upgrade over several steps gives `(Full if any step on the path is Full, certain = all steps known)`.
    - A downgrade, a local build or an unknown installed version gives `(Full, false)`.
  - `pub fn newer_than(installed:&str, visible) -> Option<&Release>`: compare dotted numeric versions, ignoring the `v` prefix and the `-amd`/`-linux` suffix. A `-amd.N` point build is newer than `-amd`.
  - `pub fn fetch_releases(lang, owner, repo) -> Result<(String /*json*/, bool /*fallback used*/), String>`:
    - `GET /repos/{o}/{r}/releases?per_page=50`, timeout 15 s.
    - An empty list on a repo other than `larpcity/larp` falls back to `larpcity/larp` with `fallback=true`.
    - Caching: `cache\releases-<owner>-<repo>.json` with a fetched-at timestamp. It is reused for 10 min, and a fresh fetch failure falls back to the stale cache.
    - Errors use the translated `err.releases_fetch`, plus the HTTP status for 403 / rate limit.

- [ ] **Step 1: Fixture.**
  - Save the real API response for `https://api.github.com/repos/larpcity/larp/releases?per_page=30` to `tests/fixtures/releases-larpcity.json`. This is a one-time `curl`, run by the implementer.
  - Trim each release's `body` to its first 1500 characters, so the fixture stays small and copyright-safe.
  - Keep at least v1.2.4, v1.2.4-amd, v1.2.4-linux, v1.2.3 and one pre-v1.2.2 release with old asset names.
- [ ] **Step 2: Write the failing tests** (`#[cfg(test)]` in releases.rs, reading the fixture):
  - `parses_current_assets`: v1.2.4 NVIDIA has FULL and UPDATE assets with sizes, and `sha256` is Some if the fixture carries `digest`. Linux releases are absent. Old-name releases are dropped.
  - `cache_impact_from_notes`: v1.2.4 is Full.
  - `amd_line_ignores_test_switch`: AMD with show_test=false lists `v1.2.4-amd`. NVIDIA with false lists no pre-release.
  - `update_only_for_direct_step`: v1.2.3 → v1.2.4 gives Update. v1.2.2 → v1.2.4 (if both are in the fixture; otherwise build a synthetic list) gives Full. A downgrade gives Full. Installed None gives Full.
  - `path_impact_rules`: covers all three cases from the interface.
  - `version_compare`: `v1.2.10 > v1.2.9`; `v1.2.3-amd.2 > v1.2.3-amd`.
  - `fork_fallback_flag`: unit-test the decision function with an empty list. Do not test the network call.
- [ ] **Step 3:** Fails, then implement. Add `ureq` 2 with features `["tls","json"]` (rustls is the default TLS there) and `sha2`. HTTP is only in `fetch_releases`. Keep parsing and choice pure.
- [ ] **Step 4:** `cargo test` passes with 0 warnings.
- [ ] **Step 5:** Commit `feat: GitHub releases list and package choice`.

### Task 3: Install engine (`src/install.rs`)

**Interfaces:**
- **Consumes:** `Asset`, `Package`, `Release` (Task 2); `procs::larp_running_strict`; the Task 1 BUILD helpers.
- **Produces:**
  - `pub fn is_protected(rel:&Path, from_full:bool, exists:bool, own_exe_name:&str) -> bool`. This applies the Global Constraints list.
  - `pub fn download(lang, asset:&Asset, dest:&Path, progress:&dyn Fn(u64,u64), cancel:&AtomicBool) -> Result<(), String>`:
    - Streams to `dest.part`, then renames it.
    - Verifies sha256 when `asset.sha256` is Some, and verifies the size always. On a mismatch it deletes the file and returns `err.checksum`.
    - Checks the redirect host allow-list.
  - `pub fn zip_root(archive) -> Result<String, String>`: the top-level folder prefix that contains `bin/larp.exe`, or `bin/` for UPDATE zips without larp.exe. Err if it is ambiguous.
  - `pub struct Manifest { replaced: Vec<String>, added: Vec<String>, build_files: Vec<String> }`, serialized as `bin\previous\manifest.json`.
  - `pub fn install_zip(lang, install:&Path, zip_path:&Path, from_full:bool, on_line:&dyn Fn(&str)) -> Result<Manifest, String>`:
    1. Check `larp_running_strict`.
    2. Extract under the root into `install\.larp-launcher-staging\`.
    3. Compute the file list minus protected paths.
    4. Clear `bin\previous\`. Copy every file that will be replaced into it, keeping relative paths. Copy BUILD.txt and BUILD-LOCAL.txt if present. Write the manifest.
    5. Move the staged files into place.
    6. On any error during step 5, call `restore` and then return the error.
    7. Always remove the staging folder.
  - `pub fn restore(lang, install:&Path) -> Result<(), String>`:
    - Put the replaced files back and delete the added ones from the manifest.
    - Restore the BUILD files. A BUILD-LOCAL.txt that was not in the backup is deleted.
    - Then clear `bin\previous\`.
    - Err `err.nothing_to_restore` when there is no manifest.
  - `pub fn backup_files(install:&Path, rels:&[&str], added:&[&str]) -> Result<Manifest,String>`, used by Task 4's build copy.
  - `pub fn has_previous(install) -> bool`
  - `pub fn finish_release_install(install:&Path, release:&Release)`: removes `BUILD-LOCAL.txt` (it is backed up already) and records the installed tag in the source state.

- [ ] **Step 1: Write the failing tests.** Build the zips in the tests with the `zip` crate in a temp dir. Never touch a real install.
  - `zip_root_detects_top_folder`: covers `Larp/bin/larp.exe` and `CNF-Larp-v1.2.4/bin/…`, and Err for two roots.
  - `protected_paths_never_overwritten`: the zip contains `options.ini`, `controls.ini`, `larp Launcher.exe`, `data/7952987A/settings.ini`, `bin/larp.exe` and `README.txt`. The existing protected files keep their bytes. `bin/larp.exe` and `README.txt` are replaced.
  - `full_writes_missing_data_files_only`: a FULL zip with `data/x.ini` creates it when it is missing and keeps it when it exists.
  - `failed_extract_restores_everything`: inject a failure on the Nth move, via a `#[cfg(test)]` hook or by making a target file read-only. Every file is byte-identical to before, no added file remains, and there is no staging folder.
  - `restore_after_success`: after a successful install, `restore` gives back the exact previous tree, including BUILD-LOCAL.txt.
  - `bad_checksum_writes_nothing`: call `download`'s verify helper on a wrong hash. The file is deleted and the install folder is untouched. Factor verification into `verify_file(path, size, sha256)` so it can be tested offline.
  - `refuses_while_running`: use a `#[cfg(test)]` override of the running check (an env var or a function pointer). Nothing is written.
- [ ] **Step 2:** Fails, then implement. Add `zip` 2 with `default-features=false, features=["deflate"]`.
- [ ] **Step 3:** `cargo test` passes with 0 warnings.
- [ ] **Step 4:** Commit `feat: staged release install with full back-out`.

### Task 4: Branch build engine (`src/build.rs`)

**Interfaces:**
- **Consumes:** `Git`/`SystemGit`, `Source`, `Extra`, `LocalBuild`, `format_build_local`, `managed_build_dir` (Task 1); `install::backup_files` (Task 3).
- **Produces:**
  - `pub struct Prereqs { git: bool, cargo: bool, msvc: bool }` and `pub fn check_prereqs() -> Prereqs`. MSVC is found through `%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath`, where a non-empty result means present. Results are cached in a `OnceLock` per process, and a `refresh` parameter clears the cache.
  - `pub fn parse_ls_remote(out:&str) -> Vec<(String /*branch*/, String /*sha*/)>` (refs/heads only) and `pub fn list_branches(lang, git, repo) -> Result<Vec<String>, String>`: `git ls-remote --heads <repo>`, sorted with `main` first.
  - `pub fn remote_tip(lang, git, repo, branch) -> Result<Option<String>, String>`.
  - `pub struct BuildPlan { dir: PathBuf, repo, branch, extras: Vec<Extra> }`, made by `pub fn plan(src:&Source) -> BuildPlan`.
  - `pub fn prepare(lang, git, plan, on_line) -> Result<LocalBuild /*without built_at*/, String>`:
    1. Clone into the managed dir if it is missing (`git clone --no-checkout <repo> <dir>`; full history).
    2. For a picked dir, require `git rev-parse --is-inside-work-tree`.
    3. Refuse if `git status --porcelain` is non-empty (`err.build_dirty`, naming the folder).
    4. `git fetch --quiet <repo> refs/heads/<branch>`, then `checkout --quiet --detach FETCH_HEAD`, then record the base tip.
    5. For each extra: fetch it. If `merge-base --is-ancestor <tip> HEAD` succeeds, skip it and log "already included". Otherwise run `merge --no-edit --quiet <tip>`. On failure, run `merge --abort` and log a translated warning, then continue.
    6. Return the LocalBuild with the commit, subject, base and the extras actually merged.
  - `pub fn cargo_build(lang, dir, on_line, cancel:&AtomicBool) -> Result<(), String>`: `cargo build --release -p larp`. It streams stdout and stderr with the existing `tail_lines` pattern and kills the process on cancel.
  - `pub fn copy_outputs(lang, install, dir, build:&LocalBuild, on_line) -> Result<(), String>`:
    - Check running.
    - `install::backup_files` for `bin\larp.exe`, every file under `bin\shader-replace\`, and BUILD-LOCAL.txt.
    - Copy `target\release\larp.exe`. Mirror `target\shader-replace` into `bin\shader-replace`: delete files that are not in the source.
    - Write BUILD-LOCAL.txt via `format_build_local`.
    - On a copy error, call `install::restore`.

- [ ] **Step 1: Write the failing tests.** Use real `git` in temp dirs (CI has git): make a bare "remote" repo with branches `main` and `fix`, plus a conflicting branch `bad`.
  - `parse_ls_remote_heads_only`.
  - `dirty_worktree_refused`: a clone with an uncommitted file. `prepare` returns Err, HEAD is unchanged, and the file is still there.
  - `prepare_merges_extras_and_skips_included`: an extra `fix` is merged. An extra that is already an ancestor is skipped. A conflicting `bad` is aborted with a warning, and the build continues without it. Check that the work tree is clean afterwards.
  - `prepare_never_moves_branches`: the local branch refs are identical before and after.
  - `copy_outputs_mirrors_and_backs_up`: use a fake `target\` tree. `shader-replace` is mirrored (a stale file is removed), the BUILD-LOCAL format is right, and `restore` brings back the old files.
  - Do not run cargo in tests. Make `cargo_build`'s command injectable (`#[cfg(test)]`) only if it is needed for a cancel test; otherwise leave it untested.
- [ ] **Step 2:** Fails, then implement.
- [ ] **Step 3:** `cargo test` passes with 0 warnings. A manual check against a temp copy of a larp folder is optional.
- [ ] **Step 4:** Commit `feat: branch build engine (detached, safe merges, mirrored copy)`.

### Task 5: Commands, update check, progress (`src/main.rs`, `src/procs.rs`, `src/i18n.rs`)

**Interfaces:**
- **Consumes:** Tasks 1 to 4.
- **Produces** these Tauri commands (async, run on the blocking pool as the existing ones do). They are the only ones the UI uses:
  - `get_source() -> SourceInfo { source, migrated: bool, installed_tag: Option<String>, local_build: Option<LocalBuild>, prereqs: Prereqs, has_previous: bool, line: Line }`. It runs `migrate` on first call and saves the result.
  - `set_source(source) -> Result<SourceInfo>`. It validates the repo and saves. Writing launcher.json is allowed while larp runs, because it is not in the larp folder.
  - `list_releases(refresh: bool) -> Result<ReleaseList { releases: Vec<ReleaseRow { tag, name, prerelease, published, notes_excerpt /*first 600 chars*/, size_update, size_full, package, impact, impact_certain, installed: bool }>, fallback: bool }>`. It uses `visible` plus `choose_package` and `path_cache_impact` for each row.
  - `list_branches(repo) -> Result<Vec<String>>`.
  - `start_install(tag) -> Result<bool /*started*/>` and `start_build() -> Result<bool>`:
    - They share the existing "one job at a time" guard with `app.updating`.
    - They emit `job-line` (a string), `job-progress { done, total }` and `job-done { ok, msg }`.
    - They refuse while larp runs.
    - Install runs download into `cache\dl\`, then `install_zip`, then `finish_release_install`, and saves `release_tag`.
    - Build runs `prepare`, then `cargo_build`, then `copy_outputs`.
  - `cancel_job()`. It sets the cancel flag. Once the copy or extract step has started, it is ignored and the UI hides the button.
  - `restore_previous() -> Result<()>`.
  - `check_source_updates() -> Result<UpdateInfo { kind: "release"|"branch"|"unknown", newer_tag: Option<String>, commits: Vec<String>, extras_changed: Vec<String>, note: Option<String> }>`:
    - Release mode: `newer_than` over `visible`.
    - Branch mode with a known Base: compare `remote_tip` with Base and each Extra tip. When Base differs, `commits` comes from `git log --format=%h %s <base>..<fetched tip>` in the build dir after a fetch.
    - Branch mode without tips: try `tips_from_merge`. If that fails, return `kind="unknown"` with the note key `update.after_first_build`.
- Remove these: `check_updates` and `start_update` (the commands), `procs::check_updates`, `procs::run_update`, the related tests, and the i18n keys that become unused. Keep `paths::build_src`, which migration uses.
- The backend error keys get all 5 languages: `err.releases_fetch`, `err.rate_limit`, `err.checksum`, `err.download`, `err.build_dirty`, `err.not_git`, `err.nothing_to_restore`, `err.repo_https`, `err.repo_github`, and the build and merge warning texts.

- [ ] **Step 1: Write the failing tests.** Test the pure parts in their modules, with the command glue kept thin:
  - `branch_check_unknown_without_tips`: a LocalBuild with no base, and a fake Git that returns a single-parent commit, gives `kind="unknown"`.
  - `branch_check_detects_new_base` uses a fake Git.
  - `release_check_newer`.
  - i18n parity covers the new keys.
- [ ] **Step 2:** Fails, then implement. Register the new commands. Delete the old ones and fix the compile errors in the UI references (they are replaced in Task 6). Keep the app usable.
- [ ] **Step 3:** `cargo test` passes and `cargo build --release` has 0 warnings.
- [ ] **Step 4:** Commit `feat: source commands, update check and job events`.

### Task 6: UI — "Quelle" card, banner, job panel (`ui/source.js`, `ui/index.html`, `ui/app.js`, `ui/i18n.js`, `ui/style.css`, `Cargo.toml`, `capabilities/default.json`)

- **Card "Quelle"**, placed above Display & HDR. It contains:
  - The repo URL field with a reset button ("Standard: larpcity/larp") and a validation message.
  - A Release | Branch segmented control. It uses the Task 7 pattern from package 1: arrows move focus, Enter and Space select.
  - **Release:**
    - A list of release rows with tag, date, a "Test" badge, the size of the package that would be used, and "installiert" on the current one.
    - A "Test-Versionen zeigen" switch, and an NVIDIA / AMD line select with "automatisch (<vendor>)".
    - The selected row shows the notes excerpt and the cache warning:
      - impact Full: "Shader-Cache wird neu aufgebaut (einmalig, kann 10–60 min dauern)"
      - impact not certain: "vermutlich"
      - None: "Shader-Cache bleibt"
    - An "Installieren" button.
    - A fallback note when the fork has no releases.
  - **Branch:**
    - A branch select, filled from `list_branches(repo)`, with a search input.
    - Rows for the extra branches (repo plus branch), with add and remove.
    - The build folder: "Vom Launcher verwaltet" or a picked folder, via the `tauri-plugin-dialog` folder picker. Add the plugin crate, init it in main.rs, and add the `dialog:allow-open` capability.
    - Prerequisite rows (git, Rust/cargo, MSVC Build Tools), each with a ✓/✗ and an install link opened via the existing `open_chat`-style fixed-URL opener. Use a new fixed-URL map with git-scm.com/download/win, rustup.rs and visualstudio.microsoft.com/visual-cpp-build-tools/.
    - "Bauen & installieren" is disabled while any prerequisite is missing.
  - A "Vorherige Version wiederherstellen" button, shown when `has_previous`, with a confirmation.
  - An info line with the current build (tag or short commit) and the migration note on first run ("Deine bisherige Update-Einstellung wurde übernommen: …").
- **Saving:** changes to the source save immediately through `set_source`, debounced for the URL field. The job buttons are disabled while larp runs or a job runs. The reasons are shown.
- **Update banner:** it uses `check_source_updates`:
  - "Neue Version v1.2.4" plus a button "Installieren" (the same flow).
  - "N neue Commits auf main" with Details, plus "Bauen & installieren".
  - "Erweiterung geändert: <branch>".
  - The unknown note.
- **Job panel:** reuse the existing log panel for `job-line`, add a progress bar for `job-progress`, and a Cancel button that hides once the copy or extract starts. It hides on the `job-phase` event `extract` or `copy` from Task 5.
- Remove the old update-check and start_update UI code and their i18n keys.
- **Accessibility** matches package 1: labelled controls, keyboard reachable, and focus not lost after actions.

- [ ] **Step 1:** Write a Rust test, `ui_source_keys_exist`. The existing i18n scan likely covers it already; extend the scan if `source.js` needs it.
- [ ] **Step 2:** Implement. Extend the browser mock used in package 1 with source data: a release list, branches, prerequisites, and a fake job that streams lines.
- [ ] **Step 3:** `cargo test` and `cargo build --release` pass with 0 warnings. Take screenshots of the card in Release mode, the card in Branch mode, and a job running, at 960 px and 480 px. Save them in the scratchpad `ui-shots` folder as 20-*.png.
- [ ] **Step 4:** Commit `feat: Quelle card, source update banner and job panel`.

### Task 7: Settings in the user's language, visible defaults, reset, translated log

Added 2026-12-08 from user feedback on the installed launcher: game setting labels and descriptions show in English although German is chosen; "Standard" does not say which value is really in effect; there is no button to go back to the default; the log ("console") in the launcher should follow the chosen language.

**Files:**
- Create: `tools/import-larp-locales.py`, `ui/larp-settings-i18n.js` (generated, committed)
- Modify: `ui/app.js`, `ui/index.html`, `ui/i18n.js`, `ui/style.css`, `src/i18n.rs` (tests), `src/build.rs` / `src/source.rs` / `src/procs.rs` (child-process language), `README.md` (one line on regenerating)

**Interfaces:**
- Consumes: `fieldText(id)`, `makeControl(s, id)`, `labelField(id)`, `VALUE_KEYS`, `appendLog(line)`, `jobDone(p)` in `ui/app.js`; `procs` line streaming; the `lang` already passed to build/install code.
- Produces: `window.LARP_SETTING_TEXT = { <lang>: { <settings.ini key>: { label, about } } }` for the launcher's languages `de, en, es, fr, pt-BR`; a per-field reset control; a per-card "all to default" action.

**Decisions (controller rulings):**
1. **Texts come from larp itself.** larp ships its own translations of every setting (`locales/<lang>.json`, keys `setting.<key>.label` and `setting.<key>.about`, 102 settings, GPL like the launcher). `tools/import-larp-locales.py <larp-source-dir>` reads `locales/{de,en,es,fr,pt-BR}.json` read-only and writes `ui/larp-settings-i18n.js` with a header comment naming the larp commit (`git -C <dir> rev-parse --short HEAD`, read-only) and the date. `fieldText(id)` order for game settings: launcher's own label key (existing `labelKeys`) → `LARP_SETTING_TEXT[lang][key]` → `LARP_SETTING_TEXT.en[key]` → settings.ini title/help. Search text includes both the translated and the settings.ini text, so English search words still find a field.
2. **What "Standard" means is shown.** The default option reads `Standard (<effective>)` where the effective value is known:
   - larp's own options: the value from larp's `Target::layer_default` (crates/larp-game/src/settings.rs) mapped by settings.ini key and translated through `ui/i18n.js` (e.g. Reflex → "an", upscaler → "DLSS, sonst FSR", scale → "Leistung").
   - the game's own fields: larp does not store the game's value anywhere the launcher can read (checked: no export in larp-game). Spend at most a short look at larp's source for a readable file holding the title's current values; if none exists, the option reads `Standard (Wert des Spiels)` and the field's help line adds one translated sentence: the game decides this value itself, change it in the game's menu or pick a value here to override it.
   - Values the launcher's recommendations would set are not "defaults"; do not mix them in.
3. **Reset.** Each field whose current (pending) value is not `default` shows a small reset button (↺, translated tooltip "Auf Standard zurücksetzen") that sets the pending value to `default` like any edit (marked changed, saved with Save, undone with Discard). Each settings card gets "Alle auf Standard" which asks for confirmation (count of fields that change) and then sets them pending. Start options without a `default` word reset to their documented default from the existing option table; fields with no known default get no button.
4. **Log language.** Every line the launcher itself writes to the log, toast or status is an i18n key (audit `ui/*.js` and `emit_line` / `on_line` callers for hard-coded text). Output of git, cargo and PowerShell scripts is shown as the programs write it, dimmed, and once per job a translated note says so. For git child processes set `LANG`/`LC_ALL` to the UI language (`de_DE.UTF-8`, `fr_FR.UTF-8`, `es_ES.UTF-8`, `pt_BR.UTF-8`, `en_US.UTF-8`) and `LANGUAGE` likewise, so Git for Windows prints its own translated messages; never parse git's human-readable output (parsing uses plumbing/porcelain formats only — verify every existing parse still uses one, or force `LC_ALL=C` for those calls).

- [ ] **Step 1: Tests first** in `src/i18n.rs`: `larp_setting_texts_cover_fixture` (every key of `tests/fixtures/settings-v1.2.3-default.ini` that has a larp translation has `label` and `about` in all five languages; at most 5 keys may be missing in total, listed in the failure), `larp_setting_texts_header_names_commit`, `reset_and_default_keys_exist` (new UI keys in all languages), plus a JS-free check that `ui/index.html` loads `larp-settings-i18n.js` before `app.js`.
- [ ] **Step 2: Import script and generated file.** Run it against `%USERPROFILE%\source\larp-daily` (read-only; no git command that changes it).
- [ ] **Step 3: UI** for decisions 1–3; screenshots `ui-shots/30-settings-de.png` (German labels, `Standard (…)`, a reset button), `31-reset-all-confirm.png`.
- [ ] **Step 4: Log language** for decision 4, with a test that git commands used for parsing run with `LC_ALL=C` or a porcelain format.
- [ ] **Step 5:** `cargo test`, `cargo build --release` with 0 warnings; commit.

### Task 8: First-time install (no larp yet)

Added 2026-12-08 from user feedback. The user wants to start the launcher on a PC where larp was never installed. Today the launcher only updates an existing larp folder: `set_larp_dir` and `job_precheck` refuse a folder without `bin\larp.exe`. larp's own first-run steps (from its README.txt and `bin\configure.ps1`) are: extract the FULL zip into a folder, write `game-dir.txt` with the game folder (the one with `game_scarlett_master.exe`), then start. The first start compiles shaders.

**Files:**
- Modify: `src/paths.rs`, `src/main.rs`, `src/install.rs` (+ tests), `src/launch.rs`, `ui/index.html`, `ui/app.js`, `ui/source.js`, `ui/i18n.js`, `ui/style.css`, `README.md`, `CHANGELOG.md`
- Create: `src/gamedir.rs` (+ tests)

**Decisions (controller rulings):**
1. **No larp yet** means that the chosen (or default) larp folder has no `bin\larp.exe`. `get_state` reports `installed: false`. Default folder: keep the configured one. With none configured, keep `%LOCALAPPDATA%\CNF-Larp-v1.2.3` if it is a larp folder. Otherwise the new default is `%LOCALAPPDATA%\Larp`, which matches the zip's root folder name.
2. **Welcome state in the UI** while `installed` is false:
   - The banner shows a translated welcome: "larp ist noch nicht installiert – wähle unten eine Version und installiere sie."
   - SPIELEN is disabled, with the reason "Erst larp installieren".
   - Recommended settings, the settings cards, the controls card and the crash panel are hidden.
   - The system check shows only the hardware rows, without the "package incomplete" errors.
   - The Quelle card is the main place:
     - The larp folder row shows the target folder with "Ändern" and "Ordner wählen …" (dialog plugin, folder picker).
     - Release mode is preselected.
     - Branch mode is disabled, with the note "Zuerst ein Release installieren, danach kannst du auf Branch wechseln."
     - The install button reads "larp installieren". It always uses the FULL package of the selected release, which defaults to the newest non-test release of the effective line.
3. **Target folder rules** (`set_larp_dir` and fresh install):
   - Accepted: a larp folder; a folder that does not exist yet but whose parent exists; an empty folder.
   - Refused, with a translated message: a non-empty folder that is not a larp folder. Example: picking Documents must never dump larp into it.
   - Refused: a path inside the game folder, or inside Program Files / Windows.
   - The fresh install creates the folder.
4. **Fresh install engine:**
   - `install_zip` with an empty or missing target extracts the FULL zip.
   - No backup is made: there is nothing to back up, so `has_previous` stays false, no manifest is written, and Restore is not offered.
   - The disk-space check counts the extracted size.
   - The per-folder job lock is taken once the folder exists. Create the folder first, then lock.
   - If the install fails or is cancelled, the folder is left as it was before: delete what this job created, but only if the folder did not exist or was empty before.
   - `job_precheck` allows a fresh target for release installs only. Builds still need a larp folder.
5. **Game folder (configure step), new module `src/gamedir.rs`:**
   - `detect_game_dirs() -> Vec<PathBuf>` looks for `game_scarlett_master.exe`. It checks, on every fixed drive: `<d>:\Games\*` and `<d>:\XboxGames\*`, then `Program Files`, `Program Files (x86)` and the Steam libraries listed in `steamapps\libraryfolders.vdf`, plus each folder's `game` and `Content` subfolders. It descends at most 3 levels and never recurses through a whole drive.
   - `set_game_dir(path)` validates that the exe is there and writes `game-dir.txt` the way `configure.ps1` does: the resolved full path, UTF-8, plus CRLF.
   - New commands: `detect_game_dirs` and `set_game_dir`.
   - After a fresh install, and any time `game_check` fails, the UI shows a "Spielordner" row:
     - With exactly one found folder, it is offered prefilled with a "Übernehmen" button.
     - With several, a select.
     - With none, "Ordner wählen …".
     - The row also says which folder is set now.
   - SPIELEN stays disabled until the game folder is set.
6. **After a fresh install:**
   - Reload everything and leave the welcome state.
   - Show a translated note that the first start compiles shaders and can take 10–60 minutes.
   - Show the game folder row if no game folder is set.
   - Then the normal UI.
7. **README and CHANGELOG:**
   - Requirements no longer say an existing larp install is needed.
   - The README gets a short first-start walkthrough: download the exe, start it, pick a version, install, pick the game folder, play.

- [ ] **Step 1: Tests first:**
  - `set_larp_dir` accepts missing, empty and larp folders, and refuses a non-empty other folder, the game folder and Program Files.
  - A fresh `install_zip` into a missing folder: the files are there, there is no `bin\previous`, and no manifest.
  - A failed or cancelled fresh install leaves no folder behind, and an empty folder stays empty.
  - `job_precheck` allows a fresh target for release installs and refuses it for builds.
  - `detect_game_dirs` finds a fake game in temp trees, including a Steam `libraryfolders.vdf`, and respects the depth limit.
  - `set_game_dir` writes exactly what `configure.ps1` would write, refuses a folder without the exe, and its output round-trips through `launch::game_exe`.
  - `get_state.installed` is false for a fresh folder.
  - New i18n keys exist in all 5 languages.
- [ ] **Step 2: Backend.**
- [ ] **Step 3: UI.** Extend the mock with a fresh state and a fake install job. Screenshots `40-welcome-de.png`, `41-fresh-installing.png`, `42-game-dir-de.png`, `43-after-install.png`, at 960 px; also `40-welcome-480.png`.
- [ ] **Step 4:** `cargo test`, `cargo build --release` and `cargo clippy --all-targets` with 0 warnings. Commit.

### Task 9: Mods card (curated mod installer)

Added 2026-12-08 from user request, with a screenshot of another launcher's "Auto Mod Installer" as the model. The user wants two mods offered, so they can choose whether to install them:
- WorldSmith Trainer VI, https://github.com/worldsmithh/WorldSmithTrainerVI (GPL-3.0)
- MFG Unlocker, https://github.com/dashdogy/MFG-Unlocker (MIT)

This replaces the v2 design's "no built-in download catalog" for these two mods only: the user asked for it directly. larp loads `.dll` and `.asi` files from `<install>\mods\` at start (`LARP_NO_MODS=1` skips them).

**Files:**
- Create: `src/mods.rs` (+ tests), `ui/mods.js`
- Modify: `src/main.rs`, `src/paths.rs` (state), `ui/index.html`, `ui/app.js`, `ui/i18n.js`, `ui/style.css`, `README.md`, `CHANGELOG.md`

**Decisions (controller rulings):**
1. **Catalog.** A fixed list compiled into the launcher, `mods::CATALOG`. It is not fetched from the network. Each entry has:
   - id, name, repo (owner/name), license
   - a translated description key
   - the GPU requirement: `nvidia_only` is true for MFG Unlocker
   - an install recipe
2. **Install recipes.** They are data-driven, not scripts. The launcher never runs a mod's .cmd, .ps1 or .exe.
   - **worldsmith:** release asset `worldsmith.dll` → `<install>\mods\worldsmith.dll`. Verify it against the API's `digest` sha256. The mod keeps its settings in `%LOCALAPPDATA%\worldsmith`, which the launcher never touches.
   - **mfg-unlocker:** the release asset `MFGUnlocker-v*.zip`. Verify the zip against its `digest`, and also against `SHA256SUMS.txt` when that file is present. Find `MFGUnlocker.dll` at any depth in the zip and write it as **`<install>\mods\winmm.dll`**. Copy nothing else. This follows the community practice set by AmericasLauncher (GPL-3.0, `MainWindow.MfgUnlocker.cs`), where the zip's DLL becomes `winmm.dll` in the runner's mods folder.
     - If a `winmm.dll` is already in `mods\` and was not recorded as ours, refuse with a translated message. Never overwrite a foreign file.
     - The docs of MFG Unlocker do not list larp, so mark it **experimental** in the UI ("Experimentell unter larp").
     - Never copy it next to `larp.exe` or into the game folder.
   - **Older versions:** each mod also offers "Ältere Version …", a select of up to 30 releases that have the matching asset, so a user can step back. This idea also comes from AmericasLauncher's "Install old".
   - Downloads reuse the release download code: github.com only, host allow-list, size and sha256 checks. Zip extraction is zip-slip safe.
3. **State.** Per install key, in launcher.json: the installed mod id, the release tag and the list of files written, with their sha256.
   - **Delete** removes exactly those files, and only if their sha256 still matches. A changed file is kept and reported.
   - **Installed** means: the recorded files exist. A `worldsmith.dll` the user put there by hand is shown as "manuell installiert (Version unbekannt)", and Delete still offers to remove it, with a confirmation.
4. **Card "Mods".** It sits below the Quelle card, and only when larp is installed. For each catalog entry:
   - name and description
   - an "Experimentell" badge for MFG Unlocker, and "Nur NVIDIA"
   - status: not installed / installed `<tag>` / update available `<tag>`
   - buttons: Installieren (or Aktualisieren), Nach Updates suchen, GitHub (opens the repo URL through a fixed-URL opener), Löschen
   
   Below the entries, a red warning box, translated: "Mods sind Sache ihrer Autoren. Prüfe die GitHub-Seite jedes Mods selbst und installiere nur, was du vertraust." Also one line listing other `.dll` and `.asi` files found in `mods\` (count and names), without managing them.
   - "Nur NVIDIA": on a non-NVIDIA GPU (`hardware_info` vendor), Install is disabled, with the reason shown.
   - Install, update and delete are refused while larp runs. They use the job slot and folder lock like other jobs, and the log panel shows their lines.
   - Update check: when the card opens and on "Nach Updates suchen", get the latest non-draft, non-prerelease release from the GitHub API. Use the existing release-cache and rate-limit protection (30 s floor).
5. **Start without mods.** A one-time checkbox "Ohne Mods starten" on the start card sets `LARP_NO_MODS=1` for that start only.

- [ ] **Step 1: Tests first:**
  - catalog sanity: repos, ids and recipes
  - recipe resolution from a fixture release JSON for each mod, including the newest tag and the asset match
  - mfg zip extraction: only the allowed files, zip-slip refused
  - install into a temp larp: files present, state recorded
  - delete: only the recorded files with a matching hash; a changed file is kept
  - a manual worldsmith.dll is detected
  - nvidia_only is refused on AMD
  - LARP_NO_MODS is set in the start env only when asked
  - new i18n keys in all 5 languages
  - One live `#[ignore]` test downloads each mod's asset into temp and verifies its sha256.
- [ ] **Step 2: Backend.**
- [ ] **Step 3: UI.** Extend the mock. Screenshots `50-mods-de.png` (both mods, one installed with an update available), `51-mods-amd.png` and `52-mods-480.png`.
- [ ] **Step 4:** `cargo test`, `cargo build --release` and `cargo clippy --all-targets` with 0 warnings. Commit.

### Task 10: Sidebar menu (pages instead of one long scroll)

User feedback 2026-12-08: "es ist recht unübersichtlich. Kannst du ein Menü erstellen, wie bei Americas Launcher?" AmericasLauncher has a fixed left sidebar (logo + name at the top, nav items with icons, active item highlighted with an accent bar, version and language picker at the bottom) and one page per item in the content area.

**Files:** `ui/index.html`, `ui/style.css`, `ui/app.js` (or a new `ui/nav.js`), `ui/i18n.js`, touched callers in `ui/source.js`, `ui/crash.js`, `ui/mods.js`, `ui/recommend.js`; Rust UI tests that read `ui/` files via `i18n::ui_file`.

**Layout (decided):**
- Left sidebar, fixed width ~220px, full height: brand ("larp" logo + "Launcher") on top; nav items; bottom block with the larp build pill, the launcher version (`larp Launcher 0.3.0`, from the same source as the window title), and the existing language picker (moved from the header, opening upward).
- Pages, one visible at a time, each a container of the EXISTING cards (move markup, do not rewrite cards):
  1. `start` — "Start": `game-card` (first install / game folder), `crash-panel`, the play card (`.hero`).
  2. `source` — "Quelle": `source-card`.
  3. `mods` — "Mods": `mods-card`.
  4. `settings` — "Spiel-Einstellungen": `controls-card`, display card, graphics card (and the settings search if it belongs to them). The "Empfohlene Einstellungen" button (`rec-btn`) moves into this page's head.
  5. `system` — "System": `syscheck`.
- The `banner` (update status, commit list, job log with cancel) stays OUTSIDE the pages, pinned at the top of the content area on every page, so a running job is always visible.
- Each page has a page title (h1) and a one-line muted subtitle, like AmericasLauncher's "Welcome to …" header. Start's subtitle says what the launcher does.
- Nav items: inline SVG icons (no new assets/deps), `<nav aria-label>` with `<button>`s, `aria-current="page"` on the active one, visible focus ring, Up/Down arrow keys move between items. Accent bar on the active item using the existing accent colour.
- Not installed (no larp yet): Quelle, Mods and Spiel-Einstellungen are disabled with a tooltip/`title` saying larp must be installed first (via the existing `setBlocked` pattern if it fits); Start and System stay available; the app opens on Start. Installed: app always opens on Start.
- A small dot/badge on "Quelle" when the banner reports an update is available; a dot on "Start" when the crash pill would show.
- Every existing jump (banner "goto source" button, crash pill, `scrollIntoView`/`focus()` targets in source.js/crash.js/mods.js, recommend dialog return focus, any heading focus with tabindex=-1) must first switch to the page that contains the target. One function `showPage(id, {focus})` does it; nothing else toggles page visibility.
- Narrow window (< 760px): sidebar collapses to icons only (labels visually hidden, still in the accessible name).
- New i18n keys `nav.start`, `nav.source`, `nav.mods`, `nav.settings`, `nav.system`, `page.<id>.title`, `page.<id>.sub`, `nav.needs_install` in all 5 UI languages; natural German.
- Header bar at the top is removed (its contents move to the sidebar / pages). Window title unchanged.

**Tests:** existing UI tests keep passing (update ids/paths they assert); add a Rust UI test asserting every `data-page` container exists for the 5 ids, every nav button targets an existing page, and every new key exists in all locales. Update the HTML mock and take screenshots of each page (installed and not-installed) in the scratchpad `ui-shots` folder.

### Task 11: Branch selectable on first install

User feedback 2026-12-08: "wieso muss ich erst ein Release herunterladen, um dann erst die Branch-Version auswählen zu können? Die sollte gleich von Anfang an wählbar sein, weil man baut es ja dann aus der Source."

Background: a branch build (`build::copy_outputs`) only produces `bin\larp.exe` and `bin\shader-replace\`; every other file of a working larp folder (bin scripts, configure, runtime DLLs, data) comes from a release package. So a branch install on an empty folder = base release package + build on top. The launcher does both in ONE job; the user just picks Branch.

**Decided:**
- Fresh state (no larp yet): Branch mode is selectable like Release. Remove `fresh.branch_note` ("Zuerst ein Release installieren …") in all languages.
- With Branch chosen in the fresh state, the card says in one muted line that the launcher first fetches the base files from the newest release of the line and then builds the branch on top (wording natural German; all 5 languages). Button text: "larp installieren" stays.
- One job, in this order: (1) build prerequisites check (`build::check_prereqs`) and branch existence (`remote_tip`) BEFORE any download — if anything is missing, nothing is downloaded and the existing prereq hints show; (2) fresh install of the FULL package of the newest non-test release of the effective line into the target (existing Task 8 engine, sibling staging, game-dir.txt etc. unchanged); (3) the normal branch build + `copy_outputs` into that folder; (4) save source = Branch in launcher.json only after (3) succeeds.
- Failure or cancel during (3): the folder keeps the working release install from (2) (do NOT delete it), the source stays Release, and the job ends with a translated error saying larp is installed as release <version> and the branch build failed / was cancelled, and that "Bauen" can be retried. Failure or cancel during (2): behaves exactly as Task 8 today (no folder left behind).
- `job_precheck` allows a fresh target for this combined job; plain builds on a missing folder are still refused.
- Progress/log shows both phases with translated step lines.

**Tests:** fresh + Branch with missing prereqs → no download attempted, no folder created; fresh + Branch success path (fake git/cargo/zip as existing tests do) → release files present, larp.exe from build, source Branch saved; build failure after base install → folder kept, source Release, error text names the release; precheck still refuses a plain build on a missing folder; i18n: `fresh.branch_note` gone, new keys in all languages. Update mock + screenshots.

### Task 12: Uninstaller ("alles wieder deinstallieren")

User request 2026-12-08: "es braucht einen Uninstaller, der alles wieder deinstalliert."

Inventory of what the launcher + larp leave on a PC (from the 2026-12-08 reset of the user's machine and larp's docs):
1. The larp folder (`paths` / launcher.json / `LARP_LAUNCHER_DIR`; default `%LOCALAPPDATA%\CNF-Larp-v1.2.3` or what Task 8 created) — bin, cache, logs, mods, mfg, data, options.ini, bindings.ini, *.cmd, BUILD*.txt, `.larp-launcher.lock`; plus leftover sibling staging folders `.<name>.larp-launcher-new` with the launcher's marker.
2. **Saves live inside it:** the launchers set `LARP_DATA_DIR` to `<larp folder>\data`; profile `data\<titleid>\saves` and `storage` (larp docs/faq.md §8). Also `%LOCALAPPDATA%\larp\` (larp's default data/cache root when the env is unset).
3. `%LOCALAPPDATA%\larp-launcher\` (build checkout / cargo target).
4. `%APPDATA%\larp-launcher\` (launcher.json, cache).
5. `%LOCALAPPDATA%\local.larp.launcher\` (WebView2 data; in use while the launcher runs).
6. A `larp Launcher.lnk` shortcut on the Desktop / Start menu, only if it points to this launcher exe.
7. The launcher exe itself.
NEVER touched: the game folder (`game-dir.txt` lives inside the larp folder), anything not on this list, Git/Rust/VS Build Tools the user installed.

**Decided:**
- Entry point: a "Deinstallieren" section at the bottom of the System page (Task 10), red outlined button "larp deinstallieren …". Available installed or not (it cleans whatever exists).
- Dialog (same modal pattern as the other confirms, focus-trapped, Esc cancels) lists each item that EXISTS with its path and size (computed in the background; "wird berechnet …" while running), each with a checkbox, all on by default except:
  - "Spielstände behalten" — a separate checkbox, ON by default: before deleting, `data\` of the larp folder and `%LOCALAPPDATA%\larp\data` (if present) are MOVED (same volume: rename; else copy+verify+delete) to `%USERPROFILE%\Documents\larp Spielstände\<yyyy-mm-dd HH-mm>\`; the final message shows this path with an "Ordner öffnen" button.
  - "Launcher selbst auch löschen" — ON by default.
- Clear wording that deletion is permanent (not the recycle bin — the folders can be tens of GB), and a confirm button "Endgültig löschen". Refuse while larp runs or a launcher job runs; take the per-folder lock.
- Safety: delete only a larp folder that is recognised as one (BUILD.txt or bin\larp.exe or the launcher's manifest/marker present) and that does NOT contain `game_scarlett_master.exe`; never follow junctions/symlinks (remove the link itself, not the target); refuse drive roots, the user profile root, Windows, Program Files, and any path that is a parent of the game folder from game-dir.txt. Staging leftovers only with the launcher's marker.
- Items in use by the running launcher (5, 7, and 4 if locked) are removed after exit: the launcher writes a small cleanup script to `%TEMP%`, starts it hidden and detached (waits for the launcher PID to exit, retries a few times, deletes the listed paths, then itself), then the launcher closes itself after showing "Deinstallation abgeschlossen – der Launcher schließt sich jetzt." Only paths from the confirmed list go into that script, each quoted.
- Partial failure: keep going with the other items, then show a list of what could not be removed and why (translated), with the path to delete by hand. Launcher does not close in that case unless the user clicks "Schließen".
- Log lines translated; all strings in all 5 languages; natural German.

**Tests (temp dirs, never real paths):** inventory finds only existing items; refuses a folder holding `game_scarlett_master.exe`, a drive root, the profile root, a parent of the game folder; a junction inside the larp folder is unlinked and its target survives; saves moved to the chosen Documents path (fake profile root) with content intact before the folder is deleted; save-move failure aborts the whole uninstall before anything is deleted; staging folder without marker is kept; cleanup script contains only confirmed paths, quoted; shortcut removed only when its target is this exe. UI mock + screenshots of the dialog (de, 960 px and 480 px).

### Task 13: Game settings before the first game start

User question 2026-12-08: "Können diese Optionen nicht im Voraus von larp ausgelesen und dann bearbeitet werden?"

Finding (larp source, `crates/larp-hle/src/settings.rs` `load`): larp writes `settings.ini` with `file::default_text()` only when the file is MISSING; an existing file is parsed as is, every key it lacks uses larp's default (`wanted: None`), unknown keys are only warned about and ignored. So a settings.ini holding just the keys the user changed is valid input for larp.

**Decided:**
- When `<larp>\data\7952987A\settings.ini` does not exist, the Spiel-Einstellungen page shows the settings anyway, from the launcher's known key table (the same data Task 7 uses for labels/abouts/`Standard (…)` values and `add_known_choices`), every row at "Standard (<effective value>)".
- Saving creates settings.ini (durable write, refuse while larp runs) containing only the changed keys, each in the section larp's `default_text()` puts it in, in larp's `key = value` format. On the first start larp keeps that file and uses its defaults for the rest.
- Settings whose choices only exist after larp ran (e.g. the resolution list, anything the current code fills from the existing file and cannot know otherwise) stay disabled before the first start with the existing translated hint; everything else is editable. The implementer lists in the report which keys fall in which group and why.
- Remove/adjust `settings.unavailable`, `display.game_later`, `rec.no_game` texts so they only appear for the keys that really need a first start. "Empfohlene Einstellungen" applies to the editable keys before the first start too.
- Reset-to-default before the first start removes the key from the new file (or doesn't create the file if nothing is left).

**Tests:** no settings.ini → page lists the known keys with defaults; saving one change creates a file with exactly that key in the right section; larp-style parse of that file (use the launcher's own parser) yields the value; reset of the only key leaves no file / an empty one as decided; first-start-only keys stay disabled; refuse while larp runs. Mock + screenshot (de) of the page before the first start.

### Task 14: Own mods from GitHub, and "Nach Updates suchen" for mods

User request 2026-12-08: "Kannst du noch hinzufügen, dass man eigene Mods hinzufügen kann per Git? Und ein Check-for-updates-Button."

larp's loader (`apps/larp/src/mods.rs`) loads every `.dll`/`.asi` directly in `<larp>\mods` (one `read_dir`, no subfolders).

**Decided — own mods:**
- Mods page: below the curated list, "Eigenen Mod hinzufügen": a text field for a GitHub repository address (`https://github.com/<owner>/<repo>` or `owner/repo`; reuse the existing repo-URL validation and its translated error) and a "Hinzufügen" button.
- The launcher reads that repo's releases (same releases code and `MAX_RELEASES` as the curated mods) and shows the newest release with its assets that are `.dll`, `.asi` or `.zip`. If several fit, the user picks one (plain select + install button, the Task 9 I1 pattern). A zip installs every `.dll`/`.asi` at its top level (none → translated error listing what is inside; existing zip safety rules: no traversal, no links, size cap).
- Checksum: use GitHub's asset `digest` when present and SHA256SUMS(.txt) when present, exactly as for curated mods. With neither, the confirm dialog says clearly that the file cannot be checked and needs an explicit tick "Ich vertraue diesem Mod" before "Installieren" is enabled.
- Target `mods\<file name from the release>`; all Task 9 safety rules apply (never overwrite a file the launcher did not install — refuse with the existing message; record name+hash; delete removes only recorded files; repair path). The repo is saved in launcher.json as a custom mod entry (owner/repo, chosen asset name pattern, installed tag) so it survives restarts and gets update checks.
- Custom entries show in the list like curated ones, with the repo owner/name, the installed version, a "GitHub" link, a "Eigener Mod" badge, and Delete / "Aus Liste entfernen" (remove deletes the recorded files first, after a confirm).
- The curated mods cannot be added again as custom (detect same owner/repo, translated hint).
- The existing warning ("Mods sind Sache ihrer Autoren …") is shown next to the add field.

**Decided — "Nach Updates suchen":**
- A button in the Mods page head: checks every installed mod (curated and custom) against its releases (newest non-prerelease that has the required asset; for curated respecting their digest rules), shows per row "Update verfügbar: <tag>" with an "Aktualisieren" button (same install path = replace a file the launcher installed, after confirm) or "Aktuell". One request per repo, errors per row (translated), no automatic install. The page also runs this check once when it is first opened per launcher session (no timers).
- The sidebar "Mods" item gets the update dot when any update is available (same badge mechanism as Quelle).

**Tests:** repo-address parsing (both forms, bad input); asset selection (single, several, none suitable); zip with several top-level dlls, nested-only dlls (error), traversal entry (refused); missing-digest path requires the trust flag (backend refuses without it); install into mods\ refuses an existing foreign file; launcher.json round-trip of custom entries; update check marks newer tag, ignores prereleases, handles a repo error per row; duplicate of a curated repo refused. Mock + screenshots (de): add flow, pick asset, no-checksum confirm, update available.

**Task 14 addendum — launcher self-update (user: "Ja, auch Launcher"):**
- One "Nach Updates suchen" button in the sidebar foot (next to the version) checks everything at once: larp (the existing update check behind the banner), all installed mods (above), and the launcher itself. The Mods page keeps its own button for mods only. On launcher start the launcher check runs once automatically (no timers), like the larp check.
- Launcher check: newest non-prerelease of `https://github.com/jonathansigg/larp-launcher` (constant), compared as semver with `CARGO_PKG_VERSION`. Assets as the release workflow publishes them: `larp-launcher-v<X.Y.Z>.exe` and `larp-launcher-v<X.Y.Z>.exe.sha256`. Both must exist; the exe must match the .sha256 (and the GitHub `digest` when present); otherwise no update is offered (translated reason in the log).
- When newer: the sidebar version line shows "Update verfügbar: v<X.Y.Z>" and an "Aktualisieren" button; a confirm shows the version and a link to its release notes on GitHub.
- Update: download to `<exe dir>\.larp-launcher-update.exe` (https://github.com only, size cap, sha256 checked), refuse while a launcher job or larp runs, then rename the running exe to `<name>.old` (allowed on Windows), rename the download onto the original name, start it, and close this instance. On startup the launcher deletes a `<own name>.old` next to itself. Any failure before the swap leaves the current exe untouched; a failure during the swap renames the .old back. If the exe dir is not writable, open the release page in the browser instead and say so.
- Tests: semver compare (0.3.0 < 0.3.1 < 0.10.0, prerelease ignored); asset pair required; sha mismatch → no offer; swap logic on temp dir files (success, failure mid-swap restores); `.old` cleanup only removes the file with the launcher's own name + `.old`.

#### Task 14 addendum — VISE as a curated bundle mod

VISE (https://github.com/letilav0/VISE, MIT) is a script extender, not a single dll, so it gets its own catalogue entry type `bundle` next to the existing single-file mods.

- Source: newest non-prerelease of `letilav0/VISE`, asset `VISE-Runner-Bundle-<X.Y.Z>-windows-x64.zip` plus `SHA256SUMS.txt`. The zip must match its line in SHA256SUMS.txt and the GitHub `digest` when present; otherwise not offered.
- Inside the zip everything is under one top folder `VISE-Runner-Bundle-<X.Y.Z>-windows-x64/`; it has `vise-bundle.json` (`schema: vise.bundle_manifest.v1`, `entry_proxy`, `core_library`, `bundled_plugins`, `preserved_user_files`). Read it; refuse an unknown schema.
- Install target: `<larp>\bin\` (next to larp.exe). Install exactly: `xinput1_4.dll`, `vise_core.dll`, `vise.ini`, `plugins\*.asi`, `profiles\*`, `scripts\**`, `mods\**`, `licenses\*`, `README.md`. Skip `Install-VISE.cmd`, `tools\`, `sdk\`, `SHA256SUMS.txt` (never run any of them). Each file is checked against the inner SHA256SUMS.txt before it is written; reject paths with `..`, absolute paths or drive letters.
- Record every written path + sha256 in launcher.json under the bundle entry.
- `preserved_user_files` (vise.ini, plugins/vise-menu-settings.json, plugins/vise-mnk.ini) and any file under `scripts\` or `mods\` whose current hash differs from the recorded one are user changes: kept on update and on removal (removal says which files stayed).
- A `xinput1_4.dll` in bin\ that is not recorded as ours: install only after a confirm, moving it to `xinput1_4.dll.vise-bak`; removal puts it back.
- larp release updates and source builds must not delete or overwrite recorded bundle files (extend the existing keep-list used for mods\/mfg\).
- UI: card text says it adds Luau scripts, a menu (F4 or Insert in game), and that "Ohne Mods starten" does NOT switch it off (it loads through xinput1_4.dll); the card has its own on/off switch which renames `xinput1_4.dll` ↔ `xinput1_4.dll.off`. Links: GitHub repo and https://portwatch-vi.xyz/mods/ (mod catalogue).
- Update check: same as other mods (version from the release tag vs. recorded version).
- Tests (temp dirs, a fixture zip built in the test): install writes the listed files only; traversal path rejected; sha mismatch aborts with nothing written; update keeps a changed vise.ini and replaces an unchanged one; foreign xinput1_4.dll → .vise-bak and restored on removal; on/off switch rename; release-update keep-list includes recorded bundle files.
