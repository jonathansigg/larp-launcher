# Builds the roadmap image: python tools/gen-roadmap.py en docs/images/roadmap.svg
#                            python tools/gen-roadmap.py de site/assets/roadmap-de.svg
# (copy the English one to site/assets/roadmap.svg; texts live in this file, keep them in step with ROADMAP.md)
"""Generate the roadmap SVG (EN + DE) for larp Launcher."""
import sys
from xml.sax.saxutils import escape

FONT = "'Segoe UI Variable Text', 'Segoe UI', system-ui, -apple-system, 'Helvetica Neue', Roboto, Arial, sans-serif"
FONT_D = "'Segoe UI Variable Display', 'Segoe UI', system-ui, -apple-system, 'Helvetica Neue', Roboto, Arial, sans-serif"

T = {
    "en": {
        "title": "Roadmap",
        "sub": "What's done, what's being worked on, and what comes later",
        "cols": [
            ("done", "Done", "0.3.1", [
                "The game's own values, with a “Game” tag",
                "Upscaler shows the internal render size",
                "Branch picker with search and checkboxes",
                "VISE plugins and scripts, each with a switch",
                "Load order for the mods folder",
                "“Ask AI for help” after a failed action",
                "Stable download link for the newest exe",
            ]),
            ("now", "Now", "0.3.x", [
                "VISE plugin load order",
                "WorldSmith keeps its file name if it needs it",
                "Unchanged VISE demo trainer switched off once on existing installs",
                "Consistent capitalisation of English choice words",
                "Long values in the “Game” tag no longer cut off",
                "Back up and restore settings and saves (zip)",
                "Automatic backup into a folder of your choice (e.g. OneDrive/Google Drive)",
                "Google Drive sign-in: back up into your own Drive, no Drive app needed",
                "Hint when Resizable BAR is off in the BIOS",
            ]),
            ("next", "Next", "planned", [
                "More curated mods, e.g. a recommended VISE character editor",
                "Settings profiles (“Performance” / “Quality”) to save and switch",
            ]),
            ("later", "Later", "ideas", [
                "Linux / Steam Deck support (larp runs under Proton)",
                "Signed exe, no SmartScreen warning",
                "Changelog page and a short demo video on the website",
                "Optional direct OneDrive sign-in (free, no own server)",
            ]),
        ],
        "foot": "Ideas and wishes: open an issue on GitHub",
        "url": "github.com/jonathansigg/larp-launcher/issues",
        "disc": "Unofficial community tool. Not affiliated with LarpCity or the game's publisher. Plans can change.",
    },
    "de": {
        "title": "Roadmap",
        "sub": "Was fertig ist, woran gearbeitet wird und was später kommt",
        "cols": [
            ("done", "Fertig", "0.3.1", [
                "Eigene Werte des Spiels, mit „Spiel“-Tag",
                "Upscaler zeigt die interne Renderauflösung",
                "Branch-Auswahl mit Suche und Checkboxen",
                "VISE-Plugins und -Skripte, je mit Schalter",
                "Ladereihenfolge für den mods-Ordner",
                "„KI um Hilfe bitten“ nach einem Fehler",
                "Fester Download-Link für die neueste exe",
            ]),
            ("now", "Jetzt", "0.3.x", [
                "Ladereihenfolge der VISE-Plugins",
                "WorldSmith behält seinen Dateinamen, wenn er ihn braucht",
                "Unveränderter VISE-Demo-Trainer wird bei bestehenden Installationen einmalig ausgeschaltet",
                "Einheitliche Groß-/Kleinschreibung englischer Auswahlwörter",
                "Lange Werte im „Spiel“-Tag werden nicht mehr abgeschnitten",
                "Einstellungen und Spielstände sichern und wiederherstellen (Zip)",
                "Automatische Sicherung in einen Ordner deiner Wahl (z. B. OneDrive/Google Drive)",
                "Anmeldung bei Google Drive: direkt ins eigene Drive sichern, ohne Drive-App",
                "Hinweis, wenn Resizable BAR im BIOS aus ist",
            ]),
            ("next", "Als Nächstes", "geplant", [
                "Mehr kuratierte Mods, z. B. ein empfohlener VISE-Charakter-Editor",
                "Einstellungsprofile („Leistung“ / „Qualität“) speichern und wechseln",
            ]),
            ("later", "Später", "Ideen", [
                "Linux / Steam Deck (larp läuft unter Proton)",
                "Signierte exe, keine SmartScreen-Warnung",
                "Changelog-Seite und ein kurzes Demo-Video auf der Website",
                "Optionale direkte Anmeldung bei OneDrive (kostenlos, ohne eigenen Server)",
            ]),
        ],
        "foot": "Ideen und Wünsche: eröffne ein Issue auf GitHub",
        "url": "github.com/jonathansigg/larp-launcher/issues",
        "disc": "Inoffizielles Community-Tool. Nicht mit LarpCity oder dem Publisher des Spiels verbunden. Pläne können sich ändern.",
    },
}

W = 1600
M = 56
GAP = 24
COLW = (W - 2 * M - 3 * GAP) / 4
PAD = 26
FS = 18
LH = 25
WIDE = set("MWmw@%ÖÄÜ")
NARROW = set("iljtfrI.,:;!'|()/ “”„")


def tw(s, fs=FS):
    w = 0.0
    for ch in s:
        if ch in WIDE:
            w += 0.85
        elif ch in NARROW:
            w += 0.32
        elif ch.isupper():
            w += 0.64
        else:
            w += 0.53
    return w * fs


def wrap(s, maxw):
    words, lines, cur = s.split(" "), [], ""
    for wd in words:
        cand = (cur + " " + wd).strip()
        if tw(cand) <= maxw or not cur:
            cur = cand
        else:
            lines.append(cur)
            cur = wd
    if cur:
        lines.append(cur)
    return lines


def build(lang):
    d = T[lang]
    textw = COLW - 2 * PAD - 30
    cols = []
    for key, name, tag, items in d["cols"]:
        cols.append((key, name, tag, [wrap(i, textw) for i in items]))
    ITEM_GAP = 14
    head_h = 92
    def body_h(items):
        return sum(len(l) * LH for l in items) + ITEM_GAP * (len(items) - 1)
    card_h = head_h + max(body_h(c[3]) for c in cols) + PAD + 6
    TL_Y = 196
    CARD_Y = 236
    FOOT_Y = CARD_Y + card_h + 44
    H = int(FOOT_Y + 84)

    o = []
    a = o.append
    a(f'<svg xmlns="http://www.w3.org/2000/svg" width="{W}" height="{H}" viewBox="0 0 {W} {H}" role="img" aria-labelledby="rm-title rm-desc">')
    a(f'<title id="rm-title">larp Launcher {escape(d["title"])}</title>')
    desc = "; ".join(f'{n} ({t}): ' + ", ".join(" ".join(l) for l in it) for _, n, t, it in cols)
    a(f'<desc id="rm-desc">{escape(desc)}</desc>')
    a('<defs>')
    a('<linearGradient id="g" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="#ff2d95"/><stop offset="1" stop-color="#ff8a3d"/></linearGradient>')
    a('<linearGradient id="gd" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#ff2d95"/><stop offset="1" stop-color="#ff8a3d"/></linearGradient>')
    a('<linearGradient id="card" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#1b1f27"/><stop offset="1" stop-color="#15181e"/></linearGradient>')
    a('<linearGradient id="edge" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#ff2d95" stop-opacity="0.85"/><stop offset="0.45" stop-color="#ff8a3d" stop-opacity="0.25"/><stop offset="1" stop-color="#ff8a3d" stop-opacity="0"/></linearGradient>')
    a('<linearGradient id="tl" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="#3ddc97" stop-opacity="0.9"/><stop offset="0.3" stop-color="#ff2d95"/><stop offset="0.55" stop-color="#ff8a3d"/><stop offset="1" stop-color="#ff8a3d" stop-opacity="0.12"/></linearGradient>')
    a('<radialGradient id="glow1" cx="1" cy="0" r="0.75"><stop offset="0" stop-color="#ff2d95" stop-opacity="0.20"/><stop offset="1" stop-color="#ff2d95" stop-opacity="0"/></radialGradient>')
    a('<radialGradient id="glow2" cx="0" cy="0" r="0.6"><stop offset="0" stop-color="#ff8a3d" stop-opacity="0.10"/><stop offset="1" stop-color="#ff8a3d" stop-opacity="0"/></radialGradient>')
    a('<filter id="soft" x="-50%" y="-50%" width="200%" height="200%"><feGaussianBlur stdDeviation="6"/></filter>')
    a('</defs>')
    a(f'<rect width="{W}" height="{H}" fill="#0f1115"/>')
    a(f'<rect width="{W}" height="{H}" fill="url(#glow1)"/>')
    a(f'<rect width="{W}" height="{H}" fill="url(#glow2)"/>')
    # header
    a(f'<g font-family="{FONT_D}">')
    a(f'<text x="{M}" y="74" font-size="16" font-weight="700" letter-spacing="3" fill="#ff8a3d">LARP LAUNCHER</text>')
    a(f'<text x="{M}" y="122" font-size="44" font-weight="800" letter-spacing="-1" fill="#e8e9ee">{escape(d["title"])}</text>')
    a('</g>')
    a(f'<text x="{M}" y="154" font-family="{FONT}" font-size="19" fill="#9097a7">{escape(d["sub"])}</text>')
    # gradient bar under title
    a(f'<rect x="{M + 210}" y="104" width="64" height="6" rx="3" fill="url(#g)"/>')

    # timeline
    a(f'<rect x="{M}" y="{TL_Y - 2}" width="{W - 2 * M}" height="4" rx="2" fill="url(#tl)"/>')
    for i, (key, name, tag, items) in enumerate(cols):
        x = M + i * (COLW + GAP)
        cx = x + 40
        if key == "done":
            a(f'<circle cx="{cx}" cy="{TL_Y}" r="15" fill="#0f1115" stroke="#3ddc97" stroke-width="3"/>')
            a(f'<path d="M{cx-6} {TL_Y} l4 4.5 l8 -9" fill="none" stroke="#3ddc97" stroke-width="3" stroke-linecap="round" stroke-linejoin="round"/>')
        elif key == "now":
            a(f'<circle cx="{cx}" cy="{TL_Y}" r="18" fill="#ff2d95" opacity="0.55" filter="url(#soft)"/>')
            a(f'<circle cx="{cx}" cy="{TL_Y}" r="15" fill="#0f1115" stroke="url(#gd)" stroke-width="3"/>')
            a(f'<circle cx="{cx}" cy="{TL_Y}" r="7" fill="url(#gd)"/>')
        elif key == "next":
            a(f'<circle cx="{cx}" cy="{TL_Y}" r="15" fill="#0f1115" stroke="#ff8a3d" stroke-width="3"/>')
        else:
            a(f'<circle cx="{cx}" cy="{TL_Y}" r="15" fill="#0f1115" stroke="#5a6273" stroke-width="3" stroke-dasharray="5 4"/>')
        # connector
        a(f'<rect x="{cx - 1}" y="{TL_Y + 17}" width="2" height="{CARD_Y - TL_Y - 17}" fill="#323949"/>')

        # card
        hl = key == "now"
        a(f'<rect x="{x}" y="{CARD_Y}" width="{COLW}" height="{card_h}" rx="18" fill="url(#card)" stroke="#262b36"/>')
        if hl:
            a(f'<rect x="{x + 0.75}" y="{CARD_Y + 0.75}" width="{COLW - 1.5}" height="{card_h - 1.5}" rx="17.5" fill="none" stroke="url(#edge)" stroke-width="1.5"/>')
        # top accent bar
        bar = {"done": "#3ddc97", "now": "url(#g)", "next": "#ff8a3d", "later": "#5a6273"}[key]
        a(f'<rect x="{x + PAD}" y="{CARD_Y + 22}" width="36" height="4" rx="2" fill="{bar}"/>')
        a(f'<text x="{x + PAD}" y="{CARD_Y + 64}" font-family="{FONT_D}" font-size="27" font-weight="800" letter-spacing="-0.5" fill="#e8e9ee">{escape(name)}</text>')
        # tag pill (right aligned)
        pw = tw(tag, 14) + 26
        px = x + COLW - PAD - pw
        pill_fill = {"done": "#3ddc97", "now": "#ff2d95", "next": "#ff8a3d", "later": "#9097a7"}[key]
        a(f'<rect x="{px:.1f}" y="{CARD_Y + 43}" width="{pw:.1f}" height="28" rx="14" fill="{pill_fill}" fill-opacity="0.12" stroke="{pill_fill}" stroke-opacity="0.45"/>')
        a(f'<text x="{px + pw / 2:.1f}" y="{CARD_Y + 62}" text-anchor="middle" font-family="{FONT}" font-size="14" font-weight="700" fill="{pill_fill if key != "now" else "#ff7ab8"}">{escape(tag)}</text>')
        # items
        y = CARD_Y + head_h + 18
        for lines in items:
            mx = x + PAD + 9
            my = y - 6
            if key == "done":
                a(f'<path d="M{mx-5} {my} l3.5 3.8 l6.5 -7.2" fill="none" stroke="#3ddc97" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"/>')
            elif key == "now":
                a(f'<circle cx="{mx}" cy="{my}" r="5" fill="url(#gd)"/>')
            elif key == "next":
                a(f'<circle cx="{mx}" cy="{my}" r="4.5" fill="none" stroke="#ff8a3d" stroke-width="2"/>')
            else:
                a(f'<circle cx="{mx}" cy="{my}" r="4.5" fill="none" stroke="#5a6273" stroke-width="2" stroke-dasharray="2.5 2"/>')
            fill = "#c4c8d2" if key != "later" else "#a9afbd"
            a(f'<text font-family="{FONT}" font-size="{FS}" fill="{fill}">')
            for j, ln in enumerate(lines):
                a(f'<tspan x="{x + PAD + 30}" y="{y + j * LH}">{escape(ln)}</tspan>')
            a('</text>')
            y += len(lines) * LH + ITEM_GAP

    # footer
    a(f'<rect x="{M}" y="{FOOT_Y - 26}" width="{W - 2 * M}" height="1" fill="#262b36"/>')
    a(f'<g transform="translate({M},{FOOT_Y + 4})"><circle cx="9" cy="-6" r="9" fill="url(#gd)"/><path d="M9 -10.5v9M4.5 -6h9" stroke="#16060e" stroke-width="2.2" stroke-linecap="round"/></g>')
    a(f'<text x="{M + 30}" y="{FOOT_Y + 4}" font-family="{FONT}" font-size="19" font-weight="650" fill="#e8e9ee">{escape(d["foot"])}<tspan fill="#9097a7" font-weight="400">  ·  </tspan><tspan fill="#ff8a3d" font-weight="600">{escape(d["url"])}</tspan></text>')
    a(f'<text x="{M}" y="{FOOT_Y + 40}" font-family="{FONT}" font-size="14" fill="#6f7686">{escape(d["disc"])}</text>')
    a('</svg>')
    return "\n".join(o) + "\n", H


if __name__ == "__main__":
    lang, out = sys.argv[1], sys.argv[2]
    svg, h = build(lang)
    with open(out, "w", encoding="utf-8", newline="\n") as f:
        f.write(svg)
    print(out, h)
