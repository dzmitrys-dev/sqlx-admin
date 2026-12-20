# Project Blueprint: `sqlx-admin` (Full-Cycle Agentic Development & Launch Spec for Axum + Actix-web)

## 1. Executive Summary & Product Positioning
* **Official Crate Name:** `sqlx-admin` (umbrella facade crate backed by `sqlx-admin-core`, `sqlx-admin-axum`, `sqlx-admin-actix`, and `sqlx-admin-macros`)
* **Brand Positioning & Tagline:** *"Drop-in, zero-config Admin UI for Rust (`Axum` & `Actix-web` + `SQLx`). Single binary, zero Node.js, safe by default."*
* **Ecosystem Disclaimer (Required in README & Docs):** Explicitly state *"Independent community crate built for SQLx — not officially affiliated with LaunchBadge / the core SQLx team"* to build trust and comply with open-source trademark etiquette.
* **Core Value Proposition:** A zero-config, single-binary, framework-agnostic admin dashboard for **both `Axum` and `Actix-web`** applications using `SQLx` (PostgreSQL). Developers mount it in one line of code—`.nest("/admin", admin.into_axum_router())` or `.service(admin.into_actix_scope("/admin"))`—and immediately get a secure, server-rendered UI enhanced with **Alpine.js** for browsing, filtering, editing, and auditing database records, with zero Node.js build steps and zero ORM lock-in.
* **Target Audience:** Rust backend engineers and SaaS teams building production APIs on `Axum` or `Actix-web` with `SQLx` who miss the productivity of Django Admin or Rails ActiveAdmin.
* **Strict Non-Goals (Scope Guardrails):**
  * Do NOT build a full-stack web framework.
  * Do NOT require Node.js, npm, webpack, or Vite at build time or runtime.
  * Do NOT require users to rewrite their data layer into SeaORM or Diesel.
  * Do NOT duplicate business logic, SQL builders, Askama templates, or embedded assets across the Axum and Actix adapters.

---

## 2. Agentic Coding Rules & Operational Guardrails
All autonomous coding agents working on this repository must obey the following engineering constraints:

1. **Zero-Panic Production Code:** Never use `.unwrap()` or `.expect()` in library crates. Propagate all errors cleanly via `thiserror` into a framework-agnostic `AdminError` enum in `sqlx-admin-core`, with thin `IntoResponse` (Axum) and `ResponseError` (Actix-web) conversions in their respective adapter crates.
2. **Strict Framework Separation:**
   * `sqlx-admin-core` MUST have zero dependency on `axum` or `actix-web`. It owns `AdminPanel`, `SchemaGraph`, `QueryBuilder`, `Askama` HTML rendering, `rust-embed` asset serving, CSRF verification logic, and transactional audit logging.
   * `sqlx-admin-axum` and `sqlx-admin-actix` must remain ultra-thin HTTP routing, header/cookie extraction, and body-parsing adapters (< 500 lines of code each).
3. **Strict SQL Injection Prevention:** Because table and column names are dynamic, **never** interpolate raw user input into SQL strings.
   * Every table name, column name, sort field, and filter operator from an HTTP request MUST be validated against the in-memory `SchemaGraph` allowlist inside `sqlx-admin-core`.
   * Once validated against the catalog, quote identifiers strictly with double quotes (`"table_name"`) and bind all values via `sqlx::QueryBuilder::push_bind()`.
4. **Compile-Time Templates & Embedded Assets:** All HTML must be rendered via `askama` (compile-time checked Jinja templates) inside `sqlx-admin-core`, and all static assets (CSS, vendored `alpine.min.js`, icons) must be compiled into the binary via `rust-embed`.
5. **MSRV & Toolchain:** Target Rust `1.94+` (matching `sqlx 0.9` MSRV), edition `2024`. Every commit must pass `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, and `cargo test --all-features`.
6. **Dual-Framework Verification Loop:** Before marking any milestone complete, agents must spin up an ephemeral PostgreSQL instance and run identical end-to-end HTTP integration test suites against **both** the Axum test server and the Actix-web test server.

---

## 3. Target Tech Stack (`Cargo.toml` Architecture)

### Workspace Layout
```text
sqlx-admin/
├── Cargo.toml                      # Virtual workspace root
├── SPEC.md                         # This master specification
├── README.md                       # 5-line quickstarts (Axum + Actix), GIF demo, community disclaimer
├── crates/
│   ├── sqlx-admin/                 # Public umbrella crate re-exporting core + feature-gated adapters
│   ├── sqlx-admin-core/            # Framework-agnostic engine: introspection, QueryBuilder, Askama UI, assets, audit
│   ├── sqlx-admin-axum/            # Thin Axum 0.8 adapter (feature = "axum")
│   ├── sqlx-admin-actix/           # Thin Actix-web 4 adapter (feature = "actix")
│   └── sqlx-admin-macros/          # Optional #[derive(AdminResource)] proc-macro (feature = "macros")
├── assets/                         # Vendored alpine.min.js + lightweight CSS (Pico/Tailwind compiled CSS)
└── examples/
    ├── axum-saas-demo/             # 1-command Axum demo with seeded SaaS tables & auth example
    └── actix-saas-demo/            # 1-command Actix-web demo with identical seeded SaaS tables
```

### Core Dependencies & Feature Flags
* **Umbrella Crate (`sqlx-admin`) Feature Flags:**
  * `axum` -> enables `sqlx-admin-axum`
  * `actix` -> enables `sqlx-admin-actix`
  * `audit-log` (default) -> enables transactional `_admin_audit_logs`
  * `macros` (default) -> enables `#[derive(AdminResource)]`
* **Core Engine (`sqlx-admin-core`):**
  * `sqlx = { version = "0.9", features = ["runtime-tokio", "tls-rustls", "postgres", "uuid", "chrono", "json", "rust_decimal"] }`
  * `askama = "0.16"`, `rust-embed = "8"`, `mime_guess = "2"`
  * `serde = { version = "1", features = ["derive"] }`, `serde_json = "1"`, `serde_urlencoded = "0.7"`
  * `uuid = { version = "1", features = ["v4", "serde"] }`, `chrono = { version = "0.4", features = ["serde"] }`, `rust_decimal = "1"`
  * `thiserror = "2"`, `tracing = "0.1"`, `hmac = "0.12"`, `sha2 = "0.10"`, `hex = "0.4"`
* **Axum Adapter (`sqlx-admin-axum`):** `axum = "0.8"`, `tower = "0.5"`
* **Actix Adapter (`sqlx-admin-actix`):** `actix-web = "4"`
* **Frontend Interactivity:** Vendored `alpine.min.js` (Alpine.js v3.x) + native `fetch()` API (zero build step)

---

## 4. Detailed System Architecture

### 4.1 Framework-Agnostic Core Engine (`sqlx-admin-core`)
To prevent code duplication between Axum and Actix-web, `sqlx-admin-core` exposes a clean internal HTTP request/response abstraction (`AdminRequest` and `AdminResponse`):
* `AdminRequest` carries: `method`, `path`, `query_string`, `headers` (for `X-CSRF-Token` and AJAX detection), `cookies` (for CSRF secret), `body_bytes`, and optional `actor: Option<AdminActor>`.
* `AdminPanel::handle(&self, req: AdminRequest) -> AdminResponse` routes every admin path (`/`, `/assets/{file}`, `/{table}`, `/{table}/new`, `/{table}/{pk}`, `/api/fk-lookup/{table}`, `/audit-logs`, `/schema/refresh`), validates CSRF tokens, executes database queries, renders `Askama` HTML or JSON, and returns `AdminResponse { status, headers, cookies, body }`.
* **Adapter Responsibilities:**
  * `sqlx-admin-axum` translates `axum::extract::Request` -> `AdminRequest` and `AdminResponse` -> `axum::response::Response` in ~80 lines of code.
  * `sqlx-admin-actix` translates `actix_web::HttpRequest` + `web::Bytes` -> `AdminRequest` and `AdminResponse` -> `actix_web::HttpResponse` in ~80 lines of code.

### 4.2 Schema Introspection Engine (`sqlx-admin-core::introspect`)
At startup (and via a manual "Refresh Schema" button in the UI), query PostgreSQL system catalogs (`pg_catalog` and `information_schema`) to build an immutable `SchemaGraph` wrapped in `Arc<RwLock<SchemaGraph>>`:
* **Tables & Views:** Discover all base tables in allowed schemas (default: `["public"]`, excluding `_sqlx_migrations` and internal admin audit tables unless configured).
* **Columns & Metadata:** Extract `column_name`, `data_type`, `udt_name`, `is_nullable`, `column_default`, `is_primary_key`, and `character_maximum_length`.
* **Foreign Keys:** Query `pg_constraint` (`contype = 'f'`) to map child columns to parent tables and parent primary keys. Auto-detect a human-readable display column on the parent table (preferring `name`, `title`, `email`, `slug`, or falling back to primary key).
* **PostgreSQL Enums:** Query `pg_type` + `pg_enum` (`typtype = 'e'`) to retrieve all valid enum variants so the UI renders `<select>` dropdowns automatically.

### 4.3 Dynamic Query & Type-Mapping Engine (`sqlx-admin-core::query`)
Dynamic queries across arbitrary tables use `sqlx::QueryBuilder<'_, Postgres>` paired with `PgRow` extraction:
* **Supported Column Types (v0.1):**
  * `uuid` -> Text/UUID input + `Uuid::parse_str` bind
  * `int2`, `int4`, `int8` -> Number input + `i16`/`i32`/`i64` bind
  * `float4`, `float8`, `numeric` -> Decimal input + `f64`/`Decimal` bind
  * `bool` -> Checkbox/Select (`true`/`false`/`null`) + `bool` bind
  * `text`, `varchar`, `citext` -> Input or `<textarea>` (if length > 255 or unbounded `text`) + `String` bind
  * `timestamp`, `timestamptz`, `date` -> `datetime-local` / `date` HTML5 input + `chrono` bind
  * `json`, `jsonb` -> Formatted JSON `<textarea>` with live Alpine.js syntax validation + `serde_json::Value` bind
  * `USER-DEFINED` (Postgres Enums) -> `<select>` dropdown with dynamic cast (`$1::"enum_type_name"`)
* **Filtering & Pagination:**
  * Cursor or Keyset pagination (with fallback `LIMIT`/`OFFSET` + fast `pg_class.reltuples` approximate count for tables > 100k rows).
  * Query parameter conventions: `?page=1&per_page=25&sort=created_at&dir=desc&q=search_term&filter[status]=active`.

### 4.4 Security, Guardrails & Audit Logging (`sqlx-admin-core::security`)
1. **Read-Only Mode:** `AdminConfig::read_only(true)` disables all `POST`/`PUT`/`DELETE` routes and hides Create/Edit/Delete buttons in templates.
2. **Table & Column Allow/Deny Lists:** Support `.include_tables(&[...])`, `.exclude_tables(&[...])`, and `.mask_columns(&[("users", "password_hash"), ("users", "ssn")])` (renders `••••••••` and blocks edits).
3. **Built-in CSRF Protection:** Generate an HMAC-signed CSRF token injected into `<meta name="csrf-token" content="...">` and an `HttpOnly; SameSite=Strict` cookie, automatically attached by a small Alpine.js `fetch` helper via the `X-CSRF-Token` header on all state-changing requests.
4. **Automatic Audit Trail (Optional Feature `audit-log`):** When enabled, automatically create an `_admin_audit_logs` table and record every mutation inside the same database transaction (`actor_id`, `table_name`, `record_pk`, `action`, `before_json`, `after_json`, `created_at`).
5. **Framework-Native Actor Injection:**
   * **Axum:** Insert `AdminActor` into request extensions via standard Tower middleware (`req.extensions_mut().insert(AdminActor::new("admin@acme.com"))`).
   * **Actix-web:** Insert `AdminActor` into `HttpMessage` extensions via standard Actix middleware (`req.extensions_mut().insert(AdminActor::new("admin@acme.com"))`).

### 4.5 Public Builder API (Unified Core + Framework Mounts)
```rust
use sqlx::PgPool;
use sqlx_admin::{AdminPanel, TableConfig};

// 1. Build the shared, framework-agnostic AdminPanel once:
pub async fn create_admin(pool: PgPool) -> Result<AdminPanel, sqlx_admin::AdminError> {
    AdminPanel::builder(pool)
        .title("Acme Internal Admin")
        .exclude_tables(["_sqlx_migrations"])
        .mask_columns([("users", "password_hash")])
        .read_only(false)
        .enable_audit_log(true)
        .table("orders", TableConfig::new().search_columns(["order_number", "customer_email"]))
        .build()
        .await
}

// 2a. Mount in Axum 0.8:
#[cfg(feature = "axum")]
pub fn mount_axum(admin: AdminPanel) -> axum::Router {
    axum::Router::new().nest("/admin", admin.into_axum_router())
}

// 2b. Mount in Actix-web 4:
#[cfg(feature = "actix")]
pub fn configure_actix(cfg: &mut actix_web::web::ServiceConfig, admin: AdminPanel) {
    cfg.service(admin.into_actix_scope("/admin"));
}
```

### 4.6 UI & Frontend Architecture (Askama + Alpine.js)
* **Zero-Build Frontend:** Vendor `alpine.min.js` (v3.x) and a clean, self-contained stylesheet (based on PicoCSS or custom minimal utility CSS with Alpine-toggled dark/light mode) inside `assets/`.
* **Interactive UX via Alpine.js (`x-data`, `x-model`, `x-show`, `@input.debounce.300ms`):**
  * **Reactive Data Grid State:** Use an `x-data="dataTable()"` component to manage search queries, multi-column filters, sort direction, selected row checkboxes (for bulk actions), and URL query-string synchronization (`history.replaceState`) while fetching partial HTML table fragments or JSON rows via `fetch()`.
  * **Searchable Foreign-Key Combobox:** Build a reusable `x-data="fkLookup(table, initialId)"` Alpine component that queries `{base_path}/api/fk-lookup/{table}?q=...` on debounced input, supports keyboard navigation (`@keydown.arrow-down`, `@keydown.enter`, `@keydown.escape`), and populates hidden form inputs cleanly. Note: Respect dynamic mount prefixes (`/admin` vs `/internal/db`) via a `<meta name="admin-base-path" content="...">` tag!
  * **Client-Side JSONB & Type Validation:** Use Alpine reactive bindings to validate `json`/`jsonb` textareas (`JSON.parse`) and format/prettify JSON payloads in-browser before form submission.
  * **Modals, Drawers & Toast Notifications:** Use Alpine transitions (`x-transition`) for delete confirmation modals, slide-over audit-diff inspection drawers, and auto-dismissing toast alerts triggered by JSON responses.

---

## 5. Phased Agentic Development Roadmap

### Phase 0: Namespace Reservation & Workspace Init (Day 0)
* **Agent & Maintainer Tasks:**
  1. Publish minimal `v0.0.1` placeholder crates (`sqlx-admin-core`, `sqlx-admin-axum`, `sqlx-admin-actix`, `sqlx-admin-macros`, `sqlx-admin`) to `crates.io` to lock down the 5-crate namespace before public announcements.
  2. Set up GitHub repository (`sqlx-admin/sqlx-admin` or personal org) with MIT/Apache-2.0 dual licensing (standard Rust ecosystem convention).

### Phase 1: Core Engine, Dual Adapters & Read-Only Browser (Days 1–5)
* **Agent Tasks:**
  1. Initialize Cargo workspace (`sqlx-admin`, `sqlx-admin-core`, `sqlx-admin-axum`, `sqlx-admin-actix`, `examples/axum-saas-demo`, `examples/actix-saas-demo`).
  2. Implement `AdminRequest` / `AdminResponse` dispatcher in `sqlx-admin-core` and wire both `sqlx-admin-axum` and `sqlx-admin-actix` adapters (ensuring base-path stripping works identically in both frameworks).
  3. Implement PostgreSQL `SchemaGraph` introspector (tables, columns, primary keys, foreign keys, enums).
  4. Build safe `QueryBuilder` list fetcher with sorting, text search across string columns, and pagination.
  5. Build `Askama` base layout, sidebar table navigation, and data table view with `rust-embed` static assets (including vendored `alpine.min.js` and reactive `dataTable()` search/sort/dark-mode state).
* **Definition of Done:** Both `cargo run --example axum-saas-demo` and `cargo run --example actix-saas-demo` launch on `localhost:3000/admin` displaying seeded `organizations`, `users`, and `orders` tables with working Alpine-powered search, sort, dark mode, and pagination.

### Phase 2: Full CRUD, Type Codecs & Foreign-Key Pickers (Days 6–10)
* **Agent Tasks:**
  1. Implement dynamic form rendering for all core Postgres types (`uuid`, ints, floats, `bool`, `text`, `timestamptz`, `jsonb`, `enum`) with Alpine.js client-side JSON prettifying/validation.
  2. Implement `INSERT`, `UPDATE`, and `DELETE` builders with strict validation and clear Postgres constraint error surfacing (e.g., unique violation or foreign key violation rendered as user-friendly form alerts).
  3. Build `{base_path}/api/fk-lookup/{table}` JSON endpoint and the Alpine.js `fkLookup()` searchable combobox component.
  4. Support composite primary keys (URL-encoded composite key tuples).
* **Definition of Done:** Shared integration test suite runs against both Axum and Actix-web test servers, verifying creating, editing, and deleting records across tables with foreign keys, JSONB payloads, and custom Postgres enums.

### Phase 3: Production Guardrails, Audit Logs & Macro Overrides (Days 11–15)
* **Agent Tasks:**
  1. Implement CSRF middleware (`X-CSRF-Token` validation), `read_only` mode, table/column masking, and `AdminActor` extension extraction for both Axum and Actix-web.
  2. Implement transactional `_admin_audit_logs` table creation and diff recording, plus a built-in Audit Log viewer UI with an Alpine.js slide-over JSON diff drawer.
  3. Create `sqlx-admin-macros` (`#[derive(AdminResource)]`) as an optional ergonomic layer for developers who want compile-time struct customization alongside schema discovery.
* **Definition of Done:** Security test suite confirms masked columns never leak in HTML responses, read-only mode rejects all mutations with `403 Forbidden`, and every edit writes an accurate `before`/`after` JSON diff row across both frameworks.

### Phase 4: Polish, Documentation & Release Packaging (Days 16–20)
* **Agent Tasks:**
  1. Write comprehensive Rustdoc comments (`#![warn(missing_docs)]`) with runnable doc-tests for both Axum and Actix-web.
  2. Create integration guides in `docs/` for `axum-login`, `tower-sessions`, `actix-identity` / `actix-session`, `Shuttle`, and Docker deployment.
  3. Configure GitHub Actions CI (Postgres service container, `clippy --all-features`, `fmt`, `cargo-semver-checks`, `cargo-audit`).
  4. Publish `v0.1.0` crates (`sqlx-admin-core`, `sqlx-admin-axum`, `sqlx-admin-actix`, `sqlx-admin-macros`, `sqlx-admin`) to `crates.io`.

---

## 6. Full-Cycle Marketing, Launch & Adoption Playbook

### 6.1 Pre-Launch Checklist (Must Have Before Day 1 Announcement)
1. **The 5-Line README Hook:** Top of `README.md` must show side-by-side 5-line snippets for **both Axum and Actix-web**, followed immediately by a crisp 15-second looping GIF/MP4 demonstrating instant table browsing, Alpine.js FK autocomplete, JSONB editing, and audit log drawers.
2. **Zero-Setup Live Sandbox:** Deploy `examples/axum-saas-demo` in `read_only(true)` mode (or hourly-reset mode) to Fly.io or Shuttle so developers can click through the UI in their browser without cloning anything.
3. **One-Command Local Demos:** Ensure `docker compose up -d && cargo run --example axum-saas-demo` and `cargo run --example actix-saas-demo` work out of the box in under 60 seconds.

### 6.2 Launch Week Distribution Strategy
* **Day 1 — `r/rust` Launch Post:**
  * *Title:* `Show r/rust: sqlx-admin – A zero-config, single-binary Admin UI for Axum & Actix-web + SQLx (no Node.js, no ORM required)`
  * *Body Structure:* Problem statement (missing Django Admin when using raw `Axum` or `Actix-web` + `SQLx`), architectural choices (framework-agnostic core + PostgreSQL catalog introspection + `Askama` + `Alpine.js` + `rust-embed`), security guardrails (identifier allowlisting, read-only mode, audit logs), link to live demo, and honest list of current limitations.
* **Day 2 — Hacker News (`Show HN`):**
  * *Title:* `Show HN: Drop-in Schema Admin Panel for Rust (Axum & Actix-web + SQLx)`
  * *Angle:* Focus on systems/architecture trade-offs—how dynamic SQL safely works on top of a compile-time-checked toolkit like `SQLx` and stays completely decoupled from `Axum` vs `Actix-web` without pulling in an ORM or JavaScript toolchain.
* **Day 3 — Newsletter & Ecosystem Directories:**
  * Open a Pull Request on the `this-week-in-rust` GitHub repository adding `sqlx-admin` under *Updates from the Rust Community* and nominating it for *Crate of the Week*.
  * Submit PRs to `awesome-rust`, `awesome-axum`, `awesome-actix`, and `blessed-rs`.
* **Day 4 — Discord & Community Showcases:**
  * Share concise demo clips in the `#showcase` channels of the **Tokio/Axum**, **Actix**, **SQLx**, and **Rust Programming Language** Discord servers.

### 6.3 Post-Launch Growth & Design Partner Loop (Weeks 2–6)
1. **Recruit 3–5 Design Partners:** Reach out to Indie Hackers and Rust SaaS builders on X/Twitter, GitHub, and local meetups (such as Rust Rhein-Main in Frankfurt). Offer white-glove onboarding to wire `sqlx-admin` into their Axum or Actix-web staging database in exchange for bug reports on real-world Postgres schemas (partitioned tables, PostGIS columns, complex schemas).
2. **Content Marketing (2 High-Signal Technical Posts):**
   * *Post 1:* "How to Safely Build Dynamic SQL Query Builders in Rust Without SQL Injection" (deep dive into catalog allowlisting + `sqlx::QueryBuilder`).
   * *Post 2:* "Writing Framework-Agnostic Web Libraries in Rust: Supporting Both Axum and Actix-web with Zero Code Duplication".
3. **v0.2 Roadmap Driven by User Issues:** Prioritize MySQL/SQLite support via feature flags (`features = ["postgres"]` vs `["sqlite"]`), CSV/JSON bulk export, and custom row actions (e.g., triggering a webhook or refund button directly from a row).

---

## 7. How to Use This Blueprint with Your Coding Agents
1. **Save as `SPEC.md`** in a fresh repository directory.
2. **Initialize your agent session** (Claude Code, Cursor, or Windsurf) with a prompt like:
   > *"Read `SPEC.md` completely. Execute Phase 1 step by step: scaffold the Cargo workspace (`sqlx-admin-core`, `sqlx-admin-axum`, `sqlx-admin-actix`, `sqlx-admin`), implement the framework-agnostic HTTP dispatcher and PostgreSQL catalog introspector in `sqlx-admin-core`, wire both the Axum and Actix-web adapters, and verify everything against a local Postgres instance using both `axum-saas-demo` and `actix-saas-demo`."*
3. **Enforce phase gates** by having the agent run `cargo clippy --all-features` and dual-framework integration tests at the end of each phase before moving to the next.
