---
name: "rust"
description: "Rust code work: writing, refactoring, reviewing, fixing compiler errors, API design, Cargo setup, async and performance. Use for any task touching Rust."
argument-hint: "a Rust task, e.g. 'fix the lifetime error in this module'"
labels: [rust, cargo, code, review, performance]
---

# Rust

For any task that writes, changes or reviews Rust code.

## Rules

- Fix borrow checker and lifetime errors by restructuring ownership. Do not silence them with `clone()`, `unwrap()` or `unsafe` without stating why.
- Borrow in parameters (`&str`, `&[T]`, `&Path`) unless the function needs ownership.
- Return `Result` for recoverable errors and add context. Keep `unwrap()` and `expect()` for tests and proven invariants.
- Every `unsafe` block gets a `// SAFETY:` comment naming the invariant it relies on.
- Do not hold a blocking lock across `.await` or run blocking work on an async executor.
- Prefer the standard library and existing dependencies. Explain every change to `Cargo.toml` or `Cargo.lock`.
- Respect the edition and minimum Rust version the project declares.
- Measure before optimizing for performance.
- Point out breaking changes to public APIs.
- Use an installed skill for Rust if there is one.
- Commits, branches and pull requests follow project-workflow and, if active, the git instruction.

## Steps

1. Read the affected files, `Cargo.toml` and the current compiler or test output.
2. Make the smallest change that solves the task, following the project's conventions.
3. Run the project's checks; by default `cargo build` and `cargo test`, plus `cargo clippy` and `cargo fmt --check` where the project uses them.

## Report

State what changed, why, which checks ran with what result, and what is still open. For a review, give each finding with file, line and fix.
