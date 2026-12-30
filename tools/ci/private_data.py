"""Looks for private data in commits before they become public.

    python3 -I tools/ci/private_data.py <revisions as for git rev-list>
    python3 -I tools/ci/private_data.py origin/master..HEAD

For every commit of the range it reads the added lines, the names of new files,
the message and the author and committer addresses; for an annotated tag also
its message and tagger. It finds e-mail addresses, home folders, private keys,
common kinds of tokens and the words of a local list: one per line in the file
named by LARP_PRIVATE_WORDS, else ~/.config/larp-launcher/private-words. That
list never belongs into the repository.

A line that is meant to be there carries the marker "private-data: allow".

Exit code: 0 nothing found, 1 something found, 2 the check could not run.
What is found is printed masked. Limits: docs/development.md.
"""

import os
import re
import subprocess
import sys

MARKER = "private-data: allow"

# addresses that are not personal
SAFE_DOMAINS = ("users.noreply.github.com", "example.com", "example.org", "example.net", "evil.com")
# before the @: machines, the way SSH remotes and URLs are written (git@host, https://pw@host) and the
# stand-ins of the tests in src/
SAFE_LOCAL_PARTS = {"noreply", "no-reply", "git", "user", "name", "you", "me", "x", "pw", "someone"}
FILE_ENDINGS = ("png", "jpg", "jpeg", "gif", "svg", "webp", "ico")

# names after /home/ or C:\Users\ that stand for nobody; most come from the tests in src/
PLACEHOLDERS = {
    "you", "user", "username", "name", "me", "u", "x", "o", "jo", "john", "runner", "claude",
    "someone", "someoneelse", "other.name", "max", "player", "example", "public", "default", "linuxbrew", "deck",
}

EMAIL = re.compile(r"[\w.%+-]+@(?:[\w-]+\.)+[^\W\d_]{2,}")
HOME = re.compile(
    r"(?:(?<![\w.-])/(?:home|Users)/|(?<![A-Za-z])[A-Za-z]:(?:\\+|/)(?i:users)(?:\\+|/))"
    r"(?P<name>[^/\\\s\"'`’<>:|*?()\[\],;{}$%]+)"
)
SECRETS = (
    ("private key", re.compile(r"-----BEGIN (?:[A-Z0-9 ]+ )?PRIVATE KEY(?: BLOCK)?-----")),
    ("GitHub token", re.compile(r"\b(?:gh[pousr]_[A-Za-z0-9]{36,}|github_pat_[A-Za-z0-9_]{22,})")),
    ("Google client secret", re.compile(r"GOCSPX-[A-Za-z0-9_-]{20,}")),
    ("Google API key", re.compile(r"\bAIza[A-Za-z0-9_-]{35}")),
    ("AWS access key", re.compile(r"\b(?:AKIA|ASIA)[0-9A-Z]{16}\b")),
    # a digit is required, so that long hyphenated names do not count
    ("secret key", re.compile(r"\bsk-(?=[A-Za-z_-]*[0-9])[A-Za-z0-9_-]{20,}")),
)


class CannotRun(Exception):
    pass


def git(*args: str) -> str:
    command = ["git", "-c", "core.quotePath=false", *args]
    run = subprocess.run(command, capture_output=True)
    if run.returncode:
        raise CannotRun(f"git {args[0]} failed: {run.stderr.decode('utf-8', 'replace').strip()}")
    return run.stdout.decode("utf-8", "replace")


def private_words() -> list[str]:
    named = os.environ.get("LARP_PRIVATE_WORDS")
    path = named or os.path.join(os.path.expanduser("~"), ".config", "larp-launcher", "private-words")
    if not named and not os.path.exists(path):
        return []
    try:
        with open(path, encoding="utf-8-sig") as f:
            lines = [line.strip() for line in f]
    except (OSError, UnicodeError):
        raise CannotRun("the list of private words cannot be read") from None
    return [line for line in lines if line and not line.startswith("#")]


def safe_address(address: str) -> bool:
    address = address.lower()
    local, _, domain = address.partition("@")
    return (
        local in SAFE_LOCAL_PARTS
        or any(domain == d or domain.endswith("." + d) for d in SAFE_DOMAINS)
        or domain.rsplit(".", 1)[-1] in FILE_ENDINGS  # icon@2x.png
    )


class Check:
    def __init__(self, words: list[str]):
        self.words = [re.compile(re.escape(w), re.IGNORECASE) for w in words]
        self.found: list[str] = []

    def matches(self, text: str):
        """(kind, start, end) of everything private in the text."""
        for m in EMAIL.finditer(text):
            if not safe_address(m[0]):
                yield "e-mail address", m.start(), m.end()
        for m in HOME.finditer(text):
            if m["name"].rstrip(".").lower() not in PLACEHOLDERS:
                yield "home path", m.start("name"), m.end("name")
        for kind, pattern in SECRETS:
            for m in pattern.finditer(text):
                yield kind, m.start(), m.end()
        for pattern in self.words:
            for m in pattern.finditer(text):
                yield "private word", m.start(), m.end()

    def masked(self, text: str) -> str:
        """The text with every match hidden, safe to print."""
        hide = set()
        for kind, start, end in self.matches(text):
            keep = 1 if kind == "private word" else 2
            hide.update(range(start + keep, end))
        return "".join("*" if i in hide else c for i, c in enumerate(text))

    def report(self, where: str, kind: str, shown: str) -> None:
        self.found.append(f"{where}: {kind}: {shown}")

    def text(self, where: str, line: str) -> None:
        if MARKER in line:
            return
        shown = self.masked(line)
        for kind, start, end in self.matches(line):
            self.report(where, kind, shown[start:end])

    def address(self, where: str, role: str, address: str) -> None:
        local, _, domain = address.lower().partition("@")
        if local in ("noreply", "no-reply") or domain == "users.noreply.github.com":
            return
        self.report(where, f"{role} e-mail is not a noreply address", address[:2] + "***")

    def message(self, where: str, message: str) -> None:
        for number, line in enumerate(message.split("\n"), 1):
            self.text(f"{where}, message line {number}", line)


def added_lines(parent: str, commit: str) -> dict:
    """{(file, line number): text} of what the commit adds compared with the parent."""
    diff = git("diff", "--unified=0", "--no-color", "--no-renames", "--no-ext-diff", "--no-textconv",
               "--src-prefix=a/", "--dst-prefix=b/", parent, commit, "--")
    lines, path, number, in_hunk = {}, "", 0, False
    for line in diff.split("\n"):
        if line.startswith("diff --git "):
            in_hunk = False
        elif line.startswith("@@"):
            number, in_hunk = int(re.search(r"\+(\d+)", line)[1]), True
        elif not in_hunk:
            if line.startswith("+++ "):
                path = line[4:].rstrip("\t").strip('"').removeprefix("b/")
        elif line.startswith("+"):
            lines[path, number] = line[1:]
            number += 1
    return lines


def new_files(parent: str, commit: str) -> set:
    names = git("diff", "--name-only", "--no-renames", "--diff-filter=A", "-z", parent, commit, "--")
    return set(filter(None, names.split("\0")))


def check_commit(check: Check, commit: str, empty_tree: str) -> None:
    short = commit[:9]
    parents, author, committer, message = git(
        "show", "-s", "--no-show-signature", "--format=%P%x00%ae%x00%ce%x00%B", commit
    ).split("\0", 3)
    check.address(short, "author", author)
    check.address(short, "committer", committer)
    check.message(short, message.rstrip("\n"))
    # for a merge only what differs from every parent is new; the rest was in one of them already
    against = parents.split() or [empty_tree]
    lines, names = added_lines(against[0], commit), new_files(against[0], commit)
    for parent in against[1:]:
        other = added_lines(parent, commit)
        lines = {key: text for key, text in lines.items() if key in other}
        names &= new_files(parent, commit)
    for name in sorted(names):
        check.text(f"{short} {check.masked(name)} (file name)", name)
    for (path, number), text in lines.items():
        check.text(f"{short} {check.masked(path)}:{number}", text)


def check_tags(check: Check, revisions: list[str]) -> None:
    """Message and tagger of the annotated tags among the revisions that are to be scanned."""
    previous = ""
    for name in revisions:
        if name == "--not":
            return
        # "-n 6": the number belongs to the option
        skip = name.startswith("-") or ".." in name or previous == "-n"
        previous = name
        if skip:
            continue
        while git("cat-file", "-t", name).strip() == "tag":
            header, _, message = git("cat-file", "tag", name).partition("\n\n")
            fields = dict(line.split(" ", 1) for line in header.split("\n"))
            where = f"tag {check.masked(fields.get('tag', ''))}"
            tagger = re.search(r"<([^>]*)>", fields.get("tagger", ""))
            if tagger:
                check.address(where, "tagger", tagger[1])
            check.message(where, message.rstrip("\n"))
            name = fields["object"]


def main(argv: list[str]) -> int:
    revisions = argv[1:]
    if not revisions:
        print(__doc__.strip())
        return 2
    try:
        check = Check(private_words())
        empty_tree = git("hash-object", "-t", "tree", os.devnull).strip()
        commits = git("rev-list", "--reverse", *revisions, "--").split()
        check_tags(check, revisions)
        for commit in commits:
            check_commit(check, commit, empty_tree)
    except (CannotRun, OSError) as error:
        print(f"Private data check could not run: {error}")
        return 2
    if not check.found:
        print(f"Private data check: {len(commits)} commit(s), nothing found.")
        return 0
    for finding in check.found:
        print(finding)
    print(f"Private data check: {len(check.found)} finding(s). Remove them from the commits (a later commit "
          f'is not enough), or mark a deliberate line with "{MARKER}". See docs/development.md.')
    return 1


if __name__ == "__main__":
    # a console that cannot show a character must not hide the finding
    sys.stdout.reconfigure(errors="replace")
    sys.exit(main(sys.argv))
