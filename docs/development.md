# Development notes

What is not obvious from the code. Each source file starts with a comment that describes it in detail; this is the map.

## Code map

`src/main.rs` holds the Tauri commands; the logic is in one module per topic, its tests in `<module>_tests.rs`. `ui/` has roughly one JS file per card or page, loaded by `ui/index.html`.

| Topic | Backend (`src/`) | UI (`ui/`) |
| --- | --- | --- |
| Install, update, releases | `install`, `releases`, `update`, `source`, `joblock` | `source.js` |
| Build larp from a branch | `build` | `source.js` |
| Several installations | `installs` | `installs.js` |
| Start the game | `launch`, `gamedir`, `gamepads` | `app.js`, `gamepads.js` |
| Settings | `settings`, `stores`, `ini`, `options`, `firststart`, `titlevalues` | `app.js`, `titlevalue.js`, `larp-settings-i18n.js` (generated) |
| Key mapping | `controls` | `controls.js` |
| Recommendations | `recommend` (hardware), `adapted` (learned from logs, per installation) | `recommend.js` |
| Mods, VISE, load order | `mods`, `custom_mods`, `modhost`, `modgit`, `catalog`, `bundle`, `vise_scripts`, `loadorder` | `mods.js`, `catalog.js`, `loadorder.js` |
| Backup | `backup`, `gdrive`, `cachebackup` | `backup.js`, `cachebackup.js` |
| Logs and performance | `logs`, `perf`, `presentmon`, `diag` | `logs.js`, `diag.js`, `console.js` |
| Crash, debug, issues | `crash`, `debugmode`, `issue`, `known_crashes.json` | `crash.js`, `debugmode.js` |
| AI help | `aiagents`, `aifix`, `aihelp`, `ai/` | `aiagents.js`, `aifix.js`, `aihelp.js` |
| PC checks | `hardware`, `pagefile`, `rebar` | `syscheck.js`, `pagefile.js`, `rebar.js` |
| Linux | `linux` (start through run.sh: `launch`) | `.windows-only` in `style.css` |
| Launcher itself | `selfupdate`, `uninstall`, `i18n`, `durable`, `paths` | `selfupdate.js`, `uninstall.js`, `i18n.js`, `langpicker.js` |

## Where things are stored

- `launcher.json` in `%APPDATA%/larp-launcher`: the launcher's own preferences, including the list of installations. Trying things out: set `LARP_LAUNCHER_DIR` to a temp copy of larp; it forces the **larp** folder only, `launcher.json` stays the real one.
- larp's own files (`settings.ini`, `controls.ini`) are edited in place and shared with larp's F10 menu, so a change in one shows in the other. `stores.rs` says which option lives where. The old `options.ini` is only migrated.
- `<larp>\logs\play.log` is the source for the performance analysis; `<larp>\logs\launcher-last-run.json` holds the last run's start, end and exit code.
- Saves: `data\<title>\saves` **and** `data\<title>\storage`. larp needs both; a backup always holds both.

On Linux: `launcher.json` is in `~/.config/larp-launcher`. larp's run.sh refuses a data or cache folder inside the larp folder, so both are where it puts them (`~/.local/share/larp/data`, `~/.cache/larp`, or what `~/.config/larp/linux.env` says), shared by all installations. Always go through `paths::data_dir` and `paths::larp_cache_dir`, never `install.join("data")`. Backups keep the names `data/...`.

## Build and test

```
cargo build --release
cargo test
cargo clippy --all-targets
python -I -m unittest discover -s tools/shots -p "test_*.py"
```

- The Google Drive client comes from the environment variables `LARP_GOOGLE_CLIENT_ID` and `LARP_GOOGLE_CLIENT_SECRET` at build time (repository secrets in CI). Without them the build works and Drive shows as unavailable. Never print them.
- **Linux:** needs `webkit2gtk-4.1`, `gtk3` and `librsvg` (Arch names). Tests of Windows paths and tools are `#[cfg(windows)]`.
- For a test build while the installed launcher is running, use another target folder: `cargo build --release --target-dir target-rel`. Name test exes `larp Launcher X-testN.exe`.
- **CI** (`ci.yml`): own pushes can run on a self-hosted runner (label `larp-pc`) when the repository variable `LOCAL_RUNNER` is `true`. If that PC is off, pushes wait: set the variable to something else. Branches other than `master` and pull requests never use it. Linux is tested on `ubuntu-latest`.

## Parallel work

1. `git worktree add -q -b feat/X ../larp-launcher-X master`, one subagent per worktree.
2. Tell each one to put logic into new files and keep hooks in shared files small.
3. `git merge --no-edit feat/X`. `CHANGELOG.md` conflicts almost always: keep both sides. Check by eye that nothing else conflicted.
4. Run all checks on the merged result, then `git worktree remove ../larp-launcher-X` and `git branch -d feat/X`.

## Release

1. `version` in `Cargo.toml` (first one), and a `## X.Y.Z` section at the top of `CHANGELOG.md`. That section becomes the release notes.
2. Roadmap: `ROADMAP.md`, `site/script.js`, `tools/gen-roadmap.py` and the image's alt text in `README.md`. Then render:
   - `python -I tools/gen-roadmap.py en docs/images/roadmap.svg`
   - `python -I tools/gen-roadmap.py de site/assets/roadmap-de.svg`
   - `docs/images/roadmap.png` from the SVG with `msedge --headless=new --window-size=1600,<height of the SVG> --screenshot=<path>`. A wrong height cuts or pads the picture.
3. `python -I tools/shots/make_shots.py` (about a minute; takes the version from `Cargo.toml`). Look at the pictures.
4. All checks (see above). Commit, push `master`.
5. `git tag -a vX.Y.Z -m "larp Launcher X.Y.Z"`, push the tag. `release.yml` builds and publishes; a tag with `-` becomes a prerelease.
6. Check the release: `larp-launcher.exe`, `larp-launcher-vX.Y.Z.exe` and a `.sha256` for each; compare the hash yourself (`sha256sum -c` may reject the file's format).
7. Update the post [larpcity/larp discussion 4401](https://github.com/larpcity/larp/discussions/4401) (id `D_kwDOWH0Nxs4Ar6IF`): a new "What's new in vX.Y.Z" section above the previous one, with screenshots (`gh api graphql`, `updateDiscussion`). Add a short comment too (`addDiscussionComment`), because an edit alone does not bump it. Never a new post, except for something like v1.0.
8. Update [STATUS.md](STATUS.md).

## Pitfalls

- **GitHub Pages deploy** sometimes fails with "No artifacts named github-pages": `gh run rerun`.
- **Pull requests from a fork** to larp show no checks (`action_required`) until one of their maintainers approves the run. Another commit does not help. Many reviewers there are AI-assisted and comment on every commit; answer once per real point.
- **A PR's page can lag** a few seconds behind a push; check with `git ls-remote` before pushing again.
- **Backslashes in inline Python** (bash heredocs) go wrong easily; use an editor tool for texts with Windows paths.
- LF/CRLF warnings from git are harmless.
- **Linux, start:** `umu-run larp.exe` gives no output; run.sh runs it through a batch file that writes `play.log`. The exit code is read from that file's last line, because a script's own has eight bits only.
- **Linux, settings:** run.sh sets variables such as `LARP_FRAME_RATE` and `LARP_UPSCALER` that win over `settings.ini`. `linux::chosen_settings` passes the user's values along. Adding one there is needed when run.sh gets another such default.
- **Linux, file names:** mod files are compared by their exact name there, while Wine ignores case. A `worldsmith.dll` and a `WorldSmith.dll` count as two files.
- **Linux, gamepads:** a pad is a device with the BTN_GAMEPAD key. `js*` alone is not enough (some keyboard receivers have one), and `kbd` does not rule a pad out (an Xbox pad over Bluetooth has it).
- **Linux, VISE:** Wine prefers its own `xinput1_4.dll` to the one beside larp.exe; `linux::dll_overrides` sets `WINEDLLOVERRIDES`.
- **Linux, window:** WebKit's DMA-BUF renderer shows an empty window with NVIDIA's driver; `main` turns it off.
- The old specs in `docs/superpowers/` are no longer accurate in detail.

## Decisions and why

- **No npm, no framework:** the UI is plain files, so anyone with Rust can build it.
- **VISE gets its own switch:** it loads through `bin\xinput1_4.dll`, not `mods\`, so "Start without mods" does not turn it off. The controller check loads the system's XInput by full path for the same reason.
- **Mods come from any public Git site** (`src/modhost.rs`). GitHub, GitLab and Gitea/Forgejo release lists are understood; what an unknown site runs is asked once and kept in `launcher.json` (`forge`). A bare `owner/repo` is GitHub, any other project is written with its host in front (`gitlab.com/group/project`). The host is the user's to type, so connections go to public addresses only, API redirects are not followed, and a mod's files come only from its own host. A site that keeps its files elsewhere (S3) is therefore refused at the download. larp itself and the launcher's update stay GitHub-only.
- **A repository without readable releases** is read by `src/modgit.rs`: git clones it bare (nothing checked out or run, https to the one host only, no credentials or user settings), and its newest commit stands for a release with the `.dll`, `.asi` and `.zip` files of the tree. There is no checksum, so the trust tick is always needed.
- **Only GitHub gives checksums.** Elsewhere a sha256 the author states in the release notes counts (as strong as a SHA256SUMS file: both come from the author), and the job log says so. GitLab gives no file size either; the server's `Content-Length` is used. A curated mod without a checksum is not offered, so when WorldSmith's newest version does not show up, look at its release notes first.
- **WorldSmith moved to GitLab** (checked 2026-12-11): the GitHub account is gone, and nothing there pointed to the new place. The evidence is indirect: the commit history holds the last commit archived from GitHub, and the released file's sha256 is the one given at the author's other new home.
- **Linux starts larp's run.sh** instead of calling Proton itself: GPU choice, DLSS/FSR, prefix setup and workarounds stay larp's job and change with every larp release.
- **The web demo** (`site/demo/`, not in git) is the UI on the screenshots' stub, built by `tools/demo/make_demo.py` in the Pages workflow. A stub handler of the form `() => null` answers "only a demo" there, unless `tools/demo/demo.js` lists it as quiet.
- **PresentMon is not bundled:** it is downloaded only after the user agrees, pinned to a version and SHA-256 (`src/presentmon.rs`), and needs administrator rights. The launcher itself runs without them.
- **Nothing is sent automatically:** crash help, issue reports and diagnostics prepare text or files; the user sends them. AI assistants are the user's own installed programs, and every setting change they propose is confirmed first.
- **Google Drive without a server:** sign-in goes straight from the PC to Google.
- **Unsigned exe:** SignPath Foundation is applied for. Until then the docs say that the checksum proves integrity, not the publisher.
- **larp's guide describes the launcher neutrally:** its reviewers insisted that claims are attributed to this project and marked as unverified. Keep this README in line with what that guide attributes to it.
