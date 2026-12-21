---
phase: 05-security-guardrails-audit
plan: 01
subsystem: security
tags: [allowlist, include-tables, exclude-tables, introspection]

requires:
  - phase: 04-crud-write-paths
    provides: The complete CRUD surface
provides:
  - include_tables/exclude_tables config scoping the schema graph
affects: [05-02, 05-06]

actuals:
  tokens: 2500
  tasks: 1
  commits: 1

tech-stack:
  added: []
  patterns:
    - "Table visibility is decided once, in introspection, never per request"

key-files:
  created: []
  modified:
    - crates/sqlx-admin-core/src/config.rs
    - crates/sqlx-admin-core/src/introspect/catalog.rs
    - crates/sqlx-admin-core/tests/introspection.rs

key-decisions:
  - "The include/exclude filter is bound into query A, so excluded relations never enter the graph and their URLs are 404s before SQL."

requirements-completed: [SEC-03]

coverage:
  - id: D1
    description: "Include/exclude lists scope the graph (and every route with it)"
    requirement: SEC-03
    verification:
      - kind: integration
        ref: "crates/sqlx-admin-core/tests/introspection.rs#table_lists_scope_the_graph"
        status: pass
    human_judgment: false

duration: 10 min
completed: 2026-12-21
status: complete
---

# Phase 5 Plan 1: Table Lists Summary

**The schema graph is scoped by include/exclude lists, so hidden tables are absent from navigation and unreachable by URL**

## Performance

- **Duration:** 10 min
- **Tasks:** 1
- **Files modified:** 3

## Accomplishments

- `AdminConfig::include_tables`/`exclude_tables` bind into the relations query; configured excludes extend the internal ones.
- A two-table fixture proves include-only, exclude-only and the combined precedence.

## Task Commit

1. **Task 1** - `cb58b9a` (feat)

**Plan metadata:** this SUMMARY commit (docs).

## Deviations

- None.

## Issues Encountered

- None.

---
*Phase: 05-security-guardrails-audit*
*Completed: 2026-12-21*
