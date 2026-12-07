# larp launcher: install source (release or branch), design

Date: 2026-12-07. Status: direction approved in chat ("ja mach los"). Details are the builder's under "mach so, dass es am besten ist".
Builds on: `2026-12-07-launcher-v2-design.md`. This pulls the release part of package 2 and the branch part of package 3 forward into one package, called "source". Multiple installations, export/import and mods stay in package 2.

## Why
Today the launcher's update button runs `bin\update-from-git.ps1`. That script hard-codes three things: the repo (larpcity/larp), the branch (`main`), and a build folder on one PC. It also merges the user's own fix branch. Nobody else can use that, and the user can't see or change any of it.

The user wants to choose in the launcher where larp comes from:
- **Release (safe):** a finished build from GitHub Releases, downloaded and installed. Nothing to compile.
- **Branch (experimental):** any branch of any repo, including the user's own fork, built on this PC. Optionally extra branches are merged in, the way the user's ultrawide fix is merged today.

## Goals
- A **Quelle (source)** setting per larp folder. It holds:
  - the repo URL. The default is `https://github.com/larpcity/larp`, and it can be reset to that default.
  - the mode: Release or Branch
  - for Release: the chosen release tag, plus a "show test versions" switch
  - for Branch: the branch, a list of extra branches to merge (each a repo URL plus a branch), and the build folder
- **Install or switch a release** into the current larp folder, with progress. Show the release notes and the shader-cache impact before installing.
- **Build a branch** into the current larp folder, with a live log, as the script does today, and copy the result into `bin\`.
- **Back out:** before every install or build, the launcher keeps the current `bin\larp.exe` and `bin\shader-replace\`. One button restores them.
- **Update banner follows the source.** In Release mode it shows "v1.2.4 available". In Branch mode it shows "N new commits on main", plus whether an extra branch changed.
- **Prerequisites for Branch mode:** git, cargo, and the MSVC build tools. If one is missing, Branch is greyed out and the UI shows what to install, with a link.
- **One-time migration for the existing user.** If `update-from-git.ps1` holds a `$src` folder and `BUILD-LOCAL.txt` exists, the source starts as:
  - Branch mode, branch `main`
  - repo = the `origin` URL in that folder
  - one extra branch: the script's `$fix` branch, with the fork URL from the branch's upstream remote
  - build folder = `$src`
  Otherwise the source starts as Release, with the installed tag read from `BUILD.txt`.

## Non-goals
- Installing larp into an empty folder, and multiple installations: package 2. In this package an install needs an existing valid larp folder (`bin\larp.exe`). A FULL zip is used only where the design below says so.
- AMD and Linux builds as first-class choices. AMD variants are listed and picked automatically when the GPU vendor is AMD. Linux assets are never offered on Windows.
- Signing or verifying builds beyond the checksums GitHub provides.
- Changing `launch.ps1`, the game files, or the settings stores.

## Anti-goals
- **Never lose user data.** An install or build must never overwrite these:
  - `options.ini`, `controls.ini`, `launcher-options.ini`, `game-dir.txt`, `launcher.json`
  - anything under `data\`, `cache\`, `mods\` or `logs\`
  - the BUILD-LOCAL history except by rewriting it
- **Never write into the larp folder while larp runs.** The whole install or build is refused, as the script refuses today.
- **Never destroy git work.** Branch mode never runs `reset --hard` on a build folder that has uncommitted changes. It refuses with a clear message. It never deletes or moves the user's branches: building happens on a detached HEAD.
- **No half-installed state.**
  - A download is complete and checksum-verified before anything is extracted.
  - An extraction failure restores the kept `bin\` files.
  - A failed build changes nothing in the larp folder. The script promises the same today.
- **Network only to GitHub**, and only on user action or the update check:
  - `api.github.com` for release lists
  - GitHub's download hosts for assets
  - `git` for the chosen repo URLs

## Facts the design rests on
- **Release assets** (larpcity/larp v1.2.4):
  - `larp-<tag>-windows-FULL.zip` (~134 MB), `larp-<tag>-windows-UPDATE.zip` (~18 MB)
  - AMD: `larp-<tag>-amd-windows-amd-*.zip` under a separate pre-release tag `<ver>-amd`
  - Linux: `<ver>-linux`, never offered on Windows
- **Release notes format.** The notes carry `Shader cache impact: FULL` or `NONE`. The UPDATE zip "extracts into the folder that contains your Larp folder", so the zip has one top folder. The builder must detect that folder, for example the one holding `bin\larp.exe` or `bin\`, rather than assume its name.
- **Installed version.** `BUILD.txt`'s first line names the release, for example `LARP v1.2.3 (FULL - Windows NVIDIA (main))`, followed by `Branch:` and `Commit:` lines. `BUILD-LOCAL.txt` exists only after a local build.
- **What the script does today:**
  - `fetch origin`, `reset --hard origin/main`
  - merge `$fix` unless it is already an ancestor; on a conflict, abort and build without it, with a warning
  - `cargo build --release -p larp`
  - keep the release's `larp.exe` and `shader-replace` once, in `bin\release-<ver>\`
  - copy `target\release\larp.exe` to `bin\`
  - mirror `target\shader-replace` to `bin\shader-replace`
  - write `BUILD-LOCAL.txt`
- **Releases API.** The GitHub releases API is public and allows 60 requests per hour per IP without a token. Assets carry a `digest` (`sha256:…`) on current API versions.

## Decided how
- **Where it lives.**
  - A new Rust module `source.rs`: the model, persistence and migration.
  - A new module `install.rs`: download, verify, extract, keep and restore.
  - A new module `build.rs`: git, cargo and the copy step.
  - The source config is stored in `%APPDATA%\larp-launcher\launcher.json`, keyed by the larp folder path, so package 2's multiple installs can use it unchanged.
- **HTTP.** A small blocking client crate (`ureq` with rustls) plus the `zip` crate. Requests send a generic User-Agent (`larp-launcher/<version>`) and no personal data. Release lists are cached for 10 minutes, and the cache is kept across restarts in the state folder, to respect the rate limit.
- **Which zip.**
  - Moving from a valid install to any release uses the UPDATE zip.
  - The FULL zip is used only if the release has no UPDATE zip.
  - Only files the zip contains are written, minus the protected list above.
  - The extraction is staged in a temp folder inside the larp folder and then moved into place, which keeps it on the same volume.
- **Keeping and restoring.**
  - Before an install or build, copy `bin\larp.exe`, `bin\shader-replace\`, `BUILD.txt` and `BUILD-LOCAL.txt` (if present) to `bin\previous\`, replacing the last copy.
  - "Vorherige Version wiederherstellen" swaps them back.
  - The script's one-time `bin\release-<ver>\` copy stays untouched.
- **Branch build.**
  - Build folder:
    - Default: a launcher-managed clone at `%LOCALAPPDATA%\larp-launcher\build\<short hash of repo URL>`, cloned on first use.
    - The user may pick another folder (folder picker, `tauri-plugin-dialog`), as the migrated user's `larp-daily` is.
    - A picked folder must be a git work tree.
  - Steps:
    1. `git fetch <repo> <branch>`, then `git checkout --detach FETCH_HEAD`.
    2. For each extra branch: fetch it. If it is already an ancestor, skip it. Otherwise `merge --no-edit`; on a conflict, `merge --abort`, warn, and continue without it.
    3. Run `cargo build --release -p larp`.
    4. Copy the outputs as the script does.
    5. Write `BUILD-LOCAL.txt` with the full commit, repo, branch and the extras actually merged.
  - Output is streamed line by line to the existing update log panel.
- **Switching modes.**
  - Branch → Release removes `BUILD-LOCAL.txt` after a successful release install, because the build pill reads it.
  - Release → Branch needs no cleanup.
- **Update check.**
  - Release: newest release newer than the installed tag. The installed tag comes from `BUILD.txt`, or from the last install record in launcher.json. Pre-releases count only with "show test versions". The GPU vendor picks the NVIDIA or AMD line.
  - Branch: `git ls-remote <repo> refs/heads/<branch>` against the built commit, plus the same check per extra branch. Commit titles come from a fetch plus `log` in the build folder, as today.
- **Prerequisites.**
  - `git --version`.
  - `cargo --version`, with a hint for rustup.
  - The MSVC linker, found via `vswhere.exe -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64`, with a hint for the Build Tools download page.
  - These are checked when the Source card opens, and the results are cached for the session.
- **UI.**
  - A **Quelle** card in the settings area, plus the update banner and buttons.
  - The card shows:
    - repo URL with a reset button
    - Release/Branch segmented control
    - for Release: a list with tag, date and Test badge; "show test versions"; notes excerpt; cache-impact warning; Install button
    - for Branch: a branch list from `ls-remote` with search; the extra branches as rows with add and remove; build folder with picker and "managed" default; prerequisite rows; "Bauen & installieren" button
    - Restore previous version button
  - All text is in the 5 languages. Long jobs show progress and can be cancelled before the copy step. Once the copy step starts, cancel is disabled.
- **The old script.** The launcher no longer calls `update-from-git.ps1`. The file stays for the user's own `Update-larp.cmd`.

## Left to the builder
- Exact layout, wording and progress display.
- Error texts.
- Detection of the zip's top folder.
- Cache file format.
- How the branch list is searched.
- Whether the release list shows more than the last 30 releases.
- Clone depth for managed build folders. Full history is fine; shallow is allowed if merges still work.

## Decisions from the builder check
The user left the details to the builder ("mach so, dass es am besten ist"). Each item below is my call.

1. **AMD line.**
   - When the GPU vendor is AMD, the list shows the `-amd` releases. They are always marked "Test" and are shown whatever the "show test versions" switch says, because every AMD build is a pre-release.
   - For the NVIDIA line, the switch adds pre-releases, which are marked "Test".
   - A user can switch the line by hand ("NVIDIA" / "AMD").
2. **UPDATE versus FULL.** Whether an UPDATE zip is a delta is unknown, so the safe rule applies:
   - The UPDATE zip is used only for a direct step: the installed release is a known release tag, and the target is the next newer release in the same line.
   - Every other move (a skip, a downgrade, or Branch → Release) uses the FULL zip.
   - Protected paths are still never overwritten.
   - From a FULL zip, files under the protected folders (`data\` etc.) are written only if they do not exist yet.
3. **Full back-out.** Before an install, every file the zip will overwrite is copied to `bin\previous\`, and a manifest lists the files that will be added. The previous BUILD files are copied too.
   - "Vorherige Version wiederherstellen" puts the copies back and deletes the added files, then clears `bin\previous\`.
   - A failure in the middle of an install runs the same restore.
   - A branch build backs up `larp.exe` and `shader-replace\` the same way, since those are all it writes.
4. **Which releases are listed.**
   - Only releases that carry an asset matching `larp-<tag>-windows-FULL.zip`, or `…-windows-amd-FULL.zip` for the AMD line, which in practice means v1.2.2 and later.
   - Older releases are hidden, with a note saying so.
   - The same match picks the UPDATE asset.
5. **More protected paths.** These are added to the never-overwrite list:
   - `larp Launcher*.exe` and any file with the running launcher's own file name
   - `launcher-v1-backup\`, `bin\previous\`, `bin\release-*\`
   - `update-from-git.ps1` and `Update-larp.cmd` (the user's own)
   - `BUILD-LOCAL.txt`. It is removed only by the mode switch rule.
6. **Shader-cache warning.**
   - For a direct step, show the impact stated in the notes.
   - For any other move, say FULL if any release on the path is FULL. Say "probably FULL" for a downgrade, after a local build, or when the impact is unknown.
7. **BUILD-LOCAL.txt format.**
   - It keeps the first line `Gebaut aus git: <short hash> <subject>`, which the build pill reads.
   - It adds `Commit: <full>`, `Repo: <url>`, `Branch: <name>`, `Base: <full tip>`, and one `Extra: <url> <branch> <full tip>` line per merged extra branch.
   - The branch update check compares `Base` and each `Extra` tip with `ls-remote`.
   - Migration: from the existing file's short hash in the build folder, if that commit is a merge, parent 1 is the base tip and parent 2 is the extra tip. Otherwise the banner says the check starts after the first launcher build.
8. **The old script runs alongside.** If `BUILD-LOCAL.txt` lacks the new lines, it was written by the old script. Treat it like the migration case: derive the tips from the merge parents, or show "unknown" until the next launcher build. Nothing else is done.
9. **Repo URLs.**
   - Branch mode accepts any `https://` git URL. The user chose that repo, and git talks to it.
   - Release mode needs a `github.com/<owner>/<repo>` URL. A GitHub fork without releases falls back to the releases of `larpcity/larp`, with a note.
   - `http://`, `file://` and `ssh` URLs are refused, to keep it simple and safe.
