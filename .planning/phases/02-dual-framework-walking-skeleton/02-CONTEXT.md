# Phase 2: Dual-Framework Walking Skeleton - Context

**Gathered:** 2026-12-20
**Status:** Ready for planning

<domain>
## Phase Boundary

Mount the Phase 1 core contract through both the Axum 0.8 and Actix-web 4 adapters and prove identical behavior with one shared end-to-end HTTP suite. Covers ADAPT-01..04: thin extension-trait mount APIs, identical base-path stripping, and adapter LOC limits. No SQL, no schema, no UI templates, no CRUD - the panel still answers 501/405/301/400/404 from the Phase 1 dispatcher; this phase proves the framework boundary around it.

</domain>

<decisions>
## Implementation Decisions

### Mount API
- **D-01:** Axum exposes `AdminPanelAxumExt::into_axum_router(self, base_path: &str) -> axum::Router` and Actix exposes `AdminPanelActixExt::into_actix_scope(self, base_path: &str) -> actix_web::Scope`, both consuming the panel. The returned value is already mounted at `base_path`. This deliberately deviates from `SPEC.md` §4.5's zero-arg Axum snippet so both adapters own stripping and base-path wiring identically (ADAPT-04); the deviation is noted for maintainer review. — **Reversibility:** costly — it is the public mount API both adapters and every downstream demo/template depend on.
- **D-02:** Adapter crates stay dependency-thin and logic-free: `sqlx-admin-axum` depends on `axum = "0.8"`, `tower = "0.5"` (tests) and `sqlx-admin-core = { path, version }`; `sqlx-admin-actix` depends on `actix-web = "4"` and `sqlx-admin-core = { path, version }`. No HTML, no routing policy, no SQL in either adapter.

### Base path
- **D-03:** The `base_path` argument is the single source of truth: the adapter normalizes it through `AdminConfig`, writes it into the consumed panel's config, and mounts at exactly that prefix (`Router::nest` for Axum, `web::scope` for Actix). The stripped prefix and the rendered links can never drift. — **Reversibility:** costly — templates and demos in later phases build on this invariant.
- **D-04:** `AdminRequest.path` reaching core is always already relative to the mount. In this phase the observable proof of base-path rendering is the `301` redirect `Location` (canonical path prefixed with `base_path`) plus identical behavior under two different prefixes (`/admin`, `/internal/db`).

### Shared E2E suite
- **D-05:** A dedicated unpublished workspace member `crates/sqlx-admin-e2e` (`publish = false`) owns ONE request table and runs it unchanged against both frameworks' in-process test services: Axum via `tower::ServiceExt::oneshot`, Actix via `actix_web::test::{init_service, call_service, TestRequest}`. It depends on both adapters and the core.
- **D-06:** The suite asserts, for every request: status code, `Content-Type`, `Allow`/`Location` headers, and body bytes - equal between the two adapters AND equal to `AdminPanel::handle` called directly on the same `AdminRequest`. No network, no live server, no PostgreSQL.
- **D-07:** The request table covers all eight routes, a wrong method (405 + `Allow`), a non-canonical path (301), a malformed escape (400) and an unknown path (404), under at least two mount prefixes.
- **D-08:** Each adapter crate carries a test (or CI check) asserting its non-test source stays under 500 LOC (ADAPT-01/02).

### Translation details
- **D-09:** Shared translation lives in core as constructors/helpers on the DTOs (e.g. a request constructor taking method/path/query/headers/body/actor, and cookie-pair parsing); adapters only extract framework-specific pieces and convert types.
- **D-10:** Actix-web's `http` 0.2 types are converted at the adapter boundary into the core's `http` 1.x types (method via `as_str().parse()`, headers by iteration); no 0.2 type ever enters core. Axum already uses `http` 1.x and passes through directly.
- **D-11:** `AdminActor` is read from request extensions in both adapters (Axum `parts.extensions.get::<AdminActor>()`, Actix `req.extensions().get::<AdminActor>()`) and defaults to `None`.
- **D-12:** Response cookies are appended as separate `Set-Cookie` headers; `ResponseBody` maps to bytes without re-deriving `Content-Type` (core constructors already set it).

### the agent's Discretion
- Exact helper names/signatures on the DTOs, the size and shape of the shared request table, and how the LOC check is written.
- Whether the E2E crate's tests are one integration file or several modules.
- Feature naming inside the adapters (none are required by ADAPT-01/02).

</decisions>

<canonical_refs>
## Canonical References

**Downstream agents MUST read these before planning or implementing.**

### Product and scope
- `SPEC.md` §4.1 (DTO fields, adapter responsibilities) and §4.5 (mount API target) — the contract this phase realizes.
- `.planning/ROADMAP.md` § Phase 2 — goal and five success criteria.
- `.planning/REQUIREMENTS.md` — ADAPT-01..04 are this phase's contract.
- `.planning/PROJECT.md` — architecture constraint: core never depends on axum/actix-web; adapters < 500 LOC.

### Prior phase decisions
- `.planning/phases/01-workspace-foundation-core-contract/01-CONTEXT.md` — locked decisions D-01..D-15 (route parser, dispatcher, error mapping, base_path in AdminConfig).
- `.planning/phases/01-workspace-foundation-core-contract/01-RESEARCH.md` — validated probe patterns (slice-based routing, error mapping) and the http 0.2 vs 1.x pitfall.
- `.planning/phases/01-workspace-foundation-core-contract/01-VERIFICATION.md` — what Phase 1 actually proved.

### Engineering rules
- `AGENTS.md` — zero-panic, framework separation, quality gates, documentation contract.
- `docs/architecture.md` and `docs/development.md` — must stay in sync with the adapter boundary described here.

</canonical_refs>

<code_context>
## Existing Code Insights

### Reusable Assets
- `crates/sqlx-admin-core/src/{panel,request,response,route,error,config}.rs` + `lib.rs` re-exports: the whole framework-agnostic contract (`AdminPanel::handle`, `AdminRequest`, `AdminResponse`, `ResponseBody`, `Route`, `AdminError`, `AdminConfig`).
- `crates/sqlx-admin-core/tests/contract.rs`: the existing public-API integration test pattern the E2E crate can mirror.
- Root `Cargo.toml`: `[workspace.dependencies]` (already holds http, thiserror, percent-encoding, serde_json, sqlx) and the strict `[workspace.lints]` policy every adapter must inherit with `[lints] workspace = true`.
- `crates/sqlx-admin-{axum,actix}/src/lib.rs`: placeholder crate docs only - both adapters start from zero code but inherit the manifest metadata pattern.

### Established Patterns
- Owned DTOs made of `http` types; no framework type crosses into core.
- Static-first route matching with typed errors; method dispatch separate from the path enum.
- Inline `#[cfg(test)]` unit tests plus `tests/` integration suites; every public item documented (`missing_docs` + `-D warnings`).
- Zero-panic lint policy: no `unwrap`/`expect`/`panic`/`indexing_slicing`/`as` casts outside tests.

### Integration Points
- `crates/sqlx-admin-axum/Cargo.toml` and `crates/sqlx-admin-actix/Cargo.toml` - add framework + core path deps here.
- Root `Cargo.toml` `[workspace.dependencies]` - add `axum`, `tower`, `actix-web` here (single-source versions).
- `crates/sqlx-admin-core/src/lib.rs` - add the shared translation helpers (D-09) here.
- `.github/workflows/quality.yml` - existing Rust gates run over the new crates automatically once they are workspace members.

</code_context>

<specifics>
## Specific Ideas

- SPEC §4.5 mount target: `.nest("/admin", admin.into_axum_router())` and `cfg.service(admin.into_actix_scope("/admin"))` - this phase realizes the same user-facing mount experience (with the base-path argument decision D-01 documented as a deviation).
- Actix-web 4 re-exports `http` 0.2 types; Phase 1 research already verified this duplicate-major pitfall and the planned `deny.toml` skip for Phase 2.
- The `301` redirect Location is the only base-path-rendering surface that exists before the Phase 3 templates; the E2E suite must assert it.

</specifics>

<deferred>
## Deferred Ideas

None - discussion stayed within phase scope.

</deferred>

---

*Phase: 2-Dual-Framework Walking Skeleton*
*Context gathered: 2026-12-20*
