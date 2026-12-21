---
phase: "3"
slug: "schema-introspection-read-only-browser"
# status lifecycle: draft (seeded by plan-phase) → validated (set by validate-phase §6)
status: draft
nyquist_compliant: false
wave_0_complete: false
created: "2026-12-20"
---

# Phase 3 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution.

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | Rust built-in harness (`cargo test`, libtest) + doctests; DB tests via `#[tokio::test]` |
| **Config file** | none for Rust; `docker-compose.yml` (created this phase) provides PostgreSQL 17 |
| **Quick run command** | `cargo test -p sqlx-admin-core` (no DB: unit tests) |
| **Full suite command** | `DATABASE_URL=postgres://postgres:postgres@localhost:5433/postgres cargo test --workspace --all-features` |
| **Estimated runtime** | ~180 s with a warm PostgreSQL container |

---

## Sampling Rate

- **After every task commit:** `cargo test -p sqlx-admin-core` + `cargo clippy --all-targets --all-features -- -D warnings`
- **After every plan wave:** `cargo fmt --all --check && cargo test --workspace --all-features` (with `DATABASE_URL`)
- **Before `/gsd-verify-work`:** full suite + `cargo deny check` + `cargo audit` + `npm run lint` + `sqlfluff lint` green
- **Max feedback latency:** 180 s

---

## Per-Task Verification Map

| Task ID | Plan | Wave | Requirement | Threat Ref | Secure Behavior | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|------------|-----------------|-----------|-------------------|-------------|--------|
| 3-TBD | TBD | 1 | SCHEMA-01 | T-3-01 | Only allowed schemas; internal tables hidden | integration (PG) | `cargo test -p sqlx-admin-core --test introspection discovers_only_browsable_relations` | ❌ W0 | ⬜ pending |
| 3-TBD | TBD | 1 | SCHEMA-02 | T-3-01 | Column metadata complete | integration (PG) | `cargo test -p sqlx-admin-core --test introspection column_metadata_is_complete` | ❌ W0 | ⬜ pending |
| 3-TBD | TBD | 1 | SCHEMA-03 | T-3-01 | FK map + display column | integration (PG) | `cargo test -p sqlx-admin-core --test introspection foreign_keys_map_to_parents` | ❌ W0 | ⬜ pending |
| 3-TBD | TBD | 1 | SCHEMA-04 | T-3-01 | Enum variants ordered | integration (PG) | `cargo test -p sqlx-admin-core --test introspection enum_variants_are_ordered` | ❌ W0 | ⬜ pending |
| 3-TBD | TBD | 1 | SCHEMA-05 | T-3-01 | Refresh swaps atomically; error keeps old graph | integration (PG) | `cargo test -p sqlx-admin-core --test introspection refresh_swaps_atomically` | ❌ W0 | ⬜ pending |
| 3-TBD | TBD | 1 | QUERY-01 | T-3-02 | Cap 100, default 25 | unit | `cargo test -p sqlx-admin-core query::params::tests` | ❌ W0 | ⬜ pending |
| 3-TBD | TBD | 1 | QUERY-02 | T-3-02 | Sort allowlist + direction enum | unit + integration | `cargo test -p sqlx-admin-core query::params::tests sort_` | ❌ W0 | ⬜ pending |
| 3-TBD | TBD | 1 | QUERY-03 | T-3-02 | `q` bound; LIKE wildcards escaped | unit + integration | `cargo test -p sqlx-admin-core query::builder::tests search_` | ❌ W0 | ⬜ pending |
| 3-TBD | TBD | 1 | QUERY-04 | T-3-02 | Filter operators allowlisted | unit + integration | `cargo test -p sqlx-admin-core query::params::tests filter_` | ❌ W0 | ⬜ pending |
| 3-TBD | TBD | 1 | QUERY-05 | T-3-02 | Detail by simple and composite PK | integration (PG) | `cargo test -p sqlx-admin-core --test query detail_by_composite_key` | ❌ W0 | ⬜ pending |
| 3-TBD | TBD | 1 | QUERY-06 | T-3-02 | Approx count > 100k; keyset deep pages | integration (PG) | `cargo test -p sqlx-admin-core --test query deep_page_uses_keyset` | ❌ W0 | ⬜ pending |
| 3-TBD | TBD | 1 | QUERY-07 | T-3-02 | Hostile identifiers never reach SQL; all values bound | unit + integration | `cargo test -p sqlx-admin-core --test query hostile_identifiers_never_reach_sql` | ❌ W0 | ⬜ pending |
| 3-TBD | TBD | 2 | UI-01 | T-3-03 | Askama layout/list/detail render server-side | unit (render) | `cargo test -p sqlx-admin-core ui::templates::tests` | ❌ W0 | ⬜ pending |
| 3-TBD | TBD | 2 | UI-02 | T-3-03 | Assets served from binary with MIME | unit | `cargo test -p sqlx-admin-core ui::assets::tests` | ❌ W0 | ⬜ pending |
| 3-TBD | TBD | 2 | UI-03 | T-3-03 | `dataTable()` syncs URL state | manual + smoke | Manual checklist (no JS runner); eslint covers syntax | ❌ W0 | ⬜ pending |
| 3-TBD | TBD | 2 | UI-04 | T-3-03 | Responsive 375/768/1024/1440, dark/light, focus, contrast | manual | ui-ux-pro-max checklist + browser check | ❌ W0 | ⬜ pending |
| 3-TBD | TBD | 2 | UI-05 | T-3-03 | Design through ui-ux-pro-max (installed this session), recorded in docs/frontend.md | manual + docs | Content check of `docs/frontend.md` | ❌ W0 | ⬜ pending |

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

---

## Wave 0 Requirements

- [ ] `docker-compose.yml` — PostgreSQL 17 with healthcheck and default `DATABASE_URL`
- [ ] `crates/sqlx-admin-core/tests/support/` — per-test unique schema, fixtures (tables, view, enum, FK, composite PK, hostile names), teardown
- [ ] `crates/sqlx-admin-core/tests/fixtures.sql` (or a SQL module) styled for `.sqlfluff`
- [ ] Async migration of `handle` + update `tests/contract.rs` and the e2e crate (`#[tokio::test]`)
- [ ] `crates/sqlx-admin-core/assets/` and `templates/` with initial files so rust-embed/Askama compile
- [ ] Extend `scripts/lint.sh`/`package.json` for CSS/JS/HTML inside the crate and ignore vendored Alpine
- [ ] `deny.toml`: skip for `windows-link` (and `getrandom` if TLS), allow CDLA-Permissive-2.0 if TLS is added

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| Alpine `dataTable()` URL-state sync | UI-03 | No JS test runner in the Rust harness | Open the list page, change search/sort/filter, verify the URL updates and reload restores state |
| Responsive/dark-mode/contrast/focus | UI-04 | Visual judgment in a browser | ui-ux-pro-max checklist at 375/768/1024/1440 px, keyboard pass, contrast ≥ 4.5:1 |
| Design process through ui-ux-pro-max | UI-05 | Process artifact | Confirm `docs/frontend.md` records the chosen style, palette, typography and checklist results |

---

## Validation Sign-Off

- [ ] All tasks have `<automated>` verify or Wave 0 dependencies
- [ ] Sampling continuity: no 3 consecutive tasks without automated verify
- [ ] Wave 0 covers all MISSING references
- [ ] No watch-mode flags
- [ ] Feedback latency < 180s
- [ ] `nyquist_compliant: true` set in frontmatter

**Approval:** pending
