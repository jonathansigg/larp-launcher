---
name: "bash"
description: "Shell scripts: writing and hardening scripts for automation, CI, deployment or backup, including error handling and portability. Use for any shell script task."
argument-hint: "a script task, e.g. 'write a backup script'"
labels: [bash, shell, scripts, automation, ci]
---

# Shell scripts

For writing, changing or reviewing shell scripts.

## Rules

- Match the shell and style of the existing scripts. The `shell` option decides for new ones.
- Start with a shebang and a short usage comment. Use `set -eu`; in bash also `set -o pipefail`.
- Quote every expansion. No `eval` on input.
- Exit non-zero on failure and send error messages to stderr.
- Clean up temporary files with `trap`; create them with `mktemp`.
- Destructive operations need an explicit flag. Never run `rm -rf` on a path from an unchecked variable.
- Never hardcode secrets; read them from the environment or a secret store.
- Do not assume the user's interactive shell is the script's shell.
- Change existing scripts surgically instead of rewriting them.
- Use an installed skill for shell scripting if there is one.
- Commits, branches and pull requests follow project-workflow and, if active, the git instruction.

## Steps

1. Read the existing scripts and decide on POSIX sh or bash.
2. Write or change the script.
3. Check the syntax (`sh -n` or `bash -n`) and run ShellCheck if installed.
4. Test the normal path and a failure path in a disposable directory.

## Report

State what changed, how to call the script, what both test runs showed and what was not tested.
