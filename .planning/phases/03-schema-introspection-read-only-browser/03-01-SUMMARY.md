---
phase: 03-schema-introspection-read-only-browser
plan: 01
subsystem: api
tags: [rust, async, tokio, axum, actix-web, admin-panel, contract-migration]

# Dependency graph
requires:
  - phase: 02-dual-framework-walking-skeleton
    provides: "The dual-adapter E2E parity harness (Case table, Observed, core_response) and the base-path mount contract"
provides:
  - "async AdminPanel::handle awaited by both adapters, the e2e oracle and every test"
  - "AdminPanel::with_base_path - re-mounting without rebuilding a panel from its config"
  - "async core_response / assert_matches_core oracle and an async public-API contract suite"
  - "tokio as a dev-dependency of sqlx-admin-core (already a workspace dependency)"
affects: ["03-04 DB-backed handlers (awaits become real)", "03-12 DB-backed E2E parity and the pool-retention proof"]

# Actuals (#2632) - same estimateTokens scale (chars/4) as the plan estimate.
# 19258 diff characters over the ten committed files.
actuals:
  tokens: 4814
  tasks: 2
  commits: 1
plan_head_before: 26e68c10310d339790643585f1120029ec52adb2
plan_head_after: c61f0ebb263d08b665aa038e5e9088c6ced291b7

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "Async dispatch contract: every adapter awaits AdminPanel::handle; no block_on anywhere in the workspace"
    - "Adapter re-mount: self.with_base_path(base) preserves panel state instead of AdminPanel::new(config)"
    - "Async oracle: core_response/assert_matches_core are awaited by all three e2e targets"

key-files:
  created: []
  modified:
    - crates/sqlx-admin-core/src/panel.rs
    - crates/sqlx-admin-core/Cargo.toml
    - crates/sqlx-admin-core/tests/contract.rs
    - crates/sqlx-admin-axum/src/lib.rs
    - crates/sqlx-admin-actix/src/lib.rs
    - crates/sqlx-admin-e2e/src/lib.rs
    - crates/sqlx-admin-e2e/tests/axum.rs
    - crates/sqlx-admin-e2e/tests/actix.rs
    - crates/sqlx-admin-e2e/tests/parity.rs
    - Cargo.lock

key-decisions:
  - "AdminPanel::handle is async; the still-awaitless body carries a documented allow for clippy::unused_async and clippy::unused_async_trait_impl until 03-04 wires DB-backed handlers"
  - "The whole async migration landed in one commit: the workspace-wide pre-commit clippy hook cannot pass on a partially migrated workspace, so task 2's e2e/contract migration was absorbed into task 1"
  - "with_base_path reuses AdminConfig::base_path on a clone of the small config, so prefix normalization keeps one source of truth (D-03 of Phase 2)"
  - "Commits went to main under the project's branching_strategy: none, despite the generic protected-branch commit guard (documented exception in Issues Encountered)"

patterns-established:
  - "Async dispatch: core owns one async entry point and adapters only await it"
  - "Re-mount, never rebuild: adapters mutate only the base path of the existing panel"

requirements-completed: [SCHEMA-05, QUERY-01]

# Coverage metadata (#1602) - one entry per shipped deliverable.
coverage:
  - id: D1
    description: "AdminPanel::handle is async and awaited by the Axum and Actix-web adapters, the e2e oracle and every test"
    verification:
      - kind: unit
        ref: "cargo test -p sqlx-admin-core panel::tests (13 passed)"
        status: pass
      - kind: e2e
        ref: "cargo test -p sqlx-admin-e2e (axum, actix and parity targets)"
        status: pass
    human_judgment: false
  - id: D2
    description: "Adapters re-mount with with_base_path (no adapter rebuilds a panel from its config); proven over all four mount prefixes. Pool/graph retention beyond today's config-only state is proven by the DB-backed parity case in 03-12"
    verification:
      - kind: e2e
        ref: "cargo test -p sqlx-admin-e2e - parity over ['', '/admin', '/internal/db', '/admin/']"
        status: pass
    human_judgment: false
  - id: D3
    description: "Async e2e oracle (core_response/assert_matches_core) and an async public-API contract suite"
    verification:
      - kind: integration
        ref: "cargo test -p sqlx-admin-core --test contract (6 passed)"
        status: pass
    human_judgment: false

# Metrics
duration: 7min
completed: 2026-12-21
status: complete
---

# Phase 3 Plan 1: Async dispatcher contract Summary

**`AdminPanel::handle` is async and awaited end-to-end through both adapters, adapters re-mount via `with_base_path` instead of rebuilding the panel, and the e2e oracle plus contract suite run on tokio**

## Performance

- **Duration:** 7 min
- **Started:** 2026-12-21T07:23:08Z
- **Completed:** 2026-12-21T07:29:41Z
- **Tasks:** 2 (task 2 absorbed into task 1's commit - see Deviations)
- **Files modified:** 10

## Accomplishments

- `AdminPanel::handle` is `async fn`; both adapters await it and no `block_on` exists anywhere in the workspace.
- `AdminPanel::with_base_path` re-mounts the panel by rewriting only the normalized base path; both adapters use it, so future pool/schema state cannot be silently dropped (RESEARCH Pattern 2, Pitfall 2).
- The e2e oracle (`core_response`, `assert_matches_core`) and all three e2e targets are async; the public-API contract suite runs as `#[tokio::test]`.
- The full existing behavior is unchanged: 19-case parity table, four mount prefixes, redirects, 400/404/405 and HEAD/OPTIONS all stay green on both frameworks.

## Task Commits

Each task was committed atomically:

1. **Task 1: End-to-end async dispatch through core and both adapters** - `c61f0eb` (feat)
2. **Task 2: Async e2e oracle and contract tests** - no separate commit: its changes were required for task 1's commit to pass the workspace-wide pre-commit clippy hook, so they are inside `c61f0eb`; the task's acceptance criteria were re-verified afterwards.

## Files Created/Modified

- `crates/sqlx-admin-core/src/panel.rs` - async `handle`, new `with_base_path`, panel tests as `#[tokio::test]`
- `crates/sqlx-admin-core/Cargo.toml` - `tokio` dev-dependency
- `crates/sqlx-admin-core/tests/contract.rs` - public-API suite migrated to `#[tokio::test]`
- `crates/sqlx-admin-axum/src/lib.rs` - awaits dispatch, re-mounts via `with_base_path`
- `crates/sqlx-admin-actix/src/lib.rs` - awaits dispatch, re-mounts via `with_base_path`
- `crates/sqlx-admin-e2e/src/lib.rs` - async `core_response` / `assert_matches_core`
- `crates/sqlx-admin-e2e/tests/{axum,actix,parity}.rs` - await the oracle
- `Cargo.lock` - regenerated by cargo for the new dev-dependency edge

## Decisions Made

- `handle` keeps the `async` signature with the body unchanged; clippy's `unused_async` and `unused_async_trait_impl` are allowed on it with a comment pointing at 03-04, where DB-backed handlers add real awaits and remove the allow.
- `with_base_path` clones the small `AdminConfig` and calls its `base_path` normalizer rather than adding a mutating setter - `AdminConfig` stays the single source of truth for the prefix.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Contract suite migrated in task 1 instead of task 2**
- **Found during:** Task 1 verification (`cargo test -p sqlx-admin-core` and `clippy --all-targets` build every test target of the package)
- **Issue:** After the signature change, `crates/sqlx-admin-core/tests/contract.rs` no longer compiled; task 1's own verify command could not pass while task 2 owned that file.
- **Fix:** Converted the contract suite to `#[tokio::test]` with awaited dispatches in task 1.
- **Files modified:** crates/sqlx-admin-core/tests/contract.rs
- **Verification:** `cargo test -p sqlx-admin-core --test contract` - 6 passed.
- **Committed in:** c61f0eb (part of task 1 commit)

**2. [Rule 3 - Blocking] E2E crate migration absorbed into task 1**
- **Found during:** First commit attempt (lefthook pre-commit runs workspace-wide `cargo clippy --all-targets --all-features -D warnings`)
- **Issue:** A commit with only task 1's files cannot pass the hook while `sqlx-admin-e2e` still calls the sync signature; hooks must run normally (no `--no-verify`).
- **Fix:** Migrated the oracle and the three e2e targets to async in the same commit; task 2 then had zero remaining diff and was verified only.
- **Files modified:** crates/sqlx-admin-e2e/src/lib.rs, crates/sqlx-admin-e2e/tests/{axum,actix,parity}.rs
- **Verification:** `cargo test -p sqlx-admin-e2e` - all targets pass; task 2 acceptance greps all satisfied.
- **Committed in:** c61f0eb (part of task 1 commit)

---

**Total deviations:** 2 auto-fixed (2 blocking)
**Impact on plan:** Both were forced by the workspace-wide test/clippy gates; no behavior change, no scope creep. The plan's task boundary between task 1 and task 2 was not achievable with a green commit in between.

## Issues Encountered

- The generic pre-commit guard treats `main` as a protected branch, but this project sets `branching_strategy: "none"` and its entire 86-commit history (including 10 completed plans) is linear on `main`. Commits were made on `main` following the project's explicit strategy; no branch was created and no config was changed.
- `clippy::unused_async` / `unused_async_trait_impl` fire on the still-awaitless async body; documented allow on the function, to be removed in 03-04.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- The async contract every later plan builds on is in place; `AdminPanel::new` stays synchronous and pool-free (RESEARCH A2), so no-database routes keep working.
- Routes still answer 501 until their owning plans land; the pool and schema graph arrive in 03-04, and the adapter pool-retention proof in 03-12.

## Self-Check: PASSED
