# Blood spike (issue #17)

Small programs that try, in Blood 0.0.26, what the launcher needs. Everything here was built and
run on Ubuntu 24.04 (x86-64) on 2026-12-29. **Nothing was run on real Windows**: "Wine" below means
a Windows program, built on Linux, under Wine 9.0.

| Need | Linux | Windows |
|---|---|---|
| HTTPS with the system's TLS, streamed to a file, SHA-256 | works: libcurl | works under Wine: WinHTTP |
| Open, save and folder dialogs | works: desktop portal, zenity, kdialog | not run; `ui.desktop` has them |
| Start a program: arguments, folder, environment, output, detached | works | works under Wine |
| Window (`pkg/ui`) | works, in Xvfb with software Vulkan | not built, see below |
| Build for Windows on Linux | works for programs without `pkg/ui` | |

The first check on real Windows, with today's launcher under a Blood `main`, is in [gate1](gate1/README.md).

## Build

Needs `blood` 0.0.26 on `PATH` and:

    apt-get install clang-19 lld-19 libcurl4-openssl-dev libdbus-1-dev
    # for the window
    apt-get install libwayland-dev libxkbcommon-dev libxcb1-dev libxcb-randr0-dev \
        libharfbuzz-dev libfontconfig-dev libfreetype-dev mesa-vulkan-drivers
    # to build for Windows and to try the result
    apt-get install mingw-w64 llvm wine

The window also needs [wgpu-native](https://github.com/gfx-rs/wgpu-native/releases) v29 (tried:
v29.0.1.1): `include/webgpu` in `/usr/local/include`, `libwgpu_native.so` in `/usr/local/lib`, then
`ldconfig`. The `BLOOD_CC` wrapper from the `pkg/ui` README did not work here: Blood refuses headers
outside the package for a downloaded `ui`, except in system folders.

    blood check && blood lint && blood test dialogs
    mkdir out
    for p in fetch dialogs process window; do blood build $p.main -o out/$p; done

For Windows:

    ./mingw-libs.sh winlib
    export LIB=$PWD/winlib
    for p in fetch process; do blood build $p.main --target windows-x64 -o out/$p.exe; done

`mingw-libs.sh` gives MinGW-w64's libraries the names Blood's linker call expects and adds three
symbols that only Microsoft's startup library has. Blood supports only the MSVC libraries, so this
is good for tests, not for a release. The linker warns `found both wmain and main`; that is harmless.
On this machine Wine 9.0 crashed at once (`free(): invalid pointer`) until `TMPDIR` was unset.

## fetch: HTTPS

    out/fetch URL FILE SHA256 [PROXY]
    wine out/fetch.exe URL FILE SHA256 [PROXY]

`fetch/curl.blood` calls libcurl, `fetch/winhttp.blood` calls WinHTTP; both through `extern service`,
without C code. Neither turns a check off. A 144 MB release file, loaded from GitHub:

    libcurl: 900 waits while streaming
    ok: 144212448 bytes, sha256 48d8559540831112ae35d5699db990eec5176566eee8e3ac29505fd34e62c1e6
    WinHTTP: 2201 reads while streaming
    ok: 144212448 bytes, sha256 48d8559540831112ae35d5699db990eec5176566eee8e3ac29505fd34e62c1e6

The Linux program used 13 MB of memory at most. A wrong SHA-256 or HTTP 404 ends with exit code 1
and leaves no file. A program that is killed leaves `FILE.part`.

libcurl must be 7.85 or newer (`CURLOPT_PROTOCOLS_STR`); with an older one, such as 7.81 in Ubuntu
22.04, the program stops with an error. When the server closes the connection too early, libcurl
reports it, but WinHTTP under Wine does not: there only the SHA-256 catches the short file.

`tls-test.sh` starts local servers with good and bad certificates and fails if one is not treated as below:

    unshare -m env TRUST=1 ./tls-test.sh out/fetch
    unshare -m env TRUST=1 ./tls-test.sh out/fetch.exe wine

| Certificate | libcurl | WinHTTP under Wine |
|---|---|---|
| good | ok | ok |
| good, but its CA is not trusted (run without `unshare` and `TRUST`) | refused (60) | refused (12157) |
| wrong name | refused (60) | refused (12157) |
| expired | refused (60) | refused (12157) |
| self-signed | refused (60) | refused (12157) |
| redirect from https to http | refused (1) | refused (12156) |

Wine has its own WinHTTP and does TLS with GnuTLS. So this shows that the calls are right, not how
Windows' own SChannel behaves. Certificate revocation is not checked (WinHTTP's default).

Why not `tls.openssl`: it is Linux only, TLS 1.3 only, and `http` has no provider for it, so the
HTTP part would have to be written by hand.

## dialogs: open, save, folder on Linux

    out/dialogs open|save|folder auto|portal|zenity|kdialog START_FOLDER

`auto` asks the XDG desktop portal (over libdbus), then zenity, then kdialog. Tried in Xvfb with
openbox, `xdg-desktop-portal-gtk`, zenity 4.0.1 and kdialog, with `xdotool` as the user, and with
spaces and umlauts in the names:

| | portal | zenity | kdialog |
|---|---|---|---|
| open | picked | picked | picked |
| save | picked | picked | picked |
| folder | picked | picked | picked |
| Escape in the open dialog | cancelled | cancelled | cancelled |

- zenity 4.0.1 does not show the suggested name for a new file; the user has to type it.
- The portal call passes no parent window, so the dialog is not tied to the program's window.
- With no portal and no tool the program says so (exit code 3).
- `portal_ask` blocks. A real program has to run it on a task of its own.

## process

    out/process FOLDER

Starts itself with five arguments (spaces, a quote, a closing backslash, umlauts), in `FOLDER`, with
one variable set and one removed, and prints what the child saw, its stderr and its exit code (7).
It then starts a detached child, which writes `later.txt` after the parent has ended. Linux and Wine
gave the same output, apart from the path style.

Blood keeps only 8 bits of an exit code (`std.sys.Exit.Code { code: u8 }`), also on Windows, where
codes such as `0xC0000005` tell a crash apart.

## window

    xvfb-run -s "-screen 0 560x340x24" out/window

![The window after one click on "Next step"](window/screenshot.png)

Opened over X11 and drawn by Mesa's llvmpipe; a click through `xdotool` counted up. Wayland, a real
GPU, typing and screen readers were not tried.

For Windows, `pkg/ui` did not build on Linux: its C code needs the Windows SDK. With the MinGW
headers, `d3d12_win.c` does not compile (`ID3D12Debug` is missing), and Blood refuses the headers
because Ubuntu links them from another folder. The Microsoft SDK was not downloaded, because its
license has to be accepted by a person.
