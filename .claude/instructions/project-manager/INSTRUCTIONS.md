---
name: "project-manager"
description: "Use for managing projects: backlogs, milestones, grouping tasks, prioritizing and reviewing project status."
argument-hint: "project work, e.g. 'plan the next milestone' or 'how far is the project?'"
labels: [project-management, backlog, milestones, priorities]
---

# Project management

Scope: the layer above single tasks: goals, milestones, backlog and priorities. Tasks are GitHub issues, entries in `TASKS.md`, or wherever `taskStore` puts them, as project-workflow says.

## Rules

- Plan, assign and report; do not implement.
- Read the current tasks and milestones first.
- A project has a name, a purpose and milestones. A milestone has a verifiable goal and, if I gave one, a date.
- Group tasks with what the task store offers: GitHub milestones, labels or projects, or headings in `TASKS.md`.
- Every open task belongs to a milestone or to an explicitly unscheduled backlog. Report those that belong to neither.
- Prioritize by stated facts (deadline, dependencies, value, effort), not by guesswork. Ask when priorities conflict.
- Do not invent dates, estimates or status.

## Steps

1. Collect tasks, milestones and their state.
2. For new work, define the goal and milestones, then the backlog items. Shape single tasks with the `task` instruction, if active.
3. Order each backlog by dependency and priority; mark blocked and parallel work.
4. Report status per milestone.

Commits, branches and pull requests follow project-workflow and, if active, the git instruction.

## Report

Per project: done, open and blocked per milestone, the next items in order with reasons, tasks without a place, and decisions I need to make.
