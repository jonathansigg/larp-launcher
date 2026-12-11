"""The web demo builds, and its page loads the fake backend before the UI.

    python -m unittest discover -s tools/demo -p "test_*.py"
"""

import os
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import make_demo  # noqa: E402


class Demo(unittest.TestCase):
    def test_builds(self):
        with tempfile.TemporaryDirectory() as d:
            out = os.path.join(d, "demo")
            make_demo.build(out)
            make_demo.build(out)  # again over its own
            with open(os.path.join(out, "index.html"), encoding="utf-8") as f:
                html = f.read()
            at = [html.index(f"demo/{s}") for s in make_demo.SCRIPTS]
            self.assertEqual(at, sorted(at))
            self.assertLess(at[-1], html.index('src="app.js"'))
            for s in make_demo.SCRIPTS + ["demo.css"]:
                self.assertTrue(os.path.isfile(os.path.join(out, "demo", s)), s)

    def test_leaves_a_foreign_folder_alone(self):
        with tempfile.TemporaryDirectory() as d:
            with self.assertRaises(SystemExit):
                make_demo.build(d)


if __name__ == "__main__":
    unittest.main()
