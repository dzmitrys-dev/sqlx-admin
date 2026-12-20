---
phase: 02-dual-framework-walking-skeleton
plan: 02
subsystem: core
tags: [rust, http, redirect, query-string, tdd]

# Dependency graph
requires:
  - phase: 01-workspace-foundation-core-contract
    provides: "AdminPanel::handle dispatcher, ParsedPath::Redirect with inline-query preservation, AdminResponse::redirect HeaderValue validation and the normalizing AdminConfig base path"
provides:
  - "Query-preserving 301 redirect in AdminPanel::handle: an adapter-shaped query survives canonicalization under any mount prefix"
  - "request_with_query test helper and the redirect regression matrix in panel::tests"
affects: ["02-03 parity matrix", "02-04 docs", "02-05 Actix adapter", "Phase 6 demos"]

# Actuals (#2632) - same estimateTokens scale (chars/4) as the plan estimate.
# 4358 diff characters over the one committed file.
actuals:
  tokens: 1090
  tasks: 2
  commits: 2
plan_head_before: 937e8995015c4cfc77186777f3c3d71fefbc0b2b
plan_head_after: c899e83ae3ec11f3689ccb95e9fc1be24ec5ae33

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "Append the adapter query only when it is non-empty and the canonical target has no inline '?': exactly one '?' in every Location"

key-files:
  created: []
  modified:
    - crates/sqlx-admin-core/src/panel.rs

key-decisions:
  - "The query rides on the Location, not on the parsed path: parse_path already canonicalizes an inline query, so handle only appends query_string when the target has no '?' of its own"
  - "An empty query string is treated exactly like None - a bare '?' never reaches the Location"
  - "The base path is prefixed after the query decision, so D-04 rendering and query preservation compose in one format! call"

patterns-established:
  - "Redirect Location = base_path + canonical path + at most one query, all through AdminResponse::redirect HeaderValue validation"

requirements-completed: [ADAPT-04]

coverage:
  - id: D1
    description: "A 301 redirect to a canonical path preserves the adapter-shaped query string and renders the base path before it"
    requirement: ADAPT-04
    verification:
      - kind: unit
        ref: "crates/sqlx-admin-core/src/panel.rs#panel::tests::{a_redirect_preserves_the_adapter_query_string,a_redirect_renders_the_base_path_before_the_query}"
        status: pass
      - kind: integration
        ref: "cargo test -p sqlx-admin-core --test contract"
        status: pass
    human_judgment: false
  - id: D2
    description: "An inline query is never duplicated, an inline query survives when no query_string is delivered, and an empty query string is ignored"
    verification:
      - kind: unit
        ref: "crates/sqlx-admin-core/src/panel.rs#panel::tests::{an_inline_query_is_never_duplicated,an_inline_query_survives_a_redirect_without_a_query_string,an_empty_query_string_is_ignored}"
        status: pass
    human_judgment: false

# Metrics
duration: 3 min
completed: 2026-12-20
status: complete
---

# Phase 2 Plan 2: Query-Preserving 301 Redirect Summary

**`AdminPanel::handle` now appends the adapter-delivered query string to a canonicalizing 301 Location exactly once - base path first - so pagination and filters survive redirects on both frameworks, proven by a five-case TDD matrix.**

## Performance

- **Duration:** 3 min
- **Started:** 2026-12-20T17:20:12Z
- **Completed:** 2026-12-20T17:23:00Z
- **Tasks:** 2 committed TDD phases (RED, GREEN) - REFACTOR had nothing to change
- **Files modified:** 1

## TDD Cycle

### RED

Test matrix added to `panel::tests` (commit `6798795`) with the `request_with_query` helper beside `request`:

| Case (path, query_string) | Expected Location | RED result |
|---|---|---|
| `/users/`, `Some("page=2")` | `/users?page=2` | FAILED - got `/users` |
| base `/admin`, `/users/`, `Some("page=2")` | `/admin/users?page=2` | FAILED - got `/admin/users` |
| `/users/?page=2`, `None` | `/users?page=2` | passed (already worked) |
| `/users/?page=2`, `Some("page=3")` | `/users?page=2` (no duplication) | passed (query was dropped) |
| `/users/`, `Some("")` | `/users` | passed (already worked) |

Actual failure output (`cargo test -p sqlx-admin-core panel::tests`, exit 101):

```text
running 13 tests
test panel::tests::a_redirect_renders_the_base_path_before_the_query ... FAILED
test panel::tests::a_redirect_preserves_the_adapter_query_string ... FAILED
...
---- panel::tests::a_redirect_renders_the_base_path_before_the_query stdout ----
assertion `left == right` failed
  left: "/admin/users"
 right: "/admin/users?page=2"
---- panel::tests::a_redirect_preserves_the_adapter_query_string stdout ----
assertion `left == right` failed
  left: "/users"
 right: "/users?page=2"

test result: FAILED. 11 passed; 2 failed; 0 ignored; 0 measured; 60 filtered out
```

Full log kept at `/tmp/opencode/02-02-red.log`; the evidence record is at `.gsd/tdd-evidence/02-02/red.json` (self-ignored).

**Semantic assessment:** valid RED - the suite compiled, 13 tests were discovered, and the two new adapter-query tests failed on the planned `Location` assertion (query dropped), not on a compile or setup error. The inline-query and empty-query cases are regression guards: they already pass and must stay green.

**Machine classifier:** `check tdd-red-evidence` returns `INVALID_RED (invalid_record, "Unsupported report format")` - the documented Rust known gap (#4379): `#[test]` lives in `src/*.rs` and cargo's console output is not a supported report format, so no report can authorize GREEN mechanically. The plan anticipated this and requires the semantic assessment above instead of faking a `tests/` path.

### GREEN

`handle` now destructures `query_string` and builds the redirect target in one place (commit `c899e83`):

```rust
let location = match query_string {
    Some(query) if !query.is_empty() && !to.contains('?') => format!("{to}?{query}"),
    _ => to,
};
Ok(AdminResponse::redirect(&format!(
    "{}{location}",
    self.config.base_path_value()
)))
```

The adapter query is appended once, only when non-empty and when the canonical target has no inline `?`; the base path is still prefixed and the final string still goes through `AdminResponse::redirect`'s `HeaderValue` validation (T-02-04). No adapter was touched.

### REFACTOR

None needed - the branch is six lines with no duplication; no refactor commit was made.

## Verification

- `cargo test -p sqlx-admin-core panel::tests` - 13 passed, 0 failed
- `cargo test -p sqlx-admin-core --test contract` - 6 passed, 0 failed
- `cargo clippy -p sqlx-admin-core --all-targets --all-features -- -D warnings` - clean
- `cargo fmt --all --check` - clean
- Commit order: `6798795` (test) then `c899e83` (fix)
- `git diff --name-only 937e899..HEAD` - only `crates/sqlx-admin-core/src/panel.rs`

## Task Commits

1. **RED: failing redirect query-preservation tests** - `6798795` (test)
2. **GREEN: query-preserving redirect branch** - `c899e83` (fix)

**Plan metadata:** `docs(02-02): complete query-preserving redirect plan` (commit follows this SUMMARY)

## Files Created/Modified

- `crates/sqlx-admin-core/src/panel.rs` - `query_string` destructuring, the single-`?` redirect target builder, `request_with_query` helper and five regression tests

## Decisions Made

- The query decision happens in `handle`, not in `parse_path`: the parser already owns the inline query, so the dispatcher only fills in the adapter-shaped one when the target has none.
- An empty query string is handled like `None` so a Location never ends in a bare `?`.

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered

- `gsd_run` is not a shell command in this environment; the GSD `query` commands run through the `gsd` tool (`gsd_invoke_command`), same note as the Phase 1 plans.
- The pre-commit hook rejected the RED commit on rustfmt; `cargo fmt --all` was applied, the file re-staged and the commit retried (normal hook handling, not a deviation).
- The protected-branch probe reports `main` as protected while the project sets `git.branching_strategy: "none"` and the executor was dispatched sequentially onto the main working tree; commits landed on `main` as dispatched (same note as 02-01).
- The machine RED-evidence classifier cannot read Rust's console output (documented known gap); the semantic assessment in the TDD Cycle section is the RED record.

## Threat Flags

None - no new network, auth or file-access surface; the redirect target keeps its existing `HeaderValue` validation.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- 02-03 can add a `/users/?page=2` case to the shared e2e table: both adapters already deliver `query_string`, so the Location now carries it under every prefix.
- ADAPT-04 is declared by 02-02, 02-03 and 02-04; it stays unmarked in REQUIREMENTS.md until its last declaring plan has a SUMMARY (shared-ID gate).

---

*Phase: 02-dual-framework-walking-skeleton*
*Completed: 2026-12-20*

## Self-Check: PASSED

- `crates/sqlx-admin-core/src/panel.rs` exists on disk
- `6798795` and `c899e83` are ancestors of HEAD
