---
phase: 01-workspace-foundation-core-contract
plan: 04
subsystem: core
tags: [rust, http, thiserror, sqlx, error-taxonomy, response, tdd]

# Dependency graph
requires:
  - plan: 01-01
    provides: "AdminError tracer (4 variants), AdminResponse/ResponseBody DTOs, Route enum, http/thiserror/sqlx dependencies"
provides:
  - "Complete D-13 AdminError taxonomy with code(), status_code(), public_message() and into_response()"
  - "AdminResponse constructors: text, html, json, redirect, bytes (plus the tracer's empty)"
  - "error::tests (8 cases, incl. the SQLX_SECRET_SENTINEL no-leak tests) and response::tests (8 cases)"
affects: ["01-05", "Phase 2 adapters", "Phase 3 handlers", "Phase 4 CSRF/auth", "Phase 5 masking"]

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "Error rendering lives in core (D-14): adapters only convert AdminResponse"
    - "public_message() is the only source of body text; thiserror Display stays for logs"
    - "Constructors own their Content-Type; every dynamic header value goes through HeaderValue parsing"

key-files:
  created: []
  modified:
    - crates/sqlx-admin-core/src/error.rs
    - crates/sqlx-admin-core/src/response.rs

key-decisions:
  - "Database and Internal render fixed generic messages; their payloads are kept for logging only (D-15, T-01-08)"
  - "text() stores the string as ResponseBody::Html; the Content-Type header decides rendering (D-11 has no Text variant, RESEARCH A1)"
  - "The RED commit carries the six variant shapes with temporary fallback match arms, because the pre-commit clippy hook refuses a non-compiling commit"
  - "Task 2's commit also switched error.rs into_response to AdminResponse::text to satisfy the plan's AdminResponse::(text|empty) key link"

# Actuals (#2632) - same estimateTokens scale (chars/4) as the plan estimate.
# 16998 diff characters over the two hand-edited files.
actuals:
  tokens: 4249
  tasks: 2
  commits: 3
plan_head_before: 934672d2faa5e5f6e2a405b6528580a8ae098abb
plan_head_after: a7fb14e131c10117fad047014a3d1f8420628099

requirements-completed: [CORE-02]

coverage:
  - id: D1
    description: "Every AdminError variant maps to its documented HTTP status and stable snake_case code"
    requirement: CORE-02
    verification:
      - kind: unit
        ref: "crates/sqlx-admin-core/src/error.rs#error::tests::every_variant_maps_to_its_status_and_code"
        status: pass
    human_judgment: false
  - id: D2
    description: "405 renders an Allow header for one and for several allowed methods"
    requirement: CORE-02
    verification:
      - kind: unit
        ref: "error::tests::method_not_allowed_renders_a_single_method_allow_header + #method_not_allowed_joins_every_allowed_method"
        status: pass
    human_judgment: false
  - id: D3
    description: "NotImplemented is 501 with an empty body and no Content-Type (D-08)"
    requirement: CORE-02
    verification:
      - kind: unit
        ref: "error::tests::not_implemented_is_501_with_an_empty_body"
        status: pass
    human_judgment: false
  - id: D4
    description: "Database and Internal bodies never contain the source text (sentinel probe), and other errors render `{status} {code}: {message}` as text/plain"
    requirement: CORE-02
    verification:
      - kind: unit
        ref: "error::tests::{database_errors_never_leak_the_source_text, internal_errors_render_a_generic_message, error_bodies_are_plain_text_status_code_and_message, not_found_body_names_the_path}"
        status: pass
    human_judgment: false
  - id: D5
    description: "AdminResponse constructors own their headers: text/html/json/bytes set Content-Type, redirect is 301 + Location, invalid dynamic header values are dropped"
    verification:
      - kind: unit
        ref: "crates/sqlx-admin-core/src/response.rs#response::tests"
        status: pass
    human_judgment: false

# Metrics
duration: 3 min
completed: 2026-12-20
status: complete
---

# Phase 1 Plan 4: Error Taxonomy and Response Constructors Summary

**`AdminError` now carries all ten D-13 variants with tested HTTP mapping and leak-proof bodies, and `AdminResponse` gained `text`/`html`/`json`/`bytes` constructors that own their headers.**

## Performance

- **Duration:** 3 min
- **Started:** 2026-12-20T09:27:40Z
- **Completed:** 2026-12-20T09:31:02Z
- **Tasks:** 2
- **Files modified:** 2

## TDD Gate Compliance

**RED** - commit `e29b72a`, `cargo test --offline -p sqlx-admin-core error::tests`:

- The matrix compiled and failed on planned assertions: 3 failed, 5 passed (target `error::tests::every_variant_maps_to_its_status_and_code` failed with `left: "unimplemented", right: "database_error"`; the two sentinel tests failed because the tracer's `into_response` still rendered `Display`, which repeats `Database`/`Internal` payloads).
- No test was skipped; no unrelated test failed; no fixture, import or discovery fault.
- **Machine classifier:** `gsd_run check tdd-red-evidence .gsd/tdd-evidence/01-04/red.json --raw` → `INVALID_RED (invalid_record)` with `report_errors: ["Unsupported report format"]`. This is the documented Rust gap (tdd.md "Known gap - Rust"): `#[test]` lives in `src/*.rs` and libtest emits no TAP/JUnit report, so no supported adapter can read the run. The classifier rejection never replaced the semantic assessment.
- **semanticAssessment:** the target test executed and failed on its planned assertion (code mapping), not on a fixture, import or discovery fault; the sentinel tests additionally proved the body still leaked source text at RED time. No test was skipped and no unrelated test failed.

**GREEN** - commit `323257e`: `cargo test -p sqlx-admin-core error::tests` → 8 passed, 0 failed.

**REFACTOR** - folded into the second task's commit (`a7fb14e`): `into_response` now builds through `AdminResponse::text` once that constructor exists.

## Accomplishments

- `AdminError` grew from four tracer variants to the complete D-13 taxonomy: `Database(#[from] sqlx::Error)`, `CsrfInvalid`, `ReadOnly`, `MaskedColumn`, `Forbidden`, `BadRequest { message }`, `NotFound { path }`, `MethodNotAllowed { allowed }`, `NotImplemented { route }`, `Internal { message }`.
- `code()` and `status_code()` cover all ten variants (400/403/404/405/500/501); `public_message()` is the single source of body text, and it drops `Database`/`Internal` payloads so raw sqlx text can never reach a response (T-01-08).
- `into_response()` keeps D-08 for 501 (empty body, no Content-Type), adds `Allow` via `HeaderValue` for 405, and renders `{status} {code}: {message}` as `text/plain; charset=utf-8` for everything else.
- `AdminResponse` gained `text`, `html`, `json` and `bytes`; `redirect` and `bytes` parse dynamic header values through `HeaderValue`, so CR/LF is dropped instead of injected (T-01-09).
- Verified: `cargo test --workspace --all-features` (38 + 3 pass), `cargo clippy --all-targets --all-features -- -D warnings` and `cargo fmt --all --check` are all clean.

## Task Commits

Each task was committed atomically (the TDD task produced two):

1. **RED: failing error taxonomy test matrix** - `e29b72a` (test)
2. **GREEN: complete AdminError taxonomy with HTTP mapping** - `323257e` (feat)
3. **Task 2: AdminResponse constructors own their headers** - `a7fb14e` (feat)

**Plan metadata:** `docs(01-04): complete error taxonomy and response constructors plan` (commit follows this SUMMARY)

## Files Created/Modified

- `crates/sqlx-admin-core/src/error.rs` - ten-variant taxonomy, `public_message`, full `code`/`status_code` mapping, `into_response` on `AdminResponse::text`, `error::tests`
- `crates/sqlx-admin-core/src/response.rs` - `text`, `html`, `json`, `bytes` constructors and `response::tests`

## Decisions Made

- `Database` and `Internal` render fixed generic strings; the payload fields stay for future logging.
- `text()` stores the body as `ResponseBody::Html` per the plan (D-11 has no Text variant); adapters key off `Content-Type`, not the body variant.
- `redirect`/`bytes` silently drop an unparsable header value rather than panicking or injecting it.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 2 - Missing critical functionality] Task 2 wired `error.rs` to `AdminResponse::text`**
- **Found during:** Task 2
- **Issue:** The plan's `key_links` must-have requires `error.rs` to build responses through `AdminResponse::(text|empty)`, but `text` only exists after task 2 - task 1's GREEN had to keep manual header/body construction.
- **Fix:** Task 2's commit replaced the manual construction with `AdminResponse::text(status, format!(...))`.
- **Files modified:** `crates/sqlx-admin-core/src/error.rs`
- **Verification:** `cargo test -p sqlx-admin-core` → 38 + 3 pass; clippy clean
- **Committed in:** `a7fb14e`

---

**Total deviations:** 1 auto-fixed (1 missing critical link)
**Impact on plan:** No behavior change; the plan-level key link is now satisfied.

## Issues Encountered

- The pre-commit hook (lefthook: typos, rustfmt, clippy) rejects a non-compiling commit, so the classic "tests reference not-yet-existing variants" RED is impossible to commit. The RED commit therefore adds the six variant shapes with temporary fallback arms, and the matrix fails on real assertions instead of a compile error.
- `gsd_run check tdd-red-evidence` reports `INVALID_RED (invalid_record)` by construction for Rust libtest (documented above and in tdd.md).
- The protected-branch probe reports `main` as protected while the project sets `git.branching_strategy: "none"`; the sequential executor committed on `main` as dispatched, same as plans 01-01/01-02/01-03.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- CORE-02 is complete: the error type is final in shape, so later phases add handlers and log the `Database`/`Internal` payloads instead of reshaping the enum.
- Plan 01-05 can now exercise the dispatcher/DTO matrix against the full taxonomy; Phase 2 adapters only need to convert `AdminResponse`.

## Self-Check: PASSED
