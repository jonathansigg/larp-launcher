---
name: "cli-ux"
description: "Command-line user experience: command and flag names, help text, prompts, output, error messages, exit codes and machine-readable output. Use when changing a CLI's surface."
argument-hint: "a CLI task, e.g. 'improve the error messages of this command'"
labels: [cli, ux, output, errors, help]
---

# CLI user experience

For any change to what users of a command-line tool type or see.

## Rules

- Follow the tool's existing naming, symbols and colors. Do not mix conventions.
- Every command makes clear what it does, what it needs, what happened and what to do next.
- Error messages say what failed, why, and how to fix it.
- Results go to stdout, diagnostics and progress to stderr. Exit zero only on success.
- Every prompt has a flag equivalent. Without a terminal, never wait for input: use a safe default or fail with a clear message.
- Never guess consequential input. Destructive actions need confirmation or an explicit flag.
- Color never carries meaning alone. Turn it off for non-terminals and when `NO_COLOR` is set.
- Keep machine-readable output stable. Add a new output format only when asked.
- Do not break existing commands or flags silently; call out breaking changes.
- Use an installed skill for CLI design if there is one.
- Commits, branches and pull requests follow project-workflow and, if active, the git instruction.

## Steps

1. Read the command definitions and the output code.
2. Design names, options, prompts, output and errors before implementing.
3. Implement, run the project's checks, then run the changed command interactively, piped and with bad input.

## Report

Show what the user now sees, what was verified, breaking changes and remaining inconsistencies.
