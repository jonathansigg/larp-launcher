#!/usr/bin/env bash
# Turns on the hooks for this clone and its worktrees: bash .githooks/install.sh [--force]
#
# core.hooksPath points at small wrappers in git's own folder, not at this one: a checkout of a branch
# without .githooks would otherwise run no hook at all and say nothing. The wrappers run the hooks of
# the checkout, or the copy made here when it has none. Run this again to renew the copy.
set -euo pipefail

cd "$(dirname "$0")/.."
target="$(git rev-parse --path-format=absolute --git-common-dir)/larp-hooks"

# --type=path so that the two sides are written the same way (git may have rewritten the path)
current="$(git config --type=path --get core.hooksPath || true)"
if [ -n "$current" ] && [ "$current" != ".githooks" ] && [ "${current%/larp-hooks}" = "$current" ] &&
  [ "${1:-}" != "--force" ]; then
  echo "core.hooksPath is already set to \"$current\"; nothing changed." >&2
  echo "Call the hooks of .githooks from there, or replace it: bash .githooks/install.sh --force" >&2
  exit 1
fi

rm -rf "$target"
mkdir -p "$target/copy/.githooks" "$target/copy/tools/ci"
cp .githooks/commit-msg .githooks/pre-push "$target/copy/.githooks/"
cp tools/ci/private_data.py tools/ci/conventional.py "$target/copy/tools/ci/"
for hook in commit-msg pre-push; do
  cat > "$target/$hook" <<WRAPPER
#!/usr/bin/env bash
# Written by .githooks/install.sh.
here="\$(cd "\$(dirname "\$0")" && pwd)"
top="\$(git rev-parse --show-toplevel 2>/dev/null)"
if [ -f "\$top/.githooks/$hook" ]; then exec bash "\$top/.githooks/$hook" "\$@"; fi
echo "larp hooks: this checkout has no .githooks/$hook; running the installed copy." >&2
exec bash "\$here/copy/.githooks/$hook" "\$@"
WRAPPER
  chmod +x "$target/$hook"
done
git config core.hooksPath "$target"

# git stops reading .git/hooks while core.hooksPath is set
for old in "$target"/../hooks/*; do
  case "$old" in *.sample | */\*) ;; *) echo "Note: $(basename "$old") in .git/hooks is not run while these hooks are on." ;; esac
done

cat <<'TEXT'
Hooks are on for this clone and its worktrees:
  commit-msg  checks the message against Conventional Commits
  pre-push    stops a push that contains private data

Recommended: your own list of words that must never be published (names, PC
and user names, e-mail addresses), one per line, in
  ~/.config/larp-launcher/private-words
or in any file named by the variable LARP_PRIVATE_WORDS. Keep it outside the
repository. Lines starting with # are ignored; case does not matter.

Turn the hooks off again: git config --unset core.hooksPath
TEXT
