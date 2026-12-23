---
phase: "07"
slug: "extensibility-custom-views-dashboards-and-row-actions"
# status lifecycle: draft (seeded by plan-phase) → validated (set by validate-phase §6)
# audit-milestone §5.5 distinguishes NOT-VALIDATED (draft) from PARTIAL (validated + nyquist_compliant: false) (#2117)
status: draft
nyquist_compliant: false
wave_0_complete: false
created: "2026-12-23"
---

# Phase 7 - Validation Strategy

> Per-phase validation contract for feedback sampling during execution.

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | Rust built-in test harness + `#[tokio::test]` (tokio 1) |
| **Config file** | none - Cargo manifests only |
| **Quick run command** | `cargo test -p sqlx-admin-core ext` (plus `cargo test -p sqlx-admin-core --lib templates`) |
| **Full suite command** | `DATABASE_URL=postgres://postgres:postgres@localhost:5433/postgres cargo test --workspace --all-features` |
| **Estimated runtime** | ~10 seconds |

---

## Sampling Rate

- **After every task commit:** `cargo test -p sqlx-admin-core ext` + `cargo clippy --workspace --all-targets --all-features -- -D warnings`
- **After every plan wave:** `DATABASE_URL=postgres://postgres:postgres@localhost:5433/postgres cargo test --workspace --all-features`
- **Before `/gsd-verify-work`:** Full suite must be green + `cargo fmt --all --check`
- **Max feedback latency:** 30 seconds

---

## Per-Task Verification Map

Task IDs are assigned by the planner; the requirement-level map below is the contract each task inherits.

| Task ID | Plan | Wave | Requirement | Threat Ref | Secure Behavior | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|------------|-----------------|-----------|-------------------|-------------|--------|
| TBD | TBD | TBD | D-05/D-06 (arm) | T-07-02 | Armed state is reset by Esc/outside click/blur; one armed button | unit (template render) | `cargo test -p sqlx-admin-core --lib templates` | ❌ W0 | ⬜ pending |
| TBD | TBD | TBD | D-05 (POST action) | T-07-03 | POST answers 405 to GET, 404 unknown, CSRF rejects without token | integration (panel) | `cargo test -p sqlx-admin-core --lib panel` | ✅ | ⬜ pending |
| TBD | TBD | TBD | D-07 (kit) | T-07-01 | Kit escapes text; `Html::raw` passes through; section composer composes | unit | `cargo test -p sqlx-admin-core kit` | ❌ W0 | ⬜ pending |
| TBD | TBD | TBD | D-08 (registry) | T-07-01 | Registered Askama template renders; unknown name is a typed error; collision policy | unit | `cargo test -p sqlx-admin-core registry` | ❌ W0 | ⬜ pending |
| TBD | TBD | TBD | D-10 (widgets) | T-07-09 | Registration order, placement, declarative output, no-pool state | unit + DB-backed | `cargo test -p sqlx-admin-core widget` | ❌ W0 | ⬜ pending |
| TBD | TBD | TBD | D-11 (write) | T-07-06 | `write()` commits on Ok / rolls back on Err; read-only rejects; audit row with actor | DB-backed integration | `DATABASE_URL=... cargo test -p sqlx-admin-core --test ext` | ❌ W0 | ⬜ pending |
| TBD | TBD | TBD | D-11 (typed ops) | T-07-07 | Typed create/update/delete writes audit in one transaction; masked write rejected | DB-backed integration | same | ❌ W0 | ⬜ pending |
| TBD | TBD | TBD | D-11 (form API) | - | `parse_form` + `form_fields` round-trip | unit | `cargo test -p sqlx-admin-core form` | ✅ | ⬜ pending |
| TBD | TBD | TBD | D-02/D-04 | - | Custom view and row action behave identically on Axum and Actix | e2e parity | `cargo test -p sqlx-admin-e2e` | ✅ (extend cases) | ⬜ pending |

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

---

## Wave 0 Requirements

- [ ] `crates/sqlx-admin-core/tests/ext.rs` - DB-backed write-API tests (TestDb harness from `tests/support`): commit/rollback, read-only, masked columns, audit attribution.
- [ ] `ext/kit.rs` unit tests - escaping matrix (`& < > " '`), raw opt-in, composition.
- [ ] `ext/widget.rs` unit tests - ordering, placement, declarative rendering, no-pool state.
- [ ] `ext/registry.rs` tests - register / render / unknown / collision.
- [ ] `templates.rs` tests - `ActionView` arm fields and dashboard grid view models.
- [ ] `sqlx-admin-e2e` case entries - custom view GET and danger POST action (both adapters).
- [ ] No framework install needed: `tokio` is already a dev-dependency.

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| Armed action looks and feels right (blur mask, one armed button, no double confirm) | D-05/D-06 | Visual/interaction quality | Open a record with a danger action, click it; verify Confirm label, then Esc/outside click resets it |
| Widget grid placement renders as intended at 375/768/1024/1440 px | D-10 | Responsive layout | Resize the dashboard through the four breakpoints with widgets registered |

---

## Validation Sign-Off

- [ ] All tasks have `<automated>` verify or Wave 0 dependencies
- [ ] Sampling continuity: no 3 consecutive tasks without automated verify
- [ ] Wave 0 covers all MISSING references
- [ ] No watch-mode flags
- [ ] Feedback latency < 30s
- [ ] `nyquist_compliant: true` set in frontmatter

**Approval:** pending
