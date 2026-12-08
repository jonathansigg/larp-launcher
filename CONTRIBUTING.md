# Contributing

Thanks for helping. This is a small community tool for [larp](https://github.com/larpcity/larp); it is not affiliated with LarpCity.

## Reporting a bug

Open an issue with:

- the launcher version (shown in the window title or the release you downloaded)
- your Windows version and GPU
- what you did, what you expected and what happened
- for a crash of the game, the text from the launcher's crash panel (user and PC names are already redacted there)

Please do not post settings files or logs that still contain personal paths.

## Translations

All launcher texts live in `ui/i18n.js` (interface) and `src/i18n.rs` (messages from the backend), one block per language. To add or fix a language:

1. Copy the English block and translate every value. Keep `{placeholders}` exactly as they are.
2. Keep the tone short and plain, like the existing texts.
3. Run `cargo test`: a test checks that every language has every key.

## Code changes

1. Fork the repo and create a branch from `master`.
2. Build with `cargo build --release` (stable Rust, no npm, no tauri-cli). The UI is plain HTML/JS under `ui/`.
3. Add or update tests for what you change, and run `cargo test`. CI runs the same on Windows.
4. Keep changes focused: one feature or fix per pull request.
5. Open a pull request that says what changed and how you tested it. Screenshots help for UI changes.

House rules for the code:

- Never write to larp's settings files while the game is running.
- Never overwrite user data without a backup, and never touch the protected paths in `src/install.rs`.
- Tests must not write to a real larp install; use temp folders (see the `LARP_LAUNCHER_DIR` variable).
- Every user-facing text goes through the translation files.

## AI-assisted contributions

AI help is fine; much of this project was written that way. You are responsible for what you submit: read and understand it, test it, and mark AI-assisted commits with a `Co-Authored-By` line naming the tool.

## License

By contributing you agree that your contribution is licensed under [GPL-3.0-or-later](LICENSE), the license of this project.
