"""Checks that the places larp comes from can be reached, as the launcher reaches them.

    python -I tools/ci/check_sources.py

Reads HOME_REPO and DEFAULT_REPO from src/source.rs, so it follows the code. For each:
the repository page, the release list through the Gitea/Forgejo API (what the launcher
reads), and `git ls-remote` (what a build from source needs). Exit code 1 when one fails.
Run daily by .github/workflows/sources.yml; GitHub mails the owner when it fails.
"""

import json
import pathlib
import re
import subprocess
import sys
import urllib.parse
import urllib.request

ROOT = pathlib.Path(__file__).resolve().parents[2]
AGENT = "larp-launcher-ci (+https://github.com/jonathansigg/larp-launcher)"


def repos() -> dict[str, str]:
    text = (ROOT / "src" / "source.rs").read_text(encoding="utf-8")
    found = dict(re.findall(r'pub const (HOME_REPO|DEFAULT_REPO): &str = "([^"]+)"', text))
    if set(found) != {"HOME_REPO", "DEFAULT_REPO"}:
        raise SystemExit(f"HOME_REPO or DEFAULT_REPO not found in src/source.rs: {found}")
    return found


def get(url: str) -> tuple[int, bytes]:
    req = urllib.request.Request(url, headers={"User-Agent": AGENT, "Accept": "application/json, text/html"})
    try:
        with urllib.request.urlopen(req, timeout=30) as r:
            return r.status, r.read()
    except urllib.error.HTTPError as e:
        return e.code, b""


def check(name: str, repo: str) -> list[str]:
    u = urllib.parse.urlparse(repo)
    path = u.path.strip("/")
    failed = []

    def step(what, fn):
        try:
            msg = fn()
            print(f"  ok    {what}: {msg}")
        except Exception as e:  # noqa: BLE001 -- every failure is reported the same way
            print(f"  FAIL  {what}: {e}")
            failed.append(f"{name} {what}")

    def page():
        status, _ = get(repo)
        if status != 200:
            raise RuntimeError(f"HTTP {status}")
        return "HTTP 200"

    def releases():
        status, body = get(f"{u.scheme}://{u.netloc}/api/v1/repos/{path}/releases?limit=5")
        if status != 200:
            raise RuntimeError(f"HTTP {status}")
        tags = [r.get("tag_name") for r in json.loads(body)]
        if not tags:
            raise RuntimeError("no releases listed")
        return ", ".join(tags[:3])

    def git():
        r = subprocess.run(["git", "ls-remote", "--heads", repo + ".git"], capture_output=True, text=True, timeout=60)
        if r.returncode != 0 or not r.stdout.strip():
            raise RuntimeError((r.stderr or "no branches").strip().splitlines()[-1])
        return f"{len(r.stdout.splitlines())} branches"

    print(f"{name}: {repo}")
    step("page", page)
    step("releases API", releases)
    step("git", git)
    return failed


def main() -> int:
    failed = [f for name, repo in repos().items() for f in check(name, repo)]
    if failed:
        print("\nNot reachable: " + "; ".join(failed))
        return 1
    print("\nAll larp sources reachable.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
