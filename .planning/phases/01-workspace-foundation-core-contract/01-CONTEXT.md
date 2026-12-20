# Phase 1: Workspace Foundation & Core Contract - Context

**Gathered:** 2026-12-20
**Status:** Ready for planning

<domain>
## Phase Boundary

Establish the five-crate Cargo workspace (`sqlx-admin`, `sqlx-admin-core`, `sqlx-admin-axum`, `sqlx-admin-actix`, `sqlx-admin-macros`), make the CI quality gates pass, reserve the five crate names on crates.io at `v0.0.1`, and implement the framework-agnostic core contract in `sqlx-admin-core`: owned `AdminRequest`/`AdminResponse` DTOs, a typed `Route` parser covering all eight admin routes, a fully typed `AdminError`, and the `AdminPanel::handle` dispatcher skeleton. Covers SETUP-01..03 and CORE-01..04. No SQL, no schema introspection, no UI, no adapters beyond compiling stubs (those belong to phases 2–5).

</domain>

<decisions>
## Implementation Decisions

### Route parser
- **D-01:** `Route` is a pure enum describing the path only; `Route::Row { table: String, pk: String }` keeps `pk` as a single `String` for now. In Phase 4 it becomes a `PrimaryKey` type (`Vec<String>` + tuple codec) without breaking the enum shape.
- **D-02:** Paths are normalized (trailing slash, empty segments) and a non-canonical path answers `301` redirect to the canonical URL; each segment is percent-decoded before matching. Malformed percent-encoding (`%ZZ`, `%2`) is a typed `AdminError::BadRequest` (400), never a panic.
- **D-03:** HTTP method is not part of `Route`. `AdminPanel::handle` matches `(method, route)` and answers `405 Method Not Allowed` with an `Allow` header when the path is known but the method is not.
- **D-04:** `AdminRequest.query_string` stays a raw string in this phase; typed parsing (`page`, `per_page`, `sort`, `dir`, `q`, `filter[...]`) belongs to the Phase 3 query engine.
- **D-05:** `/assets/{file}` is a nested path: `Route::Asset { path: Vec<String> }` captures everything after `/assets/`, matching rust-embed's nested path model.
- **D-06:** Static routes always win: matching order is static paths (`/assets`, `/api/fk-lookup`, `/audit-logs`, `/schema/refresh`, `/`) → `/{table}/new` → `/{table}/{pk}` → `/{table}`. Reserved names are documented and tested as unavailable table names.
- **D-07:** `{table}` accepts any non-empty decoded segment in Phase 1; validation against the `SchemaGraph` allowlist stays in Phase 3 (CORE-04 is parsing only).

### Dispatcher skeleton
- **D-08:** `AdminPanel::handle` returns `AdminError::NotImplemented { route }` → `501` with an empty body for routes whose real handlers arrive in later phases; every one of the eight routes is exercised by tests under CORE-01.
- **D-09:** `AdminPanel` is a minimal skeleton: `AdminPanel { config: AdminConfig }` plus `handle()`. `PgPool` and `SchemaGraph` are added in Phase 3 with the first SQL handlers.
- **D-10:** Adapters strip the mount base path and pass an already-relative path in `AdminRequest.path`; `base_path` lives in `AdminConfig` and is rendered into links/templates by core.
- **D-11:** `AdminResponse` carries a typed body enum `ResponseBody { Empty, Html(String), Json(serde_json::Value), Bytes(Vec<u8>) }` with constructors (`html`, `json`, `redirect`, `bytes`) that set `Content-Type` themselves. — **Reversibility:** costly — it is the public contract every adapter and handler matches on; changing it later touches both adapter crates and all handlers.

### Errors and HTTP types
- **D-12:** `AdminRequest`/`AdminResponse` use the `http` crate (`http::Method`, `http::StatusCode`, `http::HeaderMap`). CORE-03 forbids `axum`/`actix-web`, not `http`; adapters translate trivially. — **Reversibility:** costly — swapping to hand-rolled types would touch every DTO, adapter and test.
- **D-13:** The full `AdminError` taxonomy exists from Phase 1 (including `Database(#[from] sqlx::Error)`, `CsrfInvalid`, `ReadOnly`, `MaskedColumn`, `Forbidden`, `BadRequest`, `NotFound`, `MethodNotAllowed { allowed }`, `NotImplemented { route }`, `Internal`), even where variants are only exercised in later phases.
- **D-14:** Error→HTTP mapping and body rendering live in core: `AdminError::status_code()` and `AdminError::into_response(self) -> AdminResponse`. Adapters only convert `AdminResponse` into their framework type. — **Reversibility:** costly — it is the split that keeps adapters thin; moving it later would duplicate rendering across both adapter crates.
- **D-15:** Error bodies in Phase 1 are `text/plain` (code + message, e.g. `404 not_found: no route matches /nope`); the Askama error page arrives with the UI in Phase 3. Raw `sqlx::Error` text is not written into the body.

### the agent's Discretion
- CI pipeline structure: extending the existing `quality.yml` vs a separate Rust workflow, job layout, caching, and when the PostgreSQL service container appears (no DB tests exist in Phase 1).
- Internal crate version strategy (workspace `0.0.0` during development vs pre-bumped versions) and dependency ordering inside the workspace.
- Contents of the `v0.0.1` placeholder crates (empty `lib.rs`, README, metadata) and the exact `cargo publish` hand-off to the maintainer, whose token is required.
- Test organization for the shared route/error/dispatcher suites and fixture naming.

</decisions>

<canonical_refs>
## Canonical References

**Downstream agents MUST read these before planning or implementing.**

### Product and scope
- `SPEC.md` — master blueprint: crate layout (§3), DTO fields (§4.1), builder API target (§4.5), roadmap context (§5).
- `.planning/PROJECT.md` — project vision, constraints and locked key decisions.
- `.planning/REQUIREMENTS.md` — SETUP-01..03 and CORE-01..04 are this phase's contract; traceability table maps every requirement to a phase.
- `.planning/ROADMAP.md` § Phase 1 — goal and the five success criteria for this phase.

### Engineering rules
- `AGENTS.md` — operating rules: zero-panic, framework separation, SQL safety, quality gates, documentation contract.
- `docs/development.md` — toolchain, lint policy and local workflow expectations.
- `docs/architecture.md` — published architecture description that must stay in sync with the code.

</canonical_refs>

<code_context>
## Existing Code Insights

### Reusable Assets
- Root `Cargo.toml`: virtual workspace already declares `resolver = "3"`, `[workspace.package]` metadata (edition 2024, `rust-version = "1.94"`, dual license, repository/homepage/docs URLs) and the full `[workspace.lints]` policy. `members = []` is waiting for the five crates; every crate must add `[lints] workspace = true`.
- `rust-toolchain.toml`: stable channel with `rustfmt` + `clippy`; MSRV 1.94 is checked separately in CI.
- Linter configs already in place: `rustfmt.toml`, `clippy.toml`, `deny.toml`, `.editorconfig`, `.markdownlint-cli2.jsonc`, `.yamllint.yml`, `.taplo.toml`, `stylelint.config.mjs`, `eslint.config.mjs`, `.htmlhintrc`, `.shellcheckrc`, `.sqlfluff`, `lychee.toml`, `.gitleaks.toml`, `_typos.toml`.
- `scripts/lint.sh` and `.github/workflows/` (`quality.yml`, `pages.yml`) as the existing lint/CI entry points.

### Established Patterns
- Zero-panic and strict Clippy policy: `unwrap_used`, `expect_used`, `panic`, `todo`, `unimplemented`, `indexing_slicing`, `arithmetic_side_effects`, `as_conversions` and friends are denied workspace-wide. Code must use checked arithmetic, `get()` accessors and `?` propagation from the start.
- Documentation-first repository: docs site, README, both `llms.txt` files and SPEC already exist; no Rust source exists yet, so this phase creates the first code.
- `SPEC.md` is the source of truth; `AGENTS.md` defines how agents operate. Requirements are tracked in `.planning/`.

### Integration Points
- Root `Cargo.toml` `[workspace] members` — where the five crates get registered.
- `.github/workflows/quality.yml` — where Rust jobs (fmt, clippy, test, MSRV, deny, audit) get added next to the existing docs/config linters.
- `.planning/phases/01-workspace-foundation-core-contract/` — phase artifacts directory (checkpoint already written during discussion).

</code_context>

<specifics>
## Specific Ideas

- `AdminRequest` field list is already fixed by `SPEC.md` §4.1: `method`, `path`, `query_string`, `headers`, `cookies`, `body_bytes`, `actor: Option<AdminActor>`.
- `AdminResponse` shape is fixed by `SPEC.md` §4.1: `{ status, headers, cookies, body }`.
- The eight routes to parse are exactly: `/`, `/assets/{file}`, `/{table}`, `/{table}/new`, `/{table}/{pk}`, `/api/fk-lookup/{table}`, `/audit-logs`, `/schema/refresh`.
- Mounting API target (`SPEC.md` §4.5): `.nest("/admin", admin.into_axum_router())` and `cfg.service(admin.into_actix_scope("/admin"))` — the Phase 1 contract must not preclude it.

</specifics>

<deferred>
## Deferred Ideas

None — discussion stayed within phase scope.

</deferred>

---

*Phase: 1-Workspace Foundation & Core Contract*
*Context gathered: 2026-12-20*
