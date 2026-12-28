# Instructions

Instructions live in the `instructions/` folder next to this file. Only the index is always loaded:

@instructions/INDEX.md

## Loading on demand

Before a task, or a later step of it, that creates or changes something, or that matches a row's "Use when":

1. Work out which instructions are active: the "Default" column, overridden by the project config below.
2. For each active instruction that matches the task, read its `INSTRUCTIONS.md` and `config.json`, then follow them.
3. Read nothing else. Never read the text of an inactive or unrelated instruction, unless the task is to edit the instructions themselves.

A reference to an inactive instruction, including `project-workflow`, does not apply.

`project-workflow` matches every task that creates or changes something. Pure questions do not need it.

Threads and subagents load for themselves: when you start one, give it the absolute paths of the `INSTRUCTIONS.md` and `config.json` files it needs, plus any project overrides, and tell it to read them. Do not paste their text into the brief.

## Project configuration

These files override the defaults, the later one winning:

1. `.claude/instructions.json` in the project root
2. `.claude/instructions.local.json` in the project root

They hold only what differs:

```json
{
  "instructions": {
    "rust": { "active": true },
    "project-workflow": { "taskStore": "file" }
  }
}
```

- Keys are the names in the index. Option names and values are those in the instruction's `config.json`.
- Nested options merge entry by entry.
- Where a config value differs from the instruction's text, the config value wins.
- If a project file is not valid JSON or names an unknown instruction, option or value, tell me.
- If my message asks for something else, my message wins.
