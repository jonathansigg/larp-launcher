"""Builds the web demo: the real UI (ui/) on the fake backend of the screenshots.

    python tools/demo/make_demo.py [FOLDER]      (default: site/demo, not in git)

The website's workflow runs it before it deploys site/. Nothing but copies: no packages needed.
"""

import os
import shutil
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, "..", ".."))
SHOTS = os.path.join(ROOT, "tools", "shots")
sys.path.insert(0, SHOTS)
import cdp  # noqa: E402

SCRIPTS = ["demo-lang.js", "fixtures.js", "stub.js", "demo.js"]


def page(html):
    """ui/index.html with the demo's scripts before the UI's own."""
    i = html.index("<script")
    tags = "".join(f'<script src="demo/{s}"></script>\n  ' for s in SCRIPTS)
    html = html[:i] + tags + html[i:]
    head = '  <link rel="stylesheet" href="demo/demo.css">\n  <meta name="robots" content="noindex">\n</head>'
    assert html.count("</head>") == 1
    return html.replace("</head>", head)


def build(out):
    if os.path.isdir(out):
        # only a folder this script made is replaced
        if not os.path.isfile(os.path.join(out, "demo", "stub.js")):
            raise SystemExit(f"{out} is there and is no demo")
        shutil.rmtree(out)
    shutil.copytree(os.path.join(ROOT, "ui"), out)
    extra = os.path.join(out, "demo")
    os.makedirs(extra)
    for name in ("demo-lang.js", "demo.js", "demo.css"):
        shutil.copy(os.path.join(HERE, name), extra)
    shutil.copy(os.path.join(SHOTS, "stub.js"), extra)
    with open(os.path.join(extra, "fixtures.js"), "w", encoding="utf-8", newline="\n") as f:
        f.write(cdp.fixtures_js())
    index = os.path.join(out, "index.html")
    with open(index, encoding="utf-8") as f:
        html = f.read()
    with open(index, "w", encoding="utf-8", newline="\n") as f:
        f.write(page(html))


if __name__ == "__main__":
    build(sys.argv[1] if len(sys.argv) > 1 else os.path.join(ROOT, "site", "demo"))
