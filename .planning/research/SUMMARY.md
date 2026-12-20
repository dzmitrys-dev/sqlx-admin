# Project Research Summary

**Project:** sqlx-admin
**Domain:** Rust developer tooling - embeddable, framework-agnostic admin UI library for SQLx/PostgreSQL web apps (Axum 0.8 + Actix-web 4 adapters)
**Researched:** 2026-12-20
**Confidence:** HIGH

## Executive Summary

`sqlx-admin` is a library, not an application: a five-crate Rust workspace that mounts a server-rendered admin panel into an existing SQLx/PostgreSQL app with one line of code. The category is *application admin panel* (Django Admin, ActiveAdmin, Forest Admin) with database-console-grade schema awareness (pgAdmin, Adminer) - and the research is unanimous that the winning shape in Rust is a framework-neutral engine with thin, disposable adapters (the `tower` / `utoipa` / `askama_web` precedent). Its differentiators are zero-config catalog introspection, raw SQLx without ORM lock-in, a single binary with no Node toolchain, and byte-identical behavior on both Axum and Actix-web.

The recommended approach is a ports-and-adapters architecture around owned DTOs: `AdminPanel::handle(AdminRequest) -> Result<AdminResponse, AdminError>` in core, adapters under 500 LOC that only translate types and mount routes, an umbrella facade with additive `dep:`-gated features, and an unpublished dual-framework E2E crate that makes parity impossible to forget. Pin the stack through workspace-inherited manifests (SQLx 0.9.1 dictates the 1.94 MSRV; Axum 0.8.9, Actix-web 4.24.2, Askama 0.16.1, rust-embed 8.14.0, vendored Alpine 3.17.6), and treat `SchemaGraph` as the single source of truth for both the UI and SQL safety.

The three risks that decide whether this project succeeds are: (1) **SQL injection through dynamic identifiers** - mitigate by construction with newtypes only constructible from `SchemaGraph` plus `push_bind` for every value, fuzzed with hostile names; (2) **arbitrary PostgreSQL type decoding and NULL semantics** - mitigate with one central `CellValue` decoder, `Option<T>` everywhere, and a per-type round-trip matrix; (3) **dual-framework divergence and feature-unification surprises** - mitigate with the shared E2E harness built in the walking skeleton and a CI feature matrix. Two packaging traps are easy to hit late: rust-embed assets must live inside the core crate for crates.io packaging, and published crate versions are permanent, so the release phase must be ordered and irreversible-by-design. The research confidence is high enough to roadmap now; only crate-API minutiae need re-verification inside the relevant phases.

## Key Findings

### Recommended Stack

Workspace-inherited manifests, one pinned version per dependency, `resolver = "3"`, edition 2024, MSRV 1.94 in `[workspace.package]`. Core depends on SQLx/Askama/rust-embed and **never** on Axum or Actix - not even in dev-dependencies; dual-framework tests live in the facade or the E2E crate. CI gates: fmt, clippy `-D warnings`, nextest + doctests, `cargo hack --feature-powerset`, `cargo deny`, and an MSRV job. Full details and rationale in `STACK.md`.

**Core technologies:**
- Rust 1.94 / edition 2024 - toolchain baseline dictated by SQLx 0.9's declared MSRV
- sqlx 0.9.1 (`default-features = false`, postgres + runtime-tokio + tls-rustls + uuid/chrono/json/rust_decimal) - the product exists on raw SQLx; `QueryBuilder`/`push_bind` is the safe dynamic-SQL path
- axum 0.8.9 and actix-web 4.24.2 - thin adapters only; Actix with `default-features = false`
- askama 0.16.1 - compile-time-checked HTML, zero runtime template loading, no Node build
- rust-embed 8.14.0 (`mime-guess`) - embeds CSS, vendored Alpine 3.17.6 and icons into the binary
- thiserror 2 - one typed `AdminError` in core; adapters wrap it locally (orphan rule)
- serde/serde_json/serde_urlencoded/serde_html_form - flat forms plus `filter[col]=` query parsing
- tokio (dev/examples only), insta, http-body-util, tower, cargo-nextest, cargo-hack, cargo-deny - test and CI stack

**Rejected:** ORMs, `sqlx::query!` in library code, `askama_axum`/`askama_actix` (deprecated, framework-coupled), Node/Vite, native-tls, `any`/MySQL/SQLite drivers in v0.1, benchmarks before a measured CPU-bound hot path.

### Expected Features

The feature set is deliberately the Django-Admin shape, not a database console. Full landscape, dependencies and competitor analysis in `FEATURES.md`.

**Must have (table stakes):**
- Schema discovery + table browser - the zero-config promise; also the allowlist source
- Record list with server-side pagination, sorting, search and allowlisted filters
- Record detail page with FK links and persistent masking
- Create/edit/delete with type-aware widgets for the v0.1 type set (uuid, ints, floats, numeric, bool, text, dates/timestamps, JSON/JSONB, enums, nullable variants)
- Foreign-key lookup endpoint + Alpine combobox with a display-column heuristic
- Composite primary keys - must land with routing, retrofitting changes every URL and query
- Friendly constraint errors mapped from SQLSTATE to form fields
- Security floor: CSRF on every mutation, read-only mode, table allow/deny lists, column masking (render *and* write), `AdminActor` injection
- Transactional audit log + viewer with before/after JSON diff drawer
- Arbitrary mount base path + embedded assets
- Both adapters with one shared E2E suite; dark mode, responsive, accessible basics

**Should have (competitive):** zero-config introspection, raw-SQLx neutrality, dual-framework core, single binary, same-transaction audit diffs, masking at both layers, FK display auto-detection, enum selects, composite PKs, secure-by-default builder bundle, Alpine URL-state UI, schema refresh, optional `#[derive(AdminResource)]`.

**Defer (v1.x / v2+):** schema refresh endpoint, richer filter operators, CSV/JSON export, bulk/custom actions, file uploads, inline related lists, saved views, MySQL/SQLite (v0.2), RBAC/Authorizer hook, workflow engine, dashboards, plugin system, i18n.

**Anti-features (do not build):** built-in auth/user management, SQL console, DDL/schema editor, backup/restore/roles, GraphQL/REST generation, websockets, workflow engine, full RBAC in v0.1, SPA frontend.

### Architecture Approach

Ports and adapters with framework-neutral owned DTOs. Core is one deep module (submodules `route`, `security`, `query`, `render`, `introspect`, `assets`, `audit`) exposing `AdminPanel` - a cheap-to-clone `Arc<AdminState>` - with `AdminPanel::handle(&self, AdminRequest) -> Result<AdminResponse, AdminError>`. Adapters translate native requests/responses, mount routes via extension traits (`AdminPanelAxumExt` / `AdminPanelActixExt` - inherent methods on foreign types are impossible), and wrap errors in local newtypes implementing `IntoResponse`/`ResponseError`. Internally: enum dispatch for closed sets, traits only at extension seams; identifiers as newtypes constructible only from `SchemaGraph`; schema snapshots cloned before any `.await`; `RwLock<Arc<SchemaGraph>>` (or `ArcSwap`) for lock-free reads. Full detail in `ARCHITECTURE.md`.

**Major components:**
1. `sqlx-admin-core` - engine: DTOs, router, introspection, query engine, forms/type map, Askama render, security, audit, assets
2. `sqlx-admin-axum` / `sqlx-admin-actix` - < 500 LOC type translators + mount helpers; zero business logic
3. `sqlx-admin` - facade with additive features (`axum`, `actix`, `audit-log`, `macros`) and prelude
4. `sqlx-admin-macros` - leaf proc-macro crate; emits `::sqlx_admin::...` paths, no dependency on core
5. Unpublished E2E crate - the only place both adapters coexist; runs identical HTTP assertions against both

### Critical Pitfalls

Top 5 from `PITFALLS.md` (21 total, each mapped to a phase):

1. **SQL injection through "validated" identifiers, ORDER BY and filter operators** - identifiers only via `SchemaGraph`-constructed newtypes with quoting `Display`; direction/operator/action as enums; clamp `per_page`; fuzz with hostile identifiers and assert only graph names appear in generated SQL.
2. **Arbitrary PostgreSQL type decoding (`PgRow`) and NULL vs empty vs missing** - central `CellValue` decoder, never `Row::get`, always `Option<T>`, `Unsupported` fallback instead of errors; one documented NULL policy with a `Field<T> { Missing, Null, Value }` form model and a per-type round-trip matrix.
3. **Pool starvation, leaked transactions and lost updates / lying audit diffs** - pass `&mut PgConnection` into helpers; one transaction per mutation (`SELECT ... FOR UPDATE` -> mutate `RETURNING` -> audit insert -> commit); tests with `max_connections = 1` and concurrent edits.
4. **CSRF that looks right but isn't, plus Alpine expression injection / `x-html` XSS** - HMAC verified with `verify_slice`, double-submit cookie, enforced in core after method override; never interpolate data into `x-*` expressions (use `data-*` + `x-text`), and keep Askama auto-escaping with `|safe` banned.
5. **Feature unification and rust-embed packaging/debug-release divergence** - adapter features opt-in only, CI matrix over each combination, assets inside `crates/sqlx-admin-core/assets/`, verified with `cargo package --list` and a packaged-crate build.

Also high-impact: Axum/Actix behavioral divergence (#17), stale/incomplete `SchemaGraph` (#11), composite PK path encoding (#18), masking side channels (#20), SQLSTATE-vs-message error mapping (#19), crates.io publish irreversibility (#14), MSRV drift (#13).

## Implications for Roadmap

Recommended structure: **7 phases**, aligned with the SPEC's 5 coarse phases but sized for GSD end-to-end success criteria. Each phase must leave the dual-framework E2E suite green.

### Phase 1: Workspace Foundation & Core Contract
**Rationale:** Every later phase inherits manifests, lints, MSRV and the DTO seam; retrofitting is churn. No database needed.
**Delivers:** Five-crate workspace with workspace-inherited manifests, edition 2024 / MSRV 1.94, `unwrap_used`/`expect_used` deny lints, toolchain file, CI skeleton (fmt, clippy, MSRV, feature-matrix stubs); `v0.0.1` crate-name reservations with real metadata; core `AdminRequest`/`AdminResponse`/`AdminError`/`Route` parser/`AdminPanel` skeleton with unit tests; security-relevant fields (CSRF key, read-only flag, mask config) designed into the DTO/config from day one.
**Addresses:** Framework-agnostic dispatcher; crate name reservation.
**Avoids:** #12 feature unification, #13 MSRV drift, #14 publish ordering, #15 docs.rs metadata, #16 compile time.
**Research flag:** standard patterns - skip research-phase.

### Phase 2: Dual-Framework Walking Skeleton
**Rationale:** Proves the adapter boundary before any SQL exists - the highest-leverage step. Build the shared E2E harness here, not at the end; it becomes the definition of done for every later phase.
**Delivers:** Axum and Actix adapters serving a static admin page; extension traits; local error newtypes (correct under the orphan rule); identical HTTP assertions against both test servers; base-path, header and cookie plumbing tests.
**Uses:** axum 0.8.9, actix-web 4.24.2 (`default-features = false`), tower/http-body-util dev deps.
**Avoids:** #17 Axum/Actix divergence, #6 CSRF header plumbing, #4 pool basics.
**Research flag:** standard patterns (framework test utilities are well documented).

### Phase 3: Schema Introspection & Read-Only Browser
**Rationale:** Introspection is the first real slice and a bug there poisons everything; introspection-first is security-first because the same `SchemaGraph` drives allowlisting. This is the largest phase - plan it as several plans.
**Delivers:** `SchemaGraph` from `pg_catalog` (tables/views/partitions, columns, PKs, FKs, enums; privileges filtered; audit/migration tables excluded; built in one `REPEATABLE READ` transaction); schema-qualified validated identifier newtypes; list view (capped pagination, sort, search, allowlisted filters), detail view; Askama layout/sidebar/table partials; embedded assets from inside the core crate; dark mode, responsive, accessible basics; PK tuple codec for detail URLs; gnarly-schema fixture tests (mixed case, reserved words, views, no-PK tables, duplicate names across schemas).
**Addresses:** Schema discovery + table browser, list view, detail view, safe dynamic SQL, embedded assets, base path, usable UI.
**Avoids:** #1, #2, #3 (paging), #4, #8 Askama escaping, #9 Alpine injection, #10 rust-embed, #11 SchemaGraph completeness, #21 statement churn.
**Research flag:** needs deeper research - Askama 0.16 API details, catalog SQL specifics, and the Alpine CSP decision (`unsafe-eval` vs CSP build).

### Phase 4: CRUD Write Paths
**Rationale:** CRUD requires forms, CSRF and constraint mapping together - shipping mutations without any one creates a security hole or an unusable form. CSRF and read-only enforcement land with the first mutating routes, not later.
**Delivers:** Dynamic form renderer from `ColumnKind`; tri-state NULL policy; insert/update/delete in one transaction with `FOR UPDATE`/`RETURNING`; SQLSTATE-based constraint mapping to fields; FK lookup endpoint + Alpine combobox; composite PK support across all routes (property-tested codec); CSRF verification and read-only gate enforced in the dispatcher.
**Addresses:** CRUD forms, type-aware widgets, FK picker, composite PKs, friendly constraint errors, CSRF, read-only mode (enforcement).
**Avoids:** #1, #2 (bind direction), #3 (forms), #4, #5 lost updates, #6 CSRF, #9 Alpine injection, #18 composite PK, #19 SQLSTATE.
**Research flag:** needs deeper research - SQLx 0.9 dynamic decode API minutiae (MEDIUM) and the type-mapping matrix.

### Phase 5: Security Guardrails & Audit
**Rationale:** Masking must be a data-layer policy, not a template concern; audit needs CRUD and stable diff shapes; these are the trust features that make the panel production-pointable.
**Delivers:** `ColumnPolicy` applied at the decoder/serializer/filter/sort/search/FK/audit layers; table allow/deny lists; `AdminActor` injection in both adapters; transactional `_admin_audit_logs` with canonical JSON before/after images and redacted sensitive diffs; audit viewer with Alpine diff drawer; sentinel-absence sweep across every route.
**Addresses:** Column masking, allow/deny lists, `AdminActor`, transactional audit + viewer.
**Avoids:** #7 lying audit, #20 masking side channels, hardens #6.
**Research flag:** some research - SQLSTATE downcast details and audit JSON canonicalization.

### Phase 6: Umbrella Wiring, Macros & Demo Examples
**Rationale:** Macros are independent once the `AdminResource` trait shape stabilizes; the umbrella must compile in every feature combination before examples can prove it.
**Delivers:** Umbrella `dep:` feature wiring + prelude; `#[derive(AdminResource)]` proc macro (leaf crate, path escape hatch); `axum-saas-demo` and `actix-saas-demo` on ephemeral PostgreSQL; full feature-powerset CI matrix green.
**Addresses:** Optional macros, dual-framework demonstration.
**Avoids:** #12 feature unification (verified), #9 macro cycle.
**Research flag:** standard patterns.

### Phase 7: Documentation, CI Matrix & v0.1.0 Release
**Rationale:** Publication is permanent - it must be last, ordered, and rehearsed.
**Delivers:** Rustdoc with `missing_docs` + runnable doctests for both frameworks; docs pages and both `llms.txt` updated; docs.rs metadata per crate; `RUSTDOCFLAGS="-D warnings"` docs job; release checklist with ordered publish (core -> macros -> adapters -> umbrella) of all five crates at v0.1.0.
**Addresses:** Documentation contract, v0.1.0 publication.
**Avoids:** #14 publish ordering/irreversibility, #15 docs.rs.
**Research flag:** standard patterns (Cargo publishing is well documented).

### Phase Ordering Rationale

- **The dependency graph dictates the order:** `SchemaGraph` -> allowlisting -> list/read -> forms/CRUD -> audit. Every schema-driven feature reads the same graph, so introspection cannot come later.
- **The walking skeleton comes before SQL** because the adapter boundary is the project's core bet; proving it with a static page is cheaper than debugging it through a query engine.
- **Security is designed in Phase 1, enforced with the first route that needs it:** CSRF with mutations (Phase 4), masking/audit once mutations exist (Phase 5). The SPEC's phase grouping and the feature dependency graph agree on this shape.
- **Composite PKs land with routing (Phase 3 codec, Phase 4 everywhere):** retrofitting URL shapes is the most expensive avoidable rework.
- **Release is its own phase** because crates.io versions are permanent and the publish order spans all five crates.

### Research Flags

Phases likely needing deeper research during planning:
- **Phase 3:** Askama 0.16 API details, PostgreSQL catalog query specifics, Alpine CSP strategy.
- **Phase 4:** SQLx 0.9 `PgRow`/`PgValueRef` decode API (MEDIUM confidence), type-mapping matrix, Actix body-limit defaults.
- **Phase 5:** SQLSTATE/PgDatabaseError downcast API, audit diff canonicalization.

Phases with standard patterns (skip research-phase):
- **Phase 1:** workspace scaffolding, lints, CI skeleton.
- **Phase 2:** Axum/Actix test utilities are well documented.
- **Phase 6:** proc-macro basics and feature wiring.
- **Phase 7:** Cargo publishing and docs.rs metadata.

## Confidence Assessment

| Area | Confidence | Notes |
|------|------------|-------|
| Stack | HIGH | Every version verified against crates.io/docs.rs on 2026-12-20; API-level integration judgments (Askama details, rustls providers, syn 2 vs 3) are MEDIUM and flagged inline |
| Features | HIGH | Established product references verified from official docs; Rust competitor landscape assessed from crates.io metadata and `adminx` rustdoc; Hasura console details from general knowledge (MEDIUM) |
| Architecture | HIGH | Crate boundaries, request flow, dispatch strategy and feature layering follow ecosystem precedent; crate-specific API minutiae MEDIUM |
| Pitfalls | HIGH | Failure modes verified against SQLx/Askama/rust-embed/Axum/Actix docs; exact third-party defaults (body limits, escaping details) to re-verify against pinned versions |

**Overall confidence:** HIGH for roadmap decisions; MEDIUM for specific crate API details that must be re-verified during implementation.

### Gaps to Address

- **`http` sharing in core:** architecture recommends core-owned primitives (Actix reaches `http` 0.2 via actix-http, Axum uses `http` 1), but the alternative is acceptable - decide at scaffold time.
- **hmac/sha2 digest pair:** SPEC pins hmac 0.12 + sha2 0.10; latest is 0.13 + 0.11. Pick one consistent pair at scaffold and never mix digest majors.
- **Asset canonical location:** SPEC puts assets at workspace root; crates.io packaging requires them inside `crates/sqlx-admin-core/`. Move them and update SPEC/AGENTS.
- **Alpine CSP strategy:** `'unsafe-eval'` vs the Alpine CSP build - decide in Phase 3.
- **rustls provider:** `tls-rustls` selects ring; document the conflict if a host app forces aws-lc-rs.
- **PostgreSQL major for compose/CI:** pin an explicit tag at scaffold time and matrix the oldest supported major.
- **Masking vs PK/FK columns:** disallow masking key columns or document consequences - decide in Phase 5.
- **UI design source:** ui-ux-pro-max skill must be available for admin templates and demos before Phase 3 UI work.
- **`#[sqlx::test]` fixture API and Actix `FormConfig`/`PayloadConfig` defaults:** verify against the pinned versions in Phases 3-4.

## Sources

### Primary (HIGH confidence)
- crates.io API metadata for every pinned crate - versions, `rust_version`, edition (fetched 2026-12-20)
- docs.rs: SQLx 0.9.1 (`QueryBuilder`, `#[sqlx::test]`, `PgRow`), Askama 0.16.1, rust-embed 8.14.0, Axum, Actix-web 4.24.2 / actix-http 3.23.3
- In-repo: `SPEC.md` (master blueprint), `.planning/PROJECT.md`, `AGENTS.md`
- Official product docs: Django Admin, ActiveAdmin v3, Directus, Forest Admin, Adminer, pgAdmin 4; `adminx` rustdoc
- Cargo Book - publishing permanence, yank semantics, 10 MB limit

### Secondary (MEDIUM confidence)
- Hasura Console behavior - general product knowledge; console docs unavailable in this runtime
- Rust competitor landscape - crates.io search metadata and rustdoc, not full product docs
- Ecosystem API judgments not re-verified in this runtime - Askama 0.16 details, Alpine CSP behavior, rustls provider interactions, syn 2 vs 3, exact framework body-limit defaults

---

*Research completed: 2026-12-20*
*Ready for roadmap: yes*
