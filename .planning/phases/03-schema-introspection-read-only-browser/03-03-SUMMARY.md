---
phase: 03-schema-introspection-read-only-browser
plan: 03
subsystem: core
tags: [rust, postgresql, schema-graph, sql-quoting, tdd]
requires: [03-02]
provides:
  - "introspect module root with re-exports (SchemaGraph, TableId, TableInfo, ColumnInfo, ForeignKey, RelationKind, quote_ident)"
  - "The single identifier-quoting primitive every SQL path shares"
  - "The immutable SchemaGraph allowlist (BTreeMap-ordered) with table/enum lookup"
affects: ["03-04", "03-06", "03-07", "03-08"]
tech-stack:
  added: []
  patterns:
    - "Allowlist-then-quote: a name from HTTP resolves through SchemaGraph before quote_ident ever sees it"
    - "BTreeMap ordering makes cross-schema lookup deterministic"
key-files:
  created:
    - crates/sqlx-admin-core/src/introspect/mod.rs
    - crates/sqlx-admin-core/src/introspect/schema_graph.rs
  modified:
    - crates/sqlx-admin-core/src/lib.rs
key-decisions:
  - "quote_ident is the ONLY quoting primitive; TableId::quoted composes it for schema.name"
  - "SchemaGraph::table resolves by relation name in BTreeMap (schema-major) order - deterministic cross-schema"
  - "display_column heuristic: name > title > email > slug > first PK column > first column (view-safe)"
metrics:
  duration: "~15 min"
  tasks: 1
  files: 3
---

# Phase 3 Plan 03: SchemaGraph Domain Model and Identifier Quoting Summary

One-liner: the typed, immutable schema allowlist plus the single identifier-quoting primitive that every later SQL path must go through.

## Accomplishments

- `quote_ident` double-quotes an identifier and doubles internal quotes; hostile input with an embedded quote and statement terminator stays one inert identifier (round-trip proven).
- `TableId` (schema + name) renders the quoted dot-joined form SQL may see and a plain `schema.name` for messages.
- `SchemaGraph` stores `BTreeMap<TableId, TableInfo>` + `BTreeMap<String, Vec<String>>` enums; `table(name)` resolves deterministically across schemas, `enum_variants(name)` keeps catalog order.
- `TableInfo` exposes exact column lookup, PK-preserving primary key, FK list, estimated rows, and the `display_column` heuristic with a view-safe fallback.
- `ColumnInfo` carries the full catalog metadata and its quoted name.

## RED

Command: `cargo test -p sqlx-admin-core introspect::`

Observed: 12 tests discovered, 8 failed on planned assertions (`left: "users"` vs `right: "\"users\""`, `Some(first column)` vs `None`, ignored-name lookups), 4 passed. No compile error, no zero-test run.

Semantic assessment: the failures were exactly the planned behaviors (quoting, exact lookup, unknown-name rejection, display preference), not incidental ones. Note: the machine RED classifier reports the documented Rust `INVALID_RED (invalid_record)` gap because libtest emits no supported report format (tdd.md "Known gap - Rust").

## GREEN

Implementation: `format!("\"{}\"", raw.replace('"', "\"\""))` as the quoting primitive; `find`-based exact lookups; the preference chain `[name, title, email, slug] → PK → first column`; `enums.get(name).map(Vec::as_slice)`. After the fix of one incorrect test assertion (the hostile-input test wrongly forbade the doubled quote it should expect; replaced by a round-trip proof), `cargo test --workspace --all-features` reports 85 core tests passing.

## REFACTOR

`cargo fmt --all` only; no structural changes.

## Commits

- `db71eff`: test(03-03): add failing schema graph test matrix
- `d7c194b`: feat(03-03): implement the schema graph domain model

## Deviations from Plan

- The RED commit's stubs used `_name` parameters to satisfy `-D unused-variables`; the GREEN commit restores the real names.
- One test assertion was corrected during GREEN (it asserted the opposite of the quoting contract); the implementation was not changed to satisfy it.

## Issues Encountered

- The machine TDD classifier cannot validate Rust libtest RED output (documented gap); the semantic RED evidence above is the record.

## Next Phase Readiness

03-04 (catalog introspection) can now build on `SchemaGraph`/`TableId`/`quote_ident`; 03-06+ use them for the query builder and rendering.

## Self-Check: PASSED

- `cargo test -p sqlx-admin-core introspect::` - 12/12 pass
- `cargo clippy -p sqlx-admin-core --all-targets --all-features -- -D warnings` - clean
- `cargo fmt --all --check` - clean
- Files exist: `crates/sqlx-admin-core/src/introspect/{mod,schema_graph}.rs`
