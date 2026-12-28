# Blood rewrite (issue #17): desk check

2026-12-28, from the sources of anomalyco/blood (release 0.0.26). **Nothing was built or run:**
the cloud session could not download the compiler, so the spike in the issue is still open.

| Need of the launcher | In Blood 0.0.26 |
|---|---|
| Window | `pkg/ui` draws its own widgets (no web view). Linux needs Clang 19+, wgpu-native 29, a Vulkan driver and dev packages. |
| Window on Windows | Experimental. `docs/windows-bootstrap.md` says the `pkg/ui` tests passed on an earlier compiler and were not run again. |
| HTTPS | Windows: only `pkg/tls`, unaudited, "do not use in production". Linux: also `tls.openssl` (system OpenSSL). |
| File dialogs | `ui.desktop` returns `Unsupported` on Linux (the launcher uses them on both systems). |
| Accessibility, input | No screen reader support on Linux, no input method under Wayland. |
| Starting processes | `std.sys.Process` with arguments, folder, environment and captured output; on Windows only `.exe` and `.com` directly. |
| Stability | Pre-alpha; 0.0.26 again has breaking changes. No compatibility before 1.0. |

To redo by hand, not to port: the UI (about 29,000 lines of JS, HTML and CSS), the headless
screenshots, the web demo, and everything the `windows` crate does. Rust: about 60,000 lines
including tests.

**Assessment:** do not migrate now. Look again when Windows is no longer experimental and TLS is
audited or uses the system library on both systems.
