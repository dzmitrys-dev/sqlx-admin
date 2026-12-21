---
phase: 06-umbrella-macros-demos-release
plan: 02
subsystem: api
tags: [proc-macro, derive, syn, quote]

requires:
  - phase: 06-umbrella-macros-demos-release
    provides: The umbrella macros feature (06-01)
provides:
  - "#[derive(AdminResource)] with TABLE_NAME and COLUMNS"
affects: [06-03]

actuals:
  tokens: 1800
  tasks: 1
  commits: 1

tech-stack:
  added:
    - "proc-macro2, quote, syn (workspace dependencies)"
  patterns:
    - "A derive that only emits inherent constants, so it needs no trait or runtime"

key-files:
  created: []
  modified:
    - Cargo.toml
    - crates/sqlx-admin-macros/Cargo.toml
    - crates/sqlx-admin-macros/src/lib.rs

key-decisions:
  - "The derive is deliberately small: table name + column list, no hidden registration or runtime."
  - "Malformed input stays a compile error through parse_macro_input (no panic in the macro)."

requirements-completed: [MACRO-01]

coverage:
  - id: D1
    description: "AdminResource derives TABLE_NAME (snake_case) and COLUMNS in field order"
    requirement: MACRO-01
    verification:
      - kind: unit
        ref: "cargo test -p sqlx-admin-macros --doc (doctest on the derive)"
        status: pass
    human_judgment: false

duration: 10 min
completed: 2026-12-21
status: complete
---

# Phase 6 Plan 2: AdminResource Derive Summary

**A small proc macro: `#[derive(AdminResource)]` gives a record struct its snake_case table name and ordered column list as constants, behind the umbrella's macros feature**

## Performance

- **Duration:** 10 min
- **Tasks:** 1
- **Files modified:** 3

## Done

- `AdminResource` emits `TABLE_NAME` and `COLUMNS` for named-field structs (empty columns for tuple/unit/enum).
- The snake_case conversion uses no casts or panics.
- A doctest exercises the derive; the macros feature of the umbrella re-exports it.

## Task Commit

1. **Task 1** - `3ee1aee` (feat)

**Plan metadata:** this SUMMARY commit (docs).

## Deviations

- None.

## Issues Encountered

- None.

---
*Phase: 06-umbrella-macros-demos-release*
*Completed: 2026-12-21*
