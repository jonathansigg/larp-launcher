"""Screenshots and the demo GIF of the launcher, made from the real UI (ui/) with a fake backend.

    python tools/shots/make_shots.py            # everything
    python tools/shots/make_shots.py --shots    # only the PNGs
    python tools/shots/make_shots.py --gif      # only the GIF
    python tools/shots/make_shots.py --only settings,logs   # some PNGs

Needs Python 3.10+ with Pillow and Microsoft Edge or Google Chrome (headless, driven over the
DevTools protocol; set SHOTS_BROWSER to the exe if it is elsewhere). See tools/shots/README.md.
"""

import argparse
import io
import os
import re
import sys
import time

from PIL import Image, ImageChops

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import cdp  # noqa: E402

ROOT = cdp.ROOT
SITE_SHOTS = os.path.join(ROOT, "site", "assets", "shots")
DOCS_IMAGES = os.path.join(ROOT, "docs", "images")
W, H = 1440, 900

# README images (English): docs/images/<name>.png
DOCS = ["start", "source", "controls", "logs", "system", "backup", "vise"]
SHOTS = ["start", "source", "settings", "mods", "controls", "system", "logs", "backup", "vise"]


# ---------------------------------------------------------------- the page


class App:
    """The launcher UI in the headless browser, with helpers for the scenes."""

    def __init__(self, browser, port):
        self.b = browser
        self.port = port
        self.problems = []

    def load(self, lang, scene=""):
        url = f"http://127.0.0.1:{self.port}/index.html?lang={lang}"
        if scene:
            url += f"&scene={scene}"
        self.b.console.clear()
        self.b.goto(url)
        # everything loaded once: the installations, the settings fields, the AI list
        self.b.wait_for("typeof app !== 'undefined' && app.loaded && app.hw && document.querySelectorAll('#aia-list .aia-row').length > 0", 15)
        self.b.sleep(0.6)
        # no caret blinking and no smooth scrolling in the pictures
        self.b.eval(
            "(() => { const s = document.createElement('style'); s.textContent = "
            "'*{caret-color:transparent !important} html{scroll-behavior:auto !important}'; document.head.append(s); })()"
        )

    def js(self, expr):
        return self.b.eval(expr)

    def page(self, name):
        """Opens a page through its menu item (as a click would)."""
        self.click(f".nav-item[data-page='{name}']")
        self.b.sleep(0.35)

    def page_of(self, element_id):
        """The page that holds an element (cards may move between pages)."""
        return self.js(f"(document.getElementById('{element_id}') || document.body).closest('.page')?.dataset.page || 'start'")

    def rect(self, selector):
        r = self.js(
            f"(() => {{ const e = document.querySelector({selector!r}); if (!e) return null; "
            "const r = e.getBoundingClientRect(); return [r.left, r.top, r.width, r.height]; })()"
        )
        if not r:
            raise RuntimeError(f"not found: {selector}")
        return r

    def mouse(self, kind, x, y, button="left", clicks=1):
        self.b.send("Input.dispatchMouseEvent", {"type": kind, "x": x, "y": y, "button": button, "clickCount": clicks})

    def click(self, selector, scroll=True):
        if scroll:
            self.js(f"document.querySelector({selector!r})?.scrollIntoView({{block: 'nearest'}})")
        x, y, w, h = self.rect(selector)
        cx, cy = x + w / 2, y + h / 2
        self.mouse("mouseMoved", cx, cy, button="none", clicks=0)
        self.mouse("mousePressed", cx, cy)
        self.mouse("mouseReleased", cx, cy)

    def type(self, text):
        for ch in text:
            self.b.send("Input.insertText", {"text": ch})

    def scroll_to(self, selector, offset=24):
        """Scrolls the window so the element's top is `offset` px below the viewport top."""
        self.js(
            f"(() => {{ const e = document.querySelector({selector!r}); if (!e) return; "
            f"window.scrollTo(0, window.scrollY + e.getBoundingClientRect().top - {offset}); }})()"
        )

    def png(self):
        return Image.open(io.BytesIO(self.b.screenshot())).convert("RGB")

    def check(self, name):
        """Problems a picture must not show: missing texts, undefined values, error toasts,
        script errors."""
        found = self.js(
            r"""(() => {
              const out = [];
              const vis = (e) => !!(e.offsetParent || e.getClientRects().length);
              const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
              const keyRe = /^[a-z][a-z0-9_]*(\.[a-z_][a-z0-9_]*)+$/;
              let n;
              while ((n = walker.nextNode())) {
                const t = n.textContent.trim();
                if (!t || !n.parentElement || !vis(n.parentElement)) continue;
                if (n.parentElement.closest('script,style,.lg-view,#log,code,.dir,.aia-path')) continue;
                if (/\b(undefined|NaN|null)\b|\[object |\{[a-z_]+\}/.test(t)) out.push('text: ' + t.slice(0, 80));
                else if (keyRe.test(t) && !/\.(log|ini|dll|exe|zip|json|asi|lua|luau|md|png)$/.test(t)) out.push('key? ' + t);
              }
              const toast = document.getElementById('toast');
              if (toast && toast.classList.contains('show') && toast.classList.contains('err')) out.push('error toast: ' + toast.textContent.slice(0, 120));
              return out;
            })()"""
        )
        errs = [c for c in self.b.console if c[0] in ("error", "exception")]
        for f in found + [f"console {k}: {t[:200]}" for k, t in errs]:
            if not any(p.endswith(": " + f) for p in self.problems):
                self.problems.append(f"{name}: {f}")
        self.b.console.clear()

    def unknown_commands(self):
        return self.js("[...__shots.unknown]") or []


# ---------------------------------------------------------------- the stills


def scene_start(a):
    a.page("start")


def scene_source(a):
    a.page("source")
    a.scroll_to("#source-card", 16)


def scene_settings(a):
    a.page("settings")
    # the Frame generation dropdown, open: its recommended choice has the sparkle
    a.click("#page-settings [data-id='g|picture|frame_generation'] button[role=combobox]")
    a.b.sleep(0.3)


def scene_mods(a):
    a.page("mods")


def scene_vise(a):
    a.page("mods")
    a.js("(() => { const d = document.querySelector('li[data-extra=\"vise\"] details.vise-scripts'); if (d) d.open = true; "
         "document.querySelectorAll('li[data-extra=\"vise\"] details.vise-script-keys').forEach((k) => (k.open = true)); })()")
    a.b.sleep(0.3)
    a.scroll_to("li[data-extra='vise']", 24)


def scene_controls(a):
    a.page("controls")


def scene_system(a):
    a.page("system")
    collapse_syscheck(a)


def collapse_syscheck(a):
    a.js("(() => { const b = document.getElementById('sys-toggle'); if (b && b.getAttribute('aria-expanded') === 'true') b.click(); })()")
    a.b.sleep(0.25)


def scene_logs(a):
    a.page("logs")
    a.click("#lg-tab-perf")
    a.b.wait_for("document.querySelector('#lg-perf .perf-finding, #lg-perf li')", 5)
    a.b.sleep(0.5)


def scene_backup(a):
    page = a.page_of("gdrive")
    a.page(page)
    # Google Drive: the account, "back up now", keep, and the labelled backups (on its own page
    # the Drive card comes first; on a shared page it is scrolled to)
    if page != "backup":
        a.scroll_to("#gdrive", 30)


SCENES = {
    "start": ("", scene_start),
    "source": ("branch", scene_source),
    "settings": ("", scene_settings),
    "mods": ("", scene_mods),
    "controls": ("", scene_controls),
    "system": ("", scene_system),
    "logs": ("", scene_logs),
    "vise": ("", scene_vise),
    "backup": ("", scene_backup),
}


def save_png(img, path):
    """An optimized PNG: 256 colours when no pixel moves visibly (the UI has few colours), else
    the full RGB picture."""
    os.makedirs(os.path.dirname(path), exist_ok=True)
    pal = img.quantize(colors=256, method=Image.Quantize.MAXCOVERAGE, dither=Image.Dither.NONE)
    worst = ImageChops.difference(img, pal.convert("RGB")).convert("L").getextrema()[1]
    (pal if worst <= 6 else img).save(path, optimize=True)
    return os.path.getsize(path)


def make_shots(a, only=None):
    written = []
    for lang in ("de", "en"):
        for name in SHOTS:
            if only and name not in only:
                continue
            scene, fn = SCENES[name]
            a.load(lang, scene)
            fn(a)
            a.b.sleep(0.4)
            a.check(f"{name}-{lang}")
            img = a.png()
            path = os.path.join(SITE_SHOTS, f"{name}-{lang}.png")
            written.append((path, save_png(img, path)))
            if lang == "en" and name in DOCS:
                path = os.path.join(DOCS_IMAGES, f"{name}.png")
                written.append((path, save_png(img, path)))
            if lang == "en" and name == "vise":
                # just the card, for posts
                x, y, w, h = a.rect("li[data-extra='vise']")
                box = (max(0, int(x) - 12), max(0, int(y) - 12), min(W, int(x + w) + 12), min(H, int(y + h) + 12))
                path = os.path.join(DOCS_IMAGES, "vise-card.png")
                written.append((path, save_png(img.crop(box), path)))
            print(f"  {name}-{lang}")
    return written


# ---------------------------------------------------------------- the GIF

GIF_W = 1200
FPS = 10


class Recorder:
    """Frames with their durations; crossfades between scenes."""

    def __init__(self, app):
        self.a = app
        self.frames = []  # [Image, ms]

    def snap(self, ms=1000 // FPS):
        img = self.a.png().resize((GIF_W, round(GIF_W * H / W)), Image.LANCZOS)
        self.frames.append([img, ms])
        return img

    def hold(self, seconds):
        self.a.check(f"gif frame {len(self.frames)}")
        self.snap(int(seconds * 1000))

    def fade_to(self, steps=4):
        """Crossfades from the last frame to what the page shows now."""
        if not self.frames:
            self.snap()
            return
        last = self.frames[-1][0]
        nxt = self.a.png().resize(last.size, Image.LANCZOS)
        for i in range(1, steps):
            self.frames.append([Image.blend(last, nxt, i / steps), 40])
        self.frames.append([nxt, 1000 // FPS])


def hide_toast(a):
    a.js("document.getElementById('toast').classList.remove('show')")


def make_gif(a):
    """The demo: about 18 s through the launcher, English UI."""
    r = Recorder(a)
    a.load("en")
    a.js("__shots.manual = true")
    # the failed build's error toast would cover the console (the panel says it already)
    a.js("(() => { const s = document.createElement('style'); s.textContent = '#toast.err{display:none !important}'; document.head.append(s); })()")
    a.page("start")

    # 1. Start: the installation dropdown opens; PLAY with its start options; the backup chip
    r.hold(0.9)
    a.click("#inst-select + button")
    a.b.sleep(0.25)
    r.hold(1.0)
    a.click("#inst-select + button")  # closes it again
    a.b.sleep(0.2)
    a.click("label:has(#intro)")
    a.b.sleep(0.3)
    hide_toast(a)
    r.hold(0.7)

    # 2. Google Drive backup: a label, "back up now", the new backup on top of the list
    page = a.page_of("gdrive")
    a.page(page)
    if page != "backup":
        a.scroll_to("#gdrive", 16)
    r.fade_to(3)
    a.click("#gdrive-label")
    label = "Before the heist"
    for i in range(3, len(label) + 1, 4):
        a.js(f"document.getElementById('gdrive-label').value = {label[:i]!r}")
        r.snap(50)
    a.js(f"document.getElementById('gdrive-label').value = {label!r}")
    a.click("#gdrive-upload")
    a.b.sleep(0.15)
    r.hold(0.5)
    a.js("__shots.open('step')")
    a.b.wait_for("!document.getElementById('gdrive-upload').disabled", 5)
    a.b.sleep(0.4)
    r.hold(1.2)
    hide_toast(a)

    # 3. Source: the locked official repository, the extensions grouped by repository
    a.js("__shots.state.branch = true; loadSource(); instLoad(); refreshState();")
    a.page("source")
    a.b.sleep(0.5)
    a.scroll_to("#source-card", 16)
    r.fade_to(3)
    r.hold(0.7)
    for _ in range(4):
        a.js("window.scrollBy(0, 70)")
        r.snap(50)
    r.hold(0.8)

    # 4. Graphics: a recommended value (the sparkle), then the search over all settings
    a.page("settings")
    a.click("#page-settings [data-id='g|picture|frame_generation'] button[role=combobox]")
    a.b.sleep(0.25)
    r.fade_to(3)
    r.hold(1.0)
    a.mouse("mousePressed", 300, 880)
    a.mouse("mouseReleased", 300, 880)
    a.click("#drawer-toggle")
    a.b.sleep(0.3)
    a.scroll_to("#drawer-toggle", 90)
    r.snap(150)
    for ch in "texture":
        a.type(ch)
        a.b.sleep(0.04)
        r.snap(60)
    r.hold(0.9)

    # 5. Logs: play.log live while larp runs; the analysis; "Dig deeper" with the AI, whose
    #    answer ends in suggested changes
    a.js("__shots.state.running = true; refreshState()")
    a.page("logs")
    a.b.sleep(0.6)
    a.scroll_to("#logs-card", 16)
    r.fade_to(3)
    for _ in range(6):
        a.js("__shots.liveLines(3)")
        a.b.sleep(0.04)
        r.snap(100)
    a.js("__shots.state.running = false; refreshState()")
    a.click("#lg-tab-perf")
    a.b.wait_for("document.querySelector('#lg-perf li')", 5)
    a.b.sleep(0.4)
    r.hold(1.0)
    a.click("#lg-perf-ai button.aia-go")
    a.b.sleep(0.2)
    while a.js("__shots.open('step')"):
        a.b.sleep(0.05)
        a.js("document.querySelector('#lg-perf-ai-out .ai-block')?.scrollIntoView({block: 'end'})")
        r.snap(90)
    a.b.wait_for("document.querySelector('#lg-perf-ai-out .afx-card')", 5)
    a.b.sleep(0.3)
    a.js("document.querySelector('#lg-perf-ai-out .afx-card').scrollIntoView({block: 'end'}); window.scrollBy(0, 24)")
    r.hold(1.6)

    # 6. A build in the console fails; "Analyse with Claude Code" streams its answer
    a.page("source")
    a.js("startJob('build')")
    a.b.sleep(0.3)
    a.scroll_to("#log-wrap", 16)
    r.fade_to(3)
    n = 0
    while a.js("__shots.open('step')"):
        n += 1
        a.b.sleep(0.03)
        if n % 3 == 0:
            a.scroll_to("#log-wrap", 16)
            r.snap(70)
    a.b.sleep(0.4)
    hide_toast(a)
    a.scroll_to("#log-wrap", 16)
    r.hold(0.6)
    a.click("#log-ai-run")
    a.b.sleep(0.2)
    while a.js("__shots.open('step')"):
        a.b.sleep(0.05)
        r.snap(90)
    a.b.sleep(0.3)
    hide_toast(a)
    r.hold(1.5)

    # 7. System: ReBAR active, page file fine, the AI assistants
    a.click("#log-close")
    a.page("system")
    collapse_syscheck(a)
    r.fade_to(3)
    r.hold(0.9)
    a.scroll_to("#aiagents", 16)
    r.fade_to(3)
    r.hold(1.4)

    a.check("gif")
    return r.frames


def save_gif(frames, paths):
    # merge equal neighbours (their time adds up)
    merged = []
    for img, ms in frames:
        if merged and ImageChops.difference(merged[-1][0], img).getbbox() is None:
            merged[-1][1] += ms
        else:
            merged.append([img, ms])
    # one palette for all frames, from a sample of them
    sample = merged[:: max(1, len(merged) // 24)]
    sheet = Image.new("RGB", (GIF_W, sample[0][0].height * len(sample)))
    for i, (img, _) in enumerate(sample):
        sheet.paste(img, (0, i * img.height))
    palette = sheet.quantize(colors=255, method=Image.Quantize.MAXCOVERAGE, dither=Image.Dither.NONE)
    q = [img.quantize(palette=palette, dither=Image.Dither.NONE) for img, _ in merged]
    durations = [max(20, ms) for _, ms in merged]
    for path in paths:
        os.makedirs(os.path.dirname(path), exist_ok=True)
        q[0].save(path, save_all=True, append_images=q[1:], duration=durations, loop=0, disposal=1, optimize=False)
    # the poster (a still for reduced motion and slow connections): the first frame as PNG
    posters = []
    for path in paths:
        poster = os.path.join(os.path.dirname(path), "demo-poster.png")
        merged[0][0].save(poster, optimize=True)
        posters.append(poster)
    return sum(durations) / 1000, len(merged), posters


def contact_sheet(frames, path, cols=6, width=300):
    """Every frame small, for checking the GIF by eye."""
    h = round(width * frames[0][0].height / frames[0][0].width)
    rows = (len(frames) + cols - 1) // cols
    sheet = Image.new("RGB", (cols * width, rows * h), (40, 40, 40))
    for i, (img, _) in enumerate(frames):
        sheet.paste(img.resize((width, h), Image.LANCZOS), ((i % cols) * width, (i // cols) * h))
    sheet.save(path)


# ---------------------------------------------------------------- main


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--shots", action="store_true", help="only the PNG screenshots")
    ap.add_argument("--gif", action="store_true", help="only the demo GIF")
    ap.add_argument("--only", help="comma-separated screenshot names (" + ",".join(SHOTS) + ")")
    ap.add_argument("--sheet", help="also write a contact sheet of the GIF frames to this PNG")
    ap.add_argument("--frames", help="also write every GIF frame as PNG into this folder")
    args = ap.parse_args()
    do_shots = args.shots or not args.gif
    do_gif = args.gif or not args.shots
    only = set(args.only.split(",")) if args.only else None

    srv, port = cdp.start_server()
    b = cdp.Browser(W, H)
    a = App(b, port)
    t0 = time.time()
    written = []
    unknown = set()
    try:
        if do_shots:
            print("screenshots:")
            written += make_shots(a, only)
            unknown |= set(a.unknown_commands())
        if do_gif and not only:
            print("demo GIF:")
            frames = make_gif(a)
            unknown |= set(a.unknown_commands())
            paths = [os.path.join(DOCS_IMAGES, "demo.gif"), os.path.join(ROOT, "site", "assets", "demo.gif")]
            secs, n, posters = save_gif(frames, paths)
            for p in paths + posters:
                written.append((p, os.path.getsize(p)))
            print(f"  {n} frames, {secs:.1f} s")
            if args.sheet:
                contact_sheet(frames, args.sheet)
            if args.frames:
                os.makedirs(args.frames, exist_ok=True)
                for i, (img, ms) in enumerate(frames):
                    img.save(os.path.join(args.frames, f"{i:03d}-{ms}ms.png"))
    finally:
        b.close()
        srv.shutdown()

    print("\nwritten:")
    for path, size in written:
        print(f"  {os.path.relpath(path, ROOT):40} {size / 1024:8.0f} KB")
    missing = sorted(set(stub_gaps()) | unknown)
    if missing:
        print("\nWARNING: commands the stub does not answer (tools/shots/stub.js):\n  " + "\n  ".join(missing))
    if a.problems:
        print("\nWARNING: the pictures may show problems:\n  " + "\n  ".join(a.problems))
    print(f"\ndone in {time.time() - t0:.0f} s")
    return 1 if a.problems else 0


def ui_commands():
    """Every command name the UI invokes (ui/*.js)."""
    names = set()
    for f in os.listdir(cdp.UI):
        if f.endswith(".js"):
            with open(os.path.join(cdp.UI, f), encoding="utf-8") as fh:
                names |= set(re.findall(r"""invoke\(\s*["'`]([A-Za-z0-9_:|]+)["'`]""", fh.read()))
    return names


def stub_commands():
    """The commands stub.js answers: its handlers (H) and its NULL_OK list."""
    with open(os.path.join(cdp.HERE, "stub.js"), encoding="utf-8") as f:
        src = f.read()
    body = src[src.index("const H = {") :]
    names = {n.strip('"') for n in re.findall(r'^    ([a-z_0-9]+|"[^"]+"):', body, re.M)}
    null_ok = src[src.index("const NULL_OK = [") : src.index("];", src.index("const NULL_OK = ["))]
    return names | set(re.findall(r'"([^"]+)"', null_ok))


def stub_gaps():
    """Commands of ui/*.js the stub does not know (also run by tests: test_stub.py)."""
    return sorted(ui_commands() - stub_commands())


if __name__ == "__main__":
    sys.exit(main())
