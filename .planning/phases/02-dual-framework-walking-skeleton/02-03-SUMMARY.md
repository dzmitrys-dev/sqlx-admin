---
phase: 02-dual-framework-walking-skeleton
plan: 03
subsystem: test-support
tags: [rust, e2e, parity, axum, actix-web, loc-guard]

# Dependency graph
requires:
  - phase: 02-dual-framework-walking-skeleton
    plan: 01
    provides: "Case table, Observed normalizer, core_response oracle, assert_matches_core and the Axum mount"
  - phase: 02-dual-framework-walking-skeleton
    plan: 02
    provides: "Query-preserving 301 redirect in AdminPanel::handle"
  - phase: 02-dual-framework-walking-skeleton
    plan: 05
    provides: "AdminPanelActixExt::into_actix_scope and the Actix test runner"
provides:
  - "mount_prefixes() - the four-prefix mount matrix including the trailing-slash form"
  - "The full 19-case D-07 request table in sqlx-admin-e2e"
  - "crates/sqlx-admin-e2e/tests/parity.rs - direct Axum-vs-Actix-vs-core equality (D-06)"
  - "crates/sqlx-admin-{axum,actix}/tests/loc.rs - 500-line budget and logic-free guards"
affects: ["02-04 docs", "Phase 6 demos", "Phase 8 release hardening"]

# Actuals (#2632) - same estimateTokens scale (chars/4) as the plan estimate.
# 18834 diff characters over the six committed files.
actuals:
  tokens: 4709
  tasks: 2
  commits: 2
plan_head_before: d821318ba79fbd52bc3237a5eca22f48418d9a69
plan_head_after: 691119d4c5b8214cec2351ff4f938a315329b611

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "One table, four prefixes: URLs are built from AdminConfig-normalized prefixes, so /admin/ is proven equal to /admin instead of special-cased"
    - "Cross-adapter equality asserted directly (Axum == Actix == core) on top of each adapter-vs-core run"
    - "Guards measure only their own crate via include_str! and name every forbidden marker, never a workspace-wide check"

key-files:
  created:
    - crates/sqlx-admin-e2e/tests/parity.rs
    - crates/sqlx-admin-axum/tests/loc.rs
    - crates/sqlx-admin-actix/tests/loc.rs
  modified:
    - crates/sqlx-admin-e2e/src/lib.rs
    - crates/sqlx-admin-e2e/tests/axum.rs
    - crates/sqlx-admin-e2e/tests/actix.rs

key-decisions:
  - "The oracle never hardcodes an expected status: a Case is only (method, path, body) and core_response decides the answer, so the table cannot drift from the implementation it checks"
  - "The parity test duplicates the two framework runners instead of sharing them: the adapters are dev-dependencies of test targets only, so runners cannot live in the e2e lib"
  - "The Actix runner returns Vec<Observed> per prefix: actix_http::Request is not nameable from the e2e crate, so call_service stays inside one function with local inference"
  - "Manifest checks match whole tokens: 'tera' as a token never matches 'literal' in a comment"
  - "Forbidden source markers are matched on the lowercased source, so any casing is caught"

patterns-established:
  - "Guard mutation-checked, not assumed: appending '<div' to the Axum adapter fails axum_adapter_stays_logic_free; adding axum to core's dev-dependencies fails the core tree check"
  - "Every case runs under every prefix - a mount bug (trailing slash, double slash) fails the same table entry that a routing bug would"

requirements-completed: [ADAPT-01, ADAPT-02, ADAPT-03, ADAPT-04]

coverage:
  - id: D1
    description: "The identical 19-case table runs under four prefixes through both adapters and tests/parity.rs proves Axum == Actix == core for every pair"
    requirement: ADAPT-03
    verification:
      - kind: integration
        ref: "crates/sqlx-admin-e2e/tests/axum.rs#axum_matches_core_for_every_case_and_prefix"
        status: pass
      - kind: integration
        ref: "crates/sqlx-admin-e2e/tests/actix.rs#actix_matches_core_for_every_case_and_prefix"
        status: pass
      - kind: integration
        ref: "crates/sqlx-admin-e2e/tests/parity.rs#parity_axum_actix_and_core_agree_on_every_case_and_prefix"
        status: pass
    human_judgment: false
  - id: D2
    description: "The /users/?page=2 redirect keeps its query string under every mount prefix on both adapters (the 02-02 fix exercised end-to-end)"
    requirement: ADAPT-04
    verification:
      - kind: integration
        ref: "crates/sqlx-admin-e2e/tests/parity.rs#parity_axum_actix_and_core_agree_on_every_case_and_prefix (GET /users/?page=2)"
        status: pass
    human_judgment: false
  - id: D3
    description: "The Axum adapter source stays strictly under 500 lines and contains no HTML, SQL, template engine, routing policy or cross-framework dependency"
    requirement: ADAPT-01
    verification:
      - kind: integration
        ref: "crates/sqlx-admin-axum/tests/loc.rs#axum_adapter_stays_under_500_loc and axum_adapter_stays_logic_free"
        status: pass
    human_judgment: false
  - id: D4
    description: "The Actix-web adapter source stays strictly under 500 lines and contains no HTML, SQL, template engine, routing policy or cross-framework dependency"
    requirement: ADAPT-02
    verification:
      - kind: integration
        ref: "crates/sqlx-admin-actix/tests/loc.rs#actix_adapter_stays_under_500_loc and actix_adapter_stays_logic_free"
        status: pass
    human_judgment: false

# Metrics
duration: 6 min
completed: 2026-12-20
status: complete
---

# Phase 2 Plan 3: Full Parity Matrix and Adapter Size Guards Summary

**The complete 19-case request table now runs unchanged under four mount prefixes against both adapters, with tests/parity.rs asserting Axum == Actix == `AdminPanel::handle` directly, and both adapter crates carry mutation-checked guards for the 500-line budget and the logic-free rule.**

## Performance

- **Duration:** 6 min
- **Started:** 2026-12-20T17:35:18Z
- **Completed:** 2026-12-20T17:40:42Z
- **Tasks:** 2
- **Files modified:** 6

## Accomplishments

- `sqlx-admin-e2e` grew without changing the harness API: `mount_prefixes()` returns `["", "/admin", "/internal/db", "/admin/"]`, and `cases()` is now the full 19-case D-07 matrix - the eight routes, `/users/a%2Fb` (encoded slash), `/users?page=2` (query), `POST /` (405 + `Allow`), `POST /schema/refresh` (501), the three 301 redirects (`/users/`, `//users`, `/users/?page=2`), `/users/%ZZ` (400), `/nope/x/y/z` (404), `HEAD /users` and `OPTIONS /` (405 + `Allow`). Small `get`/`post`/`head`/`options` constructors keep each row one line; every expected value still comes from `core_response`.
- `tests/axum.rs` and `tests/actix.rs` now loop `mount_prefixes()` × `cases()` with URLs built from the NORMALIZED prefix (`AdminConfig::new().base_path(prefix).base_path_value()`): `"/admin/"` is mounted and requested exactly like `"/admin"`, proving normalization instead of accidentally producing `/admin//users`. No case is filtered, skipped or reordered per framework.
- `GET /` under the `/admin` mount requests `/admin/`, so the trailing-slash URL reaches the panel instead of a framework 404 - the `nest_service` decision from 02-01 is now regression-covered.
- New `tests/parity.rs` (D-06): for every prefix it runs the whole table through the Axum router (`tower::ServiceExt::oneshot`) AND the Actix service (`init_service`/`call_service`), normalizes both into `Observed`, and asserts each equals the other AND `core_response`. The two runners are duplicated on purpose because adapters are dev-dependencies of test targets only.
- New `tests/loc.rs` in both adapter crates: a strict `< 500` line budget over `include_str!("../src/lib.rs")`, plus a logic-free guard over source and manifest - no HTML markers, no SQL, no template engine, no `.route(`/`web::resource`/`web::route` routing policy, no `sqlx` dependency other than `sqlx-admin-core`, and no cross-framework dependency.
- Plan-level verification all green: `cargo test --workspace --all-features`, `cargo fmt --all --check`, `cargo clippy --all-targets --all-features -- -D warnings` and the framework-free core tree guard (`cargo tree -p sqlx-admin-core -e normal,dev` has no `axum`/`actix-web`).

## Task Commits

Each task was committed atomically:

1. **Task 1: Full request table over four mount prefixes, both frameworks** - `92727c6` (feat)
2. **Task 2: LOC guards for both adapter crates** - `691119d` (test)

**Plan metadata:** `docs(02-03): complete parity matrix plan` (commit follows this SUMMARY)

## Files Created/Modified

- `crates/sqlx-admin-e2e/src/lib.rs` - `mount_prefixes()`, the 19-case `cases()` table and its per-method constructors
- `crates/sqlx-admin-e2e/tests/axum.rs` - nested prefix × case loop, normalized URL construction
- `crates/sqlx-admin-e2e/tests/actix.rs` - the same nested loop through the Actix service
- `crates/sqlx-admin-e2e/tests/parity.rs` - both runners + the direct Axum/Actix/core triple assertion
- `crates/sqlx-admin-axum/tests/loc.rs` - ADAPT-01 size and D-02 logic-free guards
- `crates/sqlx-admin-actix/tests/loc.rs` - ADAPT-02 size and D-02 logic-free guards

## Decisions Made

- Expected values stay oracle-only: `Case` carries no status, so the table can never encode a wrong expectation that the adapters then have to match.
- The Actix runner is a per-prefix `Vec<Observed>` helper rather than a per-case generic function: `actix_http::Request` is not re-exported to the e2e crate, so the service bound cannot be written down; keeping `call_service` in one function lets inference do it.
- Manifest words are matched as tokens so a comment containing "literal" can never trip the "tera" template-engine check.

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered

- `gsd_run` is not a shell command in this environment; it resolves to `~/.config/opencode/gsd-core/bin/gsd_run`, added to `PATH` for the state and roadmap queries (same note as the Phase 1 and 02-01/02-02/02-05 plans).
- The protected-branch probe reports `main` as protected while the project sets `git.branching_strategy: "none"` and this executor was dispatched sequentially on the main working tree; the commits landed on `main` as dispatched (same note as 02-01).
- Untracked pre-existing `.planning/intel/` and `.planning/state.json` were left untouched.

## Threat Flags

None - the parity harness is the mitigation for T-02-05 (oracle-derived expectations, identical table for both frameworks, five-field normalizer), the LOC guard is T-02-06's accepted proxy, and no new dependency was added (T-02-SC untouched).

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- 02-04 can document the parity matrix and both guards; the counts it cites (19 cases × 4 prefixes × 2 adapters) come straight from the table.
- Later phases extend `cases()` and nothing else: both adapter tests and the parity test pick up new rows automatically.
- ADAPT-01..04 are all declared by this plan; the shared-ID gate decides when each is marked complete in REQUIREMENTS.md.

---

*Phase: 02-dual-framework-walking-skeleton*
*Completed: 2026-12-20*

## Self-Check: PASSED

- `crates/sqlx-admin-e2e/tests/parity.rs`, `crates/sqlx-admin-axum/tests/loc.rs` and `crates/sqlx-admin-actix/tests/loc.rs` exist on disk
- `92727c6` and `691119d` are ancestors of HEAD
