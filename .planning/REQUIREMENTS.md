# Requirements: sqlx-admin

**Defined:** 2026-12-20
**Core Value:** Mount a secure, schema-aware admin panel into an existing Rust app with one line of
code - no ORM, no Node.js, no second service - and have it behave identically on Axum and
Actix-web.

## v1 Requirements

Requirements for the initial release (`v0.1.0`). Each maps to exactly one roadmap phase.

### Workspace & Tooling (SETUP)

- [x] **SETUP-01**: Five-crate Cargo workspace (`sqlx-admin`, `sqlx-admin-core`,
  `sqlx-admin-axum`, `sqlx-admin-actix`, `sqlx-admin-macros`) builds on Rust 1.94 / edition 2024
  with `[lints] workspace = true` in every crate.
- [x] **SETUP-02**: All five crate names are reserved on crates.io with `v0.0.1` placeholders
  carrying real metadata (description, license, repository, docs.rs config).
- [x] **SETUP-03**: CI gates pass: `cargo fmt --check`, `cargo clippy -D warnings`,
  `cargo test`, MSRV 1.94 check, `cargo deny check`, `cargo audit`, and the docs/config linters.

### Core Engine (CORE)

- [x] **CORE-01**: `AdminPanel::handle(AdminRequest) -> Result<AdminResponse, AdminError>`
  dispatches every admin route inside `sqlx-admin-core`.
- [x] **CORE-02**: One typed `AdminError` enum (`thiserror`); core never panics on request data.
- [x] **CORE-03**: `sqlx-admin-core` has zero dependencies on `axum` or `actix-web` (including
  dev-dependencies).
- [x] **CORE-04**: Route parsing covers `/`, `/assets/{file}`, `/{table}`, `/{table}/new`,
  `/{table}/{pk}`, `/api/fk-lookup/{table}`, `/audit-logs` and `/schema/refresh`.

### Framework Adapters (ADAPT)

- [x] **ADAPT-01**: Axum 0.8 adapter mounts via an extension trait, only translates
  request/response types, and stays under 500 LOC.
- [x] **ADAPT-02**: Actix-web 4 adapter mounts via an extension trait with behavior identical to
  Axum, and stays under 500 LOC.
- [x] **ADAPT-03**: One shared end-to-end HTTP suite runs unchanged against both framework test
  servers.
- [x] **ADAPT-04**: Both adapters strip an arbitrary mount base path identically, and the panel
  renders its base path into templates.

### Schema Introspection (SCHEMA)

- [x] **SCHEMA-01**: `SchemaGraph` discovers tables and views in allowed schemas, excluding
  `_sqlx_migrations` and internal audit tables.
- [x] **SCHEMA-02**: Column metadata includes data type, `udt_name`, nullability, default,
  primary-key flag and maximum length.
- [x] **SCHEMA-03**: Foreign keys map child columns to parent tables/columns, with an automatic
  human-readable display column.
- [x] **SCHEMA-04**: PostgreSQL enums are introspected with all variants for `<select>` rendering.
- [x] **SCHEMA-05**: `/schema/refresh` rebuilds the schema graph safely without a restart.

### Dynamic Query Engine (QUERY)

- [x] **QUERY-01**: List view paginates with a hard server-side cap on `per_page`.
- [x] **QUERY-02**: Sorting is allowlisted against the schema graph; direction is an enum.
- [x] **QUERY-03**: Free-text search runs over configured or string columns with bound `ILIKE`.
- [x] **QUERY-04**: Column filters support the v0.1 operators (eq, contains, gt/lt, is null) with
  allowlisted columns and operators.
- [x] **QUERY-05**: Detail view reads one record by primary key, including composite keys.
- [x] **QUERY-06**: Large tables use approximate counts (`pg_class.reltuples`) and a keyset
  pagination fallback for deep pages.
- [x] **QUERY-07**: No identifier from HTTP reaches SQL without `SchemaGraph` validation, and every
  value is bound with `QueryBuilder::push_bind()`.

### User Interface (UI)

- [x] **UI-01**: Askama layout, sidebar navigation, list, detail and form views render server-side.
- [x] **UI-02**: CSS, vendored Alpine.js and icons are embedded via `rust-embed` and served with
  correct MIME types.
- [x] **UI-03**: Alpine `dataTable()` manages search, filters, sort, selection and URL state sync.
- [x] **UI-04**: Dark/light mode, responsive layouts at 375/768/1024/1440 px, and accessible basics
  (focus states, 4.5:1 contrast, keyboard operability) are in place.
- [x] **UI-05**: All UI work is designed through the ui-ux-pro-max skill and recorded in
  `docs/frontend.md`.

### CRUD & Forms (CRUD)

- [x] **CRUD-01**: Dynamic form widgets cover the v0.1 type set (uuid, ints, floats, numeric, bool,
  text, dates/timestamps, JSON/JSONB, enums, nullable variants).
- [x] **CRUD-02**: Create, update and delete run in one transaction with `RETURNING`.
- [x] **CRUD-03**: Form state distinguishes missing, null and value (`Field<T>` tri-state).
- [x] **CRUD-04**: PostgreSQL constraint errors map to field-level messages and preserve submitted
  values.
- [x] **CRUD-05**: FK lookup endpoint returns id + label, and the Alpine combobox is
  keyboard-navigable.
- [x] **CRUD-06**: Composite primary keys work across detail, edit, delete and FK lookup, with a
  property-tested tuple codec.
- [x] **CRUD-07**: Delete requires an explicit confirmation modal.
- [x] **CRUD-08**: Writes to masked columns are rejected.

### Security (SEC)

- [x] **SEC-01**: CSRF token is HMAC-signed, delivered via `<meta>` + `HttpOnly; SameSite=Strict`
  cookie, and verified from `X-CSRF-Token` for every mutation in core.
- [x] **SEC-02**: `read_only(true)` rejects all mutations with `403` and hides mutation controls,
  verified by tests (not only by hidden buttons).
- [x] **SEC-03**: Table include/exclude lists are enforced at introspection time.
- [x] **SEC-04**: Column masking is enforced at render and write; masked values never appear in
  HTML responses.
- [x] **SEC-05**: `AdminActor` is extracted from both frameworks' request extensions and shown in
  the audit trail.

### Audit Log (AUDIT)

- [x] **AUDIT-01**: `_admin_audit_logs` is created automatically, and each mutation writes its audit
  row in the same transaction.
- [x] **AUDIT-02**: Audit rows store canonical before/after JSON with sensitive values redacted.
- [x] **AUDIT-03**: Audit viewer lists and filters entries and shows a diff drawer in Alpine.

### Macros (MACRO)

- [x] **MACRO-01**: `#[derive(AdminResource)]` is available behind the optional `macros` feature.

### Release & Documentation (RELEASE)

- [x] **RELEASE-01**: Rustdoc passes `#![warn(missing_docs)]` and `RUSTDOCFLAGS="-D warnings"`, with
  runnable doctests for both frameworks.
- [x] **RELEASE-02**: Docs pages, README and both `llms.txt` files describe the shipped API.
- [x] **RELEASE-03**: `docs.rs` metadata is configured and all five crates are published at
  `v0.1.0` in dependency order (core -> macros -> adapters -> umbrella).

## v2 Requirements

Tracked for future releases. `DATA-02`, `EXT-02` and `EXT-04` were promoted into Phase 7 and shipped
in `v0.2.0`; the rest stay deferred.

### Data Workflows

- **DATA-01**: CSV/JSON bulk export.
- [x] **DATA-02**: Bulk actions and custom row actions. (Phase 7, v0.2.0)
- **DATA-03**: File upload fields via a pluggable storage trait.
- **DATA-04**: Inline related-record lists on the detail page (read-only first).
- **DATA-05**: Saved views / filter presets.

### Databases

- **DB-01**: MySQL support via a feature flag.
- **DB-02**: SQLite support via a feature flag.

### Extensibility

- **EXT-01**: Authorizer / RBAC hook (read-only policy seam).
- [x] **EXT-02**: Plugin system and custom field renderers. (Phase 7, v0.2.0)
- **EXT-03**: i18n of the UI.
- [x] **EXT-04**: Dashboard widgets and charts. (Phase 7, v0.2.0)

## Out of Scope

Explicitly excluded. Documented to prevent scope creep.

| Feature | Reason |
|---------|--------|
| Built-in login / user management / password reset | The embedding app owns auth; the panel only receives `AdminActor`. |
| Arbitrary SQL console | Bypasses allowlists, masking, pagination and audit; use pgAdmin/psql. |
| DDL / schema editor | Schema belongs to migrations; a UI that mutates it can break the app. |
| Backup / restore / role management | Different product category; use pgAdmin or managed database tooling. |
| GraphQL/REST API generation | The embedding app already has an API; this is a UI-only admin. |
| Real-time / websocket updates | High complexity, low admin value; explicit refresh instead. |
| Workflow / approval engine | Requires an identity and policy model the panel does not own. |
| Full RBAC / permission matrix in v0.1 | Would drift from the app's authorization and create false safety. |
| React/Vue SPA frontend | Violates the zero-build single-binary value proposition. |
| Node.js/npm/webpack/Vite in the product build | Same reason; Node is dev tooling only. |
| ORM lock-in (SeaORM/Diesel rewrite) | The product exists on raw SQLx. |
| Official affiliation with LaunchBadge / SQLx | Independent community project; trademark etiquette. |

## Traceability

Which phases cover which requirements. Populated during roadmap creation.

| Requirement | Phase | Status |
|-------------|-------|--------|
| SETUP-01 | Phase 1 | Complete |
| SETUP-02 | Phase 1 | Complete |
| SETUP-03 | Phase 1 | Complete |
| CORE-01 | Phase 1 | Complete |
| CORE-02 | Phase 1 | Complete |
| CORE-03 | Phase 1 | Complete |
| CORE-04 | Phase 1 | Complete |
| ADAPT-01 | Phase 2 | Complete |
| ADAPT-02 | Phase 2 | Complete |
| ADAPT-03 | Phase 2 | Complete |
| ADAPT-04 | Phase 2 | Complete |
| SCHEMA-01 | Phase 3 | Complete |
| SCHEMA-02 | Phase 3 | Complete |
| SCHEMA-03 | Phase 3 | Complete |
| SCHEMA-04 | Phase 3 | Complete |
| SCHEMA-05 | Phase 3 | Complete |
| QUERY-01 | Phase 3 | Complete |
| QUERY-02 | Phase 3 | Complete |
| QUERY-03 | Phase 3 | Complete |
| QUERY-04 | Phase 3 | Complete |
| QUERY-05 | Phase 3 | Complete |
| QUERY-06 | Phase 3 | Complete |
| QUERY-07 | Phase 3 | Complete |
| UI-01 | Phase 3 | Complete |
| UI-02 | Phase 3 | Complete |
| UI-03 | Phase 3 | Complete |
| UI-04 | Phase 3 | Complete |
| UI-05 | Phase 3 | Complete |
| CRUD-01 | Phase 4 | Complete |
| CRUD-02 | Phase 4 | Complete |
| CRUD-03 | Phase 4 | Complete |
| CRUD-04 | Phase 4 | Complete |
| CRUD-05 | Phase 4 | Complete |
| CRUD-06 | Phase 4 | Complete |
| CRUD-07 | Phase 4 | Complete |
| CRUD-08 | Phase 4 | Complete |
| SEC-01 | Phase 4 | Complete |
| SEC-02 | Phase 4 | Complete |
| SEC-03 | Phase 5 | Complete |
| SEC-04 | Phase 5 | Complete |
| SEC-05 | Phase 5 | Complete |
| AUDIT-01 | Phase 5 | Complete |
| AUDIT-02 | Phase 5 | Complete |
| AUDIT-03 | Phase 5 | Complete |
| MACRO-01 | Phase 6 | Complete |
| RELEASE-01 | Phase 6 | Complete |
| RELEASE-02 | Phase 6 | Complete |
| RELEASE-03 | Phase 6 | Complete |
| DATA-02 | Phase 7 | Complete |
| EXT-02 | Phase 7 | Complete |
| EXT-04 | Phase 7 | Complete |

**Coverage:**
- v1 requirements: 48 total
- Mapped to phases: 48
- v2 requirements promoted in Phase 7: 3 (DATA-02, EXT-02, EXT-04)
- Unmapped: 0 ✓

---
*Requirements defined: 2026-12-20*
*Last updated: 2026-12-26 after Phase 7 completion*
