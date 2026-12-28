# larp-more-better on Linux (spike)

An experiment for running the Windows release of
[larp-more-better](https://github.com/larp-more-better/larp-more-better) on Linux:
build its setup tools natively, prepare an install folder, then start it with Proton.

**Not tested with real game files or under Proton.** Keep a backup and expect problems.
The tools build on Linux and accept the v0.9.1 release files, but a complete conversion,
a texture bake and a start have not been tried yet.
Nothing here ships or downloads game files.

## Requirements

- git, a C compiler, and cargo installed through [rustup](https://rustup.rs)
  (upstream pins its Rust version, which rustup fetches on first build)
- [Blood](https://blood-lang.org) 0.0.26, with Clang 16 or newer
- Steam with Proton
- Your own copy of the game files, in the one version larp-more-better supports
  (its converter refuses any other)

## Steps

Start in the root of this repository. Replace the names in angle brackets with absolute paths.

1. Download the Windows release zip (`LarpMoreBetter-0.9.1.zip`) from the upstream
   [v0.9.1 release](https://github.com/larp-more-better/larp-more-better/releases/tag/v0.9.1)
   and unpack it into a new folder, outside the game folder and outside any Git repository.
   The release folder is the one with `larp-launcher.exe` in it.
2. Build the tools. The tag must match the release you downloaded.

       bash tools/lmb-linux/build-tools.sh <work dir> v0.9.1

3. Build the setup program:

       cd tools/lmb-linux/setup
       blood build -o larp-lmb-setup

4. Do a dry run, which writes nothing, and read what it reports:

       ./larp-lmb-setup --game <game dir> --lmb <release dir> --tools <work dir>/tools --dry-run

5. Close the game, then run the same command without `--dry-run`.
   If it stops or is interrupted, run it again: it undoes a half-finished conversion and
   keeps finished texture packs.
6. In Steam, use *Add a Non-Steam Game*, pick the `larp.exe` that setup created in the
   release folder, and select a Proton version under *Properties > Compatibility*.
   Setup also says at the end whether `larp-launcher.exe` (launch option `--play`) can be used instead.

## What it changes

- The game folder is only read.
- In the release folder it writes the converted files and `packs/`. Files it replaces move to
  `larp-lmb-setup-backup/<date>/`. Outdated or damaged packs are renamed to `*.txp.old-<date>`;
  delete those when you need the space.
- It refuses to run while the game, its launcher or another program from the release folder runs.
- Shaders are not prepared in advance; the game does that while it runs.

## License

larp-more-better is GPL-3.0-or-later (see its
[LICENSE](https://github.com/larp-more-better/larp-more-better/blob/v0.9.1/LICENSE)).
This repository does not distribute its tools: `build-tools.sh` builds them on
your machine from the upstream source.
