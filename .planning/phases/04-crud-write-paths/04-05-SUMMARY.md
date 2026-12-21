---
phase: 04-crud-write-paths
plan: 05
subsystem: api
tags: [fk-lookup, json-endpoint, datalist, alpine, combobox]

requires:
  - phase: 04-crud-write-paths
    provides: Forms (04-02) and writes (04-03)
provides:
  - GET /api/fk-lookup/{table} JSON id/label endpoint
  - Datalist combobox for single-column FK fields
affects: [04-06, 04-08]

actuals:
  tokens: 5347
  tasks: 2
  commits: 1

tech-stack:
  added: []
  patterns:
    - "Native datalist as the keyboard-navigable combobox; no custom key handling"
    - "row_primary_key lives with the PK codec and is shared by write and lookup"

key-files:
  created:
    - crates/sqlx-admin-core/src/query/lookup.rs
  modified:
    - crates/sqlx-admin-core/src/query/mod.rs
    - crates/sqlx-admin-core/src/query/primary_key.rs
    - crates/sqlx-admin-core/src/query/write.rs
    - crates/sqlx-admin-core/src/form.rs
    - crates/sqlx-admin-core/src/ui/templates.rs
    - crates/sqlx-admin-core/templates/form.html
    - crates/sqlx-admin-core/src/panel.rs
    - crates/sqlx-admin-core/assets/js/admin.js
    - crates/sqlx-admin-core/tests/query.rs

key-decisions:
  - "The combobox is a native datalist: the input stays a plain text field without JS and the browser owns keyboard navigation."
  - "Only single-column FKs whose parent columns are the parent PK get the combobox; anything else keeps a plain input."

requirements-completed: [CRUD-05]

coverage:
  - id: D1
    description: "The lookup returns graph-gated JSON id/label pairs and 404s an unknown table"
    requirement: CRUD-05
    verification:
      - kind: integration
        ref: "crates/sqlx-admin-core/tests/query.rs#fk_lookup_returns_id_and_label"
        status: pass
    human_judgment: false
  - id: D2
    description: "FK fields render a datalist wired to the endpoint"
    requirement: CRUD-05
    verification:
      - kind: unit
        ref: "crates/sqlx-admin-core/src/ui/templates.rs#foreign_key_fields_render_a_datalist"
        status: pass
      - kind: other
        ref: "npx eslint crates/sqlx-admin-core/assets/js"
        status: pass
    human_judgment: false

duration: 20 min
completed: 2026-12-21
status: complete
---

# Phase 4 Plan 5: FK Lookup and Combobox Summary

**A graph-gated JSON lookup plus a native-datalist combobox that stays a plain input without JavaScript**

## Performance

- **Duration:** 20 min
- **Tasks:** 2
- **Files modified:** 11

## Accomplishments

- `/api/fk-lookup/{table}?q=` answers `[{id,label}]` - id is the encoded parent PK, label the display column - searching only the display column through the escaped ILIKE path.
- FK fields on single-column FKs render a datalist fed by the `fkLookup` Alpine component; the plain input remains the no-JS fallback.
- `row_primary_key` moved next to the codec and is shared by writes and lookup.

## Task Commit

1. **Tasks 1-2** - `04d47b6` (feat)

**Plan metadata:** this SUMMARY commit (docs).

## Deviations

- Composite FKs and FKs that reference non-PK columns keep plain inputs (documented, carried by CRUD-06 scope note).

## Issues Encountered

- Clippy required a `map_or_else` and a non-moving template field (String instead of Option).

---
*Phase: 04-crud-write-paths*
*Completed: 2026-12-21*
