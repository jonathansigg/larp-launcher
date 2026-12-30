# Contributing

Thanks for helping. This is a small community tool for [larp](https://git.larpcity.xyz/larpcity/larp); it is not affiliated with LarpCity.

## Reporting a bug

Open an issue with:

- the launcher version (shown in the window title or the release you downloaded)
- your Windows version or Linux distribution, and your GPU
- what you did, what you expected and what happened
- for a crash of the game, the text from the launcher's crash panel (user and PC names are already redacted there)

Please do not post settings files or logs that still contain personal paths.

## Translations

All launcher texts live in `ui/i18n.js` (interface) and `src/texts.json` (messages from the backend). `ui/i18n.js` has one block per language, `src/texts.json` one entry per message with all six texts. To add or fix a language:

1. Copy the English block in `ui/i18n.js` (and the English text in each entry of `src/texts.json`) and translate every value. Keep `{placeholders}` exactly as they are. A new language code also goes into `LANGS` in `src/i18n.rs`.
2. Keep the tone short and plain, like the existing texts.
3. Run `cargo test`: a test checks that every language has every key.

## Code changes

1. Fork the repo and create a branch from `master`.
2. Build with `cargo build --release` (stable Rust, no npm, no tauri-cli). The UI is plain HTML/JS under `ui/`.
3. Add or update tests for what you change, and run `cargo test`, `cargo fmt` and `cargo clippy --all-targets -- -D warnings`. CI runs the same on Windows and Linux.
4. Keep changes focused: one feature or fix per pull request.
5. Open a pull request that says what changed and how you tested it. Screenshots help for UI changes. Its title follows the commit message rules below.

## Commit messages

Commit messages and pull request titles follow [Conventional Commits](https://www.conventionalcommits.org/): `type(scope): description`, the scope is optional.

- Types: `feat`, `fix`, `docs`, `style`, `refactor`, `perf`, `test`, `build`, `ci`, `chore`, `revert`. A `!` after the type marks a breaking change.
- Scope, lower case: the part of the launcher, e.g. `mods`, `backup`, `linux`, `i18n`.
- Description: short, no full stop, at most 100 characters for the whole line.
- Examples: `feat(screen): choose the screen the game opens on`, `fix(mods): keep data files on update`, `docs(status): PortWatch waits for review [skip ci]`.

Pull requests are merged with squash, so the title becomes the commit on `master`; CI checks it (`tools/ci/conventional.py`).

House rules for the code:

- Never write to larp's settings files while the game is running.
- Never overwrite user data without a backup, and never touch the protected paths in `src/install.rs`.
- Tests must not write to a real larp install; use temp folders (see the `LARP_LAUNCHER_DIR` variable).
- Every user-facing text goes through the translation files.

## Git hooks

This repository is public. Turn the hooks on once per clone:

```bash
bash .githooks/install.sh
```

They check the commit message and stop a push that contains private data: e-mail addresses, home paths, keys, tokens, and the words of your own list (`~/.config/larp-launcher/private-words`, one per line, never committed). CI runs the same check without your list. What it finds and what it misses: [docs/development.md](docs/development.md#private-data-check).

## AI-assisted contributions

AI help is fine; much of this project was written that way. You are responsible for what you submit: read and understand it, test it, and mark AI-assisted commits with a `Co-Authored-By` line naming the tool.

## License

By contributing you agree that your contribution is licensed under [GPL-3.0-or-later](LICENSE), the license of this project.
