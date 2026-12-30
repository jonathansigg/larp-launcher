"""Tests of tools/ci/private_data.py, on temporary git repositories.

Everything that looks like private data is put together at run time, so that
neither the checker nor GitHub's secret scanning finds it in this file.
"""

import os
import shutil
import subprocess
import sys
import tempfile
import unittest

SCRIPT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "private_data.py")

AT = "@"
SAFE = "1+tester" + AT + "users.noreply.github.com"
MAIL = "jane.roe" + AT + "mailbox.net"
HOME = "/ho" + "me/" + "janeroe"
MAC = "/Us" + "ers/" + "janeroe"
WIN = "C:" + "\\Users\\" + "janeroe"
WIN_ESCAPED = "C:" + "\\\\Users\\\\" + "janeroe"
KEY = "-----BEGIN " + "OPENSSH PRIVATE " + "KEY-----"
TOKENS = {
    "GitHub token": "gh" + "p_" + "a1B2" * 9,
    "GitHub fine-grained token": "github" + "_pat_" + "a1B2" * 12,
    "Google client secret": "GOC" + "SPX-" + "a1B2" * 7,
    "AWS access key": "AK" + "IA" + "ABCD1234" * 2,
    "secret key": "s" + "k-" + "proj-" + "a1B2" * 8,
}


class Repo(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.dir, True)
        self.repo = os.path.join(self.dir, "repo")
        os.mkdir(self.repo)
        self.env = {k: v for k, v in os.environ.items() if not k.startswith("GIT_")}
        self.env.update(HOME=self.dir, USERPROFILE=self.dir, GIT_CONFIG_NOSYSTEM="1")
        self.env.pop("LARP_PRIVATE_WORDS", None)
        self.env.pop("XDG_CONFIG_HOME", None)
        self.git("init", "-q", "-b", "master")
        self.git("config", "user.name", "tester")
        self.git("config", "user.email", SAFE)
        self.git("config", "commit.gpgsign", "false")
        self.git("config", "tag.gpgsign", "false")
        self.base = self.commit("chore: start", {"readme.txt": "hello\n"})

    def git(self, *args, **env):
        run = subprocess.run(
            ["git", *args], cwd=self.repo, env={**self.env, **env},
            capture_output=True, text=True, check=True,
        )
        return run.stdout.strip()

    def commit(self, message, files=None, **env):
        for name, content in (files or {}).items():
            path = os.path.join(self.repo, name)
            os.makedirs(os.path.dirname(path), exist_ok=True)
            with open(path, "w", encoding="utf-8", newline="\n") as f:
                f.write(content)
        self.git("add", "-A")
        self.git("commit", "-q", "--allow-empty", "-m", message, **env)
        return self.git("rev-parse", "HEAD")

    def scan(self, *revs, **env):
        run = subprocess.run(
            [sys.executable, "-I", SCRIPT, *(revs or (f"{self.base}..HEAD",))],
            cwd=self.repo, env={**self.env, **env}, capture_output=True, text=True, timeout=30,
        )
        return run.returncode, run.stdout + run.stderr

    def assert_found(self, kind, secret, result):
        code, out = result
        self.assertEqual(code, 1, out)
        self.assertIn(kind, out)
        self.assertNotIn(secret, out)

    def assert_clean(self, result):
        code, out = result
        self.assertEqual(code, 0, out)


class AddedLines(Repo):
    def test_email_is_found_with_file_and_line(self):
        self.commit("feat: x", {"a.txt": f"one\ncontact {MAIL}\n"})
        result = self.scan()
        self.assert_found("e-mail address", MAIL, result)
        self.assertIn("a.txt:2", result[1])

    def test_allowed_addresses_and_lookalikes(self):
        lines = [
            SAFE,
            "noreply" + AT + "anthropic.com",
            "noreply" + AT + "github.com",
            "git" + AT + "github.com:owner/repo.git",
            "player" + AT + "example.com",
            "a" + AT + "sub.example.org",
            "b" + AT + "example.net",
            "uses: actions/checkout" + AT + "v4",
            "uses: dtolnay/rust-toolchain" + AT + "stable",
            "npm i left-pad" + AT + "1.3.0",
            "icon" + AT + "2x.png",
            "Co-Authored-By: Bot <noreply" + AT + "bot.dev>",
            "https://pw" + AT + "gitlab.com/g/p",
            "name" + AT + "gmail.com",
            "x" + AT + "y.org",
            "git" + AT + "gitlab.com:g/p.git",
            "pw" + AT + "git.larpcity.xyz",
            "me" + AT + "host.test",
            "gitlab.com" + AT + "evil.com",
        ]
        self.commit("feat: x", {"a.txt": "\n".join(lines) + "\n"})
        self.assert_clean(self.scan())

    def test_home_paths(self):
        for path in (HOME, MAC, WIN, WIN_ESCAPED):
            with self.subTest(path=path[:4]):
                before = self.git("rev-parse", "HEAD")
                self.commit("feat: x", {"a.txt": f"at {path} now {len(path)}\n"})
                self.assert_found("home path", "janeroe", self.scan(f"{before}..HEAD"))

    def test_placeholder_home_paths(self):
        win = "C:" + "\\Users\\"
        unix = "/ho" + "me/"
        names = ["<name>", "<user>", "{user}", "you", "user", "username", "runner", "claude", "someone",
                 "$USER", "${USER}", "%USERNAME%", "me", "u", "x", "X", "Player", "example", "O",
                 "SomeoneElse", "Other.Name", "Public", "linuxbrew", "deck"]
        lines = [win + n + "\\file" for n in names] + [unix + n + "/file" for n in names]
        lines += ["https://api.github.com/users/octocat", "https://example.com/ho" + "me/page"]
        self.commit("feat: x", {"a.txt": "\n".join(lines) + "\n"})
        self.assert_clean(self.scan())

    def test_stand_ins_with_a_real_domain(self):
        for local in ("me", "name", "you", "x", "user", "git"):
            with self.subTest(local=local):
                before = self.git("rev-parse", "HEAD")
                address = local + AT + "mailbox.net"
                self.commit("feat: x", {"a.txt": f"{local} {address}\n"})
                self.assert_found("e-mail address", address, self.scan(f"{before}..HEAD"))

    def test_common_first_names_are_not_placeholders(self):
        for name in ("max", "john", "jo"):
            with self.subTest(name=name):
                before = self.git("rev-parse", "HEAD")
                self.commit("feat: x", {"a.txt": "/ho" + f"me/{name}/x {name}\n"})
                code, out = self.scan(f"{before}..HEAD")
                self.assertEqual(code, 1, out)

    # 4) the same folders as other shells and systems write them
    def test_home_paths_of_other_shells(self):
        for prefix in ("/c/Us" + "ers/", "/mnt/c/Us" + "ers/", "/var/ho" + "me/"):
            with self.subTest(prefix=prefix):
                before = self.git("rev-parse", "HEAD")
                self.commit("feat: x", {"a.txt": f"cd {prefix}janeroe/src  # {len(prefix)}\n"})
                self.assert_found("home path", "janeroe", self.scan(f"{before}..HEAD"))

    # 6) a long line must not take quadratic time
    def test_long_line(self):
        self.commit("feat: x", {"a.txt": "a" * 400_000 + "\n" + "sk-" * 100_000 + "\n"})
        self.assert_clean(self.scan())  # scan() gives up after 30 seconds

    def test_long_line_still_finds_an_address(self):
        self.commit("feat: x", {"a.txt": "a" * 100_000 + " " + MAIL + "\n"})
        self.assert_found("e-mail address", MAIL, self.scan())

    # 1) attributes must not switch the check off; only real binary files are skipped
    def test_attributes_do_not_hide_a_file(self):
        for attribute in ("-diff", "binary"):
            with self.subTest(attribute=attribute):
                before = self.git("rev-parse", "HEAD")
                self.commit("feat: x", {".gitattributes": f"*.dat {attribute}\n",
                                        f"{attribute}.dat": f"{MAIL}\n"})
                self.assert_found("e-mail address", MAIL, self.scan(f"{before}..HEAD"))

    def test_binary_file_is_skipped(self):
        self.commit("feat: x", {"a.bin": f"\0\1\2\n{MAIL}\n"})
        self.assert_clean(self.scan())

    def test_private_key_and_tokens(self):
        secrets = {"private key": KEY, **TOKENS}
        for kind, secret in secrets.items():
            with self.subTest(kind=kind):
                before = self.git("rev-parse", "HEAD")
                self.commit("feat: x", {"a.txt": f"value = {secret}\n"})
                self.assert_found(kind.replace(" fine-grained", ""), secret, self.scan(f"{before}..HEAD"))

    def test_words_that_only_look_like_tokens(self):
        self.commit("feat: x", {"a.txt": "task-list-of-all-the-open-things\nsk-some-very-long-css-class-name\n"})
        self.assert_clean(self.scan())

    def test_allow_marker(self):
        self.commit("feat: x", {"a.txt": f"{MAIL}  # private-data: allow\n"})
        self.assert_clean(self.scan())

    def test_only_added_lines_count(self):
        start = self.commit("feat: x", {"a.txt": f"{MAIL}\n"})
        self.commit("fix: y", {"a.txt": "gone\n"})
        self.assert_clean(self.scan(f"{start}..HEAD"))

    def test_data_removed_again_later_is_still_found(self):
        self.commit("feat: x", {"a.txt": f"{MAIL}\n"})
        self.commit("fix: y", {"a.txt": "gone\n"})
        self.assert_found("e-mail address", MAIL, self.scan())

    def test_line_starting_with_plus_signs(self):
        self.commit("feat: x", {"a.txt": f"++ {MAIL}\n"})
        self.assert_found("e-mail address", MAIL, self.scan())

    def test_first_commit_of_a_repository(self):
        self.git("checkout", "-q", "--orphan", "other")
        self.commit("feat: x", {"a.txt": f"{MAIL}\n"})
        self.assert_found("e-mail address", MAIL, self.scan("other"))


class Merges(Repo):
    def merge(self, resolution=None):
        self.git("checkout", "-q", "-b", "side")
        self.commit("feat: side", {"side.txt": "side\n"})
        self.git("checkout", "-q", "master")
        self.commit("feat: main", {"old.txt": f"{MAIL}\n"})
        main = self.git("rev-parse", "HEAD")
        self.git("checkout", "-q", "side")
        self.git("merge", "-q", "--no-ff", "--no-commit", "master")
        if resolution:
            with open(os.path.join(self.repo, "side.txt"), "w", encoding="utf-8") as f:
                f.write(resolution)
        self.commit("Merge branch 'master' into side")
        return main

    def test_what_a_merge_brings_in_is_not_new(self):
        main = self.merge()
        self.assert_clean(self.scan(f"{main}..HEAD"))

    def test_what_a_merge_adds_itself_is_found(self):
        main = self.merge(resolution=f"side {MAIL}\n")
        self.assert_found("e-mail address", MAIL, self.scan(f"{main}..HEAD"))


class NamesAndMessages(Repo):
    def test_file_name(self):
        self.commit("feat: x", {f"notes {MAIL}.txt": "empty\n"})
        result = self.scan()
        self.assert_found("e-mail address", MAIL, result)
        self.assertIn("file name", result[1])

    def test_commit_message(self):
        self.commit(f"feat: x\n\nReported by {MAIL}", {"a.txt": "a\n"})
        result = self.scan()
        self.assert_found("e-mail address", MAIL, result)
        self.assertIn("message line 3", result[1])

    def test_noreply_address_of_a_bot(self):
        bot = "noreply" + AT + "bot.dev"
        self.commit("feat: x", GIT_AUTHOR_EMAIL=bot, GIT_COMMITTER_EMAIL=bot)
        self.assert_clean(self.scan())

    def test_author_and_committer_address(self):
        for var in ("GIT_AUTHOR_EMAIL", "GIT_COMMITTER_EMAIL"):
            with self.subTest(var=var):
                before = self.git("rev-parse", "HEAD")
                self.commit("feat: x", **{var: MAIL})
                self.assert_found(var.split("_")[1].lower() + " e-mail", MAIL, self.scan(f"{before}..HEAD"))

    def test_annotated_tag(self):
        self.git("tag", "-a", "v1", "-m", f"release by {MAIL}")
        self.assert_found("e-mail address", MAIL, self.scan("v1", "--not", "master"))

    def test_tagger_address(self):
        self.git("tag", "-a", "v1", "-m", "release", GIT_COMMITTER_EMAIL=MAIL)
        self.assert_found("tagger e-mail", MAIL, self.scan("v1", "--not", "master"))


class WordList(Repo):
    WORD = "Zebra" + "quartz"

    def words(self, *lines):
        path = os.path.join(self.dir, "words")
        with open(path, "w", encoding="utf-8") as f:
            f.write("\n".join(lines) + "\n")
        return path

    def test_word_from_the_environment_file_ignores_case_and_is_masked(self):
        self.commit("feat: x", {"a.txt": f"about {self.WORD.upper()} here\n"})
        code, out = self.scan(LARP_PRIVATE_WORDS=self.words("# comment", "", self.WORD))
        self.assertEqual(code, 1, out)
        self.assertIn("private word", out)
        self.assertNotIn(self.WORD.lower(), out.lower())

    def test_word_from_the_default_file(self):
        folder = os.path.join(self.dir, ".config", "larp-launcher")
        os.makedirs(folder)
        with open(os.path.join(folder, "private-words"), "w", encoding="utf-8") as f:
            f.write(self.WORD + "\n")
        self.commit(f"feat: {self.WORD}")
        self.assert_found("private word", self.WORD, self.scan())

    def test_author_committer_and_tagger_names(self):
        words = self.words(self.WORD)
        for var in ("GIT_AUTHOR_NAME", "GIT_COMMITTER_NAME"):
            with self.subTest(var=var):
                before = self.git("rev-parse", "HEAD")
                self.commit("feat: x", **{var: f"Jane {self.WORD}"})
                code, out = self.scan(f"{before}..HEAD", LARP_PRIVATE_WORDS=words)
                self.assert_found("private word", self.WORD, (code, out))
                self.assertIn(var.split("_")[1].lower() + " name", out)
        self.git("tag", "-a", "v1", "-m", "release", GIT_COMMITTER_NAME=self.WORD)
        code, out = self.scan("v1", "--not", "HEAD", LARP_PRIVATE_WORDS=words)
        self.assert_found("private word", self.WORD, (code, out))
        self.assertIn("tagger name", out)

    def test_names_are_not_read_as_addresses(self):
        self.commit("feat: x", GIT_AUTHOR_NAME="bot /ho" + "me/janeroe " + MAIL)
        self.assert_clean(self.scan())

    # 10) without a list the check says so
    def test_notice_without_a_list(self):
        code, out = self.scan()
        self.assertEqual(out.count("no list of private words"), 1, out)
        code, out = self.scan(LARP_PRIVATE_WORDS=self.words(self.WORD))
        self.assertNotIn("no list of private words", out)

    def test_a_named_list_that_cannot_be_read_fails(self):
        code, out = self.scan(LARP_PRIVATE_WORDS=os.path.join(self.dir, "missing"))
        self.assertEqual(code, 2, out)


class FailsClosed(Repo):
    def test_unknown_revision(self):
        code, out = self.scan("0" * 40 + "..HEAD")
        self.assertEqual(code, 2, out)

    def test_a_count_as_its_own_argument(self):
        self.assert_clean(self.scan("-n", "1", "HEAD"))

    def test_no_arguments(self):
        run = subprocess.run([sys.executable, "-I", SCRIPT], cwd=self.repo, env=self.env, capture_output=True)
        self.assertEqual(run.returncode, 2)

    def test_outside_a_repository(self):
        run = subprocess.run([sys.executable, "-I", SCRIPT, "HEAD"], cwd=self.dir,
                             env={**self.env, "GIT_CEILING_DIRECTORIES": os.path.dirname(self.dir)},
                             capture_output=True)
        self.assertEqual(run.returncode, 2)


ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))


@unittest.skipIf(os.name == "nt", "the hooks run in Git Bash there; they are tried on Linux")
class Hooks(Repo):
    """The hooks of this repository, run by git in a temporary repository."""

    def setUp(self):
        super().setUp()
        for part in (".githooks", os.path.join("tools", "ci")):
            shutil.copytree(os.path.join(ROOT, part), os.path.join(self.repo, part),
                            ignore=shutil.ignore_patterns("__pycache__"))
        self.commit("chore: add the hooks")
        self.remote = os.path.join(self.dir, "remote.git")
        self.git("init", "-q", "--bare", self.remote)
        self.git("remote", "add", "origin", self.remote)
        self.git("push", "-q", "origin", "master")
        self.install()

    def install(self, *args, check=True, cwd=None):
        run = subprocess.run(["bash", os.path.join(self.repo, ".githooks", "install.sh"), *args],
                             cwd=cwd or self.repo, env=self.env, capture_output=True, text=True)
        if check:
            self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        return run.returncode, run.stdout + run.stderr

    def branch_without_the_hooks(self):
        self.git("checkout", "-q", "-b", "old", self.base)
        self.assertFalse(os.path.exists(os.path.join(self.repo, ".githooks", "pre-push")))

    def test_checkout_without_the_hooks_is_still_checked(self):
        self.branch_without_the_hooks()
        code, out = self.attempt("commit", "--allow-empty", "-m", "Added things")
        self.assertNotEqual(code, 0, out)
        self.assertIn("installed copy", out)
        self.commit("feat: x", {"a.txt": f"{MAIL}\n"})
        self.assert_found("e-mail address", MAIL, self.attempt("push", "origin", "old"))

    def test_linked_worktree_without_the_hooks_is_checked(self):
        other = os.path.join(self.dir, "other")
        self.git("worktree", "add", "-q", "-b", "old", other, self.base)
        run = subprocess.run(["git", "commit", "--allow-empty", "-m", "Added things"], cwd=other,
                             env=self.env, capture_output=True, text=True)
        self.assertNotEqual(run.returncode, 0, run.stdout + run.stderr)

    def test_a_tree_without_the_checker_fails(self):
        os.remove(os.path.join(self.repo, "tools", "ci", "private_data.py"))
        self.commit("feat: x", {"a.txt": "a\n"})
        code, out = self.attempt("push", "origin", "master")
        self.assertNotEqual(code, 0, out)

    def test_install_again_and_over_the_earlier_setting(self):
        first = self.git("config", "core.hooksPath")
        self.install()
        self.git("config", "core.hooksPath", ".githooks")
        self.install()
        self.assertEqual(self.git("config", "core.hooksPath"), first)

    def test_install_keeps_another_hooks_path(self):
        for scope in ("--local", "--global"):
            with self.subTest(scope=scope):
                self.git("config", "--local", "--unset-all", "core.hooksPath")
                self.git("config", scope, "core.hooksPath", "elsewhere")
                code, out = self.install(check=False)
                self.assertNotEqual(code, 0, out)
                self.assertIn("elsewhere", out)
                self.assertEqual(self.git("config", "core.hooksPath"), "elsewhere")
                self.install("--force")
                self.assertNotEqual(self.git("config", "core.hooksPath"), "elsewhere")

    def attempt(self, *args):
        run = subprocess.run(["git", *args], cwd=self.repo, env=self.env, capture_output=True, text=True)
        return run.returncode, run.stdout + run.stderr

    def test_commit_message(self):
        code, out = self.attempt("commit", "--allow-empty", "-m", "Added things")
        self.assertNotEqual(code, 0, out)
        for message in ("feat: fine", "Merge branch 'x'", 'Revert "feat: fine"', "fixup! feat: fine",
                        "squash! feat: fine"):
            code, out = self.attempt("commit", "--allow-empty", "-m", message)
            self.assertEqual(code, 0, f"{message}: {out}")

    def test_clean_push_of_new_branch_update_tag_and_deletion(self):
        self.git("checkout", "-q", "-b", "topic")
        self.commit("feat: x", {"a.txt": "a\n"})
        for args in (("push", "-q", "origin", "topic"),):
            self.assertEqual(self.attempt(*args)[0], 0)
        self.commit("feat: y", {"a.txt": "b\n"})
        self.assertEqual(self.attempt("push", "-q", "origin", "topic")[0], 0)
        self.git("tag", "-a", "v1", "-m", "release")
        self.assertEqual(self.attempt("push", "-q", "origin", "v1")[0], 0)
        code, out = self.attempt("push", "-q", "origin", ":topic")
        self.assertEqual(code, 0, out)

    def test_private_data_stops_new_branch_update_and_tag(self):
        self.git("checkout", "-q", "-b", "topic")
        self.commit("feat: x", {"a.txt": f"{MAIL}\n"})
        self.assert_found("e-mail address", MAIL, self.attempt("push", "origin", "topic"))
        self.assert_found("e-mail address", MAIL, self.attempt("push", "origin", "topic:master"))
        self.git("tag", "v1")
        self.assert_found("e-mail address", MAIL, self.attempt("push", "origin", "v1"))
        self.assertEqual(self.git("ls-remote", "origin", "refs/heads/topic", "refs/tags/v1"), "")


if __name__ == "__main__":
    unittest.main()
