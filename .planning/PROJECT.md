# sqlx-admin

## What This Is

A drop-in, zero-config Admin UI for Rust web applications built on SQLx (PostgreSQL), with first-class adapters for both Axum and Actix-web. It gives Rust backend engineers and SaaS teams the Django Admin experience without an ORM rewrite: mount one router, get a secure server-rendered dashboard for browsing, filtering, editing and auditing database records. It ships as a single binary with no Node.js toolchain and no separate service to deploy.

## Core Value

Mount a secure, schema-aware admin panel into an existing Rust app with one line of code - no ORM, no Node.js, no second service - and have it behave identically on Axum and Actix-web.

## Requirements

### Validated

(None yet - ship to validate)

### Active

- [ ] Reserve the five crate names on crates.io with `v0.0.1` placeholders
- [ ] Scaffold the Cargo workspace: `sqlx-admin`, `sqlx-admin-core`, `sqlx-admin-axum`, `sqlx-admin-actix`, `sqlx-admin-macros`
- [ ] Framework-agnostic `AdminRequest`/`AdminResponse` dispatcher in core (`AdminPanel::handle`)
- [ ] Thin Axum 0.8 and Actix-web 4 adapters with identical routing, extraction and error responses
- [ ] PostgreSQL `SchemaGraph` introspection: tables, columns, primary keys, foreign keys, enums
- [ ] Safe dynamic query engine: allowlisted identifiers, quoted identifiers, `push_bind` values
- [ ] Read-only browser UI: Askama layout, sidebar, data table, search, sort, dark mode, pagination
- [ ] Full CRUD with type-aware forms (uuid, ints, decimals, bool, text, timestamps, JSONB, enums)
- [ ] User-friendly PostgreSQL constraint errors (unique, foreign key, not-null) in forms
- [ ] Foreign-key lookup endpoint + Alpine.js combobox; composite primary keys
- [ ] Guardrails: CSRF, read-only mode, table/column allow-lists, column masking, `AdminActor`
- [ ] Transactional `_admin_audit_logs` recording + audit viewer with JSON diff drawer
- [ ] `#[derive(AdminResource)]` proc macro as optional ergonomics
- [ ] Shared end-to-end HTTP suite running against both Axum and Actix-web test servers
- [ ] Rustdoc with `#![warn(missing_docs)]` and runnable doc-tests for both frameworks
- [ ] Publish `v0.1.0` of all five crates to crates.io

### Out of Scope

- MySQL/SQLite support - planned for v0.2 via feature flags
- Any Node.js/npm/webpack/Vite requirement - violates the zero-build value proposition
- ORM lock-in (SeaORM/Diesel rewrite) - the panel must work on raw SQLx
- Built-in authentication/login - the embedding app provides auth and injects an `AdminActor`
- Live sandbox hosting before v0.1.0 - deferred until after release so external hosting cannot block it
- CSV/JSON bulk export and custom row actions - v0.2
- Becoming a full-stack web framework - the panel is an admin UI, not an app framework
- Official affiliation with LaunchBadge/SQLx - independent community project (trademark etiquette)

## Context

- The roadmap and requirements in `.planning/` are the source of truth for scope and phases; `README.md` and `docs/` describe the shipped API.
- Documentation-first bootstrap already shipped: `README.md`, `AGENTS.md`, root `llms.txt`, Jekyll docs site in `docs/` and the GitHub Pages deploy workflow. This infrastructure counts as done; the roadmap should not rebuild it.
- Greenfield Rust code: no Cargo workspace exists yet.
- Maintainer/creator: Dzmitry Sukhau (<https://www.linkedin.com/in/dzmitrys/>), supporting projects ferrohex.com and softchat.ru.
- All five crate names were verified free on crates.io on 2026-12-20.
- UI work (admin templates, docs site, demos) is routed through the ui-ux-pro-max skill.
- The project is developed spec-first with AI coding agents; `AGENTS.md` defines the operating rules.

## Constraints

- **Tech stack**: Rust 1.94+ (MSRV of SQLx 0.9), edition 2024, PostgreSQL only, SQLx 0.9, Axum 0.8, Actix-web 4, Askama 0.16, rust-embed 8, Alpine.js 3.
- **Architecture**: `sqlx-admin-core` must never depend on `axum` or `actix-web`; adapters stay under 500 LOC each.
- **Security**: every identifier from HTTP is allowlisted against the schema graph; values are always bound with `sqlx::QueryBuilder::push_bind`; CSRF is HMAC-signed; masked columns never reach HTML; audit entries share the mutation transaction.
- **Quality gates**: `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo test --all-features`, plus dual-framework E2E verification against ephemeral PostgreSQL.
- **Zero-panic library code**: no `.unwrap()`/`.expect()` outside tests and examples; typed `AdminError` with adapter conversions.
- **Documentation contract**: README, both `llms.txt` files and `docs/` are updated in the same PR as the change they describe.
- **Release**: crates.io publication requires the maintainer's account and a registry token/trusted publishing setup.

## Key Decisions

| Decision | Rationale | Outcome |
|----------|-----------|---------|
| Framework-agnostic core with thin Axum/Actix adapters | Prevents duplicated templates, SQL builders and assets across frameworks | — Pending |
| PostgreSQL-only in v0.1 via SQLx | Schema introspection is catalog-specific; other databases are v0.2 | — Pending |
| Askama + Alpine.js + rust-embed frontend | Zero Node.js build step and a single deployable binary | — Pending |
| Reserve all five crate names now with `v0.0.1` | Names are free but unowned and publication is permanent; reserving is cheap insurance | — Pending |
| Let GSD derive the roadmap from requirements, then reconcile with SPEC phases | SPEC phases are coarse; GSD phases need end-to-end success criteria and requirement coverage | — Pending |
| Live sandbox only after v0.1.0 | External hosting credentials must not block the release | — Pending |
| Treat the shipped README, AGENTS.md, llms.txt and Pages docs as done | They already exist and deploy; rebuilding them wastes a milestone | ✓ Good |

## Evolution

This document evolves at phase transitions and milestone boundaries.

**After each phase transition** (via `/gsd-transition`):
1. Requirements invalidated? → Move to Out of Scope with reason
2. Requirements validated? → Move to Validated with phase reference
3. New requirements emerged? → Add to Active
4. Decisions to log? → Add to Key Decisions
5. "What This Is" still accurate? → Update if drifted

**After each milestone** (via `/gsd-complete-milestone`):
1. Full review of all sections
2. Core Value check — still the right priority?
3. Audit Out of Scope — reasons still valid?
4. Update Context with current state

---
*Last updated: 2026-12-23 - removed the outdated master blueprint; the planning docs are the source of truth.*
