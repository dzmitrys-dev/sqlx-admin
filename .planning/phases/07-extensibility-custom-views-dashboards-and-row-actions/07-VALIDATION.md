---
phase: "07"
slug: "extensibility-custom-views-dashboards-and-row-actions"
# status lifecycle: draft (seeded by plan-phase) → validated (set by validate-phase §6)
# audit-milestone §5.5 distinguishes NOT-VALIDATED (draft) from PARTIAL (validated + nyquist_compliant: false) (#2117)
status: validated
nyquist_compliant: true
wave_0_complete: true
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

Task IDs are the plan/task coordinates (`07-PP-TN`); the requirement-level map below is the contract each task inherits. Audited 2026-12-23 against the executed phase - every row was run and is green.

| Task ID | Plan | Wave | Requirement | Threat Ref | Secure Behavior | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|------------|-----------------|-----------|-------------------|-------------|--------|
| 07-02-T3 | 02 | 1 | D-05/D-06 (arm) | T-07-02 | Armed state is reset by Esc/outside click/blur; one armed button | unit (template render) | `cargo test -p sqlx-admin-core --lib templates` | ✅ | ✅ green |
| 07-04-T3 | 04 | 3 | D-05 (POST action) | T-07-03 | POST answers 405 to GET, 404 unknown, CSRF rejects without token (route-level tests inherited from phase 06: `a_post_row_action_needs_the_post_method`, `a_post_row_action_requires_csrf`; re-proven DB-backed by `a_get_action_cannot_write`) | integration (panel) | `cargo test -p sqlx-admin-core --lib panel` | ✅ | ✅ green |
| 07-01-T2 | 01 | 1 | D-07 (kit) | T-07-01 | Kit escapes text; `Html::raw` passes through; section composer composes | unit | `cargo test -p sqlx-admin-core kit` | ✅ | ✅ green |
| 07-01-T3 | 01 | 1 | D-08 (registry) | T-07-01 | Registered Askama template renders; unknown name is a typed error; collision policy | unit | `cargo test -p sqlx-admin-core registry` | ✅ | ✅ green |
| 07-03-T2 | 03 | 2 | D-10 (widgets) | T-07-09 | Registration order, placement, declarative output, no-pool state | unit + DB-backed | `cargo test -p sqlx-admin-core widget` | ✅ | ✅ green |
| 07-03-T1 | 03 | 2 | EXT-04 (charts) | T-07-05 | SVG and data table share one data source; hostile labels escaped; zero-total donut guarded | unit | `cargo test -p sqlx-admin-core chart` | ✅ | ✅ green |
| 07-04-T1 | 04 | 3 | D-11 (write) | T-07-06 | `write()` commits on Ok / rolls back on Err; read-only rejects; audit row with actor | DB-backed integration | `DATABASE_URL=... cargo test -p sqlx-admin-core --test ext` | ✅ | ✅ green |
| 07-04-T2 | 04 | 3 | D-11 (typed ops) | T-07-07 | Typed create/update/delete writes audit in one transaction; masked write rejected | DB-backed integration | same | ✅ | ✅ green |
| 07-04-T2 | 04 | 3 | D-11 (form API) | - | `parse_form` + `form_fields` round-trip | unit | `cargo test -p sqlx-admin-core form` | ✅ | ✅ green |
| 07-05-T2 | 05 | 4 | DATA-02 (bulk) | T-07-10/T-07-11 | POST-only route; CSRF; every key decoded, deduped and arity-checked; read-only rejects | integration (panel) | `cargo test -p sqlx-admin-core bulk` | ✅ | ✅ green |
| 07-06-T1 | 06 | 5 | EXT-02 (renderer) | T-07-12/T-07-13 | Exact (table, column) match only; first registration wins; masking runs before the renderer; output is `Html` | unit | `cargo test -p sqlx-admin-core renderer` | ✅ | ✅ green |
| 07-07-T3 | 07 | 6 | D-02/D-04 | - | Custom view and row action behave identically on Axum and Actix | e2e parity | `cargo test -p sqlx-admin-e2e` | ✅ | ✅ green |

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

---

## Wave 0 Requirements

- [x] `crates/sqlx-admin-core/tests/ext.rs` - DB-backed write-API tests (TestDb harness from `tests/support`): commit/rollback, read-only, masked columns, audit attribution.
- [x] `ext/kit.rs` unit tests - escaping matrix (`& < > " '`), raw opt-in, composition.
- [x] `ext/widget.rs` unit tests - ordering, placement, declarative rendering, no-pool state.
- [x] `ext/registry.rs` tests - register / render / unknown / collision.
- [x] `templates.rs` tests - `ActionView` arm fields and dashboard grid view models.
- [x] `sqlx-admin-e2e` case entries - custom view GET and danger POST action (both adapters).
- [x] No framework install needed: `tokio` is already a dev-dependency.

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| Armed action looks and feels right (blur mask, one armed button, no double confirm) | D-05/D-06 | Visual/interaction quality; the workspace has no JavaScript test harness | Open a record with a danger action, click it; verify the Confirm label, then Esc/outside click resets it |
| Widget grid placement renders as intended at 375/768/1024/1440 px | D-10 | Responsive layout | Resize the dashboard through the four breakpoints with widgets registered |
| Bulk selection column and bulk bar read correctly in both themes at 375/768/1024/1440 px with usable touch targets | DATA-02 | Visual/interaction quality; no browser harness | Open a list page with a bulk action; check the selection column, the count span, the disabled state at zero selected, and the bar at each breakpoint |
| Field-renderer slot reads correctly in both themes at 375/768/1024/1440 px across every cell state (renderer, default, NULL, link, JSON, masked) | EXT-02 | Visual quality; no browser harness | Open a list and a detail page with a renderer registered; check each cell state at each breakpoint |
| Documentation prose matches the shipped API | EXT-02/EXT-04/DATA-02 | Reading judgment; the lint only proves structure | Read `docs/extensibility.md` against `crates/sqlx-admin-core/src/ext.rs` |

---

## Validation Sign-Off

- [x] All tasks have `<automated>` verify or Wave 0 dependencies
- [x] Sampling continuity: no 3 consecutive tasks without automated verify
- [x] Wave 0 covers all MISSING references
- [x] No watch-mode flags
- [x] Feedback latency < 30s
- [x] `nyquist_compliant: true` set in frontmatter

**Approval:** validated 2026-12-23 - full suite `cargo test --workspace --all-features` with `DATABASE_URL`: 335 passed, 0 failed, 0 ignored. No gaps required new tests; the remaining manual-only rows are visual/reading checks with no harness in this workspace.

## Validation Audit 2026-12-23

| Metric | Count |
|---|---|
| Gaps found | 0 |
| Resolved | 0 |
| Escalated | 0 |
