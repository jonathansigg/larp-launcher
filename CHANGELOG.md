# Changelog

## 0.3.2

- Start page: below **Eingabe** a status line shows the connected controllers, for example "Xbox-Controller verbunden · Akku voll", "DualSense verbunden (Bluetooth)" or "Kein Controller verbunden". Xbox pads come from XInput (with battery), DualSense, DualSense Edge, DualShock 4 and the Switch Pro Controller from the HID device list (USB or Bluetooth), any other gamepad shows as "Gamepad". With input mode **Automatisch** it says which button prompts the game will most likely show (Xbox or PlayStation). It updates every 2 seconds while the Start page is shown and the window has the focus; screen readers hear when a controller comes or goes.
- System page: **Sichern & Wiederherstellen** exports your larp settings (settings.ini, menu_style.ini, controls.ini, launcher-options.ini, options.ini, the launcher's language and source) and saves (`data\<title>\saves` and `storage`) as a checked zip, and imports one with a preview (date, version, parts, which saves are added or replaced); before an import the current files go to `<larp>ackups\pre-import-<time>.zip`, and a failed import puts everything back. The download source from a backup is only taken when you tick it, and the folder markers in launcher-options.ini stay with their larp folder. The uninstaller's "keep saves" also keeps `<larp>ackups`. Optionally, a backup is written automatically after every game session into a folder of your choice (e.g. OneDrive or Google Drive; the newest 10 are kept).

## 0.3.1

- Mods page: **Ladereihenfolge** lists the `.dll`/`.asi` files larp loads from `mods\`, in its order (by file name), and moves the launcher's own mod files up or down by giving them an order prefix (`10-`, `20-`, …). Files added by hand and files that need their name (proxy DLLs such as `dxgi.dll`, plugin hosts) are never renamed and show a lock; VISE plugins are ordered by VISE. Renames are all or nothing, never over an existing file, and only while larp and no job run; the order is kept per larp folder and an update or a new mod takes its place in it.
- Source, Branch: extra branches are picked from the repo's branch list (search, checkboxes, several at once; listed ones show checked, a name not in the list can still be added as typed); repo fields take `owner/repo`, `github.com/…`, `http://`, `git@github.com:…` and `/tree/<branch>` URLs and show the normalized address; the build folder shows the managed folder's real path with **Open folder**; after a change to branch, repo or extras a note (and a mark at the build pill) says to build again, with **Build now**.
- The upscaler mode setting shows the internal render size each mode gives at the chosen resolution, in its choices and in a line below ("Internal resolution: 2560x720 at 5120x1440"). It follows the resolution, upscaler and mode as you change them. With the upscaler off it says the mode has no effect and the game renders at 2/3 of the output.
- Game settings left at default show the game's own value instead of "Default (game's value)": larp reports the title's values in play.log at each start, the launcher keeps the last run's values per larp folder and preselects that choice, marked by an orange "Game" pill beside it ("Game's value, read at larp's last start"; explained in a highlighted note above each section). Picking it keeps the setting at default; a value that is no choice shows as "Game: 4 (not in the list)", or "Game: 4 (above Ultra)" past the quality scale. The render-size hint uses the game's resolution when the resolution is at default. Needs a larp that prints the values; they appear after the next game start.
- Uninstaller: shortcut check also matches short 8.3 path names.
- When an install, build, restore, mod action or uninstall fails, **Ask AI for help** builds a prompt with the action, the error, the log and your system (user and PC names removed) to copy into Claude, ChatGPT or Gemini. Nothing is sent automatically.
- Game settings: the "layer" section, the pipeline cache folder and the keep-pipelines-in-RAM setting (and the volumetrics quality) show in the chosen language instead of English; a test now checks that every setting of the default settings.ini has a text in all five languages. The texts come from larp 931b7a1.
- Own mods: a GitHub zip with a `plugins/` folder (a VISE plugin such as Modmee) installs that folder into `bin\plugins\` once VISE is there, never over VISE's files, keeps files you changed, and has its own on/off switch (`plugins\.disabled\`). An added repo shows in the list right away, also if its install fails.
- VISE card: a **Skripte** section lists the scripts in `bin\scripts\` with an on/off switch each (moves the file to `scripts\.disabled\` and back, never over an existing file), the first line of the script's comment and its keys, and a warning badge for a key larp uses itself (F10, its menu, or a key of the key mapping). A fresh VISE install puts the demo `vise_trainer.luau` (cheats on F4–F11; F9 moved the character, F10 teleported it) switched off; an update keeps switched-off scripts off and still finds and deletes them there.
- VISE: an update while switched off stays off (and leaves a foreign `xinput1_4.dll` alone), a foreign `xinput1_4.dll` is now kept as `xinput1_4.dll.pre-vise.bak` (the old `.vise-bak` is still restored), deleting VISE says how many VISE plugins stay (unloaded), and the card no longer links the mod catalogue.
- Releases also carry the exe as `larp-launcher.exe` (no version in the name), so one link always downloads the newest version; the website's Download buttons fetch it directly.

## 0.3.0

- New **Source** card: choose where larp comes from.
  - **Release:** install a finished version from GitHub (larpcity/larp or a fork), with size, release notes and shader-cache note. Downloads are size- and checksum-checked and only come from GitHub.
  - **Branch:** build a branch on this PC with git and Rust, with optional extra branches merged in. Branches that do not merge cleanly are left out with a note.
  - An existing setup that used `update-from-git.ps1` is taken over automatically.
- Every install or build backs up what it replaces. **Restore previous version** puts it back, and an interrupted install can be restored or set aside. Your settings files and the `data`, `cache`, `mods`, `mfg` and `logs` folders are never overwritten.
- The update banner follows the source: a newer release, or new commits on your branch and its extra branches.
- Long jobs show a log and a progress bar and can be cancelled while downloading, cloning, fetching or building.
- Game settings use larp's own texts in your language. Every field shows its default and can be reset, and each card has "All to default".
- Only one launcher window works in a larp folder at a time; a second one says so.
- Safer writes: backups, installed files, `launcher.json` and the settings files the launcher edits (`settings.ini`, `menu_style.ini`, `launcher-options.ini`, `controls.ini`) are flushed to disk and replaced in one step.
- A data folder that is a link (for example a moved `cache` folder) is skipped during a full install instead of stopping it.
- The old update script is no longer run by the launcher; it stays in your larp folder for your own use.
- The larp folder is now shown at the top of the Source card, with "Open folder".
- The window title shows the launcher version.
- The launcher log is in your language; output of git and cargo is shown dimmed as the tools write it.
- **First install:** the launcher no longer needs an existing larp. Without one it welcomes you, installs the full package of the version you pick into a new or empty folder (`%LOCALAPPDATA%\Larp` by default), and then asks for the game folder, which it looks for in the usual places (Games and XboxGames folders, Program Files, Steam libraries) and writes to `game-dir.txt` like larp's own configure step. A failed or cancelled first install leaves nothing behind in the larp folder; the verified download is kept for a retry. A larp folder that lost `bin\larp.exe` (a virus scanner's quarantine, say) is not treated as a new install: the launcher says what is missing and offers **Repair larp**, a full install into that folder that keeps your settings, mods and game folder.
- The game folder can be set from the launcher whenever it is missing or wrong; Play waits until it is set.
- A folder with other files in it, the game folder, Program Files and Windows are refused as the larp folder.
- New **Mods** page: install, update, step back or delete WorldSmith Trainer VI and MFG Unlocker (NVIDIA only, experimental under larp), and install VISE or your own mods, from their GitHub releases. Downloads are sha256-checked (and checked against the release's `SHA256SUMS.txt` when there is one); only one DLL is written: `mods\worldsmith.dll`, or MFG Unlocker as `mfg\winmm.dll`, where larp loads it while menu_style.ini `mfg_unlocker` is on (the first install turns it on, updates leave it as you set it; on RTX 40/50 the DLL replaces larp's built-in unlocker, so the card asks first). Releases without a sha256 are not offered. No mod script or program is ever run, and a file the launcher did not write is never deleted: Delete removes only the launcher's own unchanged files. A file under the mod's name that the launcher did not write, or a changed one of its own, is replaced only after a confirmation, and the old file is kept next to it as `.bak`. Other `.dll` and `.asi` files in `mods\` are listed, not touched.
- **Start without mods:** a one-time switch on the start card that starts larp with `LARP_NO_MODS=1` (it skips `mods\`, not MFG Unlocker).
- **Menu instead of one long page:** a sidebar on the left with Start, Source, Mods, Graphics & display, Controls and System, each its own page. The update banner and a running job's log stay at the top of every page; dots mark an available update (Source, and Mods when an installed mod has a newer release) and a crash (Start). Before the first install, Mods, Graphics & display and Controls wait until larp is installed. The sidebar also shows the build (short label, full text as tooltip), the launcher version and the language picker; in a narrow window it shrinks to icons, and its update buttons become icon buttons.
- **Graphics & display** and **Controls** are now two pages (the game's settings used to be one card).
- **Branch on the first install:** pick Branch right at the start. The launcher fetches the base files from the newest release and builds the branch on top, in one job.
- **Game settings before the first start:** you can edit them before larp has run once. Only options that cannot be known before a first run (for example the pipeline-cache folder) stay locked, with a note.
- **Own mods:** under "Eigenen Mod hinzufügen" enter a GitHub repository, pick a `.dll`, `.asi` or `.zip` from its newest release and install it. Own mods carry an "Eigener Mod" badge; one without any checksum needs "Ich vertraue diesem Mod" first.
- **VISE** (script extender) is a curated mod too: installed as a bundle next to `larp.exe`, with its own on/off switch.
- **Updates in one button:** "Nach Updates suchen" in the sidebar checks larp, all installed mods and the launcher itself; the Mods page has the same check for mods only and offers "Aktualisieren" per mod. Nothing is installed automatically.
- **Launcher self-update:** when a newer launcher release exists, the sidebar offers "Aktualisieren". After a confirmation (with a link to the release notes) the launcher downloads the new exe, checks it against the release's `.sha256` and replaces itself.
- New icon, a larger default window (1440x900).
- **Uninstall:** System → **Uninstall larp …** removes what larp and the launcher put on this PC: the larp folder, larp's data folder, leftovers of an interrupted first install, the launcher's build, settings and browser-data folders, its shortcut (only one that points to this launcher) and the launcher itself. Each item shows its path and size and can be unticked. Deletion is permanent (not the Recycle Bin). Saves are moved to `Documents\larp Spielstände\<date>` first (unless you untick **Keep saves**); if that fails, nothing is deleted. The game folder, drive roots, your user folders (Documents, Downloads, Desktop, Music, Pictures, Videos, Saved Games, Public, OneDrive) and anything above them, Windows and Program Files are refused; in a larp folder outside `%LOCALAPPDATA%\larp` only larp's own entries are deleted and your other files stay (listed at the end), as does a `launcher.json` beside the launcher; links are never followed, and nothing runs while larp or a launcher job runs. What the running launcher still uses is deleted by a small script once it has closed.

## 0.2.0

First public release.

- Update check against the larp upstream, with the list of new commits and a one-click update.
- Play button that starts `larp.exe` directly, with Series X / S choice, input mode and intro skip.
- One-click recommended settings based on your GPU and VRAM, with per-row opt-out.
- Display and graphics settings, shared with larp's in-game F10 menu through its own settings files.
- System check: Windows version, GPU, VRAM, monitor and larp package completeness.
- Crash help: known causes with fixes, and a redacted prompt to paste into an AI chat.
- Controls editor with key mapping, capture dialog, profiles and mouse sensitivity.
- Migration of the old `options.ini` keys into larp's own stores, with a backup.
- Interface in German, English, Spanish, French and Brazilian Portuguese.
- License: GPL-3.0-or-later.
- Written with AI assistance (Claude); see the AI disclosure in the README.
