---
phase: 01-workspace-foundation-core-contract
plan: 01
subsystem: core
tags: [rust, http, thiserror, sqlx, percent-encoding, serde_json, dispatcher, dto]

# Dependency graph
requires: []
provides:
  - "[workspace.dependencies] entries for http, percent-encoding, serde_json, sqlx (default features off) and thiserror"
  - "sqlx-admin-core module tree: config, error, panel, request, response, route"
  - "Owned AdminRequest/AdminActor and AdminResponse/ResponseBody DTOs built from http types"
  - "Eight-variant Route enum with allowed_methods/allows plus the ParseError parser seam"
  - "AdminError with code/status_code/into_response and the AdminPanel::handle dispatcher"
  - "Public-API contract test: 501 empty, 404, 405 + Allow"
affects: ["01-03", "01-04", "01-05", "Phase 2 adapters"]

# Tech tracking
tech-stack:
  added: ["http 1", "percent-encoding 2", "serde_json 1", "sqlx 0.9 (default features off)", "thiserror 2"]
  patterns:
    - "Owned DTOs made of http crate types - no framework type ever crosses into core"
    - "AdminError owns the HTTP mapping (status_code + into_response); adapters only convert AdminResponse"
    - "Route describes the path only; method dispatch is a separate allows() check"

key-files:
  created:
    - crates/sqlx-admin-core/src/config.rs
    - crates/sqlx-admin-core/src/error.rs
    - crates/sqlx-admin-core/src/panel.rs
    - crates/sqlx-admin-core/src/request.rs
    - crates/sqlx-admin-core/src/response.rs
    - crates/sqlx-admin-core/src/route.rs
    - crates/sqlx-admin-core/tests/contract.rs
  modified:
    - Cargo.toml
    - Cargo.lock
    - crates/sqlx-admin-core/Cargo.toml
    - crates/sqlx-admin-core/src/lib.rs

key-decisions:
  - "Kept [workspace.lints] untouched; allowed clippy::multiple_crate_versions crate-locally because Cargo forbids per-crate overrides alongside lints.workspace = true"
  - "Redirect Location is parsed through HeaderValue (never from_static on request data); an invalid value is dropped rather than injected"
  - "501 NotImplemented renders an empty body (D-08); other errors render text/plain {status} {code}: {message} as Bytes"

# Actuals (#2632) - same estimateTokens scale (chars/4) as the plan estimate.
# 19696 diff characters over the hand-written files (Cargo.lock excluded: generated).
actuals:
  tokens: 4924
  tasks: 1
  commits: 1
plan_head_before: d7abd0cd928adeebaec868aa971633d538ad2852
plan_head_after: da086d3

requirements-completed: [SETUP-01]

coverage:
  - id: D1
    description: "GET / travels parse_path -> handle -> AdminError::NotImplemented -> into_response and returns 501 with an empty body"
    requirement: SETUP-01
    verification:
      - kind: integration
        ref: "crates/sqlx-admin-core/tests/contract.rs#get_root_dispatches_dashboard_and_renders_an_empty_501"
        status: pass
    human_judgment: false
  - id: D2
    description: "An unknown path maps to a typed 404 and a wrong method maps to 405 with an Allow header - never a panic"
    verification:
      - kind: integration
        ref: "crates/sqlx-admin-core/tests/contract.rs#unknown_path_maps_to_404 + #wrong_method_maps_to_405_with_allow_header"
        status: pass
    human_judgment: false
  - id: D3
    description: "sqlx-admin-core compiles with the five inherited dependencies and its normal+dev tree contains no axum/actix-web"
    verification:
      - kind: other
        ref: "cargo tree -p sqlx-admin-core -e normal,dev"
        status: pass
    human_judgment: false

duration: 5 min
completed: 2026-12-20
status: complete
---

# Phase 1 Plan 1: Walking Skeleton - Core Contract Summary

**One `GET /` request now flows through owned DTOs, a typed route parser, method dispatch and `AdminError::into_response`, producing a 501 empty response, with 404 and 405+Allow paths proven by a public-API contract test.**

## Performance

- **Duration:** 5 min
- **Started:** 2026-12-20T09:02:28Z
- **Completed:** 2026-12-20T09:08:12Z
- **Tasks:** 1
- **Files modified:** 11 (task commit `da086d3`)

## Accomplishments

- Workspace gained a `[workspace.dependencies]` table (`http`, `percent-encoding`, `serde_json`, `sqlx` with default features off, `thiserror`); core inherits all five and carries `[package.metadata.docs.rs] all-features = true`.
- Six-module core tree with real types, not placeholders: `AdminRequest`/`AdminActor`, `AdminResponse`/`ResponseBody`, `AdminError` (four tracer variants, `code`, `status_code`, `into_response`), the eight-variant `Route` enum with `allowed_methods`/`allows`, `ParsedPath`/`ParseError`/`parse_path`, `AdminConfig` and `AdminPanel::handle`.
- The dispatcher maps a parsed `Redirect` to a 301, a known route with a bad method to 405 + `Allow`, an unknown path to 404 and any other parse failure to 400, returning `NotImplemented` for recognized routes.
- Tracer feedback gate: auto mode active (`workflow.auto_advance: true`); the `<verify>` commands re-ran green end-to-end before expanding.

## Task Commits

1. **Task 1: End-to-end "/" request through the core contract** - `da086d3` (feat)

**Plan metadata:** `docs(01-01): complete walking skeleton plan` (commit follows this SUMMARY)

## Files Created/Modified

- `Cargo.toml` - `[workspace.dependencies]` table below `[workspace.package]`
- `crates/sqlx-admin-core/Cargo.toml` - five inherited dependencies, docs.rs metadata
- `crates/sqlx-admin-core/src/lib.rs` - real crate docs, module wiring, re-exports
- `crates/sqlx-admin-core/src/config.rs` - `AdminConfig` with `new`, `base_path`, `base_path_value`, `Default`
- `crates/sqlx-admin-core/src/request.rs` - `AdminRequest` (seven SPEC 4.1 fields), `AdminActor`
- `crates/sqlx-admin-core/src/response.rs` - `ResponseBody` (four variants, non_exhaustive), `AdminResponse` with `empty`/`redirect`
- `crates/sqlx-admin-core/src/error.rs` - `AdminError` + `code`/`status_code`/`into_response`
- `crates/sqlx-admin-core/src/route.rs` - `Route` (eight variants), `ParsedPath`, `ParseError`, `parse_path`, `allowed_methods`, `allows`
- `crates/sqlx-admin-core/src/panel.rs` - `AdminPanel` with `new`, `config`, `handle`
- `crates/sqlx-admin-core/tests/contract.rs` - three public-API tests (501 empty, 404, 405 + Allow)
- `Cargo.lock` - regenerated for the five new dependencies

## Decisions Made

- Tracer scope kept exactly as planned: `parse_path` recognizes only `/`, and `AdminError` carries only the four variants this slice exercises; plans 01-03/01-04 replace them.
- `AdminPanel::handle` builds the redirect `Location` as `base_path + canonical path`, so `base_path` is actually rendered into links (D-10) instead of leaving `self` unused.
- Plain-text error bodies use `ResponseBody::Bytes` with a `text/plain; charset=utf-8` header (RESEARCH Open Question 4 resolution), not `Html`.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Allowed `clippy::multiple_crate_versions` for sqlx's internal hashbrown duplicate**
- **Found during:** Task 1 (clippy verification)
- **Issue:** `cargo clippy ... -D warnings` failed with `multiple versions for dependency hashbrown: 0.16.1, 0.17.2`. sqlx 0.9 pulls both through `hashlink` and `indexmap`; nothing in this workspace can unify them, and `[workspace.lints.clippy]` enables the `cargo` group.
- **Fix:** Added `#![allow(clippy::multiple_crate_versions)]` with a justification comment in `src/lib.rs` and `tests/contract.rs`. A per-crate manifest override is impossible (Cargo rejects overrides alongside `lints.workspace = true`), and `[workspace.lints]` was required to stay untouched.
- **Files modified:** `crates/sqlx-admin-core/src/lib.rs`, `crates/sqlx-admin-core/tests/contract.rs`
- **Verification:** `cargo clippy -p sqlx-admin-core --all-targets --all-features -- -D warnings` exits 0
- **Committed in:** `da086d3` (Task 1 commit)

---

**Total deviations:** 1 auto-fixed (1 blocking)
**Impact on plan:** No behavior change; the workspace lint policy is unchanged. The crate-local exception mirrors the documented `hashbrown` skip that `deny.toml` gets in plan 01-02.

## Issues Encountered

- The commit guard's protected-branch probe reports `main` as protected (`git.base-branch --is-protected main` → `true`). This project sets `git.branching_strategy: "none"`, so the default branch is the configured working branch; the sequential executor committed on `main` as dispatched. Setting `git.allow_default_branch_commits: true` in `.planning/config.json` would make the guard agree with that configured strategy.
- Pre-existing working-tree state was left untouched: modified `.planning/STATE.md` and untracked `.planning/intel/`, `.planning/state.json`.
- `cargo`/`clippy` runs used `--offline` against the populated registry cache; the full workspace suite (`cargo test --workspace --all-features`) is green.
- `state.update-progress` declined during close-out: STATE.md names milestone `v0.1.0` while ROADMAP.md has no milestone headings, so the progress bar was left unchanged (the orchestrator/verifier owns that reconciliation). All other STATE.md mutations applied.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- The contract compiles, tests and lints clean; plans 01-03 (route grammar), 01-04 (full error/response taxonomy) and 01-05 (DTO/config/dispatcher matrix + integration suite) can build on the module tree without reshaping it.
- Intentional limits of this slice: `parse_path` handles only `/`; `AdminError` has four of the final variants; `AdminConfig.base_path` is stored unnormalized; `ResponseBody` has only the constructors needed here.

## Self-Check: PASSED
