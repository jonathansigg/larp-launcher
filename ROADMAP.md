# Roadmap

![larp Launcher roadmap: Done in 0.3.2, Now, Next and Later](docs/images/roadmap.svg)

What is planned for larp Launcher. Plans can change; nothing here is a promise or a date. larp Launcher is an unofficial community tool, not affiliated with or endorsed by LarpCity or the game's publisher.

## Done in 0.3.2

- [x] **Backup page**: saves & settings into **your own Google Drive** (several labelled backups), export/import as zip, automatic backup after every session
- [x] Optional shader/pipeline cache backup (same PC & driver)
- [x] Several larp installations side by side, switchable on the Start page
- [x] Source page: official repository locked behind a warning, extensions grouped by repository
- [x] Git, Rust and MSVC installed with one click (winget)
- [x] Controller status (Xbox, DualSense) on the Start page; start options as switches under PLAY
- [x] Recommended values marked with a sparkle, aspect ratios next to resolutions, searchable dropdowns
- [x] Resizable BAR check with a guide for your mainboard; page file recommendation
- [x] **Logs page**: live play.log and performance analysis with suggestions
- [x] Debug mode: debug package for bug reports, prefilled larp issue (you submit it)
- [x] **Local AI assistants** (Claude Code, Gemini CLI, Codex): deeper analysis, **Fix with AI** after you confirm, recommendations adapted to your logs
- [x] Colourful job console

Earlier releases and all details: [changelog](CHANGELOG.md).

## Now (0.3.x)

- [ ] VISE plugin load order
- [ ] Mark WorldSmith Trainer as fixed-name (never renamed) if it needs its file name
- [ ] Switch off the unchanged VISE demo trainer once on existing installs
- [ ] Consistent capitalisation of English choice words
- [ ] Long values in the "Game" tag are no longer cut off
- [ ] Copy the shader cache into a new installation (no long first compile)
- [ ] "Apply recommended settings" also uses the recommendations adapted to your logs

## Next

- [ ] More curated mods, for example a recommended VISE character editor
- [ ] Settings profiles (for example "Performance" and "Quality") to save and switch between

## Later

- [ ] Linux / Steam Deck support (larp runs under Proton)
- [ ] A signed exe, so Windows SmartScreen no longer warns
- [ ] A changelog page and a short demo video on the website
- [ ] Optional direct OneDrive sign-in (free, no own server)

Ideas and wishes: [open an issue on GitHub](https://github.com/jonathansigg/larp-launcher/issues).
