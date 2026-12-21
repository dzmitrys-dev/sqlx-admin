---
phase: 03-schema-introspection-read-only-browser
plan: 06
subsystem: database
tags: [sql-builder, sqlx, querybuilder, binds, ilike, escaping, row-decoding, injection-proof]

# Dependency graph
requires:
  - phase: 03-schema-introspection-read-only-browser
    provides: SchemaGraph allowlist (03-03/03-04) and bounded ListParams (03-05)
provides:
  - SelectQuery - staged SELECT over one graph-owned relation (select list, FROM, WHERE, ORDER BY, LIMIT/OFFSET)
  - Bind/parse_value - typed value binding per catalog column type
  - Cell/decode_row - typed row decoding with the ::text fallback
  - AdminConfig::search_columns (D-08)
affects: [03-07, 03-08, 03-11, 03-12, phase-4]

# Actuals (#2632)
actuals:
  tokens: 10358
  tasks: 3
  commits: 1

tech-stack:
  added: []
  patterns:
    - QueryBuilder pushes only graph-owned quoted identifiers; every value is push_bind
    - Columns outside the decode matrix are selected as "col"::text AS "col"
    - A recorded Vec<Bind> mirrors every pushed bind for placeholder-count assertions

key-files:
  created:
    - crates/sqlx-admin-core/src/query/builder.rs
    - crates/sqlx-admin-core/src/query/bind.rs
    - crates/sqlx-admin-core/src/query/decode.rs
    - crates/sqlx-admin-core/tests/query.rs
  modified:
    - crates/sqlx-admin-core/src/config.rs
    - crates/sqlx-admin-core/src/query/mod.rs
    - crates/sqlx-admin-core/Cargo.toml

key-decisions:
  - "The builder keeps a Vec<Bind> parallel to push_bind calls so tests can prove placeholder count equals bind count."
  - "Search always casts the column to ::text before ILIKE, so a configured non-text column cannot produce a database type error."
  - "time's formatting/macros/parsing features are declared in core now that date and timestamp binds parse user input."

patterns-established:
  - "SQL text assembly: only QueryBuilder push of graph-owned quoted names, push_bind for values, never format! for identifiers."
  - "LIKE escaping: backslash, percent and underscore escaped in one char pass, with an explicit ESCAPE clause in SQL."

requirements-completed: [QUERY-03, QUERY-04, QUERY-07]

coverage:
  - id: D1
    description: "One real SELECT executes against PostgreSQL and decodes typed cells including NULL"
    verification:
      - kind: integration
        ref: "crates/sqlx-admin-core/tests/query.rs#selects_and_decodes_one_page"
        status: pass
    human_judgment: false
  - id: D2
    description: "SQL carries graph-owned quoted identifiers, never submitted values; every placeholder has one bind"
    verification:
      - kind: integration
        ref: "crates/sqlx-admin-core/tests/query.rs#sql_uses_graph_identifiers_and_never_values"
        status: pass
    human_judgment: false
  - id: D3
    description: "Both D-08 search sources execute (configured columns and the string-typed fallback)"
    requirement: QUERY-03
    verification:
      - kind: integration
        ref: "crates/sqlx-admin-core/tests/query.rs#both_search_sources_are_reachable"
        status: pass
    human_judgment: false
  - id: D4
    description: "LIKE wildcards in the search term match literally"
    requirement: QUERY-03
    verification:
      - kind: integration
        ref: "crates/sqlx-admin-core/tests/query.rs#percent_search_matches_only_the_literal_percent_row"
        status: pass
    human_judgment: false
  - id: D5
    description: "Enum columns select through ::text and decode as text"
    verification:
      - kind: integration
        ref: "crates/sqlx-admin-core/tests/query.rs#enum_columns_select_as_text"
        status: pass
    human_judgment: false
  - id: D6
    description: "Filters restrict rows and sort direction applies"
    requirement: QUERY-04
    verification:
      - kind: integration
        ref: "crates/sqlx-admin-core/tests/query.rs#filters_and_sorting_apply"
        status: pass
    human_judgment: false
  - id: D7
    description: "Composite primary keys follow the sort column as ordered tiebreakers"
    verification:
      - kind: integration
        ref: "crates/sqlx-admin-core/tests/query.rs#primary_key_tiebreakers_are_appended"
        status: pass
    human_judgment: false
  - id: D8
    description: "Hostile names are 404/400 before SQL, legitimate hostile-named columns stay quoted, values stay binds"
    requirement: QUERY-07
    verification:
      - kind: integration
        ref: "crates/sqlx-admin-core/tests/query.rs#hostile_identifiers_never_reach_sql"
        status: pass
    human_judgment: false

duration: 25 min
completed: 2026-12-21
status: complete
---

# Phase 3 Plan 6: Parameterized SQL Builder Summary

**One SELECT builder over the schema graph - quoted graph-owned identifiers, every value bound, ILIKE wildcards escaped, and typed row decoding with a ::text fallback, proven by 8 DB-backed tests**

## Performance

- **Duration:** 25 min
- **Started:** 2026-12-21T09:35:00Z
- **Completed:** 2026-12-21T10:00:00Z
- **Tasks:** 3
- **Files modified:** 7

## Accomplishments

- `SelectQuery` assembles SELECT/FROM/WHERE/ORDER BY/LIMIT/OFFSET only through `QueryBuilder`: identifiers come from `TableInfo`/`ColumnInfo` (quoted), every value is `push_bind`, and LIMIT/OFFSET use checked page math.
- Search binds one escaped ILIKE pattern per searchable column with an explicit `ESCAPE '\'`; configured columns intersect the table, and the fallback covers every string-typed column.
- Filters resolve their column through the graph and map the closed operator set to typed predicates; sort resolves through the graph with PK tiebreakers.
- `Cell`/`decode_row` cover the v0.1 type matrix and decode everything else through the `::text` select alias.

## Task Commits

The plan's three tasks share the same files and compile as one unit, so they landed in one production commit:

1. **Tasks 1-3: builder, binder, decoder and the DB-backed proof suite** - `e58388b` (feat)

**Plan metadata:** this SUMMARY commit (docs).

## Files Created/Modified

- `crates/sqlx-admin-core/src/query/builder.rs` - `SelectQuery`, predicates, ordering, paging
- `crates/sqlx-admin-core/src/query/bind.rs` - `Bind`, `parse_value`, `is_string_type`
- `crates/sqlx-admin-core/src/query/decode.rs` - `Cell`, `decode_row`, `is_decodable`
- `crates/sqlx-admin-core/src/query/mod.rs` - re-exports
- `crates/sqlx-admin-core/src/config.rs` - `search_columns` + builder/accessor
- `crates/sqlx-admin-core/Cargo.toml` - time formatting/macros/parsing features
- `crates/sqlx-admin-core/tests/query.rs` - 8 DB-backed tests

## Decisions Made

- `Vec<Bind>` is recorded alongside `push_bind` so the placeholder/bind invariant is asserted without re-binding values.
- Search casts to `::text` before ILIKE even for text columns: uniform and type-error-proof.
- Filter comparisons on types without a native bind are rejected as 400s (text equality stays available through the `::text` fallback).

## Deviations from Plan

- The FK-style per-task commit split was collapsed into one commit because the three tasks are one compile unit across the same files (recorded above).
- `time` features are declared explicitly in core's manifest although they arrive transitively through sqlx.

## Issues Encountered

- `format_description!` lives in `time::macros`, and `PgTypeInfo::name` is public only through the `TypeInfo` trait - both fixed after the first compile.
- Clippy denied a default numeric fallback in a test literal and an `expect` in a non-test helper; the helper was replaced by a literal encoded path.

## Next Phase Readiness

- QUERY-03/04/07 stay open in REQUIREMENTS.md until 03-07 (and 03-12 for QUERY-07) finish.

---
*Phase: 03-schema-introspection-read-only-browser*
*Completed: 2026-12-21*
