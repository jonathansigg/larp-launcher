# Gate 1: the launcher under a Blood `main` on Windows

Phase 0 of the [migration plan](../../../docs/blood-migration.md). The workflow
[Blood gate 1](../../../.github/workflows/blood-gate1.yml) builds four programs with Blood 0.0.26 and
Microsoft's tools and uploads them as the artifact `blood-gate1` (kept for 30 days). They are test
builds, not releases. The launcher's own build does not use anything in this folder.

| File | What it is |
|---|---|
| `larp-launcher-gate1.exe` | today's launcher as a Rust static library, started by Blood |
| `larp-launcher-gate1-old.exe` | the same with version 0.0.1, so that it offers an update |
| `blood-webview2.exe` | a small Blood window with WebView2 |
| `blood-fetch.exe` | the download test, only for the workflow |

## Checked by the workflow

- Each launcher is one exe with icon, version info and application manifest (`check_exe.py`, which also lists the DLLs it needs).
- A panic in a job is caught (`larp-launcher-gate1.exe --gate1-panic-check` ends with 0).
- Windows' own TLS refuses untrusted, wrong-name, expired and self-signed certificates (`../tls-test.sh`).
- The WebView2 page calls Blood with umlauts and gets them back (`blood-webview2.exe --self-test`).
- The launcher's window opens on GitHub's machine (`launcher.png` in the artifact).

## To try by hand (Windows PC, about 15 minutes)

These builds use the same state file as your installed launcher, `%APPDATA%\larp-launcher\launcher.json`, and change it:
copy it somewhere first and put it back afterwards. Put the programs into a new, empty folder. They work on the larp folder
chosen there, exactly like the normal launcher, so make a backup of it first or choose a copy. Windows may warn about an unknown publisher.

`larp-launcher-gate1.exe`:

- [ ] It opens, without a console window, with its icon in Explorer and the taskbar.
- [ ] Text and icons are sharp at the screen's scaling (125 % or 150 %), also after moving the window to a second screen with another scaling.
- [ ] The file dialogs open and take a choice, with umlauts in a name: choose a larp folder, save a diagnostics file, open a backup.
- [ ] PLAY starts larp.
- [ ] The virus scanner says nothing.

`larp-launcher-gate1-old.exe` (the title bar says 0.0.1):

- [ ] It offers the published version. After the update it restarts as that version, and the file is the normal launcher again.

`blood-webview2.exe`:

- [ ] It opens, and typing `äöüß é ç ã` shows the same text, with the right number of characters, in Blood's answer.
- [ ] Dead keys (´ then e), Alt+Tab away and back, and resizing work.

Afterwards delete the folder and `%TEMP%\blood-gate1-webview`.

If an exe does not start because `VCRUNTIME140.dll` is missing: that is a finding, please note it.
The normal launcher contains this library; these builds expect it from Windows (Visual C++ Redistributable).

## What these programs cannot test yet

- An update **to** a launcher built with Blood: no such version is published. Only the update away from one can be tried.
- Google Drive: the test build has no Google client, so it shows Drive as unavailable.
- Any launcher function written in Blood. Everything behind `main` is still Rust; that starts with phase 2.
- `pkg/ui`, which gate 1 lists as optional, and Windows on ARM.
- A signed exe, and how virus scanners judge a file that many people have.

## Build it yourself

In Git Bash on Windows, with Rust, Python, Blood 0.0.26, Clang 16 or newer, and Microsoft's C++ tools and SDK:

    spike/blood/gate1/build.sh ../gate1-out

- `launcher/lib.sh` copies the repository, turns the copy into a static library and adds the two C functions in `launcher/host.rs`.
- `launcher/app.manifest` replaces Blood's own manifest (`put_manifest.py`). Blood's lacks version 6 of the
  common controls, without which Windows would not start the launcher.
- `webview/webview.c` is the C shim: it declares the parts of WebView2 it needs itself, because Blood refuses headers from outside the package.
