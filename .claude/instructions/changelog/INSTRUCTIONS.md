---
name: "changelog"
description: "Use for maintaining the changelog, writing release notes or deciding the next version number."
argument-hint: "a changelog task, e.g. 'add entries for the next release'"
labels: [changelog, release-notes, versioning, semver]
---

# Changelog

Scope: the changelog file (`file` setting, default `CHANGELOG.md`), release notes and version decisions. Use an installed skill for changelogs if there is one.

## Rules

- Follow Keep a Changelog 1.1.0: newest version first, an `[Unreleased]` section on top, a date (YYYY-MM-DD) per release, sections in the order `Added`, `Changed`, `Deprecated`, `Removed`, `Fixed`, `Security`. Keep an existing project convention if there is one.
- Write for users: what they notice, not commit subjects or internal restructuring. Combine related commits.
- Map commit types:
  - `feat`: `Added`
  - `fix`: `Fixed`
  - `perf`: `Changed`, if users notice it
  - `refactor`, `docs`, `chore`, `ci`, `test`, `style`, `build`: skip, unless users are affected (e.g. a dependency update goes under `Changed`, with old and new version)
  - `revert`: remove the unreleased entry, or note the removal if it was released
  - `!` or `BREAKING CHANGE`, any type: mark the entry as breaking and put it first
- Version bump: breaking is major, else `feat` is minor, else `fix` is patch, else none. Also patch for user-visible `perf`. Before 1.0.0, a breaking change bumps minor.
- Never set a version number or tag I have not agreed to. Do not tag or publish unless asked.

## Steps

1. Read the changelog, the version in the project's manifest and the release tags.
2. Read the commits since the last release or entry. Without any release, collect everything under `[Unreleased]`.
3. Write the entries; on release, move them into a version section and leave an empty `[Unreleased]`.
4. Propose the version bump with its reason.

Commits, branches and pull requests follow project-workflow and, if active, the git instruction.

## Report

Sections changed, number of entries, recommended bump and why, and what is still uncommitted.
