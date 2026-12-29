# Development notes

What is not obvious from the code. Each source file starts with a comment that describes it in detail; this is the map.

## Code map

`src/main.rs` holds the Tauri commands; the logic is in one module per topic, its tests in `<module>_tests.rs`. `ui/` has roughly one JS file per card or page, loaded by `ui/index.html`.

| Topic | Backend (`src/`) | UI (`ui/`) |
| --- | --- | --- |
| Install, update, releases | `install`, `releases`, `update`, `source`, `joblock` | `source.js` |
| Build larp from a branch | `build` | `source.js` |
| Several installations | `installs` | `installs.js` |
| larp-more-better, the second engine (on Linux also its setup and Proton start), and the choice of the engine | `lmb`, `lmb_linux`, `lmb_tools`, its commands, `selected_engine` and `set_engine` in `main.rs` | `lmb.js`: card `#lmb` and the tiles on the Engine page (its id is still `source`), the list of its releases, the switch beside PLAY; `body.engine-lmb` in `style.css` hides what is larp's |
| larp-more-better's settings and presets | `lmb_settings`, `lmb_presets` | `lmbsettings.js`, `lmb-texts.js`, `#lset` on the Settings page |
| Shared saves of both engines; common settings and recommendations for larp-more-better | `share`, `share_settings`; commands in `share_pages` | `share.js`: card `#share-card` on the Backup page, `#share-modal`, buttons on the Settings page |
| Mods, Controls and Backup of larp-more-better | `lmb_mods`, `lmb_controls`, `lmb_backup`; commands in `lmb_pages`; its Drive files in `gdrive` (`*_lmb`) | `lmbpages.js`: cards `#lmods`, `#lbackup`, `#ldrive`; `controls.js` edits the mapping of either engine (`ctl.source`) |
| Building larp-more-better from a branch | `lmb_build`, on Linux with the toolchain of `lmb_cross` and `src/lmb_cross/` (clone through `build`, install through `lmb::install_zip`), `lmb_set_source` and `start_lmb_build` in `main.rs` | `lmbbuild.js`, inside card `#lmb` |
| Start the game, prepare shaders | `launch`, `prepare`, `procs` (find and stop larp), `stuck` (a larp Windows cannot remove), `gamedir`, `gamepads` | `app.js`, `prepare.js`, `gamepads.js` |
| Screen the game opens on (Windows) | `screen` | `screen.js`, `rendersize.js` |
| Settings | `settings`, `stores`, `ini`, `options`, `firststart`, `titlevalues` | `app.js`, `titlevalue.js`, `larp-settings-i18n.js` (generated), `setting-texts-extra.js` |
| Key mapping | `controls` | `controls.js` |
| Recommendations | `recommend` (hardware), `adapted` (learned from logs, per installation) | `recommend.js` |
| Mods, VISE, load order | `mods`, `custom_mods`, `modhost`, `modgit`, `catalog`, `bundle`, `vise_scripts`, `loadorder` | `mods.js`, `catalog.js`, `loadorder.js` |
| Backup | `backup`, `gdrive`, `cachebackup` | `backup.js`, `cachebackup.js` |
| Logs and performance | `logs`, `perf`, `presentmon`, `diag` | `logs.js`, `diag.js`, `console.js` |
| Crash, debug, issues | `crash`, `nvheap`, `debugmode`, `issue`, `known_crashes.json` | `crash.js`, `debugmode.js` |
| AI help | `aiagents`, `aifix`, `aihelp`, `ai/` | `aiagents.js`, `aifix.js`, `aihelp.js` |
| PC checks, runtimes | `hardware`, `pagefile`, `rebar`, `runtimes` | `syscheck.js`, `pagefile.js`, `rebar.js`, `runtimes.js` |
| Linux | `linux` (start through run.sh: `launch`) | `.windows-only` in `style.css` |
| Launcher itself | `selfupdate`, `uninstall`, `i18n`, `durable`, `paths` | `selfupdate.js`, `uninstall.js`, `i18n.js`, `langpicker.js`, `flags.js`, `nav.js` (pages), `cselect.js` (dropdowns) |

## Where things are stored

larp-more-better on Linux keeps its built tools, Proton prefix, start log and the logs of the last ten starts (`old-logs/<time>`) in `~/.local/share/larp-launcher/lmb`. The launcher never ships those tools: it builds them from upstream's source at the installed release's tag (chosen over shipping GPL binaries or requiring the Blood compiler).

- `launcher.json` in `%APPDATA%/larp-launcher`: the launcher's own preferences, including the list of installations. Trying things out: set `LARP_LAUNCHER_DIR` to a temp copy of larp; it forces the **larp** folder only, `launcher.json` stays the real one.
- larp's own files (`settings.ini`, `controls.ini`) are edited in place and shared with larp's F10 menu, so a change in one shows in the other. `stores.rs` says which option lives where. The old `options.ini` is only migrated.
- `<larp>\logs\play.log` is the source for the performance analysis; `<larp>\logs\launcher-last-run.json` holds the last run's start, end and exit code.
- `share.json` beside `launcher.json`: whether the saves are kept in step, and what both sides looked like at the last sync. Its backups are `backups/pre-share-<time>.zip` in the larp folder (importable on the Backup page) and `launcher-backups` of larp-more-better. While it copies there is `.launcher-share` in the data folder that receives; `launcher-share-kept-<time>` there holds saves found in the way of undoing a broken-off copy.
- larp-more-better: its folder is `lmb_dir` in `launcher.json` (suggested: `larp-more-better` beside the larp folder). Backups are in `launcher-backups\<time>\` inside that folder (saves, storage, achievements, settings, controls, save-backups, `lmb.toml`); the replaced files of a running update are in `.launcher-update-previous\` there. Removed mods are kept in `launcher-backups\mods\<time>\`. The downloaded zip goes to the launcher's download cache and is removed after the install.
- Saves: `data\<title>\saves` **and** `data\<title>\storage`. larp needs both; a backup always holds both.

On Linux: `launcher.json` is in `~/.config/larp-launcher`. larp's run.sh refuses a data or cache folder inside the larp folder, so both are where it puts them (`~/.local/share/larp/data`, `~/.cache/larp`, or what `~/.config/larp/linux.env` says), shared by all installations. Always go through `paths::data_dir` and `paths::larp_cache_dir`, never `install.join("data")`. Backups keep the names `data/...`.

## Build and test

```
cargo build --release
cargo test
cargo fmt
cargo clippy --all-targets -- -D warnings
python -I -m unittest discover -s tools/shots -p "test_*.py"
python -I -m unittest discover -s tools/ci -p "test_*.py"
python -I tools/demo/test_demo.py
node --check ui/<changed file>.js
```

`./install.sh` (Linux) and `install.cmd` (Windows) build and install for the current user. The Windows Start menu entry's name must stay the one `src/uninstall.rs` looks for.

- The Google Drive client comes from the environment variables `LARP_GOOGLE_CLIENT_ID` and `LARP_GOOGLE_CLIENT_SECRET` at build time (repository secrets in CI). Without them the build works and Drive shows as unavailable. Never print them.
- **Linux:** needs `webkit2gtk-4.1`, `gtk3` and `librsvg` (Arch names). Tests of Windows paths and tools are `#[cfg(windows)]`.
- For a test build while the installed launcher is running, use another target folder: `cargo build --release --target-dir target-rel`. Name test exes `larp Launcher X-testN.exe`.
- **Windows code checked on Linux** without mingw: `cargo check --tests --target x86_64-pc-windows-gnu` with a separate `CARGO_TARGET_DIR` and empty stand-ins for `x86_64-w64-mingw32-{gcc,g++,ar,windres,ranlib,dlltool}` in `PATH`. It checks types only; the tests run on Windows or in CI.
- **Asking Windows interfaces under Proton:** a small C program built with `clang --target=x86_64-pc-windows-msvc`, import libraries from `llvm-dlltool` and `lld-link` runs with `umu-run` in a `WINEPREFIX` of its own. That is how the HDR state of the screens was read, without larp.
- **CI** (`ci.yml`): own pushes can run on a self-hosted runner (label `larp-pc`) when the repository variable `LOCAL_RUNNER` is `true`. If that PC is off or runs Linux, pushes wait: set the variable to something else. Leaving it off also keeps the Windows cache filled: a pull request can only use caches of `master` or its own, and the local runner never saves one there, so with it on every pull request builds Windows from nothing. Pull requests skip the release build. Branches other than `master` and pull requests never use it. Linux is tested on `ubuntu-latest`.
- **Checks** (`ci.yml`): *Windows · test and build* (tests, Clippy for the Windows code, build), *Linux · test and build* (tests, the Python tools' tests, build), *Lint* (`cargo fmt --check`, Clippy with `-D warnings`, `node --check` on every `.js`, Python syntax, actionlint). The master ruleset requires checks by job **name**: renaming a job means changing the ruleset too. `pr-title.yml` checks that a pull request's title follows Conventional Commits (squash merge makes it the commit). `sources.yml` checks each morning and after changes to `src/source.rs` that `HOME_REPO` and `DEFAULT_REPO` answer (page, releases API, `git ls-remote`); it is not required, an outage there must not block work.
- **Formatting:** `rustfmt.toml` (width 140). The whole code base was reformatted once with the CI change (squash-merged, so blame shows that commit for many lines; `git log -L` or `git blame <commit>^ -- file` looks past it).

## Parallel work

1. `git worktree add -q -b feat/X ../larp-launcher-X master`, one subagent per worktree.
2. Tell each one to put logic into new files and keep hooks in shared files small.
3. `git merge --no-edit feat/X`. `CHANGELOG.md` conflicts almost always: keep both sides. Check by eye that nothing else conflicted.
4. Run all checks on the merged result, then `git worktree remove ../larp-launcher-X` and `git branch -d feat/X`.

## Release

1. `version` in `Cargo.toml` (first one), and a `## X.Y.Z` section at the top of `CHANGELOG.md`. That section becomes the release notes.
2. Roadmap: `ROADMAP.md`, `site/script.js` (EN, DE, de-CH), `tools/gen-roadmap.py` (EN, DE) and the image's alt text in `README.md` and `ROADMAP.md`. Then render:
   - `python -I tools/gen-roadmap.py en docs/images/roadmap.svg`
   - `python -I tools/gen-roadmap.py de site/assets/roadmap-de.svg`
   - `docs/images/roadmap.png` from the SVG with a headless Edge or Chrome: `msedge --headless=new --hide-scrollbars --window-size=1600,<height of the SVG> --screenshot=<path> <file URL of the SVG>`. A wrong height cuts or pads the picture.
3. `python -I tools/shots/make_shots.py` (about a minute; takes the version from `Cargo.toml`). Look at the pictures.
4. All checks (see above). Commit on a branch and open a pull request: the master ruleset requires review and the checks; the owner merges with admin rights after their ok.
5. On the merged `master`: `git tag -a vX.Y.Z -m "larp Launcher X.Y.Z"`, push the tag. `release.yml` builds and publishes; a tag with `-` becomes a prerelease.
6. Check the release: `larp-launcher.exe`, `larp-launcher-vX.Y.Z.exe` and a `.sha256` for each; compare the hash yourself (`sha256sum -c` may reject the file's format).
7. (On hold: larp's GitHub page answers 404 since 2026-12-15, nobody can read the post. larp's new home https://git.larpcity.xyz/larpcity/larp has no discussions.) Update the post [larpcity/larp discussion 4401](https://github.com/larpcity/larp/discussions/4401) (id `D_kwDOWH0Nxs4Ar6IF`): a new "What's new in vX.Y.Z" section above the previous one, with screenshots (`gh api graphql`, `updateDiscussion`). Add a short comment too (`addDiscussionComment`), because an edit alone does not bump it. Never a new post, except for something like v1.0.
8. If the PortWatch listing is live (see [portwatch/listing.md](portwatch/listing.md)): its version and release URL.
9. Update [STATUS.md](STATUS.md).

## Pitfalls

- **Screenshots on Linux** (`tools/shots`): set `SHOTS_BROWSER` to a Chrome/Chromium; as root it needs a small wrapper script that adds `--no-sandbox`. Without Segoe UI the pictures use the next font in the UI's stack (Inter), so they look slightly different from ones made on Windows. Redo all of them at once, not single ones, so they match.
- **GitHub Pages deploy** sometimes fails with "No artifacts named github-pages": `gh run rerun`.
- **Pull requests from a fork** to larp show no checks (`action_required`) until one of their maintainers approves the run. Another commit does not help. Many reviewers there are AI-assisted and comment on every commit; answer once per real point.
- **larp-more-better's folder is partly the user's:** the launcher writes only what the release's `release-manifest.json` names, never saves, `lmb.toml` (but for the settings in `lmb_settings`, see below), packs, mods, caches or the converted `larp.exe`, even if the manifest names them (`USERS` in `src/lmb.rs`). Files a new version no longer ships are removed. It refuses while the game or lmb's own window or setup runs, and a folder that overlaps a larp installation.
- **Which larp-more-better releases can be chosen:** those from 0.9.0 (`lmb::FIRST`) with their zip and a sha256. Upstream's source before v0.9.0 neither knows `release-manifest.json`, which `install_zip` needs, nor has the three setup tools that Linux builds from the tag. A release that is packed differently after all is refused before anything is changed.
  - `lmb_source.release_tag` holds a version the user took although a newer one was there; it counts only while that version is installed (`update_offered`), and taking the newest clears it.
  - Every install backs up saves and settings first, a downgrade too, and stops if it cannot. In upstream's source the save code (`xgamesave.rs`) is the same in v0.8.1, v0.9.0 and v0.9.1, so today a downgrade should keep saves readable. The one setting whose meaning differs is `graphics.movies`: `off` skips only the intro in 0.9.1, but all videos in 0.9.0, also those on TVs in the game.
  - `tools/` keeps the setup tools of one version only, so on Linux each change of version builds them again.
- **The two save layouts.** larp-more-better keeps a container as `<name>~<hash>/v<N>/` and, when it opens the saves, converts the older layout (a folder with one file per blob) and deletes the original; if both are there it deletes the older one unread. So `share` compares contents, not files, refuses a title with both or with anything it does not know, and copies versions only to a larp whose own folder already has some (whether an older larp reads them is not known). `saves` and `storage` always go together. This sync is the one exception to "only the selected engine's files are changed".
- **A save folder is no 8.3 name.** `install::safe_rel` refuses `NAME~1`, but only where the part before the dot has at most 8 characters: until 0.7.0 it also hit `<name>~<16 hex digits>` starting with a digit, and backups skipped those saves.
- **A first `lmb.toml` may hold a few keys only**; larp-more-better takes its defaults for the rest (read in its source, v0.9.1, not tried). It imports its old ini files only while there is no `lmb.toml`, so `share_settings::first_settings` writes one only where none of them exist.
- **larp-more-better reads its settings from `lmb.toml`, not `settings.ini`.** Its launcher always passes that file; the ini files beside its saves are imported once and then ignored, so a change there does nothing. `lmb_settings` therefore edits `lmb.toml` (`toml_edit`, only the changed values), first copying it to `launcher-backups/lmb.toml/` (`first.toml` once, `previous.toml` each time). A missing, unreadable or old-layout file, or a waiting `settings-backup/pending.json`, is left to larp-more-better: the page asks to open its window once. The option table is that of v0.9.1; compare it with `launcher/crates/larp-settings-core/src/registry.rs` there when a new version changes settings, and the presets with `presets.rs` beside it; then run `cargo test the_demo_page` with `LARP_UPDATE_FIXTURES=1` for `tools/shots/lmb-settings.json`. `[graphics.game]` is no sign of an old file by itself: its in-game menu keeps exposure, HUD place, language and the HDR rows there, as strings. Left out on purpose: `allow_custom_binary` (switches a check of `larp.exe` off), `skipped_version`, folders and preset labels in `[meta]`, free `[overrides]`. `monitor` is a number: "primary", then 2, 3, ... by Windows' device name (`screen::numbered`); on Linux the launcher cannot name them.
- **larp-more-better's keys are in `lmb.toml` too** (`[controls]`), not in a `controls.ini`; controller buttons cannot be remapped there, there are only options. Its presets are not all larp's (`PRESETS` in `lmb_controls`).
- **larp-more-better's mods** are the `.dll`/`.asi` files in `mods` and `bin\mods`; a mod is off when its name ends in `.disabled`, as its own launcher does it. It also loads the shared `%LOCALAPPDATA%\larp\mods`, which the page only names. The catalog stays larp's: it writes larp's folder layout and records, and larp-more-better has Multi Frame Generation and a VISE installer of its own.
- **Drive backups of the two engines share a folder** and differ by name and the `kind` property (`lmb`); neither list shows, prunes or deletes the other's.
- **A command that writes larp's settings files needs `need_engine(LARP)`** (PLAY too), one that changes larp-more-better's folder `need_engine(LMB)`: the files of the engine that is not selected are never changed. The options.ini migration waits as well.
- **A larp-more-better branch is built into a copy of the newest release** (`lmb_build`), because its repository does not hold everything a release does:
  - The vendors' DLLs and `larp_hal.dll` stay the release's. The full `larp_hal.dll` needs a plan made from the game's executable (upstream `tools/larp-hal/EXTRA_DETOURS.md`), so a branch that changes it is only warned about.
  - The version is `<release>+git.<commit>`: it ranks above that release and below the next, so only a newer release is offered as an update.
  - `tools/larp_runtime_znver5.dll` is left out, or upstream's setup would replace the built runtime with the release's on Zen 5.
  - Upstream refuses to start after the runtime changed until its setup has run once.
  - Its shaders are compiled with the `dxc` of the newest Windows SDK. The shader model 6.10 variants need dxc 1.10 or newer (environment variable `DXC_6_10`); without it upstream's build leaves them out with a warning.
  - **On Linux** it is a cross build (`lmb_cross`) for `x86_64-pc-windows-gnu`, not upstream's `-msvc`. The clone is not patched; `src/lmb_cross/cc.sh` stands in for the compiler and linker:
    - clang and not mingw's gcc: `larp-weather/src/guard.c` uses `__try`, and gcc does not align the stack for the AVX2 code of the runtime.
    - `d3d12-extra.h` adds the three heap flags that mingw-w64 11 lacks. Its headers already pass structs that D3D12 methods return as Windows does (compared in the machine code).
    - `seh.h` turns on the crash guard in `seh_guard.c`, which upstream has for Microsoft's compiler only.
    - The linker is the `ld.lld` that comes with Rust: GNU ld does not know the `/ALTERNATENAME` and `/INCLUDE` directives in upstream's code and in mimalloc.
    - Different from a release: Opus is decoded in Rust (upstream's fallback without clang-cl), `d3d12.dll`, `winmm.dll` and `xinput1_4.dll` are loaded with the runtime and not on first use, large pages are not switched on for mimalloc, the window's program has no icon or manifest. With mingw-w64 11 the texture heaps are zeroed when made.
    - The setup on Linux needs the converter, `scarlett-gut` and the baker as Linux programs; the build makes them from the same branch (`lmb_tools::tools_of_build`).
    - Check a real build with `LMB_SOURCE=<clone with submodule> cargo test -- --ignored build_for_real` (about 12 minutes on 4 cores).
    - Not chosen: `cargo-xwin` with upstream's `-msvc` target. It downloads Microsoft's CRT and Windows SDK, whose licence the user has to accept, and that server is blocked where this was made, so it was not tried.
- **larp-more-better's setup can move the install.** That is why the folder field stays editable after the install (`lmb_set_dir`); `ui/lmb.js` keeps a refused path in the field and holds back the buttons, which would act on the stored folder.
- **A PR's page can lag** a few seconds behind a push; check with `git ls-remote` before pushing again.
- **Backslashes in inline Python** (bash heredocs) go wrong easily; use an editor tool for texts with Windows paths.
- LF/CRLF warnings from git are harmless.
- **Linux, start:** `umu-run larp.exe` gives no output; run.sh runs it through a batch file that writes `play.log`. The exit code is read from that file's last line, because a script's own has eight bits only.
- **Linux, larp-more-better's Proton:** it needs GE-Proton11-19 or newer. On one NVIDIA PC v0.9.1 crashed seconds after the start with GE-Proton11-17 and umu's UMU-Proton 11.0-2e, and ran with 11-19; the cause is not known. `linux::lmb_proton` takes `PROTONPATH` from the launcher's environment as it is; else larp's (from `linux.env`, else run.sh's own choice), but instead of a GE-Proton before `LMB_GE_MINIMUM` or umu's own the newest installed one from there on (never the withdrawn 11-18). If there is none, the choice stays and the crash text says what is needed (`err.lmb_proton`). Other Protons, such as Proton Experimental, are kept: nothing is known against them. larp's own start does not use any of this. run.sh's choice is taken from larp's release notes (v1.2.3-linux.1: Proton Experimental on NVIDIA, elsewhere the newest GE-Proton that brings FSR 4), not from the current run.sh; compare them when a larp folder is at hand. The fallback to the other of the two is ours.
- **Linux, what larp-more-better does not get from run.sh or setup.sh:** the native `d3dcompiler_47.dll` in the prefix (its docs name black world geometry as the sign that it is missing), `VKD3D_CONFIG=pipeline_library_app_cache` and, on AMD, `PROTON_FSR4_UPGRADE=1`. All three are only known from larp's release notes and untried with it.
- **Linux, NVIDIA, GE-Proton 11-19:** its vkd3d-proton turns `VK_EXT_descriptor_heap` off unless `PROTON_VKD3D_DESCRIPTOR_HEAP=1` is set. Another launcher for a changed larp-more-better 0.8.1 sets it, because some PCs lost the graphics device after some minutes without it. Nothing shows that 0.9.1 needs it, and it does not match a crash after 5 s, so the launcher does not set it; a value in the launcher's environment is passed on.
- **DLSS files of larp-more-better:** its `THIRD-PARTY.txt` lists `bin/dlss` and `bin/streamline` as part of the release, and its launcher says to extract the full archive again when `sl.interposer.dll` is missing. Its new setup (0.9) fetches nothing from NVIDIA; only the old PowerShell setup downloads Streamline. `lmb::install_zip` writes every file the release's manifest names, so check that manifest before suspecting the install.
- **Linux, settings:** run.sh sets variables such as `LARP_FRAME_RATE` and `LARP_UPSCALER` that win over `settings.ini`. `linux::chosen_settings` passes the user's values along. Adding one there is needed when run.sh gets another such default.
- **Linux, file names:** mod files are compared by their exact name there, while Wine ignores case. A `worldsmith.dll` and a `WorldSmith.dll` count as two files.
- **Linux, gamepads:** a pad is a device with the BTN_GAMEPAD key. `js*` alone is not enough (some keyboard receivers have one), and `kbd` does not rule a pad out (an Xbox pad over Bluetooth has it).
- **Linux, VISE:** Wine prefers its own `xinput1_4.dll` to the one beside larp.exe; `linux::dll_overrides` sets `WINEDLLOVERRIDES`.
- **Linux, HDR:** through X11 (Proton's default) DXGI reports every screen as SDR, and larp falls back (`Windows display is not in HDR mode`). `PROTON_ENABLE_WAYLAND=1` alone is enough. `DXVK_HDR=1` is not a substitute: it reports HDR for SDR screens too. `linux::wayland_for_hdr` sets the switch when the launcher starts the game, never for the shader preparation, and leaves a `PROTON_ENABLE_WAYLAND` the user set alone. Proof in play.log: `swap chain: HDR10 … active`. A variable typed before the launcher's command in a terminal reaches the game only if that very launcher starts it, not one opened from the menu. larp-more-better also gets `PROTON_FORCE_HDR=1`: on a PC with KDE and GE-Proton11-19 the game reported `Windows display is not in HDR mode` with Wayland alone and with `PROTON_ENABLE_HDR=1` (2026-12-29). larp does not get it (not tried there).
- **Linux, scrolling:** no `background-attachment: fixed` and no large blur behind scrolling content: without the DMA-BUF renderer WebKitGTK paints on the CPU (measured 14 fps instead of 60).
- **larp's zips:** the UPDATE zips have a loose `INSTALL-UPDATE.txt` beside the `Larp` folder since v1.3.1-rc.3 at the latest; `install::zip_root` allows loose files there, they are never installed. `cargo test -- --ignored live_download_newest` installs the newest one into a stand-in folder.
- **GTA HUB's copy of larp** (git.gtahub.st, read-only, synced every few minutes) redirects every download to lucia.st. It is `source::DEFAULT_REPO` (the maintainer's decision, 2026-12-17); larp's own page is `HOME_REPO`, kept where a folder is set to it and used for problem reports. `modhost::storage_host` allows that one hop, and `install::download_from` uses it only when the sha256 is known from the release notes on git.gtahub.st, so the file server alone cannot swap a file. On 2026-12-17 the copy's sums for v1.3.1 and v1.4-rc.1 equalled those GitHub had given. Some providers' malware filters block lucia.st and git.larpcity.xyz; the launcher does not work around that.
- **larp's address:** `source::moved` reads the old GitHub address as `source::DEFAULT_REPO` (the mirror) wherever it is stored or typed. larp's own server, `HOME_REPO`, runs Forgejo: a form field is prefilled with `field:<id>=`, `template=` takes the whole path, and without a sign-in the redirect to the login keeps the link in a cookie, which is too small for a long log.
- **larp's releases:** until v1.3.1-rc.4 one release per line (`-amd`, `-linux`), since v1.3.1 one for all. `releases::parse_releases` makes an entry per line; `BUILD.txt` names the line's own tag (`v1.4-linux-rc.1`), which counts as the same version as the release's (`v1.4-rc.1`).
- **Runtimes:** versions and sha256 in `runtimes::RUNTIMES` are fixed. When larp ships newer ones, take them over (`cargo test -- --ignored runtimes_for_real` downloads all); until then the card says "other version", not "broken".
- **Shader preparation:** larp's preload run (`LARP_PRELOAD=1`). The progress is the number of pipelines `being made` in play.log, every 5 s; the first few percent take most of the time, so no time left is shown until 10 %. Since v1.4 larp starts in Safe Mode after a killed run: `prepare::forget_kill` removes that marker after *Stop*.
- **larp hangs at the end of a preload run under Proton** (seen with v1.3.1-linux-rc.4, GE-Proton11-17): the log says `preload done, leaving`, the main thread is gone, a pipeline worker waits on (it took about four minutes once). Such a process is a zombie with living threads and has no command line, so `linux::hung_below` looks for it below run.sh. `end_hung_preparation` ends it 5 s after that line; everything is on disk by then.
- **Windows, a larp that has ended but stays listed:** a thread hanging in the kernel keeps the whole process; `taskkill` finds "no running instance", only a restart of Windows helps. `src/stuck.rs` takes any of these as "ending": an exit code other than 259 (`STILL_ACTIVE`), a signaled handle, the kernel's `IsProcessDeleting` flag (`NtQueryInformationProcess`, not on Microsoft's page for it), a pid that tasklist lists but `OpenProcess` does not know, or an accepted kill. Only 60 s of it (`STUCK_AFTER_S`; at most 5 s count between two looks, so that sleep does not) make it stuck, because a normal end with 13 GB takes a moment, and one live larp beside it makes the answer "running". taskkill's exit code cannot tell "ending already" from "not allowed"; `TerminateProcess` on a handle that has the right can (`ERROR_ACCESS_DENIED` = ending already). Guards use `procs::running_text`, not `err.running`, so that the message fits.
- **Windows tests under Wine:** the mingw test exe needs `WebView2Loader.dll` beside it. If Wine stops with `free(): invalid pointer`, start it with a clean environment (`env -i PATH=… HOME=… WINEPREFIX=… wine64 …`).
- **Invisible preparation:** `src/hidden_run.sh` starts run.sh on an own `kwin_wayland --virtual --xwayland`. That KWin needs its own `XDG_CONFIG_HOME`, else it adds a `Virtual-0` screen to the user's `kwinoutputconfig.json`, and its own D-Bus session. Windows: larp has no hidden mode, its window opens.
- **Linux, window:** WebKit's DMA-BUF renderer shows an empty window with NVIDIA's driver; `main` turns it off.
- The old specs in `docs/superpowers/` are no longer accurate in detail.

- **`menu_style.ini` switches are `0` and `1`:** larp compares the exact word (its `settings/extra.rs`, `STARTS`) and takes any other, `on` too, as the default, without a message. `launcher-options.ini` is the launcher's own and does use `on`/`off`.
- **Output sizes differ between larp versions** (3840x1200 from v1.3.1-rc.4, the 16:10 ones from v1.4.0). settings.ini's `Values:` are written when larp creates the file and never updated, so `settings::installed_sizes` looks for the newer sizes' words in `bin\larp.exe` (works for source builds too; no version table). `settings::apply_sizes` puts them into the resolution setting on every load and save. larp stretches a picture whose shape differs by under 1 % from the window's over the whole window (`planes.rs` `aspect_viewport`), so 3440x1440 fills 2560x1080 and 3840x1600. `hud_placement` acts only at larp's native ultrawide output sizes, not at `default` or 16:9.

## Decisions and why

- **Two engines, no list to add more.** Another engine needs its own code for install, start and settings; a fork of larp is only another repository address on larp's card.
- **No npm, no framework:** the UI is plain files, so anyone with Rust can build it.
- **VISE gets its own switch:** it loads through `bin\xinput1_4.dll`, not `mods\`, so "Start without mods" does not turn it off. The controller check loads the system's XInput by full path for the same reason.
- **Mods come from any public Git site** (`src/modhost.rs`). GitHub, GitLab and Gitea/Forgejo release lists are understood; what an unknown site runs is asked once and kept in `launcher.json` (`forge`). A bare `owner/repo` is GitHub, any other project is written with its host in front (`gitlab.com/group/project`). The host is the user's to type, so connections go to public addresses only, API redirects are not followed, and a mod's files come only from its own host. A site that keeps its files elsewhere (S3) is therefore refused at the download. The launcher's own update stays GitHub-only; larp comes from GTA HUB's mirror, larp's own server or another source the user picks (`src/source.rs`).
- **A repository without readable releases** is read by `src/modgit.rs`: git clones it bare (nothing checked out or run, https to the one host only, no credentials or user settings), and its newest commit stands for a release with the `.dll`, `.asi` and `.zip` files of the tree. There is no checksum, so the trust tick is always needed.
- **What a mod zip installs** (`custom_mods::files_from_download`), first match wins: `.dll`/`.asi` at the top level; a `plugins/` folder with an `.asi` (VISE); a `mods/` folder with a `.dll`/`.asi` (its whole content, recorded with `/` in the names); a single top folder with the `.dll`/`.asi` directly in it. `plugins/` and `mods/` may be below one common top folder. Own mods with data keep their file names in the load order (`has_data`), because many find their data folder by their own name. Two mods that both bring `ViceHook.dll` still conflict: the second one is refused (`err.mod_foreign_file`).
- **Only GitHub gives checksums.** Elsewhere a sha256 the author states in the release notes counts (as strong as a SHA256SUMS file: both come from the author), and the job log says so. GitLab gives no file size either; the server's `Content-Length` is used. A curated mod without a checksum is not offered, so when WorldSmith's newest version does not show up, look at its release notes first.
- **WorldSmith moved to GitLab** (checked 2026-12-11): the GitHub account is gone, and nothing there pointed to the new place. The evidence is indirect: the commit history holds the last commit archived from GitHub, and the released file's sha256 is the one given at the author's other new home.
- **Linux starts larp's run.sh** instead of calling Proton itself: GPU choice, DLSS/FSR, prefix setup and workarounds stay larp's job and change with every larp release.
- **The web demo** (`site/demo/`, not in git) is the UI on the screenshots' stub, built by `tools/demo/make_demo.py` in the Pages workflow. A stub handler of the form `() => null` answers "only a demo" there, unless `tools/demo/demo.js` lists it as quiet.
- **PresentMon is not bundled:** it is downloaded only after the user agrees, pinned to a version and SHA-256 (`src/presentmon.rs`), and needs administrator rights. The launcher itself runs without them.
- **Nothing is sent automatically:** crash help, issue reports and diagnostics prepare text or files; the user sends them. AI assistants are the user's own installed programs, and every setting change they propose is confirmed first.
- **Google Drive without a server:** sign-in goes straight from the PC to Google.
- **Unsigned exe:** SignPath Foundation declined in December 2026 for lack of public visibility (see STATUS.md). The docs say that the checksum proves integrity, not the publisher.
- **larp's guide describes the launcher neutrally:** its reviewers insisted that claims are attributed to this project and marked as unverified. Keep this README in line with what that guide attributes to it.
- **Swiss German (`de-CH`) is its own UI language**, not a variant of German: a full block in `ui/i18n.js` and the sixth text in each row of `src/i18n.rs`. larp has no Swiss German locale, so `larpLang()` in `app.js` (and `larp_lang` in the tests) reads larp's German setting texts; the launcher's own supplement (`setting-texts-extra.js`) has Swiss German. Numbers keep the decimal point (`localNumber`), as Swiss German writes them. Spelling rules for the dialect (no ß, «» quotes, Zurich forms): keep them like the existing texts.
