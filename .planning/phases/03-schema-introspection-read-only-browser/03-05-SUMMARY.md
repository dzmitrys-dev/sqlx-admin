---
phase: 03-schema-introspection-read-only-browser
plan: 05
subsystem: api
tags: [query-string, serde_urlencoded, newtypes, tdd, validation]

# Dependency graph
requires:
  - phase: 03-schema-introspection-read-only-browser
    provides: AdminError taxonomy (Phase 1) and serde_urlencoded in core (03-02)
provides:
  - ListParams::parse with bounded Page/PerPage newtypes, closed SortDir and FilterOp enums, ordered Filter list
  - DEFAULT_PER_PAGE and MAX_PER_PAGE constants
affects: [03-06, 03-07, 03-11, 03-12]

# Actuals (#2632)
actuals:
  tokens: 3944
  tasks: 1
  commits: 2

tech-stack:
  added: []
  patterns:
    - Flat (key, value) pairs from serde_urlencoded parsed into newtypes and closed enums
    - Every parse failure is AdminError::BadRequest naming the offending parameter

key-files:
  created:
    - crates/sqlx-admin-core/src/query/mod.rs
    - crates/sqlx-admin-core/src/query/params.rs
  modified:
    - crates/sqlx-admin-core/src/lib.rs

key-decisions:
  - "per_page above the cap is clamped to 100 while zero and garbage are 400s; page must be >= 1 (u64)."
  - "filter[column]=v is Eq; filter[column][op]=v is a closed operator set (contains, gt, lt, isnull); anything else is a 400."
  - "Unknown bare parameters are ignored; sort and q stay verbatim until the graph allowlists them."

patterns-established:
  - "TDD in Rust: the RED commit carries the full test matrix and a compiling stub; the GREEN commit wires the parser."

requirements-completed: [QUERY-01, QUERY-02, QUERY-03, QUERY-04]

coverage:
  - id: D1
    description: "page and per_page are bounded: defaults 1/25, per_page capped at 100, zero/garbage/overflow are typed 400s"
    requirement: QUERY-01
    verification:
      - kind: unit
        ref: "crates/sqlx-admin-core/src/query/params.rs#page_is_parsed_as_u64"
        status: pass
      - kind: unit
        ref: "crates/sqlx-admin-core/src/query/params.rs#page_zero_is_rejected"
        status: pass
      - kind: unit
        ref: "crates/sqlx-admin-core/src/query/params.rs#page_garbage_and_overflow_are_rejected"
        status: pass
      - kind: unit
        ref: "crates/sqlx-admin-core/src/query/params.rs#per_page_clamps_to_the_cap"
        status: pass
    human_judgment: false
  - id: D2
    description: "dir is exactly asc or desc (default asc); sort is carried verbatim"
    requirement: QUERY-02
    verification:
      - kind: unit
        ref: "crates/sqlx-admin-core/src/query/params.rs#dir_defaults_to_asc_and_parses_both_values"
        status: pass
      - kind: unit
        ref: "crates/sqlx-admin-core/src/query/params.rs#dir_rejects_unknown_values"
        status: pass
      - kind: unit
        ref: "crates/sqlx-admin-core/src/query/params.rs#sort_is_carried_verbatim"
        status: pass
    human_judgment: false
  - id: D3
    description: "Filters parse into ordered typed entries; malformed keys and unknown operators are 400s"
    requirement: QUERY-04
    verification:
      - kind: unit
        ref: "crates/sqlx-admin-core/src/query/params.rs#filter_is_eq_by_default"
        status: pass
      - kind: unit
        ref: "crates/sqlx-admin-core/src/query/params.rs#filter_selects_the_contains_operator"
        status: pass
      - kind: unit
        ref: "crates/sqlx-admin-core/src/query/params.rs#filter_selects_the_comparison_operators"
        status: pass
      - kind: unit
        ref: "crates/sqlx-admin-core/src/query/params.rs#filter_isnull_ignores_the_submitted_value"
        status: pass
      - kind: unit
        ref: "crates/sqlx-admin-core/src/query/params.rs#filter_rejects_an_unknown_operator"
        status: pass
      - kind: unit
        ref: "crates/sqlx-admin-core/src/query/params.rs#filter_rejects_an_unterminated_key"
        status: pass
      - kind: unit
        ref: "crates/sqlx-admin-core/src/query/params.rs#repeated_filters_keep_their_order"
        status: pass
    human_judgment: false
  - id: D4
    description: "q is carried verbatim (including empty) and percent-decoded by the transport parser"
    requirement: QUERY-03
    verification:
      - kind: unit
        ref: "crates/sqlx-admin-core/src/query/params.rs#search_is_carried_verbatim"
        status: pass
      - kind: unit
        ref: "crates/sqlx-admin-core/src/query/params.rs#percent_encoded_values_are_decoded"
        status: pass
    human_judgment: false

duration: 15 min
completed: 2026-12-21
status: complete
---

# Phase 3 Plan 5: List Query Parameter Parsing Summary

**A bounded, allowlist-driven ListParams parser: 1-based u64 pages, a hard 100-row cap, closed sort/operator enums and ordered filters - 21 unit tests**

## Performance

- **Duration:** 15 min
- **Started:** 2026-12-21T09:25:00Z
- **Completed:** 2026-12-21T09:35:00Z
- **Tasks:** 1
- **Files modified:** 3

## TDD Evidence

### RED

- **Command:** `cargo test -p sqlx-admin-core query::params::tests`
- **Matrix:** 21 tests, one per documented behavior.
- **Output:** `test result: FAILED. 2 passed; 19 failed` - assertion failures (`left: [Filter { value: None }]`, `left: Page(1)`) on the planned behaviors, not a compile error and not zero tests discovered.
- **Semantic assessment:** the RED failures were exactly the behaviors the stub did not implement (non-default paging, direction, filters, search, sort and percent-decoding); the two passing tests were the default-value cases.
- **Commit:** `83177ec` `test(03-05): add the list query parameter matrix`
- **Note:** the RED-commit gate cannot distinguish `src/*.rs` inline Rust tests from ordinary source (tdd.md "Known gap - Rust"); this evidence stands in place of a `tests/`-path RED commit.

### GREEN

- **Command:** `cargo test -p sqlx-admin-core query::params::tests`
- **Output:** `test result: ok. 21 passed; 0 failed`.
- **Implementation:** `ListParams::parse` walks the flat `(String, String)` pairs from `serde_urlencoded`; `Page::new`/`PerPage::new` validate and clamp; `parse_filter` strips `filter[`/`]`, splits on `][`, maps the closed operator set and drops the value for `isnull`. One assertion-level bug (an inverted `then_some`) was fixed within the GREEN step.
- **Commit:** `898b120` `feat(03-05): parse list query parameters into typed bounds`

### REFACTOR

None needed - the parser is three small helpers over a flat loop, clippy-pedantic clean.

## Files Created/Modified

- `crates/sqlx-admin-core/src/query/params.rs` - the types, the parser and 21 tests
- `crates/sqlx-admin-core/src/query/mod.rs` - module root with re-exports
- `crates/sqlx-admin-core/src/lib.rs` - `pub mod query;`

## Decisions Made

- The newtypes keep private fields with validated constructors plus read-only getters, so the bounded invariants cannot be bypassed downstream.
- `FilterOp` has no `Eq` parser: equality is the default form with no operator bracket; `filter[x][eq]` is rejected like any unknown operator.
- BadRequest messages name the parameter and quote the value - the value never becomes SQL text.

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered

- The first GREEN run had 5 failures from an inverted `then_some` condition (values dropped for non-`isnull` operators); fixed and re-run to 21/21.

## Next Phase Readiness

- QUERY-01..04 stay open in REQUIREMENTS.md: 03-06 and 03-07 also declare them, so the shared-ID gate marks them when the last declaring plan finishes.

---
*Phase: 03-schema-introspection-read-only-browser*
*Completed: 2026-12-21*
