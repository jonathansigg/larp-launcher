# The launcher with functions ported to Blood

Phase 2 (pilot) of the [migration plan](../docs/blood-migration.md): Blood owns `main`, the launcher is a Rust static library in it, and
the logic of `ini`, `nvheap`, `stuck` and `titlevalues` runs in Blood. **The releases and `cargo build` do not use this folder.**
No release gets Blood in it before the maintainer has tried the pilot on Windows.

| Folder | What it is |
|---|---|
| `larp/` | the ported code with its tests, one file per Rust module, and `door.blood`, the one way in |
| `launcher/` | the program: `main`, and the function Rust calls back |
| `door/` | the ported code as a shared library, for the launcher's tests on Linux only |

## Build and test

Needs Blood 0.0.26 and Clang 16 or newer on `PATH` beside what the launcher needs; on Windows Git Bash, Python, and Microsoft's C++ tools and SDK.

    blood/build.sh test            # Blood's tests; on Linux also all of the launcher's with Blood in use
    blood/build.sh ../pilot-out    # ../pilot-out/larp-launcher-blood(.exe)
    ../pilot-out/larp-launcher-blood --blood-compare 7    # Blood against Rust; the number is the seed
    xvfb-run -a blood/open-check.sh ../pilot-out/larp-launcher-blood    # opens it in temporary folders (Linux)

The program's build reuses the scripts of [gate 1](../spike/blood/gate1/README.md) and works on a copy of the files Git knows, so `git add` new
ones first. The workflow *Blood pilot* does all of this on Linux and Windows and keeps the Windows program for 30 days (`blood-pilot-windows`).

## How a call goes

1. The function in `src/<module>.rs` asks `src/blood.rs` first. That file is there only with the Cargo feature `blood`.
2. `src/blood.rs` sends the function's name and its arguments as JSON to `larp_blood`, which calls `larp.answer` in `larp/door.blood`.
3. When Blood is not there or refuses the arguments, the Rust version goes on.

Rules for ported code:

- **A trap ends the launcher** (exit code 101), so nothing may trap on any input: check before indexing and subtracting, limit sums of values from outside.
- State stays in Rust and is handed in and back (`stuck::Tracker`). A function passed as an argument stays there too: for
  `ini::remove_key_lines` Blood names the key lines and Rust answers which to drop.
- JSON has neither NaN nor infinity, so an `f64` goes as its bits.
- A new function needs its Rust tests ported and a place in `src/blood_compare.rs`. A whole command goes into `table::PORTED` as well.
- While both versions exist, change both.

## To try by hand on Windows

The program uses the same `%APPDATA%\larp-launcher\launcher.json` as the installed launcher: copy that file first, and choose a copy of larp.
It counts as version of `Cargo.toml` and offers newer releases, which are all Rust.

- [ ] *Graphics & display* shows the settings of `settings.ini`; change one, save, and look at it in larp's F10 menu. The file's other lines are as before.
- [ ] Settings show the game's own values (marked "Game") after a run of larp.
- [ ] Change a key on the *Controls* page and take over a profile there.
- [ ] PLAY, *Stop* and a normal end: the Start page never says that Windows must be restarted.
- [ ] The list in the [gate 1 README](../spike/blood/gate1/README.md), if it was not done yet.
