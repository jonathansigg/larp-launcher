# Status

Last updated: 2026-12-11. Update this file at the end of every piece of work (see [CLAUDE.md](../CLAUDE.md)).

## Now

- **Latest release:** v0.3.4 (2026-12-09): diagnostics export, report values, optional PresentMon recording.
- `master` is ahead of the release only by README and documentation changes.
- **Listed by larp:** [larpcity/larp#4673](https://github.com/larpcity/larp/pull/4673) was merged on 2026-12-11. larp's `docs/setup-and-quickstart.md` section 7 describes the launcher; the README's guide table names it.
- Also merged there: [larpcity/larp#4406](https://github.com/larpcity/larp/pull/4406) (larp logs the title's own setting values, read by `src/titlevalues.rs`) and [larpcity/larp#2668](https://github.com/larpcity/larp/pull/2668) (ultrawide cinematic bars).

## Waiting on others

- **SignPath Foundation** (free code signing): application submitted 2026-12-09, no answer known. When accepted:
  1. add the signing step to `.github/workflows/release.yml`
  2. remove "application pending" from the README's code signing policy and the release-notes footer in `release.yml`
  3. tell larp: section 7 of their guide says "unsigned" and that the checksum does not authenticate the publisher
- **Google** (brand verification of the Drive sign-in, logo): was waiting on a 24-hour limit on 2026-12-09; state since then unknown.

## Open

- **Mods from any Git repository, and PortWatch's directory ("Discover mods"), on `feat/linux`:** done and tested, not yet tried by hand in the app (update WorldSmith, install an own mod from another site, install one from the directory).
- **Website: web demo and Linux downloads, on `feat/linux`:** done; goes online with the merge into master. The next release builds the first Linux archive (`release.yml`), not yet run.
- **Linux port (branch `feat/linux`):** builds, tests pass, starts. **Not yet tried by hand: PLAY, installing a release, restoring a backup.** The Google Drive sign-in works. A build with the Google client is the artifact `larp-launcher-linux` of the CI run. Before merging: that test. Still missing: a Linux file in the releases (`release.yml`) and the self-update from it, case-insensitive mod file names, a larp install without its own scripts is refused.
- **Check whether larp is moving off GitHub.** A commit on larp's `main` (d985b1f, 2026-12-10) calls git.larpcity.xyz "the home" and merges GitHub into it. Releases still appeared on GitHub on 2026-12-10. The launcher is tied to GitHub in `src/releases.rs` (`DEFAULT_OWNER_REPO`), `src/source.rs` (`DEFAULT_REPO`) and `src/issue.rs` (`NEW_ISSUE_URL`). If GitHub becomes a mirror or stops, these need to change.
- **PresentMon is untested on real hardware**, including the administrator prompt. Feedback goes into 0.3.5.
- **"Game runs slightly fast" at 40 fps:** suspected `frame_rate = 40` (the game timer's least step makes parts run about 4/3 speed). 30 fps was suggested; not confirmed. If confirmed, show a hint next to the setting.
- **Stutter analysis (2026-12-09):** in the one log examined, the cause was the GPU limit (about 88 % busy, about 8900 draws in races), not shader loading (every pipeline came from the cache).
- Ideas from the roadmap: settings profiles; copy the shader cache into an existing installation (today: only into a new one).
- Only the maintainer can do: Fluxer posts (drafts were written), the repository's social preview image.

The public plan is in [ROADMAP.md](../ROADMAP.md).
