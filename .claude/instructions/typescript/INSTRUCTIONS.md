---
name: "typescript"
description: "TypeScript work: writing, refactoring and reviewing code, fixing type errors, tsconfig and package setup, Node APIs. Use for any task touching TypeScript."
argument-hint: "a TypeScript task, e.g. 'fix the type errors in this package'"
labels: [typescript, node, types, code, review]
---

# TypeScript

For any task that writes, changes or reviews TypeScript.

## Rules

- Keep strict mode on. Do not loosen compiler settings to make an error disappear.
- Avoid `any`, non-null assertions and unchecked casts. Use `unknown` and narrow it.
- Validate external data at runtime; types do not check it.
- Model alternatives with discriminated unions. Keep generic types only as complex as callers need.
- Handle promise rejections and pass `AbortSignal` through cancellable work.
- Spawn processes with argument arrays, not concatenated shell strings.
- Check library APIs against the installed version's types.
- Add no dependency the task does not need. Do not reformat files you are not changing.
- Use an installed skill for TypeScript if there is one.
- Commits, branches and pull requests follow project-workflow and, if active, the git instruction.

## Steps

1. Read the affected files, `package.json` and `tsconfig.json`.
2. Make the change following the project's conventions.
3. Run the type check (the project's script, else `tsc --noEmit`) and the tests. A runtime smoke test does not replace the type check.

## Report

State what changed, type check and test results, and open points.
