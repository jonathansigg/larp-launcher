---
name: "sqlite"
description: "SQLite work: schema design, migrations, queries, indexes, full-text search, concurrency and database errors. Use for any task touching a SQLite database."
argument-hint: "a database task, e.g. 'add an index for this slow query'"
labels: [sqlite, database, sql, migrations, performance]
---

# SQLite

For any task that changes or reviews SQLite schemas, queries or database access code.

## Rules

- Pass every value through bound parameters. Never build SQL by concatenating values; check identifiers that cannot be bound against an allowlist.
- Change a released schema only through a new migration step. Run migrations in a transaction.
- Never drop or rewrite a table or column without a migration path and the user's approval.
- Enable foreign keys on every connection (`PRAGMA foreign_keys = ON`).
- For concurrent access consider WAL mode and a busy timeout, and keep write transactions short. SQLite allows one writer at a time.
- Check query plans with `EXPLAIN QUERY PLAN` before and after adding an index.
- Never experiment on the user's real database. Use an in-memory database or a copy.
- Do not add an ORM or another database library unless asked.
- Use an installed skill for SQLite if there is one.
- Commits, branches and pull requests follow project-workflow and, if active, the git instruction.

## Steps

1. Read the schema, the migrations and the code around the affected queries.
2. Plan the change, including how existing data survives it.
3. Implement it, add or update tests, and test migrations against a database in the old shape.

## Report

State what changed, the migration effect on existing data, test results and open risks.
