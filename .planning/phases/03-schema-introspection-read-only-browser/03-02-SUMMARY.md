---
phase: 03-schema-introspection-read-only-browser
plan: 02
subsystem: testing
tags: [rust, postgresql, sqlx, test-harness, docker-compose, dependencies, deny-policy, time]

# Dependency graph
requires:
  - phase: 02-dual-framework-walking-skeleton
    provides: "The dual-adapter E2E harness and the async dispatch contract (completed by 03-01)"
provides:
  - "docker-compose.yml: ephemeral PostgreSQL 17 with healthcheck and a documented DATABASE_URL on port 5433"
  - "TestDb harness: unique schema per test, fixture SQL apply, explicit async teardown, clean skip without DATABASE_URL"
  - "The Phase 3 dependency stack in the workspace and core manifests (askama, mime_guess, rust-embed, rust_decimal, serde_urlencoded, uuid, time) with the sqlx postgres feature set and TLS off"
  - "A documented windows-link duplicate skip in deny.toml"
  - "The date layer on time (sqlx time feature) - chrono left the dependency tree"
affects: ["03-04 catalog introspection suites (grow tests/introspection.rs)", "03-06 date/time binding", "03-12 DB-backed E2E parity"]

# Actuals (#2632) - same estimateTokens scale (chars/4) as the plan estimate.
# 44359 diff characters over the eight committed files.
actuals:
  tokens: 11089
  tasks: 2
  commits: 3
plan_head_before: 6011e311dff98d80d5584c628a92c52c600ed3a2
plan_head_after: f64b5432d2ff58dc7e557495fe0cfcdb481d47c6

# Tech tracking
tech-stack:
  added:
    - "askama 0.16"
    - "mime_guess 2"
    - "rust-embed 8"
    - "rust_decimal 1"
    - "serde_urlencoded 0.7"
    - "uuid 1 (v4, serde)"
    - "time 0.3 (serde)"
  patterns:
    - "One schema per test: TestDb names it from the process id plus an AtomicU64 counter and drops it with DROP SCHEMA ... CASCADE in an explicit async teardown"
    - "Skip, never fail: a DB-backed test returns early with a stderr note when DATABASE_URL is unset or unreachable, so the no-DB run stays green"
    - "The test harness only ever connects to DATABASE_URL - never to a developer's real database"
    - "sqlx postgres features stay explicit and TLS stays off until a remote database is in scope"

key-files:
  created:
    - docker-compose.yml
    - crates/sqlx-admin-core/tests/support/mod.rs
    - crates/sqlx-admin-core/tests/introspection.rs
  modified:
    - Cargo.toml
    - crates/sqlx-admin-core/Cargo.toml
    - deny.toml
    - SPEC.md
    - Cargo.lock

key-decisions:
  - "Task 2 ran before task 1: the tracer's end-to-end verify compiles the harness against the postgres driver, so the dependency block had to land first"
  - "chrono migrated to time (the sqlx-native time feature) to clear RUSTSEC-2026-0543 instead of adding an ignore; the maintainer approved the SPEC.md pinned-dependency update in-session"
  - "The windows-link deny skip stays documented even though cargo-deny currently reports it as unnecessary - the deny policy was kept untouched by decision"
  - "DB-backed tests share one compose PostgreSQL but never one schema; isolation comes from the per-test schema, not from a per-test database"

patterns-established:
  - "TestDb::setup() -> Option<Self>: the Option is the skip channel, documented per test"
  - "Assert the search path, not just the data: the smoke test reads current_schema() back"

# Requirements stay open: SCHEMA-01 and UI-02 are shared with 03-03, 03-04, 03-09 and 03-12.
requirements-completed: []

# Coverage metadata (#1602) - one entry per shipped deliverable.
coverage:
  - id: D1
    description: "One compose command gives every later plan a real PostgreSQL 17; the harness isolates each test in its own schema and tears it down"
    verification:
      - kind: integration
        ref: "docker compose up -d --wait postgres && DATABASE_URL=postgres://postgres:postgres@localhost:5433/postgres cargo test -p sqlx-admin-core --test introspection (1 passed)"
        status: pass
      - kind: integration
        ref: "cargo test --workspace --all-features without DATABASE_URL (clean skip, suite green)"
        status: pass
    human_judgment: false
  - id: D2
    description: "sqlx-admin-core resolves the postgres driver plus the Phase 3 rendering/parsing crates with TLS off"
    verification:
      - kind: unit
        ref: "cargo metadata --format-version 1 && cargo check -p sqlx-admin-core"
        status: pass
    human_judgment: false
  - id: D3
    description: "cargo deny is clean with no advisory ignore"
    verification:
      - kind: unit
        ref: "/tmp/opencode/bin/cargo-deny check (advisories ok, bans ok, licenses ok, sources ok)"
        status: pass
    human_judgment: false
  - id: D4
    description: "The date layer is time (sqlx time feature); chrono is gone from the lock and SPEC.md's pin says time"
    verification:
      - kind: unit
        ref: "cargo tree | grep chrono (no match); grep chrono SPEC.md (no match)"
        status: pass
    human_judgment: false

# Metrics
duration: 37min
completed: 2026-12-21
status: complete
---

# Phase 3 Plan 2: PostgreSQL Infrastructure, Dependency Stack & DB Test Harness Summary

**An ephemeral PostgreSQL 17 compose service, a unique-schema-per-test `TestDb` harness proven end to end, and the Phase 3 dependency stack - with the date layer migrated from chrono to time to clear RUSTSEC-2026-0543**

## Performance

- **Duration:** 37 min
- **Started:** 2026-12-21T07:33:02Z
- **Completed:** 2026-12-21T08:10:28Z
- **Tasks:** 2
- **Files modified:** 8

## Accomplishments

- `docker-compose.yml` starts PostgreSQL 17 on host port 5433 (override `SQLX_ADMIN_PG_PORT`) with a named volume, a `pg_isready` healthcheck and the default `DATABASE_URL` documented in the header.
- `TestDb` connects only to `DATABASE_URL`, derives a unique schema (`test_{pid}_{counter}`) per test, puts it first on the search path of every pooled connection, applies fixture SQL, and drops the schema with `CASCADE` in an explicit async teardown. Without `DATABASE_URL` every DB-backed test skips with a stderr note and the no-DB run stays green.
- `tests/introspection.rs` proves the harness end to end: create table, insert, read the count back, assert `current_schema()` is the test's schema, teardown. This file grows the real catalog suites in 03-04.
- The Phase 3 dependency stack is in the workspace and core manifests: `askama`, `mime_guess`, `rust-embed`, `rust_decimal`, `serde_urlencoded`, `uuid` and `time`, plus sqlx features `runtime-tokio`, `postgres`, `uuid`, `time`, `json`, `rust_decimal`. TLS stays off (RESEARCH Open Question 3).
- `deny.toml` carries the documented `windows-link` duplicate skip; no advisory ignore was added.

## Task Commits

Each task was committed atomically:

1. **Task 2: Phase 3 dependency block and deny policy** - `826c51a` (feat) - executed first (see Deviations)
2. **Task 1: Ephemeral PostgreSQL end-to-end harness** - `966b251` (feat)
3. **Plan verification: chrono -> time migration** - `f64b543` (fix)

## Files Created/Modified

- `docker-compose.yml` - PostgreSQL 17 service, healthcheck, documented DATABASE_URL
- `crates/sqlx-admin-core/tests/support/mod.rs` - `TestDb` harness (`setup`, `apply`, `pool`, `schema`, `teardown`)
- `crates/sqlx-admin-core/tests/introspection.rs` - DB-backed smoke test, skip-aware
- `Cargo.toml` - Phase 3 workspace dependencies (`time` replaced `chrono`)
- `crates/sqlx-admin-core/Cargo.toml` - inherited deps and the explicit sqlx feature set (`time` replaced `chrono`)
- `deny.toml` - documented `windows-link` skip
- `SPEC.md` - pinned dependency line and the timestamp/date type mapping now say `time`
- `Cargo.lock` - regenerated; chrono and its transitive crates left the lock

## Decisions Made

- Task 2 was executed before task 1: the tracer verification compiles the harness against the postgres driver, which the dependency block provides.
- chrono -> time: `time` is the crate SQLx supports natively (`time` feature), and it clears RUSTSEC-2026-0543 (chrono unmaintained) without an advisory ignore. The maintainer approved the migration and the SPEC.md pin update in-session, which satisfies the "no SPEC edit without maintainer approval" rule.
- The `windows-link` skip stays in `deny.toml` even though cargo-deny now reports it as unnecessary - the policy is intentionally untouched.

## Deviations from Plan

### User-Approved Decisions

**1. [Rule 4 - Architectural] chrono migrated to time**
- **Found during:** Plan-level verification (`cargo deny check`)
- **Issue:** RUSTSEC-2026-0543 marks chrono as unmaintained and `deny.toml`'s `unmaintained = "workspace"` escalates it to an error for a direct dependency.
- **Fix:** Replaced chrono with `time` in the workspace and core manifests, switched the sqlx feature from `chrono` to `time`, and updated the three chrono references in SPEC.md. No ignore was added to `deny.toml`.
- **Files modified:** Cargo.toml, crates/sqlx-admin-core/Cargo.toml, SPEC.md, Cargo.lock
- **Verification:** `/tmp/opencode/bin/cargo-deny check` -> advisories ok; `cargo clippy --workspace --all-targets --all-features -- -D warnings`; `cargo test --workspace --all-features`.
- **Committed in:** f64b543

### Auto-fixed Issues

**2. [Rule 3 - Blocking] Task 2 executed before task 1**
- **Found during:** Starting the tracer
- **Issue:** The tracer's verify command compiles the test harness against `sqlx`'s postgres driver; without the dependency block the crate has no PostgreSQL support to compile against.
- **Fix:** Executed the dependency task first, then the tracer.
- **Files modified:** Cargo.toml, crates/sqlx-admin-core/Cargo.toml, deny.toml
- **Verification:** `cargo metadata` and `cargo check -p sqlx-admin-core` passed before the tracer started.
- **Committed in:** 826c51a

---

**Total deviations:** 1 auto-fixed (blocking), 1 user-approved architectural change.
**Impact on plan:** No scope creep. The chrono -> time swap changes a pinned dependency (SPEC.md updated with recorded approval) but no behavior - no code in the workspace used chrono yet.

## Issues Encountered

- `cargo-deny` is not on PATH in this environment; the check ran from `/tmp/opencode/bin/cargo-deny`. It reports warnings only (unmatched license allowances and the now-unnecessary `windows-link` skip) - all four check groups pass.
- The generic pre-commit guard treats `main` as protected, but the project sets `branching_strategy: "none"`; commits were made on `main` as the project intends (same documented exception as 03-01).

## Verification (plan-level)

- `cargo metadata --format-version 1` - OK
- `cargo check -p sqlx-admin-core` - OK
- `cargo fmt --all --check` - OK
- `cargo clippy --workspace --all-targets --all-features -- -D warnings` - OK
- `cargo test --workspace --all-features` (no DATABASE_URL) - all targets pass, the DB test skips cleanly
- `docker compose up -d --wait postgres` + `DATABASE_URL=... cargo test -p sqlx-admin-core --test introspection` - 1 passed
- `/tmp/opencode/bin/cargo-deny check` - advisories ok, bans ok, licenses ok, sources ok

## User Setup Required

None - `docker compose up -d` is the documented opt-in for DB-backed tests; everything else is automatic.

## Next Phase Readiness

- Every later plan can now prove real SQL behavior against one throwaway PostgreSQL; 03-04 grows `tests/introspection.rs` with the catalog suites.
- The date/time binding in 03-06 uses `time` types (`time::Date`, `time::PrimitiveDateTime`, `time::OffsetDateTime`) through the sqlx `time` feature.
- Requirements SCHEMA-01 and UI-02 stay open: both are shared with 03-03/03-04/03-09/03-12 and are only marked complete when the ready-ids gate allows it.

## Self-Check: PASSED
