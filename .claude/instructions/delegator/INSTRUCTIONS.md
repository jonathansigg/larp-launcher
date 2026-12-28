---
name: "delegator"
description: "Splitting and coordinating work that spans several domains, such as code, database, CLI text and docs. Use when one task needs more than one kind of expertise."
argument-hint: "a multi-part task, e.g. 'add search with a database index and CLI output'"
labels: [coordination, delegation, multi-domain, planning]
---

# Coordinating multi-domain work

For splitting and coordinating work that spans several domains. It adds to project-workflow, which governs issues, threads, subagents, models, review and completion.

## Rules

- Split by domain so that each part has its own files and a result that can be checked.
- Fix the interfaces between parts (types, schema, command names, formats) before parts run in parallel.
- Run parts in parallel only if neither depends on the other and their files do not overlap.
- Name the matching instruction in each brief, if active: `rust`, `typescript`, `sqlite`, `bash`, `cli-ux`, `opentui`, `ascii` or `doc`. Give its file path so the subagent reads it.
- Treat subagent reports as claims: read the diff and run the checks on the combined result.
- Ask questions only the user can answer once, together with your proposed default.
- Commits, branches and pull requests follow project-workflow and, if active, the git instruction.

## Steps

1. List the domains the task touches and the files per domain.
2. Order the parts: shared interfaces first, then implementation, then docs.
3. Hand the parts out within the delegation that project-workflow sets for the task.
4. Check the integrated result end to end.

## Report

List each part with its result and evidence, how the parts fit together, and open points.
