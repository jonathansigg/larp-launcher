# larp Launcher: instructions for Claude

Windows app (Tauri 2) that installs, updates and starts [larp](https://github.com/larpcity/larp) and manages its settings, mods and backups. Rust in `src/`, plain HTML/JS in `ui/` (no npm, no tauri-cli), website in `site/`.

**Read first:** [docs/STATUS.md](docs/STATUS.md) (where things stand, what is open). Then, when needed:

- [docs/development.md](docs/development.md): code map, build, tests, release steps, known pitfalls, decisions and why
- [CONTRIBUTING.md](CONTRIBUTING.md): house rules for code and translations
- [tools/shots/README.md](tools/shots/README.md): screenshots and demo GIF
- [docs/google-oauth-setup.md](docs/google-oauth-setup.md): the Google Drive client
- `docs/superpowers/`: the original designs and plans (history; the code has moved on)

## Keeping this knowledge current

Git is the only place that follows the maintainer to another computer; Claude's own memory does not.

- **Start:** `git pull --ff-only`, then read `docs/STATUS.md`.
- **End of any work that changed something:** update `docs/STATUS.md` (done, open, waiting on whom) and commit it with the work. Put lasting knowledge (a decision, a pitfall) into `docs/development.md`.
- **This repository is public.** Never write real names, e-mail addresses, PC or user names, home paths, hardware of a real person, secrets or where secrets are kept into it.

## Working with the maintainer (jonathansigg)

- Answer in German, plainly: what changed, what it means, what is still open. Code, commits, docs, issues and posts are in English.
- Speed matters: independent work goes to parallel subagents, each in its own worktree; shared files are no reason to wait (merge conflicts are resolved afterwards). Remove worktrees and branches after the merge.
- When the maintainer's own Claude session works on this repo, pushing, tagging, releasing and posting (discussion #4401, replies on own PRs) is allowed without asking again; report the links. Still ask for: personal data, payments, account settings, deleting user files, new communities or accounts. This does not apply to anyone else's clone or fork.
- Goal: as much attention for the app as possible, honestly. No spam, no duplicate posts.

## Hard rules

- **Never name the game** in the repo, on the website or in posts, and use none of its assets. Say "larp", "the game" or "the title".
- The launcher never ships or downloads game files.
- Never touch larp's or the launcher's files while the game runs. Never overwrite user data without a backup; respect the protected paths in `src/install.rs`.
- Tests use temp folders and `LARP_LAUNCHER_DIR`, never a real larp installation, save or launcher.json.
- Never print or commit the Google client secret. Never type passwords, secrets or personal data into forms for the maintainer.
- Never run downloaded programs while developing. Never add flags that skip the AI assistants' permission prompts.
- Contributions to larpcity/larp are made from a fresh clone of the fork (jonathansigg/larp), never from other larp checkouts on the PC.

## Every change

1. Every text in all five languages (de, en, es, fr, pt-BR): `ui/i18n.js` and `src/i18n.rs`.
2. A new `invoke("...")` command also needs a handler in `tools/shots/stub.js`.
3. `cargo test`, `cargo clippy --all-targets`, `node --check` on changed JS, `python -I -m unittest discover -s tools/shots -p "test_*.py"`.
4. Add a line to the top section of `CHANGELOG.md`; it becomes the release notes.
5. Commits by the maintainer use `jonathansigg` with the GitHub noreply address, never a private e-mail; AI-assisted commits carry a `Co-Authored-By` line.
