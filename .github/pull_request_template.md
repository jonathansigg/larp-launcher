<!-- Title: Conventional Commits, e.g. "fix(mods): keep data files" (CONTRIBUTING.md). -->

## Summary

<!-- What changed and why. -->

## Issue

Closes #

## How it was tested

<!-- Say which system it was not tried on. Screenshots help for UI changes. -->

Windows:

Linux:

## Checklist

- [ ] `cargo fmt`, `cargo test`, `cargo clippy --all-targets -- -D warnings` (and `node --check` for changed JavaScript)
- [ ] Every new text is in all six languages (`ui/i18n.js`, `src/texts.json`)
- [ ] A new `invoke("...")` command has a handler in `tools/shots/stub.js`
- [ ] A line in the top section of `CHANGELOG.md`
- [ ] No private data: names, e-mail addresses, home paths, secrets
- [ ] The game is not named and none of its assets are used
