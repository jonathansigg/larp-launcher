# Status

Last updated: 2026-12-11. Update this file at the end of every piece of work (see [CLAUDE.md](../CLAUDE.md)).

## Now

- **Latest release:** v0.4.2 (2026-12-11): new larp folders use git.larpcity.xyz. Before it v0.4.1: larp can be installed from its new home git.larpcity.xyz and other Git sites (`modhost::source_releases`, `source::OFFICIAL_REPOS`). Before it v0.4.0: Linux, Discover mods (PortWatch), mods from any Git repository, web demo.
- **Listed by larp:** [larpcity/larp#4673](https://github.com/larpcity/larp/pull/4673) was merged on 2026-12-11. larp's `docs/setup-and-quickstart.md` section 7 describes the launcher; the README's guide table names it.
- Also merged there: [larpcity/larp#4406](https://github.com/larpcity/larp/pull/4406) (larp logs the title's own setting values, read by `src/titlevalues.rs`) and [larpcity/larp#2668](https://github.com/larpcity/larp/pull/2668) (ultrawide cinematic bars).

## Waiting on others

- **SignPath Foundation** (free code signing): application submitted 2026-12-09, no answer known. When accepted:
  1. add the signing step to `.github/workflows/release.yml`
  2. remove "application pending" from the README's code signing policy and the release-notes footer in `release.yml`
  3. tell larp: section 7 of their guide says "unsigned" and that the checksum does not authenticate the publisher
- **Google** (brand verification of the Drive sign-in, logo): was waiting on a 24-hour limit on 2026-12-09; state since then unknown.

## Open

- **larp has moved to git.larpcity.xyz** (Forgejo; the GitHub repository calls itself a read-only mirror; on 2026-12-11 the two `main` branches differed). It is the launcher's default for new folders since v0.4.2 (`source::DEFAULT_REPO`); existing folders keep their source. *Report a problem* still opens a GitHub issue, and a repository without releases still falls back to larpcity/larp on GitHub.
- **larp's Intel Arc builds** (`-arc` tags) are not listed: `releases::line_of_tag` knows NVIDIA, AMD and Linux.
- **Not yet tried by hand since 0.4.0:** installing and building larp from git.larpcity.xyz; installing mods from Discover mods and from other Git sites; updating WorldSmith; VISE under Proton; restoring a backup on Linux.
- **Linux, still missing:** the self-update, case-insensitive mod file names; a larp install without its own scripts is refused.
- **PresentMon is untested on real hardware**, including the administrator prompt. Feedback goes into 0.4.x.
- **"Game runs slightly fast" at 40 fps:** suspected `frame_rate = 40` (the game timer's least step makes parts run about 4/3 speed). 30 fps was suggested; not confirmed. If confirmed, show a hint next to the setting.
- **Stutter analysis (2026-12-09):** in the one log examined, the cause was the GPU limit (about 88 % busy, about 8900 draws in races), not shader loading (every pipeline came from the cache).
- Ideas from the roadmap: settings profiles; copy the shader cache into an existing installation (today: only into a new one).
- Only the maintainer can do: Fluxer posts (drafts were written), the repository's social preview image.

The public plan is in [ROADMAP.md](../ROADMAP.md).
