# Instructions

Instructions for Claude Code that work in every project. Each one has its own folder with `INSTRUCTIONS.md` (header and text) and `config.json` (defaults and allowed options). Examples and other material go in the same folder.

- `INDEX.md`: all instructions with default state, use and labels
- `CLAUDE.template.md`: the `CLAUDE.md` that loads the index
- `<name>/`: one instruction. On by default: `project-workflow`, `git`, `doc`, `task`, `project-manager`, `changelog`. The others are off.

Only the index is in context. An instruction's text is read when it is active and matches the task.

## Install by prompt

Paste the matching prompt into a new Claude Code chat.

For all projects on this machine:

```text
Install or update the instructions from https://github.com/jonathansigg/ai-tools (folder instructions/) for all my projects.
Clone the repository into a temporary folder and copy instructions/ to ~/.claude/instructions/.
If ~/.claude/CLAUDE.md does not exist, create it from instructions/CLAUDE.template.md. If it exists, replace its old instructions section with the template and keep everything else. No instruction text may be imported with @, only the index.
Where an existing file differs, show me the difference and ask before replacing it.
Afterwards check that every @ reference in ~/.claude/CLAUDE.md points to an existing file.
```

For the current project only (also for cloud and teams):

```text
Install or update the instructions from https://github.com/jonathansigg/ai-tools (folder instructions/) in this project.
Clone the repository into a temporary folder and copy instructions/ to .claude/instructions/.
If .claude/CLAUDE.md does not exist, create it from instructions/CLAUDE.template.md. If it exists, replace its old instructions section with the template and keep everything else. No instruction text may be imported with @, only the index.
Where an existing file differs, show me the difference and ask before replacing it.
Afterwards check that every @ reference in .claude/CLAUDE.md points to an existing file. Commit only after my OK.
```

## Install by command

Fresh installs only: existing files are kept, so use the prompt above to update. Run in the root of this repository.

```bash
mkdir -p ~/.claude
cp -rn instructions ~/.claude/
cp -n instructions/CLAUDE.template.md ~/.claude/CLAUDE.md
```

Into a single project, with `AI_TOOLS` set to the path of this repository. Commit `.claude/` afterwards.

```bash
mkdir -p .claude
cp -rn "$AI_TOOLS/instructions" .claude/
cp -n "$AI_TOOLS/instructions/CLAUDE.template.md" .claude/CLAUDE.md
```

## Adjust per project

`.claude/instructions.json` holds only what differs from `config.json`. `.claude/instructions.local.json` applies only to you and is not committed.

```json
{
  "instructions": {
    "rust": { "active": true },
    "project-workflow": { "taskStore": "file" }
  }
}
```

`"active": false` switches an instruction off.
