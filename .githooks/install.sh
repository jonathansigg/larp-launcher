#!/usr/bin/env bash
# Turns on the hooks of this folder for this clone: bash .githooks/install.sh
set -euo pipefail

cd "$(dirname "$0")/.."
git config core.hooksPath .githooks

cat <<'TEXT'
Hooks are on for this clone:
  commit-msg  checks the message against Conventional Commits
  pre-push    stops a push that contains private data

Optional, recommended: your own list of words that must never be published
(names, PC and user names, e-mail addresses), one per line, in
  ~/.config/larp-launcher/private-words
or in any file named by the variable LARP_PRIVATE_WORDS. Keep it outside the
repository. Lines starting with # are ignored; case does not matter.

Turn the hooks off again: git config --unset core.hooksPath
TEXT
