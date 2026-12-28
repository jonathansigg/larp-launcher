# larp-more-better beside larp (issue #15)

Decided by the maintainer: the launcher delegates setup and settings to larp-more-better's own launcher.

## Shape

A card of its own on the Installations page (Windows only; the release is Windows x64), not a new kind of
larp installation. larp installations stay as they are.

- **Folder:** one, remembered as `lmb_dir` in `launcher.json`. It must be empty, new, or already hold
  larp-more-better (`release-manifest.json`). Never a larp folder, and no overlap with a larp installation.
  It can be changed later, because their setup can move the install.
- **Install and update:** the newest stable `LarpMoreBetter-X.zip` of
  `github.com/larp-more-better/larp-more-better`, only with the sha256 of GitHub's release list. Only the files
  named in its `release-manifest.json` are written, and files a new version no longer names are removed. The
  replaced ones are kept until all are in place and come back if one fails or the run is interrupted. Saves,
  `lmb.toml`, `packs`, `mods`, caches and the converted `larp.exe` are never overwritten or removed. It is refused
  while the game or their window or setup runs.
- **Start:** `larp-launcher.exe --play` once setup has created `larp.exe`; else their window, for setup.
  *Setup and settings* always opens their window.
- **Backup:** saves, storage, save backups, achievements, settings, controls and `lmb.toml` are copied to
  `launcher-backups\<time>\` in that folder, on request and before every update. Their save manager brings back
  `saves` only; the other files have to be copied back by hand.

Not in scope: their settings, mods and crash help, Linux (issue #16), carrying saves over from larp.
