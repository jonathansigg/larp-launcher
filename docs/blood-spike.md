# Blood rewrite (issue #17): what was tried

2026-12-29, Blood 0.0.26 (pre-alpha) on Ubuntu 24.04, x86-64. This replaces the desk check of 2026-12-28.
**Nothing was run on real Windows:** "Wine" means a Windows program, built on Linux with MinGW's libraries, under Wine 9.0.
The programs, their build and the full results are in [spike/blood](../spike/blood/README.md); the plan that follows from them is
[blood-migration.md](blood-migration.md).

## What the launcher needs

| Need | Result |
|---|---|
| Window on Linux | Works with `pkg/ui` (own widgets, no web view) in Xvfb with software Vulkan. Needs wgpu-native 29, a Vulkan driver and dev packages. Wayland and a real GPU not tried. |
| Window on Windows | **Open.** `pkg/ui` did not build on Linux for Windows: its C code needs the Microsoft SDK, and MinGW's headers do not replace it. |
| HTTPS | Works without `pkg/tls` (unaudited): libcurl on Linux, WinHTTP under Wine, both called without C code. A 144 MB release file arrived with the right SHA-256; wrong, expired, self-signed and untrusted certificates were refused. Windows' own TLS not tried. libcurl must be 7.85 or newer (Ubuntu 22.04 has 7.81). |
| File dialogs | Linux: `ui.desktop` has none, but the desktop portal, zenity and kdialog work from Blood. Windows: `ui.desktop` has them; not run. |
| Starting processes | Works on Linux and under Wine: arguments, folder, environment, captured output, detached. The test program started itself; **larp was not started**. Exit codes are cut to 8 bits, also on Windows. |
| Accessibility, input | From Blood's documentation, not tried: no screen reader support on Linux, no input method under Wayland. |
| Stability | No compatibility before 1.0; 0.0.26 again has breaking changes. |

## Blood and Rust in one program

Tried with throwaway programs that are not in the repository (Rust 1.100.1, `x86_64-pc-windows-gnu` for Windows).

| | Linux | Windows x64 |
|---|---|---|
| Rust calls Blood, static library | works | refused by Blood: `--staticlib is supported for arm64 Apple and Linux ELF targets only` |
| Rust calls Blood, shared library | works | works under Wine |
| Blood calls a Rust static library, which calls back | works | works under Wine |
| The launcher 0.7.0 as a Rust static library under a Blood `main` | opens and shows its Start page (Xvfb) | links; under Wine it stops where it needs WebView2, which is not installed there |

- **How:** functions with plain C types on both sides (`@export` or `@c_fn` in Blood, `extern "C"` in Rust), text as pointer and length. The functions
  called included file access and starting a program, and calls from eight Rust threads at once.
- **A trap in Blood** (such as an integer overflow) returns 0 and leaves an error code when Blood is a library. When Blood owns `main`, it ends the program (exit code 101).
- **A Rust panic** under a Blood `main` is caught as usual on Linux. In the launcher's MinGW build under Wine it ended the program;
  built for Microsoft's ABI it was caught under Wine too. On real Windows, the *Blood gate 1* workflow checks it.
- The shared library needed two more stand-ins for Microsoft's startup library than `mingw-libs.sh` has (`_DllMainCRTStartup`, `_setjmp`).
- The Windows exe had no launcher icon: Tauri adds it to programs that Rust links. `windows: Windows { icon }` in `package.blood` adds one,
  with version info and Blood's own manifest. That lacks version 6 of the common controls, which the launcher needs to start; [gate 1](../spike/blood/gate1/README.md) replaces it.

## A web view from Blood

On Linux, a Blood program with a C file of about 40 lines opened a WebKitGTK window. Its page called `__TAURI__.core.invoke` (a small replacement for Tauri's)
and got its answers from Blood. Blood refuses header folders outside the package, so the C file declares the functions itself.
WebView2 on Windows was not tried.

## Assessment

Technically, a migration in small steps is possible. Whether it works on real Windows is open, and Blood's stability has not changed since the desk check.
