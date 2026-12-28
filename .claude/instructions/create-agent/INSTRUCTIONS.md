---
name: "create-agent"
description: "Create a new instruction: folder, header, config.json and index row. Use when the user wants to add an instruction, expert role or reusable way of working."
argument-hint: "the domain of the new instruction, e.g. 'JSON schema work'"
labels: [instructions, authoring, setup]
---

# Create a new instruction

For adding a new instruction next to the existing ones.

## Rules

- Ask for the name, the domain, when it applies and whether it is active by default, unless the request already says so.
- Names are lowercase with hyphens and match the folder. Never overwrite an existing instruction; if one overlaps, propose extending it.
- The header holds only `name`, `description`, `argument-hint` and `labels`. The description says what it covers and when to use it, with concrete trigger words.
- `config.json` holds `defaults` and `options`. `active` is always present; add further options only for real per-project choices.
- Write it in English, short, addressed to the thread. Keep it generic unless it is meant for one project.
- Include no secrets, personal data or private project details.
- Keep it self-contained. Do not copy third-party text; at most mention an installed skill. Install nothing without the user's confirmation.
- Do not restate project-workflow. Refer to other instructions as "the `<name>` instruction, if active" and never require an inactive one.
- Commits, branches and pull requests follow project-workflow and, if active, the git instruction.

## Steps

1. Read `INDEX.md` and one existing instruction as the format example.
2. Clarify the open points with the user.
3. Create `<name>/INSTRUCTIONS.md` with the sections scope line, Rules, Steps and Report.
4. Create `<name>/config.json`, copying the wording of the `active` option from an existing one.
5. Add a short row to the table in `INDEX.md` with the same name and default.
6. Check that the header parses, the name matches the folder and the JSON is valid.

## Report

List the files created, the index row, the default for `active` and how to activate it in a project.
