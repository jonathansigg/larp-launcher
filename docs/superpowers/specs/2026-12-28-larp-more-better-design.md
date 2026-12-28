# larp-more-better beside larp (issue #15)

Decided by the maintainer: the launcher delegates setup and settings to larp-more-better's own launcher.

## Shape

A card of its own on the Installations page (Windows only; the release is Windows x64), not a new kind of
larp installation. Everything about larp installations stays as it is.

- **Folder:** one, remembered as `lmb_dir` in `launcher.json`. It must be empty, new, or already hold
  larp-more-better (`release-manifest.json`). Never a larp folder.
- **Install and update:** the newest stable `LarpMoreBetter-X.zip` of
  `github.com/larp-more-better/larp-more-better`, only with the sha256 of GitHub's release list. Only the files
  named in its `release-manifest.json` are written; the replaced ones are kept until all are in place and come
  back if one fails. Saves, `lmb.toml`, `packs`, `mods`, caches and the converted `larp.exe` are never touched.
- **Start:** `larp-launcher.exe --play` once setup has created `larp.exe`; else their window, for setup.
  *Settings* always opens their window.
- **Backup:** `data\*\saves`, `data\*\storage` and `lmb.toml` are copied to `launcher-backups\<time>\` in that
  folder, on request and before every update. Restoring is done in larp-more-better's save manager.

Not in scope: their settings, mods and crash help, Linux (issue #16), carrying saves over from larp.
