---
phase: 03-schema-introspection-read-only-browser
plan: 12
subsystem: testing
tags: [e2e, parity, axum, actix-web, postgresql, sqlx]

# Dependency graph
requires:
  - phase: 03-schema-introspection-read-only-browser
    provides: Complete read-only browser (03-07/03-08) and assets/Alpine (03-09/03-10)
  - phase: 02-dual-framework-walking-skeleton
    provides: The stateless parity table and the Observed normalization
provides:
  - DB-backed e2e fixture harness (enum, FK, composite PK, hostile-named table)
  - db_cases() table and core_response_db oracle
  - Triple equality Axum == Actix == core over real rows for every mount prefix
affects: [03-13, phase-4]

# Actuals (#2632)
actuals:
  tokens: 4848
  tasks: 2
  commits: 1

tech-stack:
  added: []
  patterns:
    - The adapter and the oracle share one pool (and one connected panel per prefix)
    - DB-backed runners duplicate per test file (adapters are dev-dependencies of test targets)

key-files:
  modified:
    - crates/sqlx-admin-e2e/Cargo.toml
    - crates/sqlx-admin-e2e/src/lib.rs
    - crates/sqlx-admin-e2e/tests/axum.rs
    - crates/sqlx-admin-e2e/tests/actix.rs
    - crates/sqlx-admin-e2e/tests/parity.rs
  created:
    - crates/sqlx-admin-e2e/tests/support/mod.rs

key-decisions:
  - "sqlx is a normal dependency of the e2e lib because core_response_db takes a PgPool; the adapters stay dev-dependencies."
  - "Each prefix connects one panel and clones it for both adapters - a dropped pool or graph would surface as a 500 against a 200 oracle."
  - "The fixture includes an enum column, an FK, a composite PK and a hostile-named table, so the DB table exercises every read path."

patterns-established:
  - "DB-backed parity: same pool, same config, no per-adapter filtering."

requirements-completed: [QUERY-07, UI-01, UI-02]

coverage:
  - id: D1
    description: "A DB-backed request through the Axum adapter equals the core dispatcher for the same panel and pool"
    requirement: UI-01
    verification:
      - kind: e2e
        ref: "crates/sqlx-admin-e2e/tests/axum.rs#axum_matches_core_for_every_db_case_and_prefix"
        status: pass
    human_judgment: false
  - id: D2
    description: "The same DB-backed table through the Actix adapter matches core"
    requirement: UI-02
    verification:
      - kind: e2e
        ref: "crates/sqlx-admin-e2e/tests/actix.rs#actix_matches_core_for_every_db_case_and_prefix"
        status: pass
    human_judgment: false
  - id: D3
    description: "Axum == Actix == core for every DB-backed case and mount prefix"
    requirement: QUERY-07
    verification:
      - kind: e2e
        ref: "crates/sqlx-admin-e2e/tests/parity.rs#parity_on_every_db_case_and_prefix"
        status: pass
    human_judgment: false
  - id: D4
    description: "Without DATABASE_URL the DB cases skip and the 19-case no-DB table stays green"
    verification:
      - kind: e2e
        ref: "cargo test -p sqlx-admin-e2e (no DATABASE_URL)"
        status: pass
    human_judgment: false

duration: 10 min
completed: 2026-12-21
status: complete
---

# Phase 3 Plan 12: DB-Backed Adapter Parity Summary

**The Phase 2 parity table extended to real PostgreSQL rows: Axum, Actix-web and core agree byte for byte under every mount prefix, proving neither adapter drops the pool or schema graph**

## Performance

- **Duration:** 10 min
- **Started:** 2026-12-21T12:28:00Z
- **Completed:** 2026-12-21T12:36:00Z
- **Tasks:** 2
- **Files modified:** 7

## Accomplishments

- An e2e `TestDb` fixture (enum, FK, composite PK, hostile-named table) exists in the e2e crate with clean skip and teardown.
- `db_cases()` covers list with query state, search+filter, detail by simple and composite key, an asset and a refresh; `core_response_db` is the pool-backed oracle.
- Both adapters and the triple-parity test run the DB table under all four mount prefixes; without `DATABASE_URL` everything skips and the no-DB table stays green.

## Task Commits

1. **Tasks 1-2: DB harness, oracle, runners and triple parity** - `9ff695e` (feat)

**Plan metadata:** this SUMMARY commit (docs).

## Files Created/Modified

- `tests/support/mod.rs` - e2e DB harness with the fixture
- `src/lib.rs` - `db_cases`, `core_response_db`, shared `response_for`
- `tests/{axum,actix,parity}.rs` - DB-backed runners and triple equality
- `Cargo.toml`, `Cargo.lock` - sqlx dependency for the e2e lib

## Decisions Made

- `sqlx` moved into the e2e lib's dependencies (the oracle signature takes a `PgPool`); adapters remain dev-dependencies.
- Parity runners take the connected panel by reference and clone it per adapter, so both frameworks mount the same state.

## Deviations from Plan

- None.

## Issues Encountered

- The first manifest layout put the sqlx-admin-core version comment above the wrong entry after taplo's sort; reordered so the comment stays with its dependency.

## Next Phase Readiness

- QUERY-07, UI-01 and UI-02 are marked complete: every declaring plan has a summary.
- 03-13 remains for the documentation sync and phase verification.

---
*Phase: 03-schema-introspection-read-only-browser*
*Completed: 2026-12-21*
