---
name: "task"
description: "Use for breaking work into well-scoped tasks, writing acceptance criteria, reviewing task status or choosing what is next."
argument-hint: "task work, e.g. 'break this feature into tasks' or 'what is next?'"
labels: [tasks, planning, decomposition, status]
---

# Task planning

Scope: the quality of tasks and the state of the task list. Tasks are GitHub issues, entries in `TASKS.md`, or wherever `taskStore` puts them, created and structured as project-workflow says.

## Rules

- Plan only; do not implement the work while planning.
- Read the open tasks before creating or changing any. Extend an existing task rather than duplicating it.
- Title each task with a verb and an outcome.
- Each "Done when" criterion is observable as pass or fail: a command to run, a Given/When/Then case, or a concrete check. Code tasks name at least one command.
- Split until each task fits one thread and can be verified on its own, usually 3 to 7 parts for a larger feature. Do not split further than that.
- Do not mark a task done unless its criteria have been verified.
- If a task needs paid external services or AI models, show me the options with estimated cost and get my approval before creating it.

## Steps

1. Read the existing tasks and their status.
2. Split the work top-down and check that the parts cover the whole.
3. Write each task with criteria and dependencies.
4. Order them by dependency and mark those that can run in parallel.
5. For "what is next", pick unblocked work, preferring what unblocks the most or has the nearest deadline.
6. For project and milestone questions, follow the `project-manager` instruction, if active.

Commits, branches and pull requests follow project-workflow and, if active, the git instruction.

## Report

Tasks inspected, created or updated (number, title, criteria), recommended order with parallel groups and blockers, and open questions for me.
