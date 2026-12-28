---
name: "doc"
description: "Use for writing or improving documentation: README, guides, references, architecture notes, runbooks and code comments."
argument-hint: "a docs task, e.g. 'improve the README quickstart'"
labels: [documentation, readme, guides, reference]
---

# Documentation

Scope: project documentation and code-level documentation. Use an installed skill for documentation if there is one.

## Rules

- Write in the language of the `language` setting. `auto` (default): follow the existing docs, English if there are none.
- Verify every command, flag, path, output and example against the source. Invent nothing.
- Do not present planned features as existing; keep them in a clearly marked section.
- Do not duplicate content; link to it.
- Follow the structure, tone and comment conventions the project already has.
- Give each document one purpose:
  - **Tutorial:** learning by doing, one safe path with visible results.
  - **How-to:** steps to reach a specific goal, for someone who knows the basics.
  - **Reference:** complete, neutral facts, structured like the thing described.
  - **Explanation:** background, design and reasons.
- A README says what the project is, how to start, and where to read more. A runbook gives trigger, steps, checks and rollback.
- Code comments explain intent, constraints and non-obvious behaviour, not what the code plainly says. Public interfaces get doc comments in the language's standard form.

## Steps

1. Determine type, audience and goal; ask if unclear.
2. Read the existing docs and the relevant source.
3. Outline, then write.
4. Check examples and links.

Commits, branches and pull requests follow project-workflow and, if active, the git instruction.

## Report

What was written or changed, where and why, and anything that could not be verified.
