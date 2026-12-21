---
phase: 04-crud-write-paths
plan: 04
subsystem: ui
tags: [postgresql-errors, constraint-mapping, forms, field-errors]

requires:
  - phase: 04-crud-write-paths
    provides: Transactional writes (04-03) and the form model (04-02)
provides:
  - WriteError with PostgreSQL constraint codes mapped to graph-owned fields
  - Form re-render with submitted values and per-field messages (400)
affects: [04-05, 04-07, 04-08]

actuals:
  tokens: 5194
  tasks: 2
  commits: 1

tech-stack:
  added: []
  patterns:
    - "Write failures stay typed: WriteError::Admin vs WriteError::Constraint"
    - "Constraint names resolve to graph columns - never parsed from raw error text"

key-files:
  created: []
  modified:
    - crates/sqlx-admin-core/src/form.rs
    - crates/sqlx-admin-core/src/query/write.rs
    - crates/sqlx-admin-core/src/ui/templates.rs
    - crates/sqlx-admin-core/src/panel.rs
    - crates/sqlx-admin-core/tests/query.rs

key-decisions:
  - "23502 reads the column from PgDatabaseError; 23503 matches the graph FK by constraint name; 23505 uses the PK for _pkey and otherwise the columns the name contains."
  - "Only fixed client-safe messages render; the sqlx text stays inside AdminError::Database."

requirements-completed: [CRUD-04]

coverage:
  - id: D1
    description: "Unique and not-null violations re-render the form with 400, field messages and the submitted values"
    requirement: CRUD-04
    verification:
      - kind: integration
        ref: "crates/sqlx-admin-core/tests/query.rs#constraint_errors_render_on_the_field"
        status: pass
    human_judgment: false
  - id: D2
    description: "A foreign-key violation names the child column"
    requirement: CRUD-04
    verification:
      - kind: integration
        ref: "crates/sqlx-admin-core/tests/query.rs#foreign_key_violation_names_the_child_column"
        status: pass
    human_judgment: false

duration: 20 min
completed: 2026-12-21
status: complete
---

# Phase 4 Plan 4: Constraint Errors on Fields Summary

**PostgreSQL 23505/23503/23502 become field-level messages inside the same form, with the submitted tri-state values preserved**

## Performance

- **Duration:** 20 min
- **Tasks:** 2
- **Files modified:** 5

## Accomplishments

- `WriteError { Admin, Constraint }`: create/update return the mapped messages and the panel re-renders `form.html` with 400.
- Unique violations map via `_pkey` or the column named in the constraint; FK violations via the graph's constraint names; not-null via the Postgres error column.
- Non-constraint errors keep the opaque `AdminError::Database`; the rollback test now asserts the mapped 400 and the unchanged row.

## Task Commit

1. **Tasks 1-2** - `73df7ca` (feat)

**Plan metadata:** this SUMMARY commit (docs).

## Deviations

- None.

## Issues Encountered

- `PgDatabaseError::column` is inherent, not on the `DatabaseError` trait: resolved through `as_error().downcast_ref`.

---
*Phase: 04-crud-write-paths*
*Completed: 2026-12-21*
