---
phase: 01-workspace-foundation-core-contract
plan: 05
subsystem: core
tags: [rust, http, dispatcher, dto, config, integration-tests, docs, tdd]

# Dependency graph
requires:
  - plan: 01-01
    provides: "AdminPanel::handle tracer, owned AdminRequest/AdminActor DTOs, AdminConfig, contract.rs"
  - plan: 01-03
    provides: "full route grammar with canonical redirects and typed parse errors"
  - plan: 01-04
    provides: "complete AdminError taxonomy with into_response and the AdminResponse constructors"
provides:
  - "AdminConfig base-path normalization (seven tested cases)"
  - "HEAD-as-GET dispatcher behavior and the panel::tests matrix (eight cases)"
  - "Six-test public-API contract suite: 501 for all eight routes, 405 + Allow, 301 + Location, typed 400 and 404"
  - "docs/architecture.md core-owned error mapping; docs/development.md framework-separation command"
affects: ["Phase 2 adapters (executable contract)", "Phase 3 handlers"]

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "HEAD is an effective method for the allow-list decision; the request is never mutated"
    - "base_path is normalized in the builder; core renders it into links but never routes on it (D-10)"
    - "The integration suite imports only sqlx_admin_core:: items - the public API is the contract"

key-files:
  created: []
  modified:
    - crates/sqlx-admin-core/src/config.rs
    - crates/sqlx-admin-core/src/request.rs
    - crates/sqlx-admin-core/src/panel.rs
    - crates/sqlx-admin-core/tests/contract.rs
    - docs/architecture.md
    - docs/development.md

key-decisions:
  - "Normalization happens in the base_path builder: split on '/', drop empty segments, re-join behind one leading slash; an empty result means the root mount"
  - "HEAD is mapped to GET in a local effective-method binding, so Route stays method-free (D-03) and the request is not rewritten"
  - "lib.rs needed no change: pub mod config and the AdminConfig re-export already existed from the tracer"
  - "Test assertions avoid panic! because the workspace denies clippy::all (including clippy::panic) in test code too"

# Actuals (#2632) - same estimateTokens scale (chars/4) as the plan estimate.
# 16680 diff characters over the six hand-edited files.
actuals:
  tokens: 4170
  tasks: 3
  commits: 5
plan_head_before: a11e60a6adaaf5eae9e5f1300fe054c149009190
plan_head_after: ae052d483fe22ae7e53c81107faae7ba37a5c70e

requirements-completed: [CORE-01]

coverage:
  - id: D1
    description: "Every documented route reaches handle and answers NotImplemented, rendering 501 with an empty body"
    requirement: CORE-01
    verification:
      - kind: unit
        ref: "crates/sqlx-admin-core/src/panel.rs#panel::tests::every_documented_route_reaches_the_dispatcher"
        status: pass
      - kind: integration
        ref: "crates/sqlx-admin-core/tests/contract.rs#every_documented_route_answers_501"
        status: pass
    human_judgment: false
  - id: D2
    description: "A known path with a wrong method answers 405 with Allow; HEAD behaves like GET; OPTIONS answers 405 + Allow; POST is allowed on /schema/refresh"
    requirement: CORE-01
    verification:
      - kind: unit
        ref: "panel::tests::{a_wrong_method_is_405_with_an_allow_header, head_is_treated_like_get, options_is_405_with_the_routes_allow_list, schema_refresh_accepts_post}"
        status: pass
      - kind: integration
        ref: "crates/sqlx-admin-core/tests/contract.rs#wrong_method_maps_to_405_with_allow_header"
        status: pass
    human_judgment: false
  - id: D3
    description: "A non-canonical path answers 301 with Location, a malformed path a typed 400, an unknown path a typed 404 with a text/plain body"
    requirement: CORE-01
    verification:
      - kind: unit
        ref: "panel::tests::{a_non_canonical_path_redirects, a_malformed_path_is_a_typed_400, an_unknown_path_is_a_typed_404}"
        status: pass
      - kind: integration
        ref: "crates/sqlx-admin-core/tests/contract.rs#{non_canonical_path_redirects_with_location, malformed_path_is_a_typed_400, unknown_path_maps_to_404}"
        status: pass
    human_judgment: false
  - id: D4
    description: "AdminRequest carries all seven SPEC 4.1 fields, AdminActor exposes its id and AdminConfig normalizes every base-path shape"
    requirement: CORE-01
    verification:
      - kind: unit
        ref: "crates/sqlx-admin-core/src/config.rs#config::tests (7 cases) + src/request.rs#request::tests"
        status: pass
    human_judgment: false
  - id: D5
    description: "docs/architecture.md describes core-owned error mapping and docs/development.md documents the framework-separation command"
    verification:
      - kind: other
        ref: "npx --no-install markdownlint-cli2 docs/architecture.md docs/development.md -> exit 0; grep IntoResponse docs/architecture.md -> 0"
        status: pass
    human_judgment: false

# Metrics
duration: 4 min
completed: 2026-12-20
status: complete
---

# Phase 1 Plan 5: DTOs, Base Path, Dispatcher Matrix and Contract Suite Summary

**`AdminPanel::handle` now dispatches all eight documented routes with tested 501/405/301/400/404 outcomes, `AdminConfig` normalizes any base path, and a six-test public-API suite is the executable Phase 1 contract.**

## Performance

- **Duration:** 4 min
- **Started:** 2026-12-20T09:35:17Z
- **Completed:** 2026-12-20T09:39:02Z
- **Tasks:** 3
- **Files modified:** 6

## TDD Gate Compliance

**Task 1 RED** - commit `1076ef3`, `cargo test --offline -p sqlx-admin-core --lib`:

- 47 tests discovered, 43 passed, 4 failed. All four failures are the planned normalization assertions (`/admin/` keeps its slash, `admin` gains none, `/` does not collapse, `//admin//panel//` is not collapsed) - `base_path` stored the raw string.
- No test was skipped; no unrelated test failed; no fixture, import or discovery fault.
- **Machine classifier:** `check tdd-red-evidence .gsd/tdd-evidence/01-05/red-task1.json --raw` -> `INVALID_RED (invalid_record)` with `report_errors: ["Unsupported report format"]` - the documented Rust gap (tdd.md "Known gap - Rust"): libtest emits no TAP/JUnit report. The classifier rejection never replaced the semantic assessment.
- **semanticAssessment:** the target test `config::tests::empty_segments_are_collapsed` executed and failed on its planned assertion, not on a fixture or compile fault.

**Task 1 GREEN** - commit `8fe0c1c`: `cargo test -p sqlx-admin-core --lib` -> 47 passed, 0 failed.

**Task 2 RED** - commit `7542ad8`, `cargo test --offline -p sqlx-admin-core --lib panel::tests`:

- 8 dispatcher tests discovered, 7 passed, 1 failed: `head_is_treated_like_get` - HEAD was rejected as `MethodNotAllowed` instead of reaching the dispatcher as GET.
- **Machine classifier:** `check tdd-red-evidence .gsd/tdd-evidence/01-05/red-task2.json --raw` -> `INVALID_RED (invalid_record)`, same documented Rust gap.
- **semanticAssessment:** the target test failed on its planned assertion (HEAD handling); the seven passing cases already matched the existing handle.

**Task 2 GREEN** - commit `a0f3398`: `cargo test -p sqlx-admin-core --lib` -> 55 passed, 0 failed.

**REFACTOR** - no cleanup was warranted; none of the six changed files needed reshaping, so no `refactor(01-05)` commit exists.

## Accomplishments

- `AdminConfig::base_path` normalizes its input: `"/admin/"`, `"admin"` and `"//admin//panel//"` become `"/admin"` and `"/admin/panel"`; `"/"`, `""` and slash-only paths collapse to `""` (root mount). Seven unit cases pin the rules and the doc comment records D-10 (adapters strip the prefix, core only renders it).
- `AdminRequest` keeps its seven SPEC 4.1 fields public and documented (D-04: the query string stays raw); `AdminActor::new`/`id` and both types' `Debug`/`Clone` are covered by `request::tests`.
- `AdminPanel::handle` now treats `HEAD` as `GET` for the allow-list decision via a local effective method (RESEARCH Open Question 2), keeps 405 + `Allow` for every other unlisted method (D-03), returns the base-path-prefixed 301 for canonical redirects, and the typed 400/404 mapping for parse failures.
- `panel::tests` covers the whole matrix with the required `every_documented_route_reaches_the_dispatcher` name; `tests/contract.rs` grew to six public-API tests (all eight routes -> 501, 405 + Allow, 301 + exact Location with a re-parse check, typed 400, typed 404).
- `docs/architecture.md` now states that core owns the HTTP error mapping (`status_code()`/`into_response()`) and adapters only convert `AdminResponse`; the stale `IntoResponse`/`ResponseError` claim is gone. `docs/development.md` documents the guarded `cargo tree -p sqlx-admin-core -e normal,dev` framework-separation command (CORE-03, dev edges included).

## Task Commits

Each task was committed atomically (the two TDD tasks produced a RED and a GREEN commit each):

1. **Task 1 RED: failing base-path and DTO tests** - `1076ef3` (test)
2. **Task 1 GREEN: base-path normalization** - `8fe0c1c` (feat)
3. **Task 2 RED: dispatcher matrix tests** - `7542ad8` (test)
4. **Task 2 GREEN: HEAD as GET** - `a0f3398` (feat)
5. **Task 3: contract suite + docs sync** - `ae052d4` (test)

**Plan metadata:** `docs(01-05): complete DTO, dispatcher and contract suite plan` (commit follows this SUMMARY)

## Files Created/Modified

- `crates/sqlx-admin-core/src/config.rs` - normalized `base_path` builder, documented rules, `config::tests` (7 cases)
- `crates/sqlx-admin-core/src/request.rs` - `request::tests` (actor id, fully populated request)
- `crates/sqlx-admin-core/src/panel.rs` - HEAD-as-GET effective method, `panel::tests` (8 cases)
- `crates/sqlx-admin-core/tests/contract.rs` - three new public-API tests (six total)
- `docs/architecture.md` - corrected error model paragraph
- `docs/development.md` - framework-separation command in the workspace commands block

## Decisions Made

- Normalization lives in the `base_path` builder, so `base_path_value()` is always canonical and every consumer can trust it.
- `HEAD` becomes an effective method in a local binding: `Route` stays method-free (D-03) and the request is not rewritten.
- `lib.rs` was left untouched: the tracer had already declared `pub mod config` and re-exported `AdminConfig`.
- Test assertions use `matches!` instead of `panic!` because the workspace denies `clippy::all`, which includes `clippy::panic`, even in test code.

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered

- The pre-commit hook rejected the first RED commit on `rustfmt` formatting; `cargo fmt --all` fixed it and the commit was re-run.
- The first dispatcher test version used `panic!` in the fallback arms; the workspace's `clippy::all = deny` rejects it in tests too, so the assertions were rewritten as `assert!(matches!(...))` before the RED commit.
- `gsd_run` is not a shell command in this environment; the GSD query verbs were reached through the `gsd` tool router instead (state and roadmap updates included).
- The protected-branch probe reports `main` as protected while the project sets `git.branching_strategy: "none"` (same note as plans 01-01..01-04); the sequential executor committed on `main` as dispatched.
- Untracked pre-existing `.planning/intel/` and `.planning/state.json` were left untouched.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- CORE-01 is satisfied end-to-end: one entry point dispatches every documented route, and `tests/contract.rs` is the executable contract Phase 2 adapters must keep passing unchanged.
- Phase 2 only needs to build `AdminRequest` from each framework's request and convert `AdminResponse` back; HEAD body-dropping belongs to the adapters.
- Phase 3 replaces `{table}` text with `SchemaGraph` allowlisting (D-07) and adds real handlers where `NotImplemented` answers today.

## Self-Check: PASSED
