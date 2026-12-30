# Blood migration plan (issue #17)

2026-12-29, for launcher 0.7.0 and Blood 0.0.26. **Each phase needs the maintainer's approval.** Approved: phases 0 and 1 (done) and, on
2026-12-30, the start of phase 2, with no release that has Blood in it before the maintainer's test on Windows. The pilot is built, see
[Phase 2: how it went](#phase-2-how-it-went).
What was tried is in [blood-spike.md](blood-spike.md).

## Recommendation

**Approve phases 0 and 1 only, and decide about the rest at gate 1.**

- A migration in small steps is possible. Blood can own `main` and link today's launcher as a Rust static library, so there is one
  program at every step. On Linux the whole 0.7.0 launcher opened that way.
- Keep the web UI. Redrawing it with `pkg/ui` would double the work and lose things users have (see below).
- Users gain nothing visible from the migration. It costs at least as much work as the launcher did, and Blood is pre-alpha,
  without compatibility between releases. **Judged by the users' benefit alone, not migrating is the better choice.** The reasons to do it are
  one language and interest in Blood; whether they are worth it is the maintainer's call.
- Phase 0 is small and answers the biggest unknown, real Windows. Phase 1 improves the Rust code even if the answer is no.

## Shape of the steps

| Option | Linux | Windows x64 (built on Linux, run under Wine) |
|---|---|---|
| Rust `main`, Blood as a static library | works | Blood 0.0.26 refuses (`--staticlib is supported for arm64 Apple and Linux ELF targets only`) |
| Rust `main`, Blood as a shared library | works | works, but the DLL is a second file |
| **Blood `main`, Rust as a static library** | **works, also with the whole launcher** | **works; the whole launcher links and runs until it needs WebView2, which Wine does not have** |

The third option is chosen because the self-updater of every released launcher fetches exactly one exe (`larp-launcher-vX.Y.Z.exe`),
so a DLL would have to be hidden inside it and unpacked.

How a step looks:

- `ui/` stays as it is and calls the same 177 commands and listens to the same 18 events.
- A ported command keeps its name. Its Rust function becomes one line that hands the arguments to Blood as JSON and returns Blood's JSON.
  Progress goes back through one `emit(name, json)` callback.
- Shared state (current installation, running job, locks) stays in Rust until phase 6 and is passed in. No state lives on both sides.
- The replaced Rust code stays behind a build switch for one release, as the way back, and is then deleted.

## Web UI or `pkg/ui`

| | Web UI in the system's web view | `pkg/ui` |
|---|---|---|
| UI code (32,000 lines) | kept; it uses only `core.invoke`, `event.listen` and the open and save dialogs of Tauri | written again |
| Screenshots, demo GIF, web demo, their tests | kept | lost, to be built again |
| Screen readers, input methods | from the web view | none on Linux; no input method under Wayland |
| Windows | needs a small C shim for WebView2, **not tried** | did not build without the Microsoft SDK, **not tried** on real Windows |
| Linux | WebKitGTK as today; a test page called Blood and got its answers | works in the spike; needs wgpu-native and Vulkan |

**Choice: the web UI.** Its price is about one small C file per system, so "all Blood" would mean Blood, the web UI and two C shims.
`pkg/ui` can be looked at again after the Rust code is gone.

## Phases

Lines are Rust code without comments, blank lines and tests (34,500 in total, plus tests).

| Phase | Work | Lines | What users get |
|---|---|---|---|
| 0. Windows check | a throwaway branch with today's launcher under a Blood `main`, built with Microsoft's tools in CI | – | nothing |
| 1. Prepare in Rust | see below | 3,300 (texts) | a normal release without Blood |
| 2. Pilot | Blood `main`; `ini`, `nvheap`, `stuck`, `titlevalues` (without its two functions for the launcher's state) | 600 | a prerelease, then the first release with Blood in it |
| 3. Reading and deciding | releases, recommendations, performance, crash help, logs, paths, sources | 5,100 | normal releases |
| 4. Writing files | settings, controls, backup, install, mods, larp-more-better, locks | 10,400 | releases, each with a prerelease first |
| 5. Network and system | downloads, Drive, builds, start of the game, hardware, screens, Windows interfaces | 9,000 | as phase 4 |
| 6. Host | web view shims, dialogs, command table, self-update, uninstall; then Tauri and all Rust code go | 6,000 | a prerelease, then the release without Rust |

The app can be released from `master` after every phase, and phases 3 to 5 are split into several releases.

**Phase 1 in detail**, all useful without Blood:

- Break up the big cycle: 41 modules with 21,000 lines depend on each other in a circle (install, backup, mods, settings, paths, source and
  more). A port needs an order from the bottom up, and today only `ini`, `durable`, `joblock`, `nvheap`, `stuck` and `i18n` depend on nothing.
  The hardware, linux and gamepads cycle is small and can move as one piece.
- Move the texts of `src/i18n.rs` into a data file that both languages read.
- Send all commands through one table (name, JSON in, JSON out), and build the comparison tool below on it.

**Why the pilot starts with `ini`:** it is small, has 13 tests, writes nothing itself, and every settings page depends on it.
`durable` and `joblock` are small too, but a mistake there damages user files, so they wait for phase 4.

### Phase 2: how it went

2026-12-30, in [blood/](../blood/README.md), Blood 0.0.26. Where it differs from the plan above:

- **No command moved.** The four modules hold no command, only functions that commands use, so `table::PORTED` is still empty. The functions ask
  Blood first and keep their Rust code below. The comparison tool runs whole commands with the ported functions on one side and the Rust ones on the other.
- **`stuck`: the decisions only.** Asking Windows about a process and ending it (`stuck::win`, about half of the module) stays in Rust until phase 5.
- **`ini::remove_key_lines`** takes a function. That stays in Rust while its callers do, so this one needs two calls to Blood.
- Blood's code stays beside Rust's in the pilot only. Nothing is replaced in the releases yet.

Checked: 38 tests in Blood; all of the launcher's tests on Linux with Blood in use; 6.7 million calls with fixtures and generated broken input, from eight
threads, without a difference on Linux and under Wine (MinGW build). Five mistakes put in on purpose were all found. The program opens on Linux (Xvfb)
and shows the settings page. The workflow *Blood pilot* passed on Linux and on Windows with
Microsoft's compiler. **Not checked:** a real Windows PC (the test by hand), a real stuck larp, a trap in the middle of a write (nothing ported writes).

**Measured effort**, for gate 2:

| | |
|---|---|
| Rust logic ported | about 465 lines |
| Blood for it | 650 lines, and 80 for the door |
| Tests in Blood | 350 lines |
| Rust to reach it and to compare | 630 lines |
| Work | one AI session, about half an hour from the first line to the checked program on Linux and under Wine |
| Speed | a whole `settings.ini` in 0.22 ms instead of 0.11 ms, because of the JSON between the two |

**This cannot be scaled up to 34,500 lines.** The pilot is text in, text out; phases 4 to 6 have files, network, threads and Windows, and the slow
part there is trying things on real PCs. Blood itself cost little time: about fifteen refusals by its compiler, mostly about views and types, no wrong result.

## Gates

| Gate | Go only if | Otherwise |
|---|---|---|
| **1, after phase 0** | on **real Windows**, see the list below | stay on Rust; phase 1 is still worth doing |
| **2, after the pilot** | two weeks in a release without a report caused by Blood; one Blood update done; the measured effort is acceptable | take the pilot out (build switch), stay on Rust |
| **3, before phase 4** | the comparison finds no difference in phase 3; a trap or a kill in the middle of a write leaves user files whole | stop with a mixed app or go back |
| **4, before phase 5** | downloads pass the bad-certificate test with Windows' own TLS; full 32-bit exit codes on Windows | keep network and game start in Rust |
| **5, before the Rust code goes** | every point of the parity list below checked on both systems | keep the Rust host |

**Gate 2, still open:** the test by hand on Windows, the release and its two weeks, and one Blood update (0.0.26 is still in use).

**Gate 1, automatic (GitHub's Windows machine, Microsoft's compiler):**

- The launcher under a Blood `main` builds as one exe, with its icon, version and application manifest.
- A Rust panic is still caught. In the MinGW build under Wine it ended the program; the launcher relies on catching it in its jobs.
- The spike's `fetch` refuses the bad certificates with Windows' own TLS.

**Gate 1, by hand (the maintainer's Windows PC, one sitting):**

- That exe opens, is sharp at the screen's scaling, shows its file dialogs, starts larp and updates itself from a published version.
- A small Blood window with WebView2 opens, calls Blood and takes umlauts from the keyboard.
- Optional: the spike's `pkg/ui` window, only to know whether it is an option at all.

## Checking against the Rust version

1. **Same tests:** a module's Rust tests (960 in total) are ported before its code.
2. **Same results:** the comparison tool runs one command in both versions on copies of the same temporary folder and compares the returned JSON
   and every file, byte by byte. Inputs: `tests/fixtures`, and generated broken ini files, logs and zips. It runs in CI on both systems.
3. **Same pages:** `tools/shots/test_stub.py` and the screenshots keep working, because `ui/` does not change.
4. **By hand:** each release with ported code gets a prerelease and a short list for the maintainer, on Windows and Linux.

**Parity list for gate 5:** all pages of 0.7.0 with **both engines** (choice of larp or larp-more-better, and per engine install, update, build, settings, controls, mods,
backup, Drive, start), six languages, self-update from the last Rust release **to** the first pure Blood release, uninstall, first start with an old `launcher.json`.

**Fixed names:** releases keep `larp-launcher-vX.Y.Z.exe`, `larp-launcher.exe` and `larp-launcher-linux-x86_64.tar.gz` (with `larp-launcher` in it), each with its `.sha256`.

## Effort

- Size: 34,500 lines of code and most of 16,000 test lines in separate files (more tests are inside the modules), plus new code for what crates do today: web view,
  dialogs, Windows interfaces, HTTPS. Zip and TOML exist as Blood packages; whether they fit is not checked.
- The first design of the launcher is dated 2026-12-07, so today's app took about three weeks of AI-assisted work. **Expect at least that again**,
  spread over a longer time, because the slow part is trying things on real PCs.
- Rough size: 40 to 60 issues, and at least six rounds of testing by hand on each system. This is an estimate from the line counts, not a
  measurement; phase 2 measures it, and gate 2 uses that number.
- New features during phases 3 to 6 are either held back or made twice.

## Risks

| Risk | Answer |
|---|---|
| Blood changes with every release and may stop | pin the version, update once per phase, keep the way back until gate 5 |
| A trap in Blood (such as an integer overflow) **ends the whole program** when Blood owns `main`; Rust's panics are caught today | broken input in the comparison tests; writes only through temporary file and rename; gate 3 |
| Windows is experimental in Blood | gate 1; a Windows build in CI from phase 0 on |
| Blood's own TLS is unaudited | not used: WinHTTP and libcurl, as in the spike. Linux users then need libcurl 7.85 or newer (Ubuntu 22.04 has 7.81, there the spike's download stops with an error) |
| Exit codes have 8 bits in Blood, also on Windows | own calls to Windows for the game's process, before `launch` is ported |
| Blood builds for processors with AVX2 by default | release builds set `BLOOD_CPU=x86-64` |
| Virus scanners may react to a new kind of unsigned exe | check the phase 0 exe before the first prerelease |
| Fewer people can help with Blood than with Rust | none; part of the decision |

## The alternative: stay on Rust

Do phase 1, keep Rust and Tauri, and use Blood for separate tools such as `tools/lmb-linux/`. Users get new features sooner and no migration bugs.
Look at #17 again when Blood calls Windows stable and promises compatibility. Nothing is lost by waiting: phase 1 stays useful, and the spike can be run again.

## Decisions for the maintainer

1 and the start of phase 2 are decided, see the top.

1. Approve phases 0 and 1 now, or stay on Rust and close or park #17?
2. Is keeping the web UI, with one small C shim per system, fine as the goal?
3. Is one sitting at the Windows PC for gate 1 possible, and when?
4. If gate 1 is passed: hold back new features during phases 3 to 6, or accept making them twice?

Phase 2 should not start before 0.7.0 has been tried on real PCs (list in [STATUS.md](STATUS.md)); otherwise old and new bugs cannot be told apart.
