---
phase: 03-schema-introspection-read-only-browser
plan: 08
subsystem: ui
tags: [detail-view, primary-key, codec, foreign-keys, json, askama, composite-key]

# Dependency graph
requires:
  - phase: 03-schema-introspection-read-only-browser
    provides: SchemaGraph + FKs (03-04), SelectQuery/Bind/Cell (03-06), list page (03-07)
provides:
  - GET /{table}/{pk} detail page with a bound PK predicate and LIMIT 1
  - PrimaryKey codec (Phase 3 stopgap) with href as the only detail-URL builder
  - FK parent display links, missing-parent badges, JSON details blocks
  - List PK cells linking to detail
affects: [03-11, 03-12, phase-4]

# Actuals (#2632)
actuals:
  tokens: 8570
  tasks: 3
  commits: 5

tech-stack:
  added: []
  patterns:
    - Detail URL = codec href, never template concatenation
    - The codec output is percent-encoded once more for the URL so the router's single decode round-trips

key-files:
  created:
    - crates/sqlx-admin-core/src/query/detail.rs
    - crates/sqlx-admin-core/src/query/primary_key.rs
    - crates/sqlx-admin-core/templates/detail.html
  modified:
    - crates/sqlx-admin-core/src/query/mod.rs
    - crates/sqlx-admin-core/src/query/list.rs
    - crates/sqlx-admin-core/src/ui/templates.rs
    - crates/sqlx-admin-core/templates/list.html
    - crates/sqlx-admin-core/src/panel.rs
    - crates/sqlx-admin-core/tests/query.rs

key-decisions:
  - "The PK predicate and LIMIT 1 are unconditional; a PK-less relation is a 400 before any SQL."
  - "The codec escapes % and ~ in-band; href percent-encodes the codec output so the already-decoded path segment round-trips."
  - "FK resolution queries the parent by the referenced columns (not assumed PK) and reads its PK back to build the detail URL."

patterns-established:
  - "A detail read always carries the full PK predicate; arity is checked against the graph before SQL."
  - "Askama templates receive Option-valued fields instead of boolean flags."

requirements-completed: [QUERY-05, SCHEMA-03, UI-01]

coverage:
  - id: D1
    description: "One record opens by PK into an escaped definition list; missing and malformed keys are typed errors"
    requirement: QUERY-05
    verification:
      - kind: integration
        ref: "crates/sqlx-admin-core/tests/query.rs#detail_renders_one_record"
        status: pass
    human_judgment: false
  - id: D2
    description: "Composite keys round-trip and bind one value per PK column in ordinal order"
    requirement: QUERY-05
    verification:
      - kind: integration
        ref: "crates/sqlx-admin-core/tests/query.rs#detail_by_composite_key"
        status: pass
    human_judgment: false
  - id: D3
    description: "The codec escapes and decodes in a single pass; href is the only detail-URL builder"
    verification:
      - kind: unit
        ref: "crates/sqlx-admin-core/src/query/primary_key.rs#separator_and_percent_round_trip"
        status: pass
      - kind: unit
        ref: "crates/sqlx-admin-core/src/query/primary_key.rs#decode_is_single_pass"
        status: pass
      - kind: unit
        ref: "crates/sqlx-admin-core/src/query/primary_key.rs#href_reencodes_the_separator_for_the_url_layer"
        status: pass
    human_judgment: false
  - id: D4
    description: "The list's PK cell links to detail through the codec"
    requirement: UI-01
    verification:
      - kind: integration
        ref: "crates/sqlx-admin-core/tests/query.rs#list_pk_cell_links_to_detail"
        status: pass
    human_judgment: false
  - id: D5
    description: "FK values link to the parent record; a dangling parent shows the badge and no link"
    requirement: SCHEMA-03
    verification:
      - kind: integration
        ref: "crates/sqlx-admin-core/tests/query.rs#detail_resolves_foreign_keys"
        status: pass
    human_judgment: false
  - id: D6
    description: "JSON renders a details/pre block with escaped pretty output"
    verification:
      - kind: integration
        ref: "crates/sqlx-admin-core/tests/query.rs#detail_renders_json_as_a_details_block"
        status: pass
    human_judgment: false
  - id: D7
    description: "A PK-less relation is a typed 400 on detail while its list page works"
    verification:
      - kind: integration
        ref: "crates/sqlx-admin-core/tests/query.rs#detail_rejects_a_relation_without_a_primary_key"
        status: pass
    human_judgment: false

duration: 30 min
completed: 2026-12-21
status: complete
---

# Phase 3 Plan 8: Detail Page, PK Codec and Foreign Keys Summary

**A record view addressed by a URL-safe composite primary key - one bound row per URL, parent links resolved from foreign keys, JSON inspectable and dangling parents marked**

## Performance

- **Duration:** 30 min
- **Started:** 2026-12-21T10:35:00Z
- **Completed:** 2026-12-21T11:05:00Z
- **Tasks:** 3
- **Files modified:** 9

## TDD Evidence (task 2)

### RED
- **Command:** `cargo test -p sqlx-admin-core query::primary_key::tests`
- **Output:** `test result: FAILED. 4 passed; 3 failed` - the escaping/round-trip and href-re-encoding assertions, not a compile error.
- **Commit:** `b8fd5e9` `test(03-08): add the primary key codec matrix`

### GREEN
- **Command:** same
- **Output:** `test result: ok. 7 passed; 0 failed`.
- **Commit:** `36b0613` `feat(03-08): escape the primary key codec in-band`

### REFACTOR
None needed.

## Accomplishments

- `GET /{table}/{pk}` fetches exactly one record: the PK predicate binds one value per key column in ordinal order and `LIMIT 1` is unconditional.
- The `PrimaryKey` codec escapes `%`/`~` in-band, decodes in one pass, and owns the only detail-URL construction (`href`), percent-encoding the codec output for the URL layer.
- FK cells show the parent's display column linked to the parent record; a missing parent keeps the raw key with a `missing` badge. JSON values open as escaped pretty-printed `details`. A PK-less relation is a typed 400 while its list still renders.

## Task Commits

1. **Task 1: one record by primary key** - `172c170` (feat)
2. **Task 2 RED: codec matrix** - `b8fd5e9` (test)
3. **Task 2 GREEN: codec escaping** - `36b0613` (feat)
4. **Task 2 wiring + list links** - `4e689a3` (feat)
5. **Task 3: FK resolution, JSON, no-PK** - `6481fd2` (feat)

**Plan metadata:** this SUMMARY commit (docs).

## Files Created/Modified

- `src/query/detail.rs` - detail orchestration, FK resolution, no-PK rejection
- `src/query/primary_key.rs` - the codec and its matrix
- `templates/detail.html` - definition list, NULL, JSON, missing badge
- `src/ui/templates.rs` - `DetailPage`, `DetailField`, `CellLink`
- `src/query/list.rs` - PK-cell links per row
- `src/panel.rs` - `Route::Row` dispatch
- `tests/query.rs` - 6 new DB-backed tests

## Decisions Made

- FK parent lookup uses the referenced parent columns in the WHERE and reads the parent PK back for the link, so a FK to a unique non-PK column still links correctly.
- The detail heading shows the codec's canonical encoding, not the raw path segment.

## Deviations from Plan

- The `PrimaryKey` switch landed together with the tracer's plain split (the plan split them across tasks); the codec replaced the split in the same wave.
- The parent query selects through the normal SELECT list and decodes it, rather than a hand-written projection.

## Issues Encountered

- Clippy denied `&mut Vec` (ptr_arg), bool-field clusters (struct_excessive_bools) and a non-Copy argument; fixed by slices, Option-valued fields and a Copy request struct.

## Next Phase Readiness

- UI-01 stays open until 03-11/03-12 finish. The detail view is ready for the error-page and asset plans.

---
*Phase: 03-schema-introspection-read-only-browser*
*Completed: 2026-12-21*
