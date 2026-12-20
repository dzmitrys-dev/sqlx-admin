# Walking Skeleton — sqlx-admin

**Phase:** 1
**Generated:** 2026-12-20

## Capability Proven End-to-End

> A `GET /` request enters `sqlx-admin-core` as an owned `AdminRequest`, is parsed into a typed `Route`, dispatched by the single `AdminPanel::handle` entry point, rendered as a typed `AdminError`, and returned as an `AdminResponse` (501, empty body) — the framework-agnostic contract both the Axum and Actix-web adapters will mount in Phase 2.

## Architectural Decisions

| Decision | Choice | Rationale |
|---|---|---|
| Framework | Framework-agnostic core now; Axum 0.8 and Actix-web 4 adapters in Phase 2 | CORE-03: core never depends on either framework, so behavior cannot drift between them |
| HTTP types | `http` 1.x (`Method`, `StatusCode`, `HeaderMap`, `HeaderValue`) | D-12: the protocol-types crate both frameworks already use; adapters convert trivially |
| Data layer | SQLx 0.9 / PostgreSQL, `default-features = false` for now | No SQL exists in Phase 1; `PgPool` and `SchemaGraph` join `AdminPanel` in Phase 3 (D-09) |
| Error model | One `thiserror` `AdminError` enum owning `status_code()` and `into_response()` in core | D-14: keeps both adapters thin and identical; adapters only convert `AdminResponse` |
| Auth | None in the panel; the embedding app injects `AdminActor` | SPEC §4.4: the panel only receives the actor (`Option<AdminActor>` on the request today) |
| Deployment target | Library crates (no runtime deployment); local full-stack run is `cargo test --workspace --all-features` | The product ships as crates; the demos and the live sandbox are later phases |
| Directory layout | Five-crate workspace under `crates/`; core modules `config`, `error`, `panel`, `request`, `response`, `route` | SPEC §3 layout; one deep interface (`AdminPanel::handle`) over small focused modules |
| Quality gates | Workspace lint policy inherited by every crate; CI in `.github/workflows/quality.yml` | AGENTS.md: `[lints] workspace = true`, fmt/clippy/test/MSRV/deny/audit plus docs/config linters |

## Stack Touched in Phase 1

- [x] Project scaffold (workspace, build, lint, test runner)
- [x] Routing — the typed route parser and the `(method, route)` dispatcher, exercised through one real entry point
- [ ] Database — no read or write in Phase 1; SQLx error type is carried in the contract, real queries arrive with `SchemaGraph` in Phase 3
- [ ] UI — deferred to Phase 3 (Askama templates + rust-embed assets)
- [x] Deployment — no deploy target for library crates; the documented local full-stack run command is `cargo test --workspace --all-features`

## Out of Scope (Deferred to Later Slices)

- Axum and Actix-web adapter implementations and the shared end-to-end HTTP suite (Phase 2)
- PostgreSQL schema introspection, dynamic query engine, Askama UI, embedded assets (Phase 3)
- CRUD write paths, type-aware forms, CSRF, read-only enforcement (Phase 4)
- Masking, table policies, audit log and viewer (Phase 5)
- Umbrella feature flags, `#[derive(AdminResource)]`, demo apps, v0.1.0 publication (Phase 6)

## Subsequent Slice Plan

Each later phase adds one vertical slice on top of this skeleton without altering its architectural decisions:

- Phase 2: mount the same panel in both adapters and prove identical behavior with one shared HTTP suite
- Phase 3: introspect a live PostgreSQL schema and browse it read-only
- Phase 4: create, edit and delete records safely
- Phase 5: enforce column/table policies and audit every mutation
- Phase 6: umbrella facade, derive macro, demos, documentation and the ordered v0.1.0 release
