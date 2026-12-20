---
phase: "2"
slug: "dual-framework-walking-skeleton"
# status lifecycle: draft (seeded by plan-phase) → validated (set by validate-phase §6)
status: draft
nyquist_compliant: false
wave_0_complete: false
created: "2026-12-20"
---

# Phase 2 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution.

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | Rust built-in test harness (libtest) + `#[tokio::test]` |
| **Config file** | none — inline unit modules and integration `tests/` |
| **Quick run command** | `cargo test -p sqlx-admin-e2e` |
| **Full suite command** | `cargo test --workspace --all-features` |
| **Estimated runtime** | ~90 seconds (cold build dominates) |

---

## Sampling Rate

- **After every task commit:** Run `cargo test -p sqlx-admin-e2e`
- **After every plan wave:** Run `cargo fmt --all --check && cargo clippy --all-targets --all-features -- -D warnings && cargo test --workspace --all-features`
- **Before `/gsd-verify-work`:** Full suite + `cargo deny check` + `cargo audit` + docs/config linters green
- **Max feedback latency:** 180 seconds

---

## Per-Task Verification Map

| Task ID | Plan | Wave | Requirement | Threat Ref | Secure Behavior | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|------------|-----------------|-----------|-------------------|-------------|--------|
| 2-TBD | TBD | 1 | ADAPT-01 | T-2-01 | Axum adapter translates only; hostile path/headers never panic | integration | `cargo test -p sqlx-admin-e2e --test axum` + `cargo test -p sqlx-admin-axum --test loc` | ❌ W0 | ⬜ pending |
| 2-TBD | TBD | 1 | ADAPT-02 | T-2-01 | Actix adapter behaves identically; http 0.2 types never enter core | integration | `cargo test -p sqlx-admin-e2e --test actix` + `cargo test -p sqlx-admin-actix --test loc` | ❌ W0 | ⬜ pending |
| 2-TBD | TBD | 1 | ADAPT-03 | — | Same suite, unchanged, both servers | integration | `cargo test -p sqlx-admin-e2e` | ❌ W0 | ⬜ pending |
| 2-TBD | TBD | 1 | ADAPT-04 | T-2-02 | Base path stripped identically; `Location` carries the prefix; no open redirect | integration | cases with `/admin`, `/internal/db`, `/admin/` in the suite | ❌ W0 | ⬜ pending |
| 2-TBD | TBD | 1 | (core regression) | T-2-02 | Query string preserved on 301 | unit | `cargo test -p sqlx-admin-core panel::tests` | ❌ W0 (test missing) | ⬜ pending |
| 2-TBD | TBD | 1 | (helper contracts) | — | strip_mount, cookie pairs, body bytes | unit | `cargo test -p sqlx-admin-core` | ❌ W0 | ⬜ pending |

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

---

## Wave 0 Requirements

- [ ] `crates/sqlx-admin-e2e/` — new unpublished crate (request table, two integration tests)
- [ ] `crates/sqlx-admin-axum/tests/loc.rs` and `crates/sqlx-admin-actix/tests/loc.rs` — LOC guards
- [ ] `crates/sqlx-admin-core/src/{config,request,response}.rs` — tests for the new helpers
- [ ] `crates/sqlx-admin-core/src/panel.rs` — regression test for the query-preserving redirect
- [ ] `deny.toml` — `http` and `syn` skips
- [ ] Docs: `docs/architecture.md`, `docs/development.md`, README/llms.txt (AGENTS.md contract)

---

## Manual-Only Verifications

*All phase behaviors have automated verification.*

---

## Validation Sign-Off

- [ ] All tasks have `<automated>` verify or Wave 0 dependencies
- [ ] Sampling continuity: no 3 consecutive tasks without automated verify
- [ ] Wave 0 covers all MISSING references
- [ ] No watch-mode flags
- [ ] Feedback latency < 180s
- [ ] `nyquist_compliant: true` set in frontmatter

**Approval:** pending
