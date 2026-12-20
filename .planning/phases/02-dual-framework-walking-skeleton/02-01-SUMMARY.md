---
phase: 02-dual-framework-walking-skeleton
plan: 01
subsystem: adapter
tags: [rust, axum, http, adapter, e2e, harness]

# Dependency graph
requires:
  - phase: 01-workspace-foundation-core-contract
    provides: "AdminPanel::handle dispatcher, owned AdminRequest/AdminResponse DTOs, typed AdminError with into_response, route grammar and the normalizing AdminConfig base path"
provides:
  - "AdminConfig::strip_mount - the segment-boundary-safe mount prefix stripper"
  - "AdminRequest::new, parse_cookie_pairs and MAX_BODY_BYTES in core"
  - "ResponseBody::into_bytes - one body-to-bytes mapping for every adapter"
  - "AdminPanelAxumExt::into_axum_router - the Axum 0.8 mount API (nest_service + OriginalUri)"
  - "sqlx-admin-e2e - shared Case table, Observed normalizer, core_response oracle and assert_matches_core"
affects: ["02-02 query-preserving redirect", "02-03 parity matrix", "02-04 docs", "02-05 Actix adapter", "Phase 3 UI", "Phase 6 demos"]

# Actuals (#2632) - same estimateTokens scale (chars/4) as the plan estimate.
# 33884 diff characters over the ten committed files.
actuals:
  tokens: 8471
  tasks: 1
  commits: 1
plan_head_before: bc3fa1e492b5a68f6ee09e62333951eb661c8804
plan_head_after: 0e58de9d1ce0a4cee4e59fa5be87fea3b9fcc1de

# Tech tracking
tech-stack:
  added: ["axum 0.8", "tower 0.5 (util)", "tokio 1 (macros, rt)"]
  patterns:
    - "Extension-trait mount: a local trait on AdminPanel returns the already-mounted framework object"
    - "One request table in the e2e lib; each adapter test only normalizes native responses and compares them with the core oracle"

key-files:
  created:
    - crates/sqlx-admin-e2e/Cargo.toml
    - crates/sqlx-admin-e2e/src/lib.rs
    - crates/sqlx-admin-e2e/tests/axum.rs
  modified:
    - Cargo.toml
    - Cargo.lock
    - crates/sqlx-admin-core/src/config.rs
    - crates/sqlx-admin-core/src/request.rs
    - crates/sqlx-admin-core/src/response.rs
    - crates/sqlx-admin-axum/Cargo.toml
    - crates/sqlx-admin-axum/src/lib.rs

key-decisions:
  - "Mount with Router::nest_service, not Router::nest: nest misses the trailing-slash URL /admin/ while Actix's scope matches it; the deviation from D-03's literal wording is documented in the module docs"
  - "The Axum handler reads OriginalUri and strips it with AdminConfig::strip_mount: StripPrefix collapses a double slash at the mount boundary, which Actix does not (RESEARCH Pitfall 3)"
  - "Cargo rejects `version.workspace = true` inside a dependency entry (cargo 1.98: `invalid type: map, expected a string`), so both local path dependencies carry the literal workspace version 0.0.1"
  - "core_response returns Observed, not Result: the oracle does no fallible work and clippy::unnecessary_wraps is denied through -D warnings; only the adapter round-trip in the test stays fallible"
  - "Commits landed on main: the project sets git.branching_strategy none and this executor was dispatched sequentially on the main working tree (same note as the Phase 1 plans)"

patterns-established:
  - "Adapters never match AdminError variants: Ok(response) converts, Err(error) goes through into_response (D-14)"
  - "Core status and headers pass through verbatim in the Axum adapter; cookies are appended as separate Set-Cookie headers via HeaderValue::from_str, invalid values skipped (D-12)"
  - "Shared e2e helpers live in the crate lib (never tests/common) and return values instead of unwrapping (RESEARCH Pitfall 13)"

requirements-completed: [ADAPT-01, ADAPT-03]

coverage:
  - id: D1
    description: "Core translation helpers: strip_mount, AdminRequest::new, parse_cookie_pairs, MAX_BODY_BYTES and ResponseBody::into_bytes"
    verification:
      - kind: unit
        ref: "crates/sqlx-admin-core/src/{config,request,response}.rs inline test modules (5 + 5 + 4 new cases)"
        status: pass
    human_judgment: false
  - id: D2
    description: "The Axum adapter mounts the panel through the extension trait and converts request/response without owning any policy"
    requirement: ADAPT-01
    verification:
      - kind: integration
        ref: "crates/sqlx-admin-e2e/tests/axum.rs#axum_matches_core_for_every_case_and_prefix"
        status: pass
      - kind: other
        ref: "cargo clippy -p sqlx-admin-axum --all-targets --all-features -- -D warnings"
        status: pass
    human_judgment: false
  - id: D3
    description: "One framework-neutral request table runs unchanged against the Axum adapter and is compared with AdminPanel::handle as the oracle"
    requirement: ADAPT-03
    verification:
      - kind: integration
        ref: "crates/sqlx-admin-e2e/tests/axum.rs#axum_matches_core_for_every_case_and_prefix"
        status: pass
    human_judgment: false

# Metrics
duration: 8 min
completed: 2026-12-20
status: complete
---

# Phase 2 Plan 1: Axum Walking Skeleton Summary

**GET / mounted at the root and at /admin answers identically through the Axum adapter and `AdminPanel::handle`, backed by core translation helpers and a shared parity harness in `sqlx-admin-e2e`.**

## Performance

- **Duration:** 8 min
- **Started:** 2026-12-20T17:05:33Z
- **Completed:** 2026-12-20T17:13:24Z
- **Tasks:** 1
- **Files modified:** 10

## TDD Gate Compliance

This is a `type="tracer"` task, not a `type: tdd` plan, but the task action mandates a RED start; it was captured:

- **RED:** `cargo test -p sqlx-admin-e2e --test axum` before the adapter existed - exit 101 with `error[E0432]: unresolved import sqlx_admin_axum::AdminPanelAxumExt` and `error[E0599]: no method named into_axum_router found for struct AdminPanel`. Full log kept at `/tmp/opencode/02-01-red.log` (outside the repo; this SUMMARY is the durable record).
- **GREEN:** the same command after the adapter - 1 passed, 0 failed.
- **REFACTOR:** `cargo fmt --all` normalized two line wraps; no behavior change.

## Accomplishments

- `[workspace.dependencies]` gained `axum = "0.8"`, `tokio = { version = "1", features = ["macros", "rt"] }` and `tower = { version = "0.5", features = ["util"] }`, alphabetically placed; `[workspace.lints]` is untouched.
- Core translation helpers (D-09) with unit tests: `AdminConfig::strip_mount` (segment-boundary safe: `/administrator` is not under `/admin`; the mount root and `/admin/` both map to `/`; a double slash after the mount is preserved), `AdminRequest::new` (six arguments, derives cookies), `parse_cookie_pairs` (all Cookie headers, trims, skips malformed fragments, never unwraps) and `MAX_BODY_BYTES = 262_144`, plus `ResponseBody::into_bytes` (one wildcard arm covers `Empty` and future variants, avoiding `match_same_arms`).
- `sqlx-admin-axum` now depends only on `axum`, test-only `tower`/`tokio` and the core path dep: `AdminPanelAxumExt::into_axum_router` normalizes the base path, writes it into the panel, mounts via `nest_service` (empty base returns the inner router - nesting at the root panics), and the fallback handler reads `OriginalUri`, builds the `AdminRequest` with `MAX_BODY_BYTES`-capped body and `AdminActor` from extensions, and converts `AdminResponse` verbatim.
- New unpublished `crates/sqlx-admin-e2e` (picked up by `members = ["crates/*"]`): `Case`, `cases()`, `Observed` (`Debug, PartialEq, Eq`), `core_response` and `assert_matches_core`, plus `tests/axum.rs` running the table through `tower::ServiceExt::oneshot` for `["", "/admin"]` and comparing each response with the core oracle.
- Plan-level verification all green: `cargo test --workspace --all-features`, `cargo fmt --all --check`, `cargo clippy --all-targets --all-features -- -D warnings`, the framework-free core tree guard, `cargo deny check` and `cargo audit`.

## Task Commits

Each task was committed atomically:

1. **Task 1: End-to-end GET / through the Axum adapter and the shared suite** - `0e58de9` (feat)

**Plan metadata:** `docs(02-01): complete Axum walking skeleton plan` (commit follows this SUMMARY)

## Files Created/Modified

- `Cargo.toml` - workspace dependencies `axum`, `tokio`, `tower`
- `Cargo.lock` - generated by cargo (never hand-edited)
- `crates/sqlx-admin-core/src/config.rs` - `AdminConfig::strip_mount` + 5 tests
- `crates/sqlx-admin-core/src/request.rs` - `MAX_BODY_BYTES`, `AdminRequest::new`, `parse_cookie_pairs` + 5 tests
- `crates/sqlx-admin-core/src/response.rs` - `ResponseBody::into_bytes` + 4 tests
- `crates/sqlx-admin-axum/Cargo.toml` - axum, core (path), test-only tower/tokio
- `crates/sqlx-admin-axum/src/lib.rs` - extension trait, mount, handler, response conversion
- `crates/sqlx-admin-e2e/Cargo.toml` - unpublished e2e member
- `crates/sqlx-admin-e2e/src/lib.rs` - shared harness
- `crates/sqlx-admin-e2e/tests/axum.rs` - Axum parity test

## Decisions Made

- `nest_service` over `nest` (trailing-slash parity with Actix), documented in the adapter module docs as the deviation from D-03's literal wording.
- `OriginalUri` + `strip_mount` instead of the stripped `uri.path()` (Pitfall 3).
- Literal `version = "0.0.1"` beside each local `path` dependency - Cargo has no per-field workspace inheritance.
- `core_response` is infallible; `assert_matches_core` keeps the `Result` so the test propagates the only fallible step (the adapter round-trip).

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] `version.workspace = true` is invalid inside a dependency entry**
- **Found during:** Task 1 (e2e crate manifest)
- **Issue:** `sqlx-admin-core = { path = "...", version.workspace = true }` fails manifest parsing on cargo 1.98 with `invalid type: map, expected a string`; the dotted `[dependencies.sqlx-admin-core] version.workspace = true` form fails identically (verified in a scratch workspace).
- **Fix:** literal `version = "0.0.1"` next to `path`, with a comment to bump it together with `[workspace.package]`.
- **Files modified:** `crates/sqlx-admin-e2e/Cargo.toml`, `crates/sqlx-admin-axum/Cargo.toml`
- **Verification:** `cargo metadata`, `cargo test` and `cargo clippy` parse and build both manifests.
- **Committed in:** `0e58de9` (task commit)

**2. [Rule 3 - Blocking] `core_response` cannot return `Result` under `-D warnings`**
- **Found during:** Task 1 (e2e harness)
- **Issue:** the planned signature `Result<Observed, Box<dyn Error>>` never returns `Err`, so `clippy::unnecessary_wraps` (pedantic, warned by the workspace policy and denied by `-D warnings`) rejects it.
- **Fix:** return `Observed` directly; `assert_matches_core` still returns `Result<(), String>`, so the test keeps `?` on the only fallible path.
- **Files modified:** `crates/sqlx-admin-e2e/src/lib.rs`
- **Verification:** `cargo clippy -p sqlx-admin-e2e --all-targets --all-features -- -D warnings` is clean.
- **Committed in:** `0e58de9` (task commit)

---

**Total deviations:** 2 auto-fixed (2 blocking)
**Impact on plan:** both are mechanical adaptations to the toolchain; the plan's architecture and tests are unchanged.

## Issues Encountered

- `gsd_run` is not a shell command in this environment; state and roadmap updates go through the `gsd` tool namespace (same note as the Phase 1 plans).
- The protected-branch probe reports `main` as protected while the project sets `git.branching_strategy: "none"`; the sequential executor committed on `main` as dispatched.
- Untracked pre-existing `.planning/intel/` and `.planning/state.json` were left untouched.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- The Axum half of the walking skeleton is proven end-to-end; 02-05 mirrors it for Actix.
- 02-02's query-preserving redirect only appends a `/users/?page=2` entry to `cases()` - the adapter and harness need no change.
- 02-03 extends the table and the prefix list; the `Observed` derives already allow direct Axum-vs-Actix comparison.
- ADAPT-01 and ADAPT-03 hold for the single case on Axum; ADAPT-02 follows in 02-05 and the full matrix in 02-03.

---
*Phase: 02-dual-framework-walking-skeleton*
*Completed: 2026-12-20*

## Self-Check: PASSED
