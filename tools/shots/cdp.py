"""Minimal Chrome DevTools Protocol client (stdlib only) plus the local web server.

Edge (or Chrome) runs headless with --remote-debugging-port; this talks to its page target
over a tiny hand-written websocket client. No third-party packages.
"""

import base64
import http.client
import http.server
import json
import os
import re
import shutil
import socket
import struct
import subprocess
import tempfile
import threading
import time
import urllib.parse

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
UI = os.path.join(ROOT, "ui")
HERE = os.path.dirname(os.path.abspath(__file__))

BROWSERS = [
    os.environ.get("SHOTS_BROWSER", ""),
    r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
    r"C:\Program Files\Microsoft\Edge\Application\msedge.exe",
    r"C:\Program Files\Google\Chrome\Application\chrome.exe",
    "/usr/bin/microsoft-edge",
    "/usr/bin/google-chrome",
    "/usr/bin/google-chrome-stable",
    "/usr/bin/chromium",
]


def free_port():
    s = socket.socket()
    s.bind(("127.0.0.1", 0))
    port = s.getsockname()[1]
    s.close()
    return port


# ---------------------------------------------------------------- web server


def _read(*parts):
    with open(os.path.join(ROOT, *parts), encoding="utf-8", errors="replace") as f:
        return f.read()


def controls_tables():
    """ACTIONS, GROUPS, KEY_NAMES and CLASSIC of src/controls.rs, so the stub's controls page
    follows the source (load_controls returns these static tables)."""
    src = _read("src", "controls.rs")

    def const_block(name):
        m = re.search(r"pub const " + name + r":[^=\n]*=\s*&\[([^\n]*?)\];", src)
        if not m:
            m = re.search(r"pub const " + name + r":[^=]*=\s*&\[(.*?)\n\];", src, re.S)
        return m.group(1) if m else ""

    actions = []
    for m in re.finditer(r'act\(\s*"([^"]+)",\s*&\[([^\]]*)\],\s*"([^"]+)",\s*"([^"]+)",\s*(true|false),\s*(\w+)\s*\)', const_block("ACTIONS")):
        actions.append({
            "key": m.group(1),
            "aliases": re.findall(r'"([^"]+)"', m.group(2)),
            "group": m.group(3),
            "default": m.group(4),
            "first_key_only": m.group(5) == "true",
            "layer": m.group(6).lower(),
        })
    groups = re.findall(r'"([^"]+)"', const_block("GROUPS"))
    keys = re.findall(r'"([^"]+)"', const_block("KEY_NAMES"))
    classic = [[a, b] for a, b in re.findall(r'\("([^"]+)",\s*"([^"]*)"\)', const_block("CLASSIC"))]
    return {"actions": actions, "groups": groups, "key_names": keys, "classic": classic}


def lmb_options():
    """OPTIONS of src/lmb_settings.rs as lmb_load_settings returns them, all at their default."""
    src = _read("src", "lmb_settings.rs")
    named = {n: re.findall(r'"([^"]+)"', v) for n, v in re.findall(r"const (\w+): Kind = Kind::Choice\(&\[(.*?)\]\);", src)}
    out = []
    for line in src.split("const OPTIONS", 1)[1].split("\n];", 1)[0].splitlines()[1:]:
        kind = re.search(r"Kind::(\w+)(?:\((.*?)\)[,)])?", line)
        if line.strip().startswith("Opt {"):
            section, key, text = (re.search(n + r': "([^"]+)"', line).group(1) for n in ("section", "key", "text"))
            group, default = "display", "off"
        else:
            group, key, second = re.match(r'\s*(\w+)\("(\w+)", "?(\w+)', line).groups()
            section, text = "controls" if group == "controller" else group, second
            if group == "raw":
                group, section, text, default = "untested", "raw_block", key, "default"
            else:
                tail = re.search(r', (DEFAULT|"[^"]*"), "[^"]*"\),$', line).group(1)
                default = "default" if tail == "DEFAULT" else tail.strip('"')
        o = {"id": f"{section}.{key}", "group": group, "text": text, "kind": "choice", "choices": [], "min": 0, "max": 0,
             "default": default, "value": default, "fixed": None}
        if kind is None:
            o["choices"] = list(named[re.search(r"\b(QUALITY|BVH|INHERITED)\b", line).group(1)])
        elif kind.group(1) == "Int":
            o["kind"] = "int"
            o["min"], o["max"] = map(int, kind.group(2).split(","))
        elif kind.group(1) == "Bool":
            o["choices"] = ["off", "on"]
            o["kind"] = "choice" if default == "default" else "bool"
        else:
            o["choices"] = re.findall(r'"([^"]+)"', kind.group(2))
        if default == "default" and o["choices"] and "default" not in o["choices"]:
            o["choices"].insert(0, "default")
        out.append(o)
    return out


def fixtures_js():
    """The demo files the stub reads (play.log and settings.ini samples, the controls tables,
    larp-more-better's options), as a JS global."""
    data = {
        "playLog": _read("tests", "fixtures", "play-perf-sample.log"),
        "settingsIni": _read("tests", "fixtures", "settings-v1.2.3.ini"),
        "controls": controls_tables(),
        "lmbOptions": lmb_options(),
    }
    # the launcher's version from Cargo.toml, so the shots show the version being released
    with open(os.path.join(os.path.dirname(UI), "Cargo.toml"), encoding="utf-8") as f:
        m = re.search(r'^version = "([^"]+)"', f.read(), re.M)
    version = m.group(1) if m else "0.0.0"
    return ("window.__SHOTS_FIXTURES = " + json.dumps(data) + ";\n"
            + "window.__SHOTS_VERSION = " + json.dumps(version) + ";\n")


class Handler(http.server.SimpleHTTPRequestHandler):
    """Serves ui/ with the stub injected into index.html; /__shots/ from tools/shots/."""

    def __init__(self, *a, **kw):
        super().__init__(*a, directory=UI, **kw)

    def log_message(self, *a):
        pass

    def end_headers(self):
        self.send_header("Cache-Control", "no-store")
        super().end_headers()

    def send_bytes(self, data, ctype):
        self.send_response(200)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def do_GET(self):
        path = urllib.parse.urlparse(self.path).path
        if path in ("/", "/index.html"):
            with open(os.path.join(UI, "index.html"), encoding="utf-8") as f:
                html = f.read()
            inject = '<script src="/__shots/fixtures.js"></script>\n  <script src="/__shots/stub.js"></script>\n  '
            i = html.find("<script")
            html = html[:i] + inject + html[i:]
            return self.send_bytes(html.encode("utf-8"), "text/html; charset=utf-8")
        if path == "/__shots/fixtures.js":
            return self.send_bytes(fixtures_js().encode("utf-8"), "text/javascript; charset=utf-8")
        if path.startswith("/__shots/"):
            name = os.path.basename(path)
            with open(os.path.join(HERE, name), "rb") as f:
                return self.send_bytes(f.read(), "text/javascript; charset=utf-8")
        if path.startswith("/__site/"):
            rel = path[len("/__site/"):]
            full = os.path.normpath(os.path.join(ROOT, "site", rel))
            if not full.startswith(os.path.join(ROOT, "site")) or not os.path.isfile(full):
                self.send_error(404)
                return
            ctype = self.guess_type(full)
            with open(full, "rb") as f:
                return self.send_bytes(f.read(), ctype)
        return super().do_GET()


def start_server():
    port = free_port()
    srv = http.server.ThreadingHTTPServer(("127.0.0.1", port), Handler)
    threading.Thread(target=srv.serve_forever, daemon=True).start()
    return srv, port


# ---------------------------------------------------------------- websocket


class WebSocket:
    def __init__(self, url):
        u = urllib.parse.urlparse(url)
        self.sock = socket.create_connection((u.hostname, u.port), timeout=60)
        key = base64.b64encode(os.urandom(16)).decode()
        req = (
            f"GET {u.path} HTTP/1.1\r\nHost: {u.hostname}:{u.port}\r\nUpgrade: websocket\r\n"
            f"Connection: Upgrade\r\nSec-WebSocket-Key: {key}\r\nSec-WebSocket-Version: 13\r\n\r\n"
        )
        self.sock.sendall(req.encode())
        head = b""
        while b"\r\n\r\n" not in head:
            chunk = self.sock.recv(1)
            if not chunk:
                raise ConnectionError("websocket handshake failed")
            head += chunk
        if b" 101 " not in head.split(b"\r\n", 1)[0]:
            raise ConnectionError("websocket handshake refused: " + head.decode(errors="replace"))

    def _exact(self, n):
        buf = bytearray()
        while len(buf) < n:
            chunk = self.sock.recv(min(n - len(buf), 1 << 20))
            if not chunk:
                raise ConnectionError("websocket closed")
            buf += chunk
        return bytes(buf)

    def send(self, text, opcode=1):
        data = text.encode() if isinstance(text, str) else text
        head = bytes([0x80 | opcode])
        n = len(data)
        if n < 126:
            head += bytes([0x80 | n])
        elif n < 65536:
            head += bytes([0x80 | 126]) + struct.pack(">H", n)
        else:
            head += bytes([0x80 | 127]) + struct.pack(">Q", n)
        mask = os.urandom(4)
        masked = bytes(b ^ mask[i % 4] for i, b in enumerate(data))
        self.sock.sendall(head + mask + masked)

    def recv(self):
        parts = []
        while True:
            b0, b1 = self._exact(2)
            op = b0 & 0x0F
            n = b1 & 0x7F
            if n == 126:
                n = struct.unpack(">H", self._exact(2))[0]
            elif n == 127:
                n = struct.unpack(">Q", self._exact(8))[0]
            mask = self._exact(4) if b1 & 0x80 else None
            data = self._exact(n)
            if mask:
                data = bytes(b ^ mask[i % 4] for i, b in enumerate(data))
            if op == 9:  # ping
                self.send(data, opcode=10)
                continue
            if op == 8:
                raise ConnectionError("websocket closed by peer")
            parts.append(data)
            if b0 & 0x80:
                return b"".join(parts).decode("utf-8")

    def close(self):
        try:
            self.sock.close()
        except OSError:
            pass


# ---------------------------------------------------------------- browser


class Browser:
    def __init__(self, width=1440, height=900):
        exe = next((b for b in BROWSERS if b and os.path.isfile(b)), None)
        if not exe:
            raise SystemExit("No Edge/Chrome found (set SHOTS_BROWSER to the browser's exe).")
        self.port = free_port()
        self.profile = tempfile.mkdtemp(prefix="larp-shots-")
        self.proc = subprocess.Popen(
            [
                exe,
                "--headless=new",
                f"--remote-debugging-port={self.port}",
                f"--user-data-dir={self.profile}",
                f"--window-size={width},{height}",
                "--hide-scrollbars",
                "--no-first-run",
                "--no-default-browser-check",
                "--disable-extensions",
                "--disable-gpu",
                "--force-color-profile=srgb",
                "--font-render-hinting=none",
                "about:blank",
            ],
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        ws_url = None
        for _ in range(100):
            try:
                c = http.client.HTTPConnection("127.0.0.1", self.port, timeout=2)
                c.request("GET", "/json/list")
                targets = json.loads(c.getresponse().read())
                pages = [t for t in targets if t.get("type") == "page"]
                if pages:
                    ws_url = pages[0]["webSocketDebuggerUrl"]
                    break
            except (OSError, ValueError):
                pass
            time.sleep(0.1)
        if not ws_url:
            self.close()
            raise SystemExit("The browser did not open its debugging port.")
        self.ws = WebSocket(ws_url)
        self.next_id = 0
        self.events = []
        self.console = []
        self.send("Page.enable")
        self.send("Runtime.enable")
        self.viewport(width, height)

    def send(self, method, params=None):
        self.next_id += 1
        mid = self.next_id
        self.ws.send(json.dumps({"id": mid, "method": method, "params": params or {}}))
        while True:
            msg = json.loads(self.ws.recv())
            if msg.get("id") == mid:
                if "error" in msg:
                    raise RuntimeError(f"{method}: {msg['error']}")
                return msg.get("result", {})
            self._event(msg)

    def _event(self, msg):
        m = msg.get("method")
        if m == "Runtime.consoleAPICalled":
            p = msg["params"]
            text = " ".join(str(a.get("value", a.get("description", ""))) for a in p.get("args", []))
            self.console.append((p.get("type"), text))
        elif m == "Runtime.exceptionThrown":
            d = msg["params"]["exceptionDetails"]
            text = d.get("exception", {}).get("description") or d.get("text")
            self.console.append(("exception", text))
        else:
            self.events.append(msg)
            del self.events[:-200]

    def viewport(self, width, height):
        self.width, self.height = width, height
        self.send("Emulation.setDeviceMetricsOverride", {"width": width, "height": height, "deviceScaleFactor": 1, "mobile": False})

    def eval(self, expr, await_promise=True):
        r = self.send("Runtime.evaluate", {"expression": expr, "awaitPromise": await_promise, "returnByValue": True})
        if "exceptionDetails" in r:
            d = r["exceptionDetails"]
            raise RuntimeError("JS: " + (d.get("exception", {}).get("description") or d.get("text", "")))
        return r.get("result", {}).get("value")

    def goto(self, url):
        self.send("Page.navigate", {"url": url})
        self.wait_for("document.readyState === 'complete'")

    def wait_for(self, cond, timeout=10.0):
        end = time.time() + timeout
        while time.time() < end:
            try:
                if self.eval(f"!!({cond})", await_promise=False):
                    return True
            except RuntimeError:
                pass
            time.sleep(0.05)
        raise TimeoutError(f"waiting for: {cond}")

    def sleep(self, s):
        """Waits while still draining browser events."""
        self.eval(f"new Promise(r => setTimeout(r, {int(s * 1000)}))")

    def screenshot(self, path=None):
        data = base64.b64decode(self.send("Page.captureScreenshot", {"format": "png"})["data"])
        if path:
            with open(path, "wb") as f:
                f.write(data)
        return data

    def close(self):
        try:
            self.ws.close()
        except Exception:
            pass
        if getattr(self, "proc", None):
            self.proc.terminate()
            try:
                self.proc.wait(5)
            except subprocess.TimeoutExpired:
                self.proc.kill()
        shutil.rmtree(getattr(self, "profile", ""), ignore_errors=True)
