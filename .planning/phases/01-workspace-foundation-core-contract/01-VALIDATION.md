---
phase: "1"
slug: "workspace-foundation-core-contract"
# status lifecycle: draft (seeded by plan-phase) → validated (set by validate-phase §6)
status: draft
nyquist_compliant: false
wave_0_complete: false
created: "2026-12-20"
---

# Phase 1 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution.

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | Rust built-in test harness (`cargo test`, libtest) + doctests |
| **Config file** | none — inline `#[cfg(test)]` modules; no dev-dependencies needed |
| **Quick run command** | `cargo test -p sqlx-admin-core` |
| **Full suite command** | `cargo test --workspace --all-features` |
| **Estimated runtime** | ~60 seconds (cold build dominates; tests themselves are fast) |

---

## Sampling Rate

- **After every task commit:** Run `cargo test -p sqlx-admin-core`
- **After every plan wave:** Run `cargo fmt --all --check && cargo clippy --all-targets --all-features -- -D warnings && cargo test --workspace --all-features`
- **Before `/gsd-verify-work`:** Full suite + `cargo deny check` + `cargo audit` + docs/config linters must be green
- **Max feedback latency:** 120 seconds

---

## Per-Task Verification Map

| Task ID | Plan | Wave | Requirement | Threat Ref | Secure Behavior | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|------------|-----------------|-----------|-------------------|-------------|--------|
| 1-TBD | TBD | 1 | SETUP-01 | — | N/A | smoke | `cargo build --workspace --all-features` | ✅ workspace exists; core deps pending | ⬜ pending |
| 1-TBD | TBD | 1 | SETUP-02 | — | N/A | manual (external registry) | `cargo search sqlx-admin` / crates.io API | ✅ names owned at 0.0.1 | ⬜ pending |
| 1-TBD | TBD | 1 | SETUP-03 | — | N/A | integration | `scripts/lint.sh` + CI matrix | ❌ W0: deny.toml skip; local tools missing | ⬜ pending |
| 1-TBD | TBD | 1 | CORE-01 | T-1-01 | Dispatcher rejects unknown/invalid input with typed errors, never panics | unit | `cargo test -p sqlx-admin-core panel::tests::every_documented_route_reaches_the_dispatcher` | ❌ W0 | ⬜ pending |
| 1-TBD | TBD | 1 | CORE-02 | T-1-01 | No raw `sqlx::Error` text in response bodies; typed 400/404/405/500/501 | unit + lint gate | `cargo test -p sqlx-admin-core error::tests` + clippy deny lints | ❌ W0 | ⬜ pending |
| 1-TBD | TBD | 1 | CORE-03 | — | N/A | shell/smoke | `! cargo tree -p sqlx-admin-core -e normal,dev --prefix none \| grep -Eq '^(axum\|actix-web)( \|$)'` | ❌ W0: add CI step | ⬜ pending |
| 1-TBD | TBD | 1 | CORE-04 | T-1-02 | Percent-decoding pre-validated; traversal/control segments rejected; reserved names win | unit | `cargo test -p sqlx-admin-core route::tests` | ❌ W0 | ⬜ pending |

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

---

## Wave 0 Requirements

- [ ] `crates/sqlx-admin-core/src/route.rs` — parser tests for the 10-case matrix (8 routes, redirects, malformed escapes, UTF-8 errors, traversal, reserved names)
- [ ] `crates/sqlx-admin-core/src/error.rs` — status mapping, `Allow` header, no-sqlx-leak tests
- [ ] `crates/sqlx-admin-core/src/panel.rs` — 8-route dispatch, 405, redirect tests
- [ ] `crates/sqlx-admin-core/tests/contract.rs` — public-API integration test (DTO construction → handle → response)
- [ ] `deny.toml` — documented `hashbrown` skip entry (sqlx 0.9.1 pulls 0.16 and 0.17)
- [ ] `.github/workflows/quality.yml` — framework-separation `cargo tree` step (CORE-03)

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| Five crate names owned on crates.io at 0.0.1 | SETUP-02 | External registry state; requires the maintainer's account | `cargo search sqlx-admin-core` (and the other four) returns 0.0.1; or check crates.io API |

*All other phase behaviors have automated verification.*

---

## Validation Sign-Off

- [ ] All tasks have `<automated>` verify or Wave 0 dependencies
- [ ] Sampling continuity: no 3 consecutive tasks without automated verify
- [ ] Wave 0 covers all MISSING references
- [ ] No watch-mode flags
- [ ] Feedback latency < 120s
- [ ] `nyquist_compliant: true` set in frontmatter

**Approval:** pending
