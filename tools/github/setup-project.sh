#!/usr/bin/env bash
# Creates the GitHub project "larp Launcher tasks", links it to the repository and adds all open
# issues. For the maintainer, on their own PC; safe to run again.
#
#   gh auth refresh -s project      (once: lets gh change projects)
#   bash tools/github/setup-project.sh
#
# The new project's field "Status" already has Todo, In Progress and Done.
set -euo pipefail

owner="jonathansigg"
repo="$owner/larp-launcher"
title="larp Launcher tasks"

# closed projects count too, so that a second one of the same name is never created
number="$(gh project list --owner "$owner" --closed --limit 100 --format json \
  --jq "[.projects[] | select(.title == \"$title\") | .number][0] // empty")"

if [ -n "$number" ]; then
  echo "Project \"$title\" exists already (number $number)."
else
  number="$(gh project create --owner "$owner" --title "$title" --format json --jq .number)"
  echo "Project \"$title\" created (number $number)."
fi

gh project link "$number" --owner "$owner" --repo "$repo"

# an issue that is in the project already stays there once
issues="$(gh issue list --repo "$repo" --state open --limit 1000 --json url --jq '.[].url')"
for url in $issues; do
  gh project item-add "$number" --owner "$owner" --url "$url" >/dev/null
  echo "Added: $url"
done
