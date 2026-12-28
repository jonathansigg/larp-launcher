# Screenshots and demo GIF

The website and README pictures are made from the **real UI** (`ui/index.html`, its CSS and
JS) in a headless Edge/Chrome, with a fake backend that answers every Tauri command with demo
data. No larp, no game, no real user data: the PC is a fictional RTX 4080 SUPER / Ryzen 7 7800X3D
/ 32 GB, the user is "Player" (`C:\Users\Player\...`), the Google account `player@example.com`.

## Re-run after UI changes (one command)

```
python tools/shots/make_shots.py
```

About a minute. It writes:

| Files | Used by |
| --- | --- |
| `site/assets/shots/{start,source,settings,mods,controls,system,logs,backup,vise}-{de,en}.png` | website (`site/script.js` picks `-de`/`-en` by the page language) |
| `docs/images/{start,source,controls,logs,system,backup,vise}.png`, `docs/images/vise-card.png` | README (English) |
| `docs/images/demo.gif`, `site/assets/demo.gif` (+ `demo-poster.png`, the first frame) | README top, website hero |

All PNGs are 1440×900 (viewport, device scale 1); the GIF is 1200 px wide, English UI.

Options: `--shots` (PNGs only), `--gif` (GIF only), `--only settings,logs` (some PNGs),
`--sheet out.png` (contact sheet of the GIF frames), `--frames DIR` (every GIF frame as PNG).

**Look at the result** before committing: the script warns about visible `undefined`/`NaN`,
`{placeholders}`, untranslated text keys, error toasts and script errors, but not about layout.

## Needs

- Python 3.10+ with Pillow (`pip install pillow`)
- Microsoft Edge or Google Chrome; another location via `SHOTS_BROWSER=C:\path\to\msedge.exe`

No Playwright, Node or ffmpeg: `cdp.py` is a small DevTools-protocol client (stdlib websocket)
plus the local web server that serves `ui/` with the stub injected.

## Files

- `make_shots.py` – the scenes (what each screenshot shows) and the GIF script
- `stub.js` – the fake `window.__TAURI__` (`core.invoke`, `event.listen`) and the demo data;
  `?lang=de|en`, `?scene=branch` (the Source shot: main + 2 extensions), `?scene=stuck` (larp ended, but Windows
  cannot remove its process). In the GIF the flows
  (build log, AI answer, Drive upload) wait for the driver (`__shots.manual`, `__shots.open("step")`)
- `cdp.py` – browser, web server; reads `tests/fixtures/play-perf-sample.log`,
  `tests/fixtures/settings-v1.2.3.ini` and the controls tables of `src/controls.rs`
- `test_stub.py` – fails when `ui/*.js` invokes a command the stub does not know:
  `python -m unittest discover -s tools/shots -p "test_*.py"`

## When the UI changed

- **A new command** (`invoke("...")`): the script prints it under "commands the stub does not
  answer". Add a handler in `H` in `stub.js` with data in the shape of the Rust command's return
  type, or add the name to `NULL_OK` if no picture needs an answer.
- **A card moved to another page**: scenes find cards by element id (`page_of("gdrive")`) and open
  their page through the sidebar, so most moves need nothing.
- **A selector a scene clicks is gone**: the script stops with `not found: <selector>`; adjust
  the scene in `make_shots.py`.

Rules for the demo data: never a real name, path, e-mail or PC; the game is never named (only
"larp" / "the title").
