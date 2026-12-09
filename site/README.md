Preview: open `site/index.html` in a browser (no build step); screenshots go in `site/assets/shots/` as `start.png`, `source.png`, `settings.png`, `mods.png`, `controls.png` and replace the placeholders automatically.
GitHub Pages: in the repository's Settings → Pages, set Source to "GitHub Actions"; `.github/workflows/pages.yml` then deploys this folder on every push to master that touches `site/**` (or run it by hand).
Pages' "Deploy from a branch" option only offers the folders `/` and `/docs`, not `/site`, which is why the workflow exists.
