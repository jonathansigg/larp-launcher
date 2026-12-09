Preview: open `site/index.html` in a browser (no build step); screenshots go in `site/assets/shots/` as `<name>-en.png` and `<name>-de.png` (start, source, settings, mods, controls) and replace the placeholders automatically, following the EN/DE switch.
GitHub Pages: in the repository's Settings → Pages, set Source to "GitHub Actions"; `.github/workflows/pages.yml` then deploys this folder on every push to master that touches `site/**` (or run it by hand).
Pages' "Deploy from a branch" option only offers the folders `/` and `/docs`, not `/site`, which is why the workflow exists.
Roadmap: the timeline is rendered by `script.js` from the `ROADMAP` array (EN + DE per item). Keep it in step with `ROADMAP.md` in the repo root.
