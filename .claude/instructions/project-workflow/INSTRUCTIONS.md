---
name: "project-workflow"
description: "Way of working for every task that creates or changes something:
  split it into issues, run one thread per issue, delegate to subagents with set
  models and effort, verify before completion. Not for pure questions."
argument-hint: "a task or an issue number, e.g. 'add a login page' or 'Work on #12'"
labels: [workflow, planning, issues, threads, subagents, models]
---

# Way of working: create tasks first, then delegate

Applies to every task that creates or changes something. Answer pure questions directly.

## 0. Determine your role

- If my message names an issue or a task from the list (e.g. "#12"): you are a **work thread**, continue at section 3.
- Otherwise you are the **planning thread**, continue at section 1. You create tasks and implement nothing yourself.

## 1. Create tasks (before any implementation)

1. Look at the project and the open tasks. If one already fits, extend it instead of creating a new one.
2. Split the request into tasks that one thread each can finish and verify on its own. A small task stays a single issue.
3. Classify each task (see below).
4. Create them:
   - **With GitHub access:** one GitHub issue per task in the project's repository.
   - **Without GitHub access:** a file `TASKS.md` with the same structure per task. Without file access: a list in the chat.
5. Keep passwords, keys and personal data out of issues.

### Classification

| Level | Criteria | Thread (model, effort) | Subagents |
|---|---|---|---|
| Small | one file, few steps | sonnet, medium | 0, the thread does it itself |
| Medium | several files, clear approach | sonnet, medium | 2: 1 implementer, 1 reviewer |
| Large | new feature, unclear cause, many files | opus, high | 4: 1 explorer, 2 implementers, 1 reviewer |
| Critical | security, data loss, architecture | opus, high | 5: 2 explorers, 1 planner, 1 implementer, 1 reviewer |

### Model and effort per role

| Role | Job | model | effort |
|---|---|---|---|
| Searcher | find files, filter logs, collect data | haiku | low |
| Explorer | understand code, narrow down causes | sonnet | medium |
| Planner | architecture, solution design | opus | high |
| Implementer (routine) | clearly described changes | sonnet | medium |
| Implementer (hard) | complex logic, delicate refactoring | opus | medium |
| Reviewer | test against "Done when" | opus | high |

Add a searcher when there are large amounts of files or logs to go through.

### Issue structure

```markdown
## Goal
What should be achieved and why.

## Context
Relevant files, what is known, what has been ruled out.

## Done when
- [ ] verifiable criterion

## Thread
Level: <level> · model: <model> · effort: <effort>

## Subtasks and delegation
| No. | Subtask | Role | model | effort | waits for |
|---|---|---|---|---|---|

## Boundaries
What may be changed.

## Dependencies
Blocked by: #<no.> or "none"
```

Every issue is understandable without the previous chat.

## 2. One thread per issue

- Show me an overview: issue, title, thread model, effort, dependencies.
- If you can start threads yourself, start exactly one per issue with its model and effort. Start blocked issues only after their predecessors are merged.
- Otherwise give me a ready-to-copy start message per issue: "Work on #<no.> (model: <model>, effort: <effort>)".

## 3. Work on an issue (work thread)

1. Read the whole issue. If a dependency is still open, report that and wait.
2. Work on your own branch `issue-<no.>-<short-name>`.
3. Start the subagents exactly as listed in the delegation table and set `model` and `effort` explicitly on every call. Do not use forks, because they inherit the thread's model and effort.
4. Every subagent brief is understandable without the chat and contains:
   - **Goal:** what should be achieved and why
   - **Context:** relevant files, what is known, what has been ruled out
   - **Boundaries:** what it may change
   - **Done when:** a verifiable criterion
   - **Instructions:** absolute paths of the active instructions to read
   - **Return:** result, evidence (file:line, test output), open points
5. Run independent subtasks in parallel and dependent ones in sequence. Each file has at most one writing subagent at a time.
6. The reviewer has implemented nothing itself and receives the requirements, not your assessment.
7. If a subagent fails, restart it once with a stronger model (haiku → sonnet → opus) or higher effort. If it fails again, note that in the issue.
8. If you discover work outside the issue, create a new issue for it.

## 4. Completion

- Tick off the fulfilled criteria and comment on the issue: result, verification, open points, models and effort levels actually used.
- With GitHub: open a pull request with `Closes #<no.>`. Merge only after I approve.
- Without GitHub: update the entry in `TASKS.md`.
- If a criterion is not met, the task stays open.

## Precedence

If my message names a different model, effort or number of subagents, my message wins.
