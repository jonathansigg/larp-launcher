# Status

Last updated: 2026-12-28. Update this file at the end of every piece of work (see [CLAUDE.md](../CLAUDE.md)).

## Next session (written 2026-12-28 on Linux)

First:

- Check `git status`, then `git pull --ff-only` (the Windows clone needs it too).
- **Ask the maintainer:** was *Publish branding* clicked at Google? The deadline (2026-12-22) has passed and the state is to be checked; if it expired, the brand verification has to be done again. Has PortWatch decided on the listing (see *Waiting on others*)?
- **Review the pull request for #15**, then ask which issue comes next (#16 and #17 are not started):
  - [#15](https://github.com/jonathansigg/larp-launcher/issues/15) larp-more-better as a second engine (Windows only): **implemented in a pull request** (card on the Installations page: install, update, start, back up; setup and settings stay in its own window). **Not yet tried on Windows or in the app.** The maintainer approves the [design note](superpowers/specs/2026-12-28-larp-more-better-design.md) at review. To check on Windows: install into a new folder, run its setup, Play, update, back up, and choose the folder again after its setup moved it.
  - [#16](https://github.com/jonathansigg/larp-launcher/issues/16) Linux setup for it, written in Blood.
  - [#17](https://github.com/jonathansigg/larp-launcher/issues/17) rewrite the launcher in Blood (a spike first).

Recent work:

- **Claude instructions** from jonathansigg/ai-tools installed in `.claude/` (2026-12-28); the root `CLAUDE.md` is unchanged.

- **Documentation** brought up to date on 2026-12-28; the roadmap (and its image) now counts up to 0.6.3 and lists #15 to #17 as exploring. The screenshots and the demo GIF were not redone for 0.6.3.
- **Ultrawide (v0.6.3, PR #14):** new output sizes, HUD *screen edges* recommended on wider than 16:9, a note for screens larp has no size for. The maintainer tried the test build on Linux and confirmed it; not tried on Windows; the *screen edges* radar on Series S is unchecked. The sizes come from scanning `bin\larp.exe`; checked read-only against a real larp.exe.
- Issue #11 (faster CI): `LOCAL_RUNNER` is `false` since 2026-12-28; pull requests skip the release build.
- `install.sh` and `install.cmd`/`install.ps1` came in with PR #10. **The Windows script has not been run yet:** try it on Windows (install, run again, System > uninstall removes exe and Start menu entry).
- A ruleset requires a review on `master`; the owner merges pull requests with admin rights after their ok. `gh` was signed in again on 2026-12-28.

Still open from earlier:

0. **v0.6.0 (2026-12-18):** larp from GTA HUB's copy by default (`source::DEFAULT_REPO`), a clear message for blocked servers, **Swiss German (`de-CH`, Züritüütsch) as the sixth language** (launcher and website), the video tour in README and on the site. Swiss German was translated by AI from the German texts: ask the maintainer to read through it in the app and note wording to fix. Not tried in the launcher itself on Windows or Linux; `cargo test` ran in CI only.
   - larp has not moved again: GTA HUB calls its page a read-only copy of git.larpcity.xyz. GitHub blocked larpcity/larp on 2026-12-16 after a DMCA notice (HTTP 451). A whole download from the mirror was not checked, because the provider's malware filter blocks lucia.st and git.larpcity.xyz on the PC used.
   - Screenshots, demo GIF and roadmap were redone for 0.6.0 on Linux with headless Chromium (Inter instead of Segoe UI). The site has no Swiss German screenshots; it shows the German ones.
1. Issue [#2](https://github.com/jonathansigg/larp-launcher/issues/2): fixed in v0.5.2 (the launcher wrote `mfg_unlocker = on`, larp accepts only `1`; `settings::repair_menu_flags` corrects old files before each start). Not tried in the game. Waiting for the reporter; close the issue when they confirm.
2. Issue [#1](https://github.com/jonathansigg/larp-launcher/issues/1) is answered and closed: a bug of v0.4.2, fixed since v0.5.0.
3. On GitHub's Windows runner two tests that wait for PowerShell (`joblock::a_held_lock_survives_only_its_process`, `launch::start_reports_stderr_failure_and_logs_it`) ran into their time limits once when it was very slow; the rerun passed. Longer limits would help if it happens again.
4. **Open bug, shader preparation on Windows (seen 2026-12-15 with v0.5.1, larp's plugins on):** all pipelines were made and `preload done, leaving` was logged, then `vise-menu.asi` crashed (0xc0000005) while larp ended, and `larp.exe` stayed: no window, one thread, 13 GB. Stop in the launcher did not help either. `taskkill /F` answers "There is no running instance of the task" although tasklist lists the process: it has ended for Windows but a thread is stuck in it; only a restart of the PC removes it. What holds the thread is unknown.
   - The launcher says "Game is running" in that state, also after its own restart. To do: tell such a process from a running one and say that Windows must be restarted; `procs::stop_larp` throws its result away, report it; write guards must stay on, as larp's files may still be in use.
   - To check: whether the preparation without mods ends cleanly, and whether the 5 s of `end_hung_preparation` are involved.
   - The window is hidden on Linux only (`linux::can_hide`); on Windows it opens. Find out whether it can be hidden there.
5. **Screen choice (Windows), released in v0.5.3:** `src/screen.rs`, `ui/screen.js`. larp has no option for it, so the launcher moves larp's window after it appears and sets `LARP_RESOLUTION` for that run. Confirmed by the maintainer in the game (2026-12-15: borderless on a 4K TV beside an ultrawide main screen). Limits: no list on Linux; larp reads HDR from the first screen only (`crates/larp-gpu/src/hdr.rs`, `EnumOutputs(0)`), so its brightness values are those of the main screen.
   - **Safe Mode hint, same version:** larp leaves `cache/safe-mode.marker` while it runs; one left over makes the next start windowed, without mods and frame generation. `get_state.safe_next` shows the switch under PLAY, `prepare::skip_safe_mode` removes the marker. Alt+F4 ends larp cleanly. Checked headless and by unit test only, not yet with a real crash.
   - The maintainer does not want the game library (drafted 2026-12-15). Settings profiles: proposed, not decided.
   - If `LOCAL_RUNNER` is ever `true` again: while the maintainer plays, do not let a `master` run start on that PC.
6. **Crash help, NVIDIA shader heap, released in v0.5.4:** `src/nvheap.rs` reads larp's line `nvidia … effective application: profile "X" …, shader heap …` from the start of the failed run's play.log and gives the fitting text and command for 0x887A0005/6: plain, with `--allow-existing-profile` (larp.exe in another program's profile), none (heap large enough, or a profile matched by path only). The texts are `crash.heap_*.fix` in `src/i18n.rs`; the panel shows the command with a copy button (`?scene=crash` in the stub). Without that line (older larp) the general text stays. Checked by unit tests, against the log of a real crash, and headless; not yet seen in the launcher after a real crash. After the heap was raised to 2048 MB the maintainer played 3.5 hours in one run without a crash (2026-12-15; before, it crashed after about ten minutes).
7. **Mod zips with a `mods` folder, released in v0.5.5:** own mods and Discover mods install the zip's whole `mods/` folder, also below one common top folder, with data in subfolders (`custom_mods::mods_root`, rules in development.md). Checked with unit tests and with LeonidaVoices v1.2.0 in a temp folder (install, state, delete); the maintainer tried the test build and confirmed it (2026-12-15). Open: two mods that both bring `ViceHook.dll` conflict, the second one is refused.
8. To try by hand on Windows: the update from v0.4.2 through the launcher, *Prepare and play* / *Only prepare shaders* (larp's window opens there, that is expected) and *Stop*, installing a runtime from the Runtimes card.
9. Issue [#8](https://github.com/jonathansigg/larp-launcher/issues/8) (2026-12-22, Linux): larp does not start from the launcher; the log shows a D3D12 device failure under Wine (`no usable D3D12 device`, RTX 4070) while the crash panel said "GPU without ray tracing" and suggested `LARP_ALLOW_NO_RT=1`. The crash help now separates the two: exit 78 with that line in play.log shows `crash.d3d12_device.*` (check vkd3d-proton, the Vulkan and GPU drivers, the discrete GPU on a laptop), a plain exit 78 keeps the ray-tracing advice. `src/known_crashes.json`, `src/i18n.rs` (six languages), test `exit_78_d3d12_device_is_not_no_raytracing` in `src/crash.rs`. Unit-tested; not seen in the launcher after a real failure. Merged as 709d2fc (2026-12-22), released in v0.6.2. The launch failure itself is in larp/wine/vkd3d-proton, not the launcher; the reporter should update vkd3d-proton and the Vulkan driver and confirm whether they set LARP_* variables in their session. Note: the eight `build::tests` fail on this PC only (`safe.bareRepository=explicit` in the global git config); they pass on a clean master and in CI, unrelated to this change.

## Now

- **Latest version:** v0.6.3, published 2026-12-28 with all six files, the Windows hashes checked (better ultrawide support, PR #14). Not tried on Windows; screenshots were not redone.
- **Video tour (2026-12-18):** 7 YouTube videos (en, de, Swiss German, es, fr, it, pt-BR), linked in the README and on the website (`VIDEO_URLS` in `site/script.js`, en/de). Made from the web demo frames (tools/shots scenes) with the maintainer's own voice recordings and music; the build scripts are not in the repo. The README picture is `docs/images/video-tour.jpg`.

- Before it v0.6.2 (2026-12-22): the crash help names the real cause of exit 78 (a D3D12 device failure under Wine vs. a GPU without ray tracing).
- Before it v0.6.1 (2026-12-18): the launcher updates itself on Linux too.
- Before it v0.6.0 (2026-12-18): larp from GTA HUB's copy by default, Swiss German, video tour.
- Before it v0.5.6 (2026-12-15): larp from git.larpcity.xyz (stored GitHub sources switch by themselves, `source::moved`), larp's UPDATE zips install again (`install::zip_root` refused their loose `INSTALL-UPDATE.txt`), problem reports go to larp's new server.
- Before it v0.5.5 (2026-12-15): mod zips with a `mods` folder install with their data.
- Before it v0.5.4 (2026-12-15): the crash help gives the NVIDIA shader heap command that fits the PC.
- Before it v0.5.3 (2026-12-15): choose the screen, Safe Mode explained.
- Before it v0.5.2 (2026-12-15): MFG Unlocker really switches on.
- Before it v0.5.1 (2026-12-15): HDR on Linux.
- Before it v0.5.0 (2026-12-15): larp's combined releases for AMD and Linux, GitHub as the default source, shader preparation (`src/prepare.rs`), the Runtimes card (`src/runtimes.rs`), smooth scrolling on Linux, installation guides (`docs/install/`).
- Before it v0.4.2 (2026-12-11): new larp folders use git.larpcity.xyz. Before it v0.4.1: larp can be installed from its new home git.larpcity.xyz and other Git sites (`modhost::source_releases`, `source::OFFICIAL_REPOS`). Before it v0.4.0: Linux, Discover mods (PortWatch), mods from any Git repository, web demo.
- **Listed by larp:** [larpcity/larp#4673](https://github.com/larpcity/larp/pull/4673) was merged on 2026-12-11. larp's `docs/setup-and-quickstart.md` section 7 describes the launcher; the README's guide table names it.
- Also merged there: [larpcity/larp#4406](https://github.com/larpcity/larp/pull/4406) (larp logs the title's own setting values, read by `src/titlevalues.rs`) and [larpcity/larp#2668](https://github.com/larpcity/larp/pull/2668) (ultrawide cinematic bars).

## Waiting on others

- **PortWatch listing** (2026-12-18): everything for the form is in [docs/portwatch/listing.md](portwatch/listing.md), the proof of ownership in `.portwatch`. Submitted on 2026-12-18 (category "launchers"); it waits for PortWatch's staff, flagged "Similar name" and "Leak site link". The second is most likely the README naming git.gtahub.st and lucia.st (the default source on `master`); PortWatch checks on its server, so this is not certain. The maintainer chose to wait for the review rather than change the default. If it is refused for that, the fallback is `git.larpcity.xyz` as the default again, with the mirror still allowed as a source one types in. When the listing is live, keep its text in step with the app.
- **Google** (brand verification of the Drive sign-in, logo): verified on 2026-12-15 with the own domain, minutes after it was confirmed in the Search Console as a *Domain* property (it had been refused for the github.io address). *Publish branding* had to be clicked within 7 days (by 2026-12-22), or the result expires; **whether that happened is to be checked.**
- **Website:** https://larplauncher.app/ since 2026-12-15 (domain and DNS at Cloudflare, records "DNS only"; GitHub Pages serves it, the custom domain is set in the repository's Pages settings; the old github.io address redirects). It was not on Google under the old address. On 2026-12-15 the domain was confirmed in the Search Console, the sitemap read (3 pages) and indexing requested; check with `site:larplauncher.app` whether it is listed. Keep Google's TXT record in the DNS.
- **larp's GitHub page answers 404 since 2026-12-15** (the whole account `larpcity`). The maintainer confirmed the same evening that git.larpcity.xyz is the official home now; its release notes say so too. The links to larpcity pull requests and the discussion above and below are dead for everybody else. A new place for the launcher's post needs an account on git.larpcity.xyz: the maintainer's decision.

## Open

- **Blood rewrite (#17):** desk check done on 2026-12-28 ([blood-spike.md](blood-spike.md)): not advisable now. Deferred by the maintainer (2026-12-28): look again when Blood is further on Windows and TLS. The spike (build and run) was not done.
- **Streaming budget recommendation (found 2026-12-28, not fixed):** the launcher's log recommendation can set a 3000 MB streaming budget on a 16 GB card, and larp then refused many texture loads. Worth checking the finding for a full card in `src/perf.rs` (a quarter of the card's budget, 1500 to 6000 MB).
- **Code signing: SignPath Foundation declined** (answer to the application of 2026-12-09): not enough public visibility yet (stars, forks, contributors, articles, independent discussions); applying again later is welcome. Before that, collect evidence: independent posts, larp's guide naming the launcher, download numbers, more stars. On 2026-12-15: 4 stars, 0 forks, about 775 downloads (592 of them v0.4.2). When a certificate comes: signing step in `release.yml`, the README's code signing policy, the notes footer in `release.yml`, and larp's guide (section 7 says "unsigned").
  - **Plan (2026-12-15): no money for now, apply around June 2027** to [OSSign](https://ossign.org/) (free, Sweden; needs 6 months of activity, applications were suspended) and again to SignPath.
  - Paid fallback: Certum Open Source in the cloud (49 EUR a year, individuals only). Ask first about the country of residence and the donation link, and wait for news on the attack on Certum of 3 to 6 December 2026. Microsoft Artifact Signing takes individuals from the USA and Canada only. No certificate removes the SmartScreen warning at once.
- **larp lives on git.larpcity.xyz** (2026-12-15). Before, v0.4.2 had it as the default, v0.5.0 to v0.5.5 GitHub. If GitHub comes back, nothing has to change. Not tried: submitting a real problem report there (needs an account; field names checked against Forgejo's source and the repository's template), and a build in a clone made from the old address. Launchers up to v0.5.5 cannot list larp's releases without an older cached list until they are updated; their own update comes from this repository and works.
- **HDR on Linux:** the launcher now sets `PROTON_ENABLE_WAYLAND=1` when HDR is on and the main screen is in HDR mode (`linux::wayland_for_hdr`, KDE only). A query program under GE-Proton11-17 got HDR10 for the screen with it and SDR without. Confirmed in the game (2026-12-15: `swap chain: HDR10 … active`, v1.3.1 on an RTX card). Released in v0.5.1. Not checked: mouse, full screen and Alt+Tab through Wayland, AMD cards, other desktops than KDE (the switch stays off there).
- **larp's Intel Arc builds** (`-arc` zips) are not listed: `releases::lines_of_tag` knows NVIDIA, AMD and Linux.
- **Not yet tried by hand:** a real shader preparation on the invisible screen (to its end, stopped, with *Play afterwards*) and on Windows; installing a runtime from the card; Streamline under Proton; installing mods from Discover mods and from other Git sites; updating WorldSmith; VISE under Proton; restoring a backup on Linux.
- **Linux self-update** (v0.6.1): `selfupdate::Kind::LinuxTar` takes `larp-launcher` from `larp-launcher-linux-x86_64.tar.gz` (sha256 checked, ELF checked, mode 755) and swaps it in like the Windows exe. Checked by unit tests only; a real update on Linux (from v0.6.1 or newer to the next release) is still to be tried by hand. Launchers up to 0.6.0 on Linux answer *Check for updates* with "up to date" and need one update by hand.
- **Linux, still missing:** case-insensitive mod file names; a larp install without its own scripts is refused.
- **PresentMon is untested on real hardware**, including the administrator prompt. Feedback goes into 0.5.x.
- **"Game runs slightly fast" at 40 fps:** suspected `frame_rate = 40` (the game timer's least step makes parts run about 4/3 speed). 30 fps was suggested; not confirmed. If confirmed, show a hint next to the setting.
- **Stutter analysis (2026-12-09):** in the one log examined, the cause was the GPU limit (about 88 % busy, about 8900 draws in races), not shader loading (every pipeline came from the cache).
- **Full card memory (2026-12-15, Linux):** with full textures and DLSS "ultra quality" at a very wide resolution a run fell to 8 to 12 fps, card memory full and the GPU 100 % busy. Textures one level down and "quality" were suggested; the result is not known. larp's log then advises a larger streaming budget, which does not fit when the card is full.
- **Grainy picture (2026-12-15, Linux):** suggested film grain off, ray-traced shadows on medium, `ssro_sample_count` 4; the result is not known.
- Ideas from the roadmap: settings profiles; copy the shader cache into an existing installation (today: only into a new one).
- Only the maintainer can do: Fluxer posts (drafts were written), the repository's social preview image.

The public plan is in [ROADMAP.md](../ROADMAP.md).
