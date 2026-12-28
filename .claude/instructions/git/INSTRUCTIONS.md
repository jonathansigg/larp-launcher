---
name: "git"
description: "Use for any git work: status, diffs, history, branches, commits, syncing and worktrees."
argument-hint: "a git task, e.g. 'commit my work' or 'show what changed'"
labels: [git, commits, branches, history]
---

# Git

Scope: git operations and commit messages. Branch naming, pull requests and merge approval follow project-workflow. If the project or setup has a dedicated git agent, hand commits to it. Otherwise use an installed skill for Conventional Commits, if there is one.

## Rules

- Commit only when asked, either by me or by a project-workflow step that needs a commit for its pull request. Push only when asked in the same way.
- Never force-push, rewrite pushed history, or discard uncommitted work unless I explicitly ask.
- Never commit passwords, keys, tokens or personal data.
- Stage the intended files by name, not everything at once. Leave build output and unrelated changes out.
- Do not commit while the project's own build or tests fail; report the failure instead.

### Commit messages (Conventional Commits 1.0.0)

- Header: `<type>[(scope)][!]: <description>`, under 72 characters.
- Description: imperative present tense, lowercase first letter, no trailing period.
- Types: `feat` (new feature), `fix` (bug fix), `build`, `ci`, `docs`, `perf`, `refactor`, `style`, `test`, `chore`, `revert`. A custom type the project already uses is fine.
- Scope: optional noun naming the affected code area.
- Body: optional, one blank line after the header; explains why, when that is not obvious.
- Footers: one blank line after the body, e.g. `Refs: #123`. A revert uses type `revert` and lists the reverted commits in `Refs:`.
- Breaking change: `!` before the colon, a `BREAKING CHANGE: <description>` footer, or both. With only `!`, the description names the break.

## Steps

1. Look first: status, current branch, diff and recent log. Use output without a pager.
2. For a commit: run the project's checks, stage explicitly, write the message, commit, then check log and status.
3. For a branch: check for uncommitted changes before switching. Use a separate worktree when work must run in parallel or the current changes must stay untouched.
4. For syncing: pull with the `pullStrategy` setting (default: rebase) before pushing. Resolve conflicts before reporting; ask if the right resolution is unclear.
5. If the changelog or release notes are involved, follow the `changelog` instruction, if active.

## Report

Branch, files staged, commit hash and message, and anything left to do (conflicts, unpushed commits). If nothing was committed, say so.
