---
phase: 04-crud-write-paths
plan: 03
subsystem: database
tags: [crud, transactions, csrf, read-only, sqlx, returning]

# Dependency graph
requires:
  - phase: 04-crud-write-paths
    provides: CSRF pair (04-01) and the form model (04-02)
provides:
  - create/update/delete in one transaction each with RETURNING
  - The mutation gate (read_only then CSRF) before any SQL
  - POST grammar on New/Row and the Delete route
affects: [04-04, 04-05, 04-06, 04-07, 04-08]

actuals:
  tokens: 8034
  tasks: 3
  commits: 1

tech-stack:
  added: []
  patterns:
    - "Bind::push_into is the one place a typed value becomes a bound parameter (used by read and write paths)"
    - "Every mutation is pool.begin() -> statement -> commit; an error drops the transaction"

key-files:
  created:
    - crates/sqlx-admin-core/src/query/write.rs
  modified:
    - crates/sqlx-admin-core/src/route.rs
    - crates/sqlx-admin-core/src/config.rs
    - crates/sqlx-admin-core/src/query/bind.rs
    - crates/sqlx-admin-core/src/query/builder.rs
    - crates/sqlx-admin-core/src/query/mod.rs
    - crates/sqlx-admin-core/src/panel.rs
    - crates/sqlx-admin-core/tests/query.rs

key-decisions:
  - "The mutation gate runs read_only first, then CSRF, before any SQL on New/Row/Delete POST."
  - "The CSRF token is accepted from X-CSRF-Token or the _csrf form pair (plain forms cannot set headers)."
  - "NULL is written as the NULL keyword so PostgreSQL infers the column type; every non-null value is a typed bind."

patterns-established:
  - "Write paths share the graph-first identifier rule with reads."

requirements-completed: [CRUD-02]

coverage:
  - id: D1
    description: "Create inserts one record in a transaction and redirects to it"
    requirement: CRUD-02
    verification:
      - kind: integration
        ref: "crates/sqlx-admin-core/tests/query.rs#create_inserts_one_record"
        status: pass
    human_judgment: false
  - id: D2
    description: "Update and delete each commit exactly one change"
    requirement: CRUD-02
    verification:
      - kind: integration
        ref: "crates/sqlx-admin-core/tests/query.rs#update_changes_one_record"
        status: pass
      - kind: integration
        ref: "crates/sqlx-admin-core/tests/query.rs#delete_removes_one_record"
        status: pass
    human_judgment: false
  - id: D3
    description: "CSRF is enforced on every write route"
    verification:
      - kind: integration
        ref: "crates/sqlx-admin-core/tests/query.rs#csrf_is_required_for_every_mutation"
        status: pass
    human_judgment: false
  - id: D4
    description: "read_only rejects every write route with 403 and keeps the data"
    requirement: SEC-02
    verification:
      - kind: integration
        ref: "crates/sqlx-admin-core/tests/query.rs#read_only_rejects_every_mutation"
        status: pass
    human_judgment: false
  - id: D5
    description: "A failed statement rolls back the whole transaction"
    verification:
      - kind: integration
        ref: "crates/sqlx-admin-core/tests/query.rs#a_failed_insert_rolls_back"
        status: pass
    human_judgment: false

duration: 25 min
completed: 2026-12-21
status: complete
---

# Phase 4 Plan 3: Transactional Write Paths Summary

**Create, update and delete over HTTP - one transaction each with RETURNING - behind a mutation gate that enforces read-only and CSRF before any SQL**

## Performance

- **Duration:** 25 min
- **Tasks:** 3
- **Files modified:** 8

## Accomplishments

- `create_record`/`update_record`/`delete_record` assemble graph-owned identifiers and typed binds, run in one transaction and decode the RETURNING row.
- The mutation gate (`read_only` then CSRF from header or `_csrf` pair) guards every write route; `read_only(true)` is a real 403 proven by tests.
- POST grammar on New/Row and the Delete route; constraint failures roll back with a typed database error.

## Task Commit

1. **Tasks 1-3** - `b4dad27` (feat)

**Plan metadata:** this SUMMARY commit (docs).

## Deviations

- None.

## Issues Encountered

- Clippy required merging identical method arms and factoring `Bind::push_into` for reuse across read and write paths.

---
*Phase: 04-crud-write-paths*
*Completed: 2026-12-21*
