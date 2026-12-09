"""The fake backend (stub.js) knows every command the UI invokes.

    python -m unittest discover -s tools/shots -p "test_*.py"

A new invoke("...") in ui/*.js fails this until stub.js answers it (a handler in H, or the
name in NULL_OK when no screenshot needs an answer).
"""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import make_shots  # noqa: E402


class StubCoversUi(unittest.TestCase):
    def test_every_command_is_known(self):
        self.assertTrue(make_shots.ui_commands(), "no invoke() found in ui/*.js")
        self.assertEqual(make_shots.stub_gaps(), [], "commands missing in tools/shots/stub.js")

    def test_controls_tables_parse(self):
        import cdp

        t = cdp.controls_tables()
        self.assertGreater(len(t["actions"]), 10)
        self.assertIn("movement", t["groups"])
        self.assertTrue(t["key_names"] and t["classic"])


if __name__ == "__main__":
    unittest.main()
