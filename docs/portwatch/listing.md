# PortWatch listing

What larp Launcher's entry on [PortWatch](https://portwatch-vi.xyz/mods/) says, field by field, so it can be copied into the form and kept in step with the app. The repository proves it is ours with the file [`.portwatch`](../../.portwatch).

Submitted on 2026-12-18 with the tag v0.5.6. The texts below have been updated since; once the listing is live, bring its texts, version and release URL up to date.

## Form fields

**Mod name:** larp Launcher

**Category:** Launchers

**Public Git repository URL:** https://github.com/jonathansigg/larp-launcher

**Short summary:**

> Install, update and start larp on Windows and Linux. Graphics settings, mods, saves backup to Google Drive, crash help and performance analysis. Free and open source.

**Full description (Markdown):**

```markdown
**larp Launcher** installs, updates and starts larp, and keeps everything around it in one window. Windows and Linux, free and open source (GPL-3.0).

You need your own legal copy of the game. The launcher never ships or downloads game files: it gets larp's releases (by default from GTA HUB's read-only mirror of larp's page) and checks every download against its size and, where the release gives one, its checksum.

## What it does

- **larp-more-better** as a second engine (new, experimental).
- **Install and update larp** with one click: pick a release, read its notes and see whether the shader cache stays. Anything it replaces is backed up first, and *Restore previous version* puts it back.
- **Prepare the shaders** before you play, with percent, time left and a stop button.
- **Graphics & display:** larp's settings with plain explanations, ultrawide output sizes, and *Recommended settings* for your PC (GPU, VRAM, monitor, HDR).
- **Mods:** install, update and switch off mods, VISE and its scripts, and the load order. *Discover mods* lists PortWatch's directory.
- **Backup:** saves and settings into your own Google Drive or any folder, automatically after every session. No server in between.
- **Crash help and performance:** reads larp's log after a crash or a slow session, explains what went wrong and what to try, with FPS, VRAM and a frame-rate curve.
- **Runtimes:** checks the graphics files beside larp (DirectX 12 Agility SDK, FidelityFX, DLSS) against their makers' official ones.
- **Linux:** starts larp through Proton, with HDR on KDE Plasma.
- In German, Swiss German (Zurich dialect), English, Spanish, French and Brazilian Portuguese.

## Get it

- Windows: download `larp-launcher.exe` from the latest release. It is one portable file and updates itself.
- Linux: download `larp-launcher-linux-x86_64.tar.gz`, unpack it and start `larp-launcher`.
- Step-by-step guide in five languages: https://github.com/jonathansigg/larp-launcher/blob/master/docs/install/README.md
- Website and a demo in your browser: https://larplauncher.app/

The exe is not code-signed yet, so Windows SmartScreen may warn. Each release has a `.sha256` file to compare the download with.

larp Launcher is an independent community tool. It is not affiliated with or endorsed by LarpCity or the game's publisher.
```

**Banner:** https://raw.githubusercontent.com/jonathansigg/larp-launcher/master/docs/portwatch/banner.png

**Icon:** https://raw.githubusercontent.com/jonathansigg/larp-launcher/master/docs/portwatch/icon.png

**Gallery** (one per line):

```
https://raw.githubusercontent.com/jonathansigg/larp-launcher/master/docs/portwatch/gallery-1-start.png
https://raw.githubusercontent.com/jonathansigg/larp-launcher/master/docs/portwatch/gallery-2-source.png
https://raw.githubusercontent.com/jonathansigg/larp-launcher/master/docs/portwatch/gallery-3-mods.png
https://raw.githubusercontent.com/jonathansigg/larp-launcher/master/docs/portwatch/gallery-4-system.png
https://raw.githubusercontent.com/jonathansigg/larp-launcher/master/docs/portwatch/gallery-5-backup.png
https://raw.githubusercontent.com/jonathansigg/larp-launcher/master/docs/portwatch/gallery-6-logs.png
```

**Initial version tag:** v0.5.6

**Release URL:** https://github.com/jonathansigg/larp-launcher/releases/tag/v0.5.6

**Licence:** GPL-3.0-or-later
