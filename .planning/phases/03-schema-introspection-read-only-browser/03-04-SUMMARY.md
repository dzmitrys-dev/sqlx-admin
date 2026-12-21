---
phase: 03-schema-introspection-read-only-browser
plan: 04
subsystem: database
tags: [postgresql, pg_catalog, sqlx, introspection, allowlist, rwlock, http-redirect]

# Dependency graph
requires:
  - phase: 03-schema-introspection-read-only-browser
    provides: SchemaGraph domain model (03-03), TestDb harness and compose PostgreSQL (03-02), async handle contract (03-01)
provides:
  - Live pg_catalog introspection of relations, columns, primary keys, foreign keys and enums
  - AdminPanel pool plus shared schema graph state - connect(), schema_snapshot(), refresh_schema()
  - Atomic /schema/refresh answering 303 to ?refreshed=N, keeping the old graph on failure
  - allowed_schemas configuration (default ["public"])
affects: [03-05, 03-06, 03-07, 03-08, 03-09, 03-10, 03-11, 03-12, 03-13, phase-4]

# Actuals (#2632) - pairs with the plan's estimate.
actuals:
  tokens: 10866
  tasks: 3
  commits: 4

# Tech tracking
tech-stack:
  added: []
  patterns:
    - One catalog query per concern, every value bound, manual FromRow row structs
    - Build the whole graph outside the lock, swap it under a short write lock

key-files:
  created:
    - crates/sqlx-admin-core/src/introspect/catalog.rs
    - crates/sqlx-admin-core/src/introspect/refresh.rs
  modified:
    - crates/sqlx-admin-core/src/config.rs
    - crates/sqlx-admin-core/src/introspect/mod.rs
    - crates/sqlx-admin-core/src/panel.rs
    - crates/sqlx-admin-core/tests/contract.rs
    - crates/sqlx-admin-core/tests/introspection.rs
    - crates/sqlx-admin-actix/src/lib.rs
    - crates/sqlx-admin-e2e/src/lib.rs

key-decisions:
  - "The relations query is the allowlist: internal tables and partition children never enter the graph, so hostile names 404 before any SQL."
  - "Refresh builds the complete graph before taking the write lock; a failed rebuild leaves the previous graph active."
  - "The FK catalog query filters the child relation by allowed schemas like the other queries (the research example omitted that filter)."
  - "HEAD responses never carry a body in the Actix adapter (RFC 9110); the e2e oracle compares HEAD without a body."

patterns-established:
  - "Catalog queries: one query per concern, all parameters bound, row structs pub(crate)-private with manual FromRow."
  - "Graph assembly from flat ordered row streams through BTreeMap<TableId, ...> - no array indexing in Rust."

requirements-completed: [SCHEMA-01, SCHEMA-02, SCHEMA-03, SCHEMA-04, SCHEMA-05]

# Coverage metadata (#1602)
coverage:
  - id: D1
    description: "Browsable relations are exactly allowed-schema SELECT-able tables, partitioned parents, views, materialized views and foreign tables, minus internal tables and partition children"
    requirement: SCHEMA-01
    verification:
      - kind: integration
        ref: "crates/sqlx-admin-core/tests/introspection.rs#discovers_only_browsable_relations"
        status: pass
    human_judgment: false
  - id: D2
    description: "Column metadata: readable type, udt_name, nullability, default, PK flag, declared maximum length"
    requirement: SCHEMA-02
    verification:
      - kind: integration
        ref: "crates/sqlx-admin-core/tests/introspection.rs#column_metadata_is_complete"
        status: pass
    human_judgment: false
  - id: D3
    description: "Foreign keys map child columns to parent table/columns (composite included) and the parent resolves a display column"
    requirement: SCHEMA-03
    verification:
      - kind: integration
        ref: "crates/sqlx-admin-core/tests/introspection.rs#foreign_keys_map_to_parents"
        status: pass
    human_judgment: false
  - id: D4
    description: "Enum variants in enumsortorder, only for enums used by browsable columns"
    requirement: SCHEMA-04
    verification:
      - kind: integration
        ref: "crates/sqlx-admin-core/tests/introspection.rs#enum_variants_are_ordered"
        status: pass
    human_judgment: false
  - id: D5
    description: "Atomic /schema/refresh: 303 to {base}/?refreshed=N on success, previous graph kept on failure"
    requirement: SCHEMA-05
    verification:
      - kind: integration
        ref: "crates/sqlx-admin-core/tests/introspection.rs#refresh_swaps_atomically"
        status: pass
    human_judgment: false
  - id: D6
    description: "Unknown table names are typed 404s before any SQL; a graph-owned name reaches the dispatcher"
    verification:
      - kind: unit
        ref: "crates/sqlx-admin-core/src/panel.rs#table_routes_answer_404_when_the_graph_does_not_own_the_name"
        status: pass
      - kind: unit
        ref: "crates/sqlx-admin-core/src/panel.rs#a_graph_owned_table_reaches_the_dispatcher"
        status: pass
    human_judgment: false

duration: 1h 15m
completed: 2026-12-21
status: complete
---

# Phase 3 Plan 4: Schema Introspection and Panel Wiring Summary

**Live pg_catalog introspection filling a shared SchemaGraph, graph-gated dispatch, and an atomic /schema/refresh - proven against real PostgreSQL 17**

## Performance

- **Duration:** 1h 15m
- **Started:** 2026-12-21T08:10:00Z (approximate: resumed from the mid-plan checkpoint)
- **Completed:** 2026-12-21T09:25:00Z
- **Tasks:** 3
- **Files modified:** 9

## Accomplishments

- Query A discovers exactly the browsable relations (allowed schemas, SELECT privilege, no partition children, no internal tables); an unknown or excluded name is a typed 404 before any SQL.
- Queries B-E fill columns (type, udt_name, nullability, default, max length), primary keys in declared order, composite-aligned foreign keys and ordered enum variants.
- `AdminPanel` owns the pool and a shared `Arc<RwLock<SchemaGraph>>`; `/schema/refresh` rebuilds outside the lock and swaps atomically, answering 303 to `{base}/?refreshed=N`, and keeps the old graph when the rebuild fails.
- The Actix adapter now drops the body of HEAD responses, restoring adapter parity after table routes became body-carrying 404s.

## Task Commits

Each task was committed atomically:

1. **Task 1: Tracer - config, panel state, query A, graph dispatch** - `6bad3c1` (feat)
2. **Task 2: Columns, keys and enums from the catalog** - `94fb543` (feat)
3. **Task 3: Atomic /schema/refresh with typed failure** - `8d56420` (feat)

**Plan metadata:** `d23d8cf` (fix: HEAD body parity), plus this SUMMARY commit (docs).

## Files Created/Modified

- `crates/sqlx-admin-core/src/introspect/catalog.rs` - queries A-E, row structs, graph assembly
- `crates/sqlx-admin-core/src/introspect/refresh.rs` - atomic rebuild-and-swap
- `crates/sqlx-admin-core/src/introspect/mod.rs` - exposes the catalog and refresh modules
- `crates/sqlx-admin-core/src/config.rs` - `allowed_schemas` field, builder and accessor
- `crates/sqlx-admin-core/src/panel.rs` - pool and graph state, `connect`, `schema_snapshot`, `refresh_schema`, graph-resolving dispatch and the refresh handler
- `crates/sqlx-admin-core/tests/contract.rs` - route expectations after the dispatch change
- `crates/sqlx-admin-core/tests/introspection.rs` - five DB-backed tests (discovery, columns, FKs, enums, refresh)
- `crates/sqlx-admin-actix/src/lib.rs` - HEAD responses carry no body
- `crates/sqlx-admin-e2e/src/lib.rs` - the oracle observes no body for HEAD

## Decisions Made

- Kept the research SQL shape, including unused-but-selected catalog columns, so each row struct mirrors its query one-to-one.
- Added the allowed-schema/exclusion filter to the FK query (the research example lacked it) so the catalog work stays proportional to the browsable set.
- The no-pool refresh error is `AdminError::Internal` (renders a generic 500), matching the poisoned-lock handling.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] Actix delivered a body on HEAD responses**
- **Found during:** plan-level verification (`cargo test --workspace --all-features` without DATABASE_URL)
- **Issue:** After table routes became 404s with text bodies, `HEAD /users` diverged: Axum/hyper drops the body (RFC 9110), while the Actix adapter forwarded it. The e2e oracle also compared the core body for HEAD.
- **Fix:** The Actix adapter empties the body for HEAD while keeping status and headers; the e2e oracle observes no body for HEAD.
- **Files modified:** `crates/sqlx-admin-actix/src/lib.rs`, `crates/sqlx-admin-e2e/src/lib.rs`
- **Verification:** `cargo test -p sqlx-admin-e2e` - actix, axum and parity all pass.
- **Committed in:** `d23d8cf`

---

**Total deviations:** 1 auto-fixed (1 bug)
**Impact on plan:** No scope creep; the fix restores the parity invariant the phase is built on.

## Issues Encountered

- The pre-commit clippy hook rejected a closure clippy wanted replaced by a method reference; fixed before the task 1 commit.
- `tests/introspection.rs` needs a pool clone from `TestDb`; for the failure path the test opens its own pool, closes it and leaves the harness pool intact, so teardown still drops the schema.

## User Setup Required

None - the compose PostgreSQL service is already part of the repository.

## Next Phase Readiness

- The graph is the single allowlist every later handler resolves through; 03-05 (query parser) and the view plans build on it.
- SCHEMA-03 stays open in REQUIREMENTS.md until 03-08 (also declaring it) finishes.

---
*Phase: 03-schema-introspection-read-only-browser*
*Completed: 2026-12-21*
