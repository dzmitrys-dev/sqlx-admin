---
phase: 01-workspace-foundation-core-contract
plan: 03
subsystem: core
tags: [rust, http, routing, percent-encoding, path-traversal, tdd]

# Dependency graph
requires:
  - plan: 01-01
    provides: "Route/ParsedPath/ParseError seam, the parse_path tracer, http + percent-encoding dependencies"
provides:
  - "Full route grammar: all eight routes, canonical redirects with query preservation, validated percent-decoding, traversal rejection, static-first precedence"
  - "route::tests - a 22-case unit matrix covering CORE-04"
affects: ["01-04", "01-05", "Phase 2 adapters", "Phase 3 SchemaGraph validation"]

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "Split the RAW path before decoding - an encoded slash can never create a segment"
    - "Validate % + two hex digits before percent-decoding (the crate passes malformed escapes through)"
    - "Static-first slice-pattern matching; reserved names documented in the module docs"

key-files:
  created: []
  modified:
    - crates/sqlx-admin-core/src/route.rs
    - crates/sqlx-admin-core/tests/contract.rs

key-decisions:
  - "Canonical redirect rebuilt from RAW segments; the query is appended only when non-empty"
  - "Asset segments reject a decoded '/' or '\\' in addition to the global dot/control checks"
  - "Contract 404 test now requests /no-such-page/1/2 because /no-such-page is a valid table route (D-07)"

# Actuals (#2632) - same estimateTokens scale (chars/4) as the plan estimate.
# 13013 diff characters over the two hand-edited files.
actuals:
  tokens: 3253
  tasks: 3
  commits: 2
plan_head_before: 00b75ea31e3eeb7ea327b3b287a1e30539f4d41d
plan_head_after: 5835203ce7f30cb8394a07decf0d50a414d5bd74

requirements-completed: [CORE-04]

coverage:
  - id: D1
    description: "All eight documented routes parse into their typed Route variant"
    requirement: CORE-04
    verification:
      - kind: unit
        ref: "crates/sqlx-admin-core/src/route.rs#route::tests::{dashboard_root_parses, nested_asset_path_parses, table_routes_parse, fk_lookup_parses, audit_logs_parses, schema_refresh_parses}"
        status: pass
    human_judgment: false
  - id: D2
    description: "Non-canonical paths redirect to the canonical path, preserving the query string, and every redirect target re-parses to a route (no loops)"
    requirement: CORE-04
    verification:
      - kind: unit
        ref: "route::tests::{non_canonical_paths_redirect_to_the_canonical_form, redirects_preserve_the_query_string, redirect_targets_reparse_to_routes}"
        status: pass
    human_judgment: false
  - id: D3
    description: "Hostile input ends in typed errors, never a panic: malformed % escapes (BadPercent), invalid UTF-8 (BadUtf8), dot segments and control characters (BadSegment), empty/relative paths (NotAbsolute)"
    requirement: CORE-04
    verification:
      - kind: unit
        ref: "route::tests::{malformed_percent_escapes_are_typed_errors, invalid_utf8_is_a_typed_error, traversal_segments_are_rejected, encoded_separator_is_rejected_inside_asset_paths, control_characters_are_rejected, relative_and_empty_paths_are_not_absolute}"
        status: pass
    human_judgment: false
  - id: D4
    description: "Static first segments win over {table}, 'new' is reserved only as a second segment, an encoded slash stays inside one segment, and query strings are stripped defensively before matching"
    requirement: CORE-04
    verification:
      - kind: unit
        ref: "route::tests::{static_routes_win_over_table_names, new_is_only_reserved_as_a_second_segment, encoded_slash_stays_inside_one_segment, query_is_stripped_defensively, schema_refresh_accepts_get_and_post_while_others_accept_get_only}"
        status: pass
    human_judgment: false

# Metrics
duration: 2 min
completed: 2026-12-20
status: complete
---

# Phase 1 Plan 3: Complete Admin Route Grammar Summary

**`parse_path` now covers all eight admin routes with canonical redirects, validated percent-decoding, traversal rejection and static-first precedence, proven by a 22-case `route::tests` matrix.**

## Performance

- **Duration:** 2 min
- **Started:** 2026-12-20T09:18:52Z
- **Completed:** 2026-12-20T09:21:16Z
- **Tasks:** 3 (RED, GREEN, REFACTOR - refactor produced no changes)
- **Files modified:** 2

## TDD Gate Compliance

**RED** - commit `45973a0`, `cargo test -p sqlx-admin-core --offline route::tests`:

- 22 tests discovered, 5 passed, 17 failed, exit code 101.
- Every failure is a libtest assertion failure on the planned behavior, never a compile or load error. Representative output:
  - `route::tests::table_routes_parse` - `called Result::unwrap() on an Err value: NotFound` (the tracer recognized only `/`)
  - `route::tests::traversal_segments_are_rejected` - `assertion left == right failed: left: NotFound, right: BadSegment`
- The 5 passing cases are behaviors the tracer already satisfied (`/`, `/assets` 404, static-prefix 404, over-long 404, the method table).
- **Machine classifier:** `gsd_run check tdd-red-evidence .gsd/tdd-evidence/01-03/red.json --raw` → `INVALID_RED (invalid_record)` with `report_errors: ["Unsupported report format"]`. This is the documented Rust gap (tdd.md "Known gap - Rust"): `#[test]` lives in `src/*.rs` and libtest emits no TAP/JUnit report, so no supported adapter can read the run. The plan anticipates this exact verdict and forbids faking a `tests/` path; the classifier rejection never replaced the semantic assessment.
- **semanticAssessment:** target test `route::tests::table_routes_parse` failed on its planned assertion (`/users` expected `Route::List { table: "users" }`, observed `Err(NotFound)` from the tracer); 22 tests executed, none skipped, no fixture or discovery fault.

**GREEN** - commit `5835203`, `cargo test -p sqlx-admin-core route::tests` → 22 passed, 0 failed (exit 0).

**REFACTOR** - no cleanup was warranted, so no `refactor(01-03)` commit exists (the gate allows it to be absent).

## Accomplishments

- `parse_path` strips a query suffix defensively, requires a leading `/`, splits the remainder on `/`, filters empty segments and rebuilds the canonical path from the RAW segments: a mismatch returns `ParsedPath::Redirect` (query preserved) before any decoding, so redirect targets are canonical by construction and re-parse to routes.
- `decode_segment` pre-validates every `%` escape (two ASCII hex digits, else `BadPercent`) because `percent-encoding` passes malformed escapes through, then decodes and maps invalid UTF-8 to `BadUtf8`; `is_forbidden` rejects dot segments and control characters (`BadSegment`).
- Static-first slice matching: `assets` (nested, rejecting decoded separators), `api/fk-lookup/{table}`, `audit-logs`, `schema/refresh`, `/`, then `/{table}/new`, `/{table}/{pk}`, `/{table}` - reserved names are documented in the module docs.
- 22-case `route::tests` matrix covers all eight routes, redirects + no-loop re-parse, malformed escapes, invalid UTF-8, traversal, encoded slash, reserved-name precedence, empty/relative paths and the method table.

## Task Commits

Each TDD phase was committed atomically:

1. **RED: failing route grammar test matrix** - `45973a0` (test)
2. **GREEN: full admin route grammar** - `5835203` (feat)

No REFACTOR commit - no changes were made.

**Plan metadata:** `docs(01-03): complete route grammar plan` (commit follows this SUMMARY)

## Files Created/Modified

- `crates/sqlx-admin-core/src/route.rs` - reserved-name module docs, full `parse_path`, `decode_segment`, `is_forbidden`, `route::tests`
- `crates/sqlx-admin-core/tests/contract.rs` - the 404 test path moved to `/no-such-page/1/2`

## Decisions Made

- Canonical form is rebuilt from raw segments before decoding, so `%2F` can never create a segment (RESEARCH Pitfalls 6/9).
- A redirect appends the query only when it is non-empty; `/users?page=2` is matched (not redirected) because the stripped path is already canonical.
- Asset segments get an extra decoded `/` and `\` rejection on top of the global dot/control checks (T-01-06, T-01-07 defense in depth).

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] Contract test used a path that is now a valid table route**
- **Found during:** GREEN verification (`cargo test -p sqlx-admin-core`)
- **Issue:** `unknown_path_maps_to_404` asserted `/no-such-page` → 404, but D-07 accepts any non-empty segment as a table, so it now parses to `List` and reaches `NotImplemented` (501).
- **Fix:** requested `/no-such-page/1/2` instead - no route matches that shape.
- **Files modified:** `crates/sqlx-admin-core/tests/contract.rs`
- **Verification:** `cargo test -p sqlx-admin-core` → 22 + 3 tests pass
- **Committed in:** `5835203`

---

**Total deviations:** 1 auto-fixed (1 bug)
**Impact on plan:** The test's intent (unknown path → 404) is preserved; no scope creep.

## Issues Encountered

- The protected-branch probe reports `main` as protected while the project sets `git.branching_strategy: "none"`; the sequential executor committed on `main` as dispatched, same as plans 01-01/01-02.
- The machine RED gate is `INVALID_RED` by construction for Rust libtest (documented in TDD Gate Compliance); the semantic assessment carries the RED verdict.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- CORE-04 is complete; `parse_path` is ready for the dispatcher matrix (01-05) and the Phase 2 adapters.
- Phase 3 must add `SchemaGraph` allowlisting for `{table}` (D-07); Phase 4 replaces `pk: String` with `PrimaryKey` (D-01).
- `HEAD` is not special-cased yet (RESEARCH A6 / Open Question 2) - a Phase 2 decision.

---
*Phase: 01-workspace-foundation-core-contract*
*Completed: 2026-12-20*

## Self-Check: PASSED
