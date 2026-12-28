# Instructions index

One row per instruction. Paths are `<name>/INSTRUCTIONS.md` and `<name>/config.json` in this folder. "Default" mirrors `active` in the instruction's `config.json`; a project can override it.

| Name | Default | Use when | Labels |
|---|---|---|---|
| project-workflow | on | any task that creates or changes something: issues, threads, subagents, completion | workflow, planning, issues, threads, subagents |
| git | on | git work: status, diffs, history, branches, commits, syncing, worktrees | git, commits, branches |
| doc | on | writing or improving documentation, README, guides, reference, runbooks, code comments | documentation, readme, guides |
| task | on | breaking work into tasks, acceptance criteria, task status, what is next | tasks, planning, status |
| project-manager | on | backlogs, milestones, grouping and prioritizing, project status | project-management, backlog, milestones |
| changelog | on | changelog, release notes, next version number | changelog, release-notes, semver |
| rust | off | Rust code, APIs, Cargo, async, performance | rust, cargo |
| sqlite | off | SQLite schemas, migrations, queries, indexes, database errors | sqlite, database, sql |
| ascii | off | terminal banners, loaders, progress displays, ASCII art and animations | ascii, terminal, animation |
| bash | off | shell scripts for automation, CI, deployment, backup | bash, shell, ci |
| create-agent | off | creating a new instruction | instructions, authoring |
| cli-ux | off | CLI commands, flags, help, prompts, output, errors, exit codes | cli, ux |
| delegator | off | splitting and coordinating work across several domains | coordination, delegation |
| opentui | off | terminal UIs with OpenTUI: layout, widgets, keymaps, themes | opentui, tui |
| typescript | off | TypeScript code, type errors, tsconfig, packages, Node APIs | typescript, node |

## Adding an instruction

1. Create `<name>/INSTRUCTIONS.md`, starting with a header: `name`, `description`, `argument-hint`, `labels`.
2. Create `<name>/config.json` with `defaults` and `options`. It always has `active`.
3. Put examples and other material in the same folder.
4. Add a row to the table above, with the same default as `config.json`.
