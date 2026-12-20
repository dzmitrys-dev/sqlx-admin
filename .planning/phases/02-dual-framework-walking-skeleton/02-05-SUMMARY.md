---
phase: 02-dual-framework-walking-skeleton
plan: 05
subsystem: adapter
tags: [rust, actix-web, http, adapter, e2e, deny]

# Dependency graph
requires:
  - phase: 02-dual-framework-walking-skeleton
    plan: 01
    provides: "AdminConfig::strip_mount, AdminRequest::new, ResponseBody::into_bytes, the shared Case table, Observed normalizer, core_response oracle and assert_matches_core"
provides:
  - "AdminPanelActixExt::into_actix_scope - the Actix-web 4 mount API (web::scope + Data + PayloadConfig + default_service)"
  - "The http 0.2 -> 1.x request/response boundary confined to the Actix adapter (D-10)"
  - "actix-web (default features off) in [workspace.dependencies]"
  - "Documented http/syn duplicate skips in deny.toml"
  - "crates/sqlx-admin-e2e/tests/actix.rs - the Actix run of the shared table"
affects: ["02-03 parity matrix", "02-04 docs", "Phase 6 demos"]

# Actuals (#2632) - same estimateTokens scale (chars/4) as the plan estimate.
# 29701 diff characters over the seven committed files.
actuals:
  tokens: 7425
  tasks: 1
  commits: 1
plan_head_before: 75a0ec5e5bbc9fee61a84a5deb367fd124148a47
plan_head_after: 23c9d8ae1349355e9470283d2f51d9981895db9a

# Tech tracking
tech-stack:
  added: ["actix-web 4 (default features off)"]
  patterns:
    - "Actix boundary: http 0.2 types are converted with validating constructors (from_bytes, as_str().parse(), from_u16) and never cross into core"
    - "One mount API shape for both adapters: a local extension trait on AdminPanel returns the already-mounted framework object"

key-files:
  created:
    - crates/sqlx-admin-e2e/tests/actix.rs
  modified:
    - Cargo.toml
    - Cargo.lock
    - deny.toml
    - crates/sqlx-admin-actix/Cargo.toml
    - crates/sqlx-admin-actix/src/lib.rs
    - crates/sqlx-admin-e2e/Cargo.toml

key-decisions:
  - "Header conversion goes through the 1.x validating constructors (HeaderName/HeaderValue::from_bytes) with append for duplicates; an invalid entry is skipped, never forwarded"
  - "The Actix response status is rebuilt with http 0.2 StatusCode::from_u16 and falls back to 500 - no as casts, so the arithmetic/as_conversions lints stay denied"
  - "The unparsable-method branch is the only error the adapter names itself (AdminError::BadRequest); every other failure goes through error.into_response (D-14)"
  - "actix-web is a workspace dependency with default features off: defaults pull h2 and cookie with RustSec advisories (RESEARCH Pitfall 6)"
  - "The non-None AdminActor path is compile-verified only: actix-web 4.24 TestRequest exposes no request-extension injection, so every E2E case covers the None default (D-11)"

patterns-established:
  - "Both adapters stay symmetric: into_axum_router/into_actix_scope consume the panel, normalize the base through AdminConfig and mount at exactly that prefix"
  - "Framework-native test code normalizes into Observed and defers every expectation to assert_matches_core - the oracle is never re-implemented per adapter"

requirements-completed: [ADAPT-02, ADAPT-03]

coverage:
  - id: D1
    description: "The Actix-web adapter mounts the panel through the extension trait and converts http 0.2 request parts into core http 1.x DTOs and back, without owning any policy"
    requirement: ADAPT-02
    verification:
      - kind: integration
        ref: "crates/sqlx-admin-e2e/tests/actix.rs#actix_matches_core_for_every_case_and_prefix"
        status: pass
      - kind: other
        ref: "cargo clippy -p sqlx-admin-actix --all-targets --all-features -- -D warnings"
        status: pass
    human_judgment: false
  - id: D2
    description: "The same shared request table runs unchanged against the Actix adapter and is compared with AdminPanel::handle as the oracle, under the same two prefixes as the Axum run"
    requirement: ADAPT-03
    verification:
      - kind: integration
        ref: "crates/sqlx-admin-e2e/tests/actix.rs#actix_matches_core_for_every_case_and_prefix"
        status: pass
    human_judgment: false

# Metrics
duration: 4 min
completed: 2026-12-20
status: complete
---

# Phase 2 Plan 5: Actix Walking Skeleton Summary

**GET / mounted at the root and at /admin answers identically through the Actix-web adapter and `AdminPanel::handle`, with the http 0.2 -> 1.x boundary confined to the adapter and the http/syn duplicate policy documented in deny.toml.**

## Performance

- **Duration:** 4 min
- **Started:** 2026-12-20T17:25:17Z
- **Completed:** 2026-12-20T17:29:17Z
- **Tasks:** 1
- **Files modified:** 7

## Accomplishments

- `[workspace.dependencies]` gained `actix-web = { version = "4", default-features = false }` in alphabetical position: default features pull `h2` and `cookie` with RustSec advisories, and features are additive, so an embedding app with defaults loses nothing.
- `deny.toml` `[bans].skip` now documents the `http` (axum/tower 1.x vs actix-http/actix-router 0.2) and `syn` (proc-macro host deps) duplicates; `multiple-versions` stays `deny` and `cargo deny check` passes.
- `sqlx-admin-actix` depends only on `actix-web`, `http` (the D-10 boundary types), test-only `tokio` and the core path dep. `AdminPanelActixExt::into_actix_scope` normalizes the base path, writes it into the panel, and returns `web::scope(normalized).app_data(Data::new(panel)).app_data(PayloadConfig::new(MAX_BODY_BYTES)).default_service(web::to(handle))`.
- The handler reads the full `req.path()` and strips the mount with the shared `AdminConfig::strip_mount`, parses the method into http 1.x (unparsable -> typed 400), maps an empty query to `None`, converts headers with validating constructors (duplicates preserved), reads `AdminActor` from extensions (default `None`), then dispatches and converts the response back (status via `from_u16`, headers appended, cookies as separate `Set-Cookie`, body via `ResponseBody::into_bytes`).
- `crates/sqlx-admin-e2e/tests/actix.rs` runs the unchanged shared table through `actix_web::test::{init_service, call_service, read_body}` with `#[tokio::test]` for `["", "/admin"]` and asserts against the same core oracle as the Axum run.
- Plan-level verification all green: `cargo test -p sqlx-admin-e2e --test actix`, `cargo clippy -p sqlx-admin-actix --all-targets --all-features -- -D warnings`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, `cargo fmt --all --check`, `cargo test --workspace --all-features`, `cargo deny check`, `cargo audit` and the framework-free core tree guard.

## Task Commits

Each task was committed atomically:

1. **Task 1: End-to-end GET / through the Actix-web adapter, same suite unchanged** - `23c9d8a` (feat)

**Plan metadata:** `docs(02-05): complete Actix walking skeleton plan` (commit follows this SUMMARY)

## Files Created/Modified

- `Cargo.toml` - workspace dependency `actix-web` (default features off)
- `Cargo.lock` - generated by cargo (never hand-edited)
- `deny.toml` - documented `http` and `syn` skip entries
- `crates/sqlx-admin-actix/Cargo.toml` - actix-web, http, core (path), test-only tokio
- `crates/sqlx-admin-actix/src/lib.rs` - extension trait, scope mount, handler, http 0.2 -> 1.x request/response conversion
- `crates/sqlx-admin-e2e/Cargo.toml` - actix-web and the Actix adapter as dev-dependencies
- `crates/sqlx-admin-e2e/tests/actix.rs` - Actix parity test over the shared table

## Decisions Made

- The handler keeps the plan's extractor order `(HttpRequest, web::Bytes, web::Data<AdminPanel>)`; the probe verified it works, and the payload extractor reads the body before any other extraction touches it.
- The 1.x and 0.2 header types are distinguished by import aliases (`HeaderMap` vs `ActixHeaderMap`, ...) rather than re-implementing any conversion logic.
- The test imports `HeaderMap` from `actix_web::http::header` (Actix re-exports http 0.2 there; `actix_web::http::HeaderMap` does not exist).

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered

- `actix_web::http::HeaderMap` is not a re-export; the type lives at `actix_web::http::header::HeaderMap`. The test import was corrected (one compile error, fixed before the commit).
- `cargo fmt --all --check` flagged one over-long line in the adapter; `cargo fmt --all` re-wrapped it (no behavior change).
- `gsd_run` is not a shell command in this environment; the GSD state commands run through the `gsd` tool namespace (same note as the Phase 1 and 02-01/02-02 plans).
- The protected-branch probe reports `main` as protected while the project sets `git.branching_strategy: "none"` and this executor was dispatched sequentially on the main working tree; the commit landed on `main` as dispatched (same note as 02-01).
- Per the plan's note: `TestRequest` exposes no request-extension injection in actix-web 4.24, so the non-None `AdminActor` path is compile-verified only; every E2E case covers the `None` default (D-11).
- Untracked pre-existing `.planning/intel/` and `.planning/state.json` were left untouched.

## Threat Flags

None - no new network, auth or file-access surface beyond the plan's threat model. T-02-08 is mitigated by the validating-constructor conversions and T-02-09 by the typed 400 for an unparsable method, the `PayloadConfig` body cap and the no-unwrap style.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- Both adapters now answer the shared table identically; 02-03 can extend `cases()` and the prefix list without touching either adapter test.
- 02-04 can document the Actix mount snippet: `App::new().service(admin.into_actix_scope("/admin"))`.
- ADAPT-02 and ADAPT-03 are declared by this plan; ADAPT-03 is shared with 02-01/02-03, so REQUIREMENTS.md is updated only by the shared-ID gate.

---

*Phase: 02-dual-framework-walking-skeleton*
*Completed: 2026-12-20*

## Self-Check: PASSED

- `crates/sqlx-admin-e2e/tests/actix.rs` exists on disk
- `crates/sqlx-admin-actix/src/lib.rs` carries `AdminPanelActixExt`
- `23c9d8a` is an ancestor of HEAD
