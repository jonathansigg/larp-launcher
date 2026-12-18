import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from conventional import problems  # noqa: E402


class ConventionalTitles(unittest.TestCase):
    def test_good_titles(self):
        for t in [
            "feat: choose the screen the game opens on",
            "fix(mods): keep data files on update",
            "ci!: rename the CI jobs",
            "docs(status): PortWatch waits for review [skip ci]",
            "chore(deps): bump tauri to 2.9",
        ]:
            self.assertEqual(problems(t), [], t)

    def test_bad_titles(self):
        for t in [
            "",
            "Status: PortWatch listing prepared",
            "larp Launcher 0.5.6: larp from git.larpcity.xyz",
            "feat:missing space",
            "feature: unknown type",
            "fix(Mods): upper-case scope",
            "fix: ends with a full stop.",
            "fix: " + "x" * 120,
        ]:
            self.assertNotEqual(problems(t), [], t)

    def test_only_the_first_line_counts(self):
        self.assertEqual(problems("fix: short\n\nLonger body. With full stops."), [])


if __name__ == "__main__":
    unittest.main()
