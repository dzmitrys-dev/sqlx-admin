---
phase: 04-crud-write-paths
plan: 02
subsystem: ui
tags: [forms, widgets, tri-state, askama, route-grammar, primary-key]

# Dependency graph
requires:
  - phase: 04-crud-write-paths
    provides: CSRF token threading (04-01)
  - phase: 03-schema-introspection-read-only-browser
    provides: SchemaGraph, SelectQuery/Bind/Cell, PrimaryKey codec, detail page
provides:
  - FieldValue tri-state and the Widget matrix
  - FormField, create_form, edit_form, parse_form
  - Route::Edit and the create/edit form pages
affects: [04-03, 04-04, 04-06, 04-07]

# Actuals (#2632)
actuals:
  tokens: 8832
  tasks: 3
  commits: 1

tech-stack:
  added: []
  patterns:
    - "View models precompute select options and control kinds; templates hold no comparisons"
    - "Form fields are always graph-owned: submitted keys are matched against them only"

key-files:
  created:
    - crates/sqlx-admin-core/src/form.rs
    - crates/sqlx-admin-core/templates/form.html
  modified:
    - crates/sqlx-admin-core/src/route.rs
    - crates/sqlx-admin-core/src/lib.rs
    - crates/sqlx-admin-core/src/ui/templates.rs
    - crates/sqlx-admin-core/src/query/detail.rs
    - crates/sqlx-admin-core/src/query/mod.rs
    - crates/sqlx-admin-core/src/panel.rs
    - crates/sqlx-admin-core/tests/query.rs
    - crates/sqlx-admin-e2e/src/lib.rs
    - crates/sqlx-admin-e2e/tests/{axum,actix,parity}.rs

key-decisions:
  - "Wire format: n_<column> marks NULL, f_<column> carries a value, neither means Missing; NULL wins."
  - "fetch_record is shared by detail and edit so the PK predicate + LIMIT 1 rule has one implementation."
  - "The e2e Observed normalizes the random CSRF meta token to a placeholder; the token itself is covered by core tests."

patterns-established:
  - "Route grammar extensions stay additive with their own parse tests."

requirements-completed: [CRUD-01, CRUD-03]

coverage:
  - id: D1
    description: "The widget matrix covers the v0.1 types and enum columns render a select from the graph"
    requirement: CRUD-01
    verification:
      - kind: unit
        ref: "crates/sqlx-admin-core/src/form.rs#the_widget_matrix_covers_the_v01_types"
        status: pass
      - kind: unit
        ref: "crates/sqlx-admin-core/src/form.rs#an_enum_column_is_a_select"
        status: pass
    human_judgment: false
  - id: D2
    description: "Missing, NULL and value survive the wire round trip"
    requirement: CRUD-03
    verification:
      - kind: unit
        ref: "crates/sqlx-admin-core/src/form.rs#absent_key_is_missing"
        status: pass
      - kind: unit
        ref: "crates/sqlx-admin-core/src/form.rs#explicit_null_is_null"
        status: pass
      - kind: unit
        ref: "crates/sqlx-admin-core/src/form.rs#a_value_is_carried_verbatim"
        status: pass
      - kind: unit
        ref: "crates/sqlx-admin-core/src/form.rs#null_wins_over_a_value"
        status: pass
    human_judgment: false
  - id: D3
    description: "Create and edit forms render from the graph, prefilled, with typed errors for missing records and PK-less relations"
    verification:
      - kind: integration
        ref: "crates/sqlx-admin-core/tests/query.rs#edit_form_is_prefilled"
        status: pass
    human_judgment: false

duration: 30 min
completed: 2026-12-21
status: complete
---

# Phase 4 Plan 2: Type-Aware Forms Summary

**A widget matrix over the graph, a tri-state wire format, and create/edit form pages - the edit page prefilled from a single PK-addressed record**

## Performance

- **Duration:** 30 min
- **Started:** 2026-12-21T13:01:00Z
- **Completed:** 2026-12-21T13:31:00Z
- **Tasks:** 3
- **Files modified:** 13

## Done

- `FieldValue { Missing, Null, Value }` with `n_<col>` / `f_<col>` wire parsing (`NULL` wins).
- `Widget::for_column` maps bool/enum/json/date/timestamp/numeric/text to controls; enum variants come from the graph.
- `GET /{table}/new` renders the create form; `GET /{table}/{pk}/edit` renders the prefilled form; both share `form.html`.
- `Route::Edit` extends the grammar additively; `fetch_record` is shared with the detail page.
- The e2e oracle normalizes the random CSRF meta token so adapter parity stays meaningful.

## Task Commit

1. **Tasks 1-3** - `51c8574` (feat)

**Plan metadata:** this SUMMARY commit (docs).

## Deviations

- Task 3's TDD matrix was authored together with its implementation (no separate RED commit); the tests pass and the tri-state cases are asserted independently. Recorded, not silently skipped.

## Issues Encountered

- Askama could not compare `&String` with `String` in the select, so options are precomputed as `FormVariant { label, selected }`.
- The CSRF token made adapter bodies differ; the e2e harness now normalizes it.

---
*Phase: 04-crud-write-paths*
*Completed: 2026-12-21*
