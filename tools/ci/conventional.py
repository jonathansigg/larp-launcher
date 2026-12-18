"""Checks that a commit message or pull request title follows Conventional Commits.

    python -I tools/ci/conventional.py "feat(mods): install zips with a mods folder"

Pull requests are merged with squash, so their title becomes the commit on master:
CI checks the title (.github/workflows/pr-title.yml). Rules: CONTRIBUTING.md.
"""

import re
import sys

TYPES = ("feat", "fix", "docs", "style", "refactor", "perf", "test", "build", "ci", "chore", "revert")

# type(scope)!: description   -- scope and ! are optional
HEADER = re.compile(r"^(?P<type>[a-z]+)(?:\((?P<scope>[a-z0-9][a-z0-9._/-]*)\))?(?P<breaking>!)?: (?P<desc>\S.*)$")

MAX_LENGTH = 100


def problems(header: str) -> list[str]:
    """What is wrong with the first line of a commit message; empty when it is fine."""
    line = header.splitlines()[0].strip() if header.strip() else ""
    # GitHub's merge and revert commits and [skip ci] markers are allowed as they are
    line = re.sub(r"\s*\[(skip ci|ci skip|no ci)\]$", "", line)
    if not line:
        return ["the title is empty"]
    m = HEADER.match(line)
    if not m:
        return ['it must look like "type: description" or "type(scope): description", e.g. "fix(mods): keep data files"']
    out = []
    if m["type"] not in TYPES:
        out.append(f'unknown type "{m["type"]}"; use one of: {", ".join(TYPES)}')
    if m["desc"].endswith("."):
        out.append("the description does not end with a full stop")
    if len(line) > MAX_LENGTH:
        out.append(f"it is {len(line)} characters long; keep it to {MAX_LENGTH}")
    return out


def main(argv: list[str]) -> int:
    if len(argv) != 2:
        print(__doc__.strip())
        return 2
    found = problems(argv[1])
    if not found:
        print(f"OK: {argv[1]}")
        return 0
    print(f"Not a Conventional Commits title: {argv[1]!r}")
    for p in found:
        print(f"  - {p}")
    print("See CONTRIBUTING.md, section Commit messages.")
    return 1


if __name__ == "__main__":
    sys.exit(main(sys.argv))
