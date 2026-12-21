---
phase: 04-crud-write-paths
plan: 06
subsystem: testing
tags: [primary-key, property-test, composite-key, lcg]

requires:
  - phase: 04-crud-write-paths
    provides: The codec (04-02) and every write route (04-03/04-05)
provides:
  - Generated codec round-trip matrix (256 keys, adversarial alphabet)
  - Composite-key proof on update, delete and lookup
affects: [04-08]

actuals:
  tokens: 1275
  tasks: 2
  commits: 1

tech-stack:
  added: []
  patterns:
    - "Deterministic LCG property testing without a proptest dependency"

key-files:
  created: []
  modified:
    - crates/sqlx-admin-core/src/query/primary_key.rs
    - crates/sqlx-admin-core/tests/query.rs

key-decisions:
  - "No proptest: an LCG over the alphabet that matters proves the same round-trip property with zero new dependencies."

requirements-completed: [CRUD-06]

coverage:
  - id: D1
    description: "The codec round-trips 256 generated keys and keeps their component count"
    requirement: CRUD-06
    verification:
      - kind: unit
        ref: "crates/sqlx-admin-core/src/query/primary_key.rs#the_codec_round_trips_for_every_generated_value"
        status: pass
    human_judgment: false
  - id: D2
    description: "Composite keys update, delete and look up exactly their record"
    requirement: CRUD-06
    verification:
      - kind: integration
        ref: "crates/sqlx-admin-core/tests/query.rs#composite_keys_work_on_every_write_route"
        status: pass
    human_judgment: false

duration: 15 min
completed: 2026-12-21
status: complete
---

# Phase 4 Plan 6: Composite Keys Everywhere Summary

**A generated codec matrix over `%`, `~`, `_`, alphanumerics and a multi-byte char, plus a composite key proven on update, delete and lookup**

## Performance

- **Duration:** 15 min
- **Tasks:** 2
- **Files modified:** 2

## Accomplishments

- 256 LCG-generated keys round-trip through encode/decode with their component count intact.
- A `(org_id, line_no)` record is updated and deleted by its composite URL, and the lookup returns encoded composite ids.

## Task Commit

1. **Tasks 1-2** - `20dc427` (test)

**Plan metadata:** this SUMMARY commit (docs).

## Deviations

- `proptest` is not added: the deterministic generator covers the adversarial alphabet with no new dependency.

## Issues Encountered

- Clippy's numeric-fallback lint required an explicit `usize` range literal.

---
*Phase: 04-crud-write-paths*
*Completed: 2026-12-21*
