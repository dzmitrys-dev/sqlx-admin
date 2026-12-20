# Architecture Research

**Domain:** Framework-agnostic Rust web library - a drop-in admin UI for SQLx/PostgreSQL applications mounted in Axum 0.8 or Actix-web 4.
**Researched:** 2026-12-20
**Confidence:** HIGH for crate boundaries, request/response flow, dispatch strategy and feature layering; MEDIUM for crate-specific API minutiae (Askama 0.16 internals, SQLx 0.9 type-codec details) - marked inline where it matters.

## Standard Architecture

### System Overview

```text
┌───────────────────────────────────────────────────────────────────────────┐
│ Consumer application (Axum 0.8 or Actix-web 4 + the app's own auth)        │
│  Tower / Actix middleware inserts AdminActor into request extensions       │
│  Mounts: .nest("/admin", admin.into_axum_router())                          │
│          cfg.service(admin.into_actix_scope("/admin"))                      │
├───────────────────────────────────────────────────────────────────────────┤
│ Adapter layer  (sqlx-admin-axum | sqlx-admin-actix)  - < 500 LOC each       │
│  Request  -> AdminRequest          AdminResponse -> native response        │
│  Local error wrapper -> IntoResponse / ResponseError                        │
├───────────────────────────────────────────────────────────────────────────┤
│ Facade  (sqlx-admin umbrella)                                               │
│  feature flags: axum, actix, audit-log, macros  -> re-exports               │
├───────────────────────────────────────────────────────────────────────────┤
│ Core engine  (sqlx-admin-core)  - no axum / actix-web dependency           │
│                                                                            │
│  AdminPanel::handle(AdminRequest) -> Result<AdminResponse, AdminError>     │
│      │                                                                     │
│      ├─ router      path -> Route enum (list, detail, form, api, assets)   │
│      ├─ security    CSRF verify, read-only gate, allowlist, masking        │
│      ├─ services    introspect · query · forms/type-map · audit            │
│      ├─ render      Askama view structs -> HTML / JSON                     │
│      └─ assets      rust-embed -> bytes + mime + etag                      │
│                                                                            │
│  Shared state: Arc<AdminState { PgPool, AdminConfig,                       │
│                                RwLock<SchemaGraph>, CsrfKey }>             │
├───────────────────────────────────────────────────────────────────────────┤
│ Data layer: sqlx PgPool  ->  PostgreSQL (pg_catalog, user tables,          │
│                                          _admin_audit_logs)                │
└───────────────────────────────────────────────────────────────────────────┘
```

### Component Responsibilities

| Component | Responsibility | Typical Implementation |
|-----------|----------------|------------------------|
| `sqlx-admin-axum` | Translate `axum::extract::Request` -> `AdminRequest`, `AdminResponse` -> `axum::response::Response`; mount router; extract `AdminActor` | ~80-150 LOC: handler, `FromRequestParts`-style conversion, local error newtype implementing `IntoResponse`, extension trait `AdminPanelAxumExt` |
| `sqlx-admin-actix` | Translate `HttpRequest` + `web::Bytes` -> `AdminRequest`, `AdminResponse` -> `HttpResponse`; register scope; extract `AdminActor` | ~80-150 LOC: handler, local error newtype implementing `ResponseError`, extension trait `AdminPanelActixExt` |
| `sqlx-admin` | Public facade. Re-export core always; adapters/macros behind features; prelude | Feature-gated `pub use`/`pub mod` |
| `AdminPanel` | Cheap-to-clone handle to shared state; builder; `handle()` entry point | `struct AdminPanel { inner: Arc<AdminState> }`, `#[derive(Clone)]` |
| `AdminRequest` / `AdminResponse` | Framework-neutral owned DTOs crossing the adapter boundary | Plain structs; `bytes::Bytes` body; core-owned method/status/header types |
| Router | Parse method + path into a closed `Route` enum; no SQL, no HTML | `enum Route { Dashboard, Asset { file }, List { table }, New { table }, Detail { table, pk }, ... }` |
| Introspection | Build `SchemaGraph` from PostgreSQL catalogs; refresh on demand | Dedicated module issuing catalog SQL, returning `Result<SchemaGraph, AdminError>` |
| Query engine | List/read/create/update/delete across arbitrary tables with allowlisted identifiers and bound values | `sqlx::QueryBuilder<'_, Postgres>` + `PgRow` extraction; validated newtypes |
| Forms / type mapping | Map PostgreSQL types to HTML controls and back to bound `PgValue`; surface constraint errors per field | `ColumnKind` enum + `PgValue` enum |
| Render | Askama view structs; layout + page + partial templates | `#[derive(Template)]` structs in `render/view.rs`, templates in `render/templates/` |
| Assets | Serve embedded CSS/JS/icons | `#[derive(RustEmbed)]` struct + MIME allowlist + ETag |
| Security | CSRF, read-only mode, table/column allow/deny, masking | Pure functions over `AdminRequest` + `AdminConfig` |
| Audit | Create `_admin_audit_logs`; record before/after JSON in the mutation transaction | Functions taking `&mut Transaction<'_, Postgres>` |
| `AdminError` | One typed error enum for the whole engine; status/body presentation lives in core | `thiserror` enum with `#[from] sqlx::Error`, `askama::Error` |
| `sqlx-admin-macros` | Optional `#[derive(AdminResource)]`; emits trait impl tokens only | `proc-macro = true`; no runtime dependency on core |

### Ecosystem precedents

The "engine + adapters + facade" shape is the norm for framework-agnostic Rust libraries (HIGH confidence):

- **`tower`**: framework-neutral `Service` abstraction; Axum is built on it, Actix has its own `actix-service` - the neutral core is what makes reuse possible.
- **`utoipa`**: core spec generation plus per-framework crates (`utoipa-axum`, `utoipa-actix-web`).
- **`askama` / `askama_web`**: core templating engine plus framework integration crates for Axum/Actix.
- **`tracing` / `opentelemetry`**: a stable facade over swappable implementations.
- **`sqlx` itself**: database-agnostic runtime pieces with backend-specific modules behind features.

The lesson: keep the neutral contract small and owned by core, and let each adapter crate be disposable.

## Recommended Project Structure

```text
sqlx-admin/
├── Cargo.toml                      # [workspace], resolver = "3", workspace.package, workspace.dependencies, lints
├── rust-toolchain.toml              # channel = "1.94" (or stable), components fmt/clippy
├── SPEC.md / README.md / AGENTS.md
├── crates/
│   ├── sqlx-admin-core/
│   │   ├── Cargo.toml
│   │   ├── askama.toml              # template dirs + escapers
│   │   ├── assets/                 # CSS, alpine.min.js, icons  (see Pattern 8)
│   │   ├── src/
│   │   │   ├── lib.rs              # #![warn(missing_docs)], re-exports, prelude
│   │   │   ├── panel.rs            # AdminPanel, AdminState, builder, handle()
│   │   │   ├── request.rs          # AdminRequest, Method, HeaderMap, CookieJar
│   │   │   ├── response.rs         # AdminResponse, StatusCode(u16), Body
│   │   │   ├── route.rs            # Route enum + path parser
│   │   │   ├── config.rs           # AdminConfig, TableConfig, ReadOnly, masks
│   │   │   ├── error.rs            # AdminError + status/presentation
│   │   │   ├── introspect/
│   │   │   │   ├── mod.rs
│   │   │   │   ├── graph.rs        # SchemaGraph, TableSchema, Column, ForeignKey, EnumType
│   │   │   │   └── postgres.rs     # catalog SQL
│   │   │   ├── query/
│   │   │   │   ├── mod.rs
│   │   │   │   ├── ident.rs        # TableRef, ColumnRef, EnumTypeRef (validated newtypes)
│   │   │   │   ├── value.rs        # PgValue, ColumnKind, bind/decode
│   │   │   │   ├── list.rs         # filters, sort, pagination, search
│   │   │   │   ├── read.rs
│   │   │   │   └── write.rs        # insert/update/delete + constraint mapping
│   │   │   ├── render/
│   │   │   │   ├── mod.rs
│   │   │   │   ├── view.rs         # Askama view structs
│   │   │   │   └── templates/
│   │   │   │       ├── layout.html
│   │   │   │       ├── pages/{dashboard,list,form,detail,audit}.html
│   │   │   │       └── partials/{sidebar,table,pagination,field,modal,toast}.html
│   │   │   ├── security/
│   │   │   │   ├── mod.rs
│   │   │   │   ├── csrf.rs
│   │   │   │   ├── allowlist.rs
│   │   │   │   └── masking.rs
│   │   │   ├── audit.rs
│   │   │   └── assets.rs
│   │   └── tests/
│   ├── sqlx-admin-axum/src/lib.rs
│   ├── sqlx-admin-actix/src/lib.rs
│   ├── sqlx-admin-macros/src/lib.rs
│   └── sqlx-admin/src/lib.rs        # facade + prelude
├── tests/
│   └── e2e/                        # publish = false: identical suite vs both adapters
│       ├── Cargo.toml
│       └── src/…
├── examples/
│   ├── axum-saas-demo/
│   └── actix-saas-demo/
└── docker-compose.yml              # ephemeral PostgreSQL
```

### Structure Rationale

- **Core is one deep module with submodules, not a micro-crate explosion.** Boundaries inside core are Rust modules (`query`, `render`, `security`), which keeps refactoring cheap while the public API stays one crate.
- **Templates and assets live with the code that renders them.** A separate assets crate adds publish-order complexity for no runtime benefit (see Pattern 8 for the packaging constraint).
- **Adapters are leaf crates.** They depend on core; nothing depends on them except the umbrella and the e2e harness. That keeps the dependency graph acyclic and the adapters replaceable.
- **Macros are a leaf too.** The proc-macro crate must not depend on core; it emits paths that resolve in the consumer's crate.
- **The e2e crate is unpublished.** It is the only place that depends on both adapters at once, so dual-framework verification is impossible to forget.

## Architectural Patterns

### Pattern 1: Ports and adapters with framework-neutral owned DTOs

**What:** Core defines the port: owned `AdminRequest` in, owned `AdminResponse` out. Adapters translate native requests into it and native responses out of it. Core never sees `axum` or `actix_web` types.

**When to use:** Always - this is the reason the five-crate split exists.

**Trade-offs:** One extra allocation/copy at the boundary (body is `bytes::Bytes`, so it is cheap to move). In exchange, all routing, SQL, HTML and security are written once and tested once. The neutral DTO must be complete enough that adapters never need to reach back into core internals; expect the DTO to grow as new routes appear.

**Example:**

```rust
// sqlx-admin-core/src/request.rs
pub struct AdminRequest {
    pub method: Method,                 // core-owned: Get, Post, Put, Patch, Delete
    pub path: String,                   // path relative to the admin mount point
    pub query: Option<String>,
    pub headers: HeaderMap,             // core-owned: Vec<(String, String)> or small map
    pub cookies: Vec<(String, String)>,
    pub body: bytes::Bytes,
    pub actor: Option<AdminActor>,
}

// sqlx-admin-core/src/response.rs
pub struct AdminResponse {
    pub status: StatusCode,             // core-owned newtype over u16
    pub headers: Vec<(String, String)>, // includes Set-Cookie lines
    pub body: Body,                     // Bytes + content type, or enum { Html, Json, Asset }
}
```

**Design decision (recommended): do not share the `http` crate with core.** Axum 0.8 is built on `http` 1.x, while Actix-web 4.24 reaches `http` 0.2.7 through `actix-http` 3.23 (verified in its `Cargo.toml`). If core used `http::StatusCode`, one adapter would need a version conversion anyway, and the workspace would carry two `http` versions. Core-owned primitive types (`u16` status, string header pairs, a five-variant method enum) keep both adapters trivial and version-proof. Alternatively core may depend on `http = "1"` and let the Actix adapter map values; that is more ergonomic inside core but couples the neutral layer to a semver-major version. Confidence: HIGH on the version split, MEDIUM on which side of the trade-off the maintainer will prefer.

### Pattern 2: Facade crate with additive feature flags

**What:** The umbrella `sqlx-admin` crate is a thin re-export layer. Feature flags select adapters and optional engine capabilities; default features never pull in a web framework.

```toml
# crates/sqlx-admin/Cargo.toml
[features]
default = ["audit-log", "macros"]
axum   = ["dep:sqlx-admin-axum"]
actix  = ["dep:sqlx-admin-actix"]
audit-log = ["sqlx-admin-core/audit-log"]
macros = ["dep:sqlx-admin-macros"]

[dependencies]
sqlx-admin-core = { path = "../sqlx-admin-core", version = "0.1.0" }
sqlx-admin-axum = { path = "../sqlx-admin-axum", version = "0.1.0", optional = true }
sqlx-admin-actix = { path = "../sqlx-admin-actix", version = "0.1.0", optional = true }
sqlx-admin-macros = { path = "../sqlx-admin-macros", version = "0.1.0", optional = true }
```

**When to use:** Whenever a library has optional integrations. The rule is *additive*: enabling any combination must compile, and no feature may turn another off.

**Trade-offs:** Feature unification means the union of all features in a build is what gets compiled (Cargo resolver 3 unifies per build graph, not per user intent). A dev-dependency that enables `axum` can silently make an `actix`-only test build heavier or mask a missing dependency. Countermeasure: CI matrix with `--no-default-features`, each adapter alone, both adapters, and `--all-features`; leaf crates get `default = []`; only the umbrella has defaults. Also set `[package.metadata.docs.rs] all-features = true` and `rustdoc-args = ["--cfg", "docsrs"]`.

**Re-export shape:**

```rust
// sqlx-admin/src/lib.rs
pub use sqlx_admin_core::{AdminError, AdminPanel, AdminActor, TableConfig};

#[cfg(feature = "axum")]
pub use sqlx_admin_axum as axum;
#[cfg(feature = "actix")]
pub use sqlx_admin_actix as actix;

pub mod prelude {
    pub use sqlx_admin_core::prelude::*;
    #[cfg(feature = "axum")]  pub use sqlx_admin_axum::AdminPanelAxumExt;
    #[cfg(feature = "actix")] pub use sqlx_admin_actix::AdminPanelActixExt;
}
```

**Extension-trait necessity:** `admin.into_axum_router()` cannot be an inherent method added by the adapter crate - Rust forbids inherent impls for foreign types outside the defining crate. The adapter defines `pub trait AdminPanelAxumExt { fn into_axum_router(self) -> axum::Router; }` and implements it for `AdminPanel`. The umbrella re-exports the trait in its prelude. Same for `into_actix_scope`. Confidence: HIGH.

### Pattern 3: Enum dispatch for closed sets, traits only at extension seams

**What:** Use enums for everything the library itself owns and matches exhaustively; use traits only where users or adapters plug in.

**When to use:**
- Enum: `Route`, `AdminError`, `Method`, `ColumnKind`, `PgValue`, `FilterOp`, `SortDir`, `Body`. These are closed, cheap, `match`-friendly and object-safety-free.
- Trait: `AdminResource` (user structs/macro output), optional table hooks (`Arc<dyn TableHook>` if v0.2 needs them), and adapter-side conversion (foreign traits on local wrappers).

**Trade-offs:** Enums make adding a variant a breaking-ish change for internal matches but produce compiler-enforced completeness and no vtable/allocation. Trait objects enable user extension but force `Send + Sync` bounds, allocation, and object-safety constraints. Do not make `AdminPanel` generic over a user type - it must remain one concrete, object-safe type so adapters can store it in `web::Data` / `State` without generics.

**Example:**

```rust
enum Route {
    Dashboard,
    Asset { file: String },
    List { table: String },
    New { table: String },
    Detail { table: String, pk: Vec<String> },
    Edit { table: String, pk: Vec<String> },
    Create { table: String },
    Update { table: String, pk: Vec<String> },
    Delete { table: String, pk: Vec<String> },
    FkLookup { table: String },
    AuditLogs,
    RefreshSchema,
    NotFound,
}

// Extension seam: concrete panel, trait-based hooks only where users customize.
pub trait AdminResource {
    fn table_name() -> &'static str;
    fn configure(cfg: &mut TableConfig) {}
}
```

### Pattern 4: Send-safe async - snapshot shared state before any `.await`

**What:** `AdminPanel::handle` is an `async fn` on `&self`. Every future it returns must be `Send` because Axum's `Handler` requires it (Actix is looser about `Send`, but the panel state must be `Send + Sync` for `web::Data` anyway). The classic failure is holding a non-`Send` guard across `.await`.

**When to use:** From the first line of async code. Encode the rule in review and in tests (`fn assert_send<T: Send>(_: T) {}` helper or a `static_assertions` test).

**Trade-offs:** Snapshotting (clone an `Arc` or a small metadata struct) costs an atomic increment; holding a guard saves that but risks `!Send` futures and lock contention across a database round-trip. Snapshot always wins for request paths.

**Example:**

```rust
// WRONG: RwLockReadGuard is !Send; this future is !Send and breaks axum handlers.
let graph = self.schema.read().unwrap();
let rows = sqlx::query(/* ... */).fetch_all(&self.pool).await?; // guard alive across await

// RIGHT: clone the snapshot out, drop the guard, then await.
let snapshot: Arc<SchemaGraph> = {
    let guard = self.schema.read().unwrap();
    Arc::clone(&guard)
};
let rows = sqlx::query(/* ... */).fetch_all(&self.pool).await?;
```

**Related rules:**
- `AdminRequest: Send + 'static`, `AdminActor: Clone + Send + Sync + 'static`, `AdminPanel: Clone + Send + Sync`.
- No `Rc`, `RefCell` or `dyn Trait` without `+ Send + Sync` in request paths.
- If a core trait needs async methods, prefer return-position `impl Future + Send` (Rust 1.94 supports it) over `#[async_trait]`; or keep hooks synchronous to avoid the question entirely.
- `std::sync::RwLock` is fine *only* under the snapshot rule; `tokio::sync::RwLock` is needed only if a guard genuinely must live across an await (it should not).

### Pattern 5: Newtype-validated identifiers + bound values for dynamic SQL

**What:** The schema graph is the only constructor for identifier values. A raw `&str` from HTTP can never reach `QueryBuilder::push` as an identifier.

```rust
// query/ident.rs - constructible only through SchemaGraph lookups
pub struct TableRef<'a>(&'a str);
pub struct ColumnRef<'a>(&'a str);
pub struct EnumTypeRef<'a>(&'a str);

impl fmt::Display for TableRef<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // PostgreSQL identifier quoting: double the quotes, wrap in quotes.
        write!(f, "\"{}\"", self.0.replace('"', "\"\""))
    }
}
```

**When to use:** Every dynamic SQL fragment: table names, column names in `SELECT`/`ORDER BY`/`WHERE`, enum casts. Values always go through `push_bind`.

**Trade-offs:** Newtypes add boilerplate and lifetimes, but they turn "did we validate?" into a compile-time question. Keep them crate-private (or `pub(crate)`), so users cannot construct one from arbitrary strings.

**Example:**

```rust
let table = graph.table(&params.table).ok_or(AdminError::TableNotFound)?;
let mut qb = QueryBuilder::<Postgres>::new("SELECT * FROM ");
qb.push(table);                                   // validated, quoted identifier
if let Some(sort) = params.sort {
    let col = table.column(&sort).ok_or(AdminError::ColumnNotAllowed)?;
    qb.push(" ORDER BY ").push(col)
      .push(if params.desc { " DESC" } else { " ASC" });
}
qb.push(" LIMIT ").push_bind(limit as i64)
  .push(" OFFSET ").push_bind(offset as i64);

// Heterogeneous form values: match to call the generic push_bind with a concrete type.
match value {
    PgValue::Text(v) => { qb.push_bind(v); }
    PgValue::Int(v)  => { qb.push_bind(v); }
    PgValue::Json(v) => { qb.push_bind(v); }
    PgValue::Enum { ty, value } => { qb.push_bind(value).push("::").push(ty); }
    PgValue::Null   => { qb.push("NULL"); }
}
```

**Notes from SQLx 0.9 docs (verified):** `QueryBuilder::push` does no sanitization; `push_bind` inserts `$N` placeholders; `separated()` helps with dynamic `IN (...)` lists; PostgreSQL bind limit is 65535. Also call `.persistent(false)` on built queries with varying shapes to avoid flooding the prepared-statement cache.

**Reading rows:** query results are `PgRow`; column types are only known at runtime. Match on `row.columns()[i].type_info().name()` (or `udt_name`) and `try_get::<Option<T>, _>(i)` per supported type, converting to a `CellValue` enum for the view model. `try_get_raw` + `PgValueRef::to_owned` is the alternative for a fully dynamic decode. Confidence: MEDIUM on exact 0.9 API names; the approach is standard.

### Pattern 6: Snapshot-and-swap schema graph

**What:** `SchemaGraph` is immutable once built. The panel holds it behind a lock (SPEC: `Arc<RwLock<SchemaGraph>>`) and refresh replaces it wholesale.

```rust
pub struct SchemaGraph {
    tables: BTreeMap<String, TableSchema>,   // deterministic sidebar order
    by_name: HashMap<String, usize>,         // O(1) lookup (or BTreeMap only)
    enums: HashMap<String, Vec<String>>,
}

pub struct TableSchema {
    pub schema: String,
    pub name: String,
    pub columns: Vec<Column>,
    pub primary_key: Vec<String>,
    pub foreign_keys: Vec<ForeignKey>,
    pub display_column: Option<String>,
    pub kind: TableKind,                    // Table | Partitioned | View
}

pub struct Column {
    pub name: String,
    pub pg_type: String,                    // data_type / udt_name
    pub kind: ColumnKind,                   // Uuid, Int2/4/8, Float, Numeric, Bool, Text, Timestamp, Json, Enum(String), Unsupported
    pub nullable: bool,
    pub default: Option<String>,
    pub is_primary_key: bool,
    pub max_length: Option<i64>,
}
```

**When to use:** Startup and manual refresh. Reads vastly outnumber writes, so the lock is read-mostly.

**Trade-offs:**
- `Arc<RwLock<SchemaGraph>>` matches the SPEC and is adequate if every request clones the data it needs and drops the guard immediately.
- A slightly better shape is `RwLock<Arc<SchemaGraph>>` (or `arc-swap::ArcSwap<SchemaGraph>`): readers clone an `Arc` and never block a refresh; refresh builds a new graph off-lock and swaps in one write. This keeps the SPEC's semantics while eliminating read contention. Confidence: HIGH.
- A refresh must be single-flight: only one introspection runs at a time (a `tokio::sync::Mutex<()>` or compare-and-swap), otherwise concurrent DBAs clicking "Refresh" multiply catalog load.
- Build the graph inside one `REPEATABLE READ` transaction so DDL mid-introspection cannot produce a half-consistent graph.

**Catalog sources (PostgreSQL):**
- tables/views: `pg_class` (`relkind IN ('r','p','v')`) + `pg_namespace`, or `information_schema.tables`.
- columns: `pg_attribute` + `pg_type` (`attnum > 0`, `NOT attisdropped`), or `information_schema.columns`.
- primary keys: `pg_index` (`indisprimary`) + `pg_constraint`.
- foreign keys: `pg_constraint` (`contype = 'f'`) with `conkey`/`confkey` arrays unnest-ed to column pairs.
- enums: `pg_type` (`typtype = 'e'`) joined to `pg_enum` ordered by `enumsortorder`.
- Always bind schema names as values; never interpolate them.

### Pattern 7: Askama view structs with layout/partials and context-aware escaping

**What:** Each page is a struct deriving `askama::Template`; templates live under `render/templates/`, share `layout.html`, and include partials.

```rust
#[derive(Template)]
#[template(path = "pages/list.html")]
pub struct ListView<'a> {
    pub title: &'a str,
    pub base_path: &'a str,
    pub csrf_token: &'a str,
    pub table: &'a TableSchema,
    pub rows: Vec<RowView>,
    pub pagination: PaginationView,
    pub flash: Option<Flash>,
}
```

**Template organization:**

```text
templates/
├── layout.html              # <html>, head, meta base-path + csrf, sidebar, toasts
├── pages/
│   ├── dashboard.html       # {% extends "layout.html" %}
│   ├── list.html
│   ├── form.html            # one template for create + edit
│   ├── detail.html
│   └── audit.html
└── partials/
    ├── sidebar.html
    ├── data_table.html
    ├── pagination.html
    ├── field.html           # {% match column.kind %} -> input/select/textarea
    ├── delete_modal.html
    └── toast.html
```

**When to use:** All HTML. Never build HTML strings in Rust; adapters never contain HTML literals (SPEC §2).

**Trade-offs:**
- Askama is compile-time checked: a typo in a field name fails the build, which is excellent for a library that must work identically on both frameworks. The cost is that view structs and templates must evolve together.
- `{% include %}` shares the parent context; use it for partials that need the page's fields. For partials with distinct data, render them as their own `Template` structs and pass the resulting string through a trusted wrapper - but never mark user data `safe`.
- Escape by default. Askama's HTML escaper is automatic for `.html` (confirmed in 0.16.1 docs: a malicious user cannot insert scripts; only the developer can disable it with `|safe`). Rules:
  - `|safe` only on output of another template or static constants, never on database/HTTP values.
  - HTML escaping is not URL escaping: never put user values into `href`/`src` without scheme validation (`javascript:` risk).
  - HTML escaping is not JavaScript escaping: do not embed JSON in `<script>`; put it in `data-*` attributes or fetch it from a JSON endpoint.
  - Configure an `askama.toml` escaper per extension if JSON templates are ever rendered server-side.

**Render boundary:** `Template::render()` is synchronous and returns `Result<String, askama::Error>`; map into `AdminError::Template`. It happens after all awaits, so borrowed view fields are fine.

### Pattern 8: rust-embed asset module with allowlist, MIME and cache metadata

**What:** Compile static assets into the binary and serve them from core.

```rust
#[derive(RustEmbed)]
#[folder = "assets/"]              // relative to the core crate root
struct Assets;

pub fn get_asset(path: &str) -> Result<AdminResponse, AdminError> {
    let file = Assets::get(path).ok_or(AdminError::AssetNotFound)?; // exact-name lookup
    let mime = mime_guess::from_path(path).first_or_octet_stream();
    // allowlist: css, js, svg, png, woff2 only
    Ok(AdminResponse::asset(mime, file.data, etag(&file.metadata)))
}
```

**When to use:** CSS, vendored `alpine.min.js`, icons, fonts.

**Trade-offs and gotchas:**
- **Packaging constraint (important):** crates.io packages only include files under the crate root. A core crate that embeds `../../assets/` compiles in the workspace but fails when published, because the packaged source tree has no `../../assets`. Keep the embedded folder inside `crates/sqlx-admin-core/` (e.g. `crates/sqlx-admin-core/assets/`), or make assets a separately published crate. The workspace-level `assets/` in SPEC §3 can remain a source-of-truth location only if a build step copies it into the crate before packaging - which adds exactly the kind of build step this project avoids. Recommendation: move the canonical assets into core's crate directory and update SPEC/AGENTS accordingly. Confidence: HIGH.
- **Debug vs release:** rust-embed embeds in release builds and reads from the filesystem in debug builds unless the `debug-embed` feature is enabled. Integration tests in debug mode therefore depend on the asset path existing; enable `debug-embed` in dev-dependencies or CI.
- **Security:** exact-name lookup against the embedded set inherently prevents path traversal (`..`, absolute paths, backslashes simply miss). Still normalize leading `/`, reject empty paths, and set `X-Content-Type-Options: nosniff`. Do not dynamically join user paths.
- **Caching:** `EmbeddedFile` exposes metadata including a content hash. Serve `ETag` + `304 Not Modified` on `If-None-Match`; immutable long cache only for content-hashed filenames. rust-embed 8.14 exposes `EmbeddedFile`, `Metadata` and `Filenames` (verified).
- **Binary size:** vendored Alpine (~45 KB min) and CSS are negligible; icons dominate. Prefer SVG sprites.

### Pattern 9: Layered error enum with core-side presentation and adapter-side wrappers

**What:** Core owns `AdminError` (typed, `thiserror`) and the mapping from error to status + user-facing message + HTML/JSON body. Adapters only convert the neutral response into native types.

```rust
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum AdminError {
    #[error("not found")]                       NotFound,
    #[error("table is not exposed")]            TableNotAllowed,
    #[error("column is not exposed")]           ColumnNotAllowed,
    #[error("read-only mode")]                  ReadOnly,
    #[error("CSRF validation failed")]          Csrf,
    #[error("invalid input: {0}")]              Validation(String),
    #[error("constraint violation: {0}")]       Constraint(#[from] ConstraintError),
    #[error(transparent)]                       Db(#[from] sqlx::Error),
    #[error(transparent)]                       Template(#[from] askama::Error),
    #[error("asset not found")]                 AssetNotFound,
    #[error("internal error")]                  Internal,
}

impl AdminError {
    pub fn status(&self) -> StatusCode { /* 400/403/404/409/500 */ }
    pub fn to_response(&self) -> AdminResponse { /* shared HTML or JSON error page */ }
}
```

**Constraint mapping (user-facing PostgreSQL errors):**

```rust
fn classify(e: &sqlx::Error) -> Option<ConstraintError> {
    let db = e.as_database_error()?;
    match db.code()?.as_ref() {
        "23505" => Some(ConstraintError::Unique { .. }),   // unique_violation
        "23503" => Some(ConstraintError::ForeignKey { .. }),// foreign_key_violation
        "23502" => Some(ConstraintError::NotNull { .. }),   // not_null_violation
        "22P02" => Some(ConstraintError::InvalidText),      // invalid_text_representation
        _ => None,
    }
}
```

**The orphan-rule correction (important):** SPEC §2 says adapters implement `IntoResponse`/`ResponseError` for `AdminError`. That is not possible: both the trait (Axum/Actix) and the type (`AdminError`, defined in core) are foreign to the adapter crate. Rust's orphan rule forbids it. Compliant options:

1. **Local newtype (recommended):**

```rust
// sqlx-admin-axum
pub struct AxumError(pub AdminError);
impl axum::response::IntoResponse for AxumError {
    fn into_response(self) -> axum::response::Response {
        to_axum_response(self.0.to_response())
    }
}

// sqlx-admin-actix
pub struct ActixError(pub AdminError);
impl actix_web::ResponseError for ActixError {
    fn status_code(&self) -> actix_web::http::StatusCode { self.0.status().into_actix() }
    fn error_response(&self) -> actix_web::HttpResponse { to_actix_response(self.0.to_response()) }
}
```

2. Keep `handle` returning `AdminResponse` and render errors inside core, so adapters need no error impl at all (only framework extraction errors are handled locally). This matches SPEC §4.1's signature literally but hides failures from framework middleware.

Recommendation: `handle` returns `Result<AdminResponse, AdminError>`, adapters wrap in a local error type. Both frameworks then produce byte-identical bodies because core builds the body once. Confidence: HIGH.

**Do not leak database internals.** `sqlx::Error` display can include SQL and values. Log the full error with `tracing::error!`, render a generic message plus a request id for 500s; render field-level friendly text for known constraint codes.

### Pattern 10: Workspace-inherited manifests, one version per dependency

**What:** Root `Cargo.toml` owns versions, edition, MSRV, license and lints; members inherit.

```toml
[workspace]
members = ["crates/*", "tests/e2e", "examples/*"]
resolver = "3"                       # explicit in a virtual workspace; edition 2024

[workspace.package]
version = "0.1.0"
edition = "2024"
rust-version = "1.94"
license = "MIT OR Apache-2.0"
repository = "https://github.com/…/sqlx-admin"

[workspace.dependencies]
sqlx = { version = "0.9.1", default-features = false, features = [
  "runtime-tokio", "tls-rustls", "postgres",
  "uuid", "chrono", "json", "rust_decimal",
] }
askama = "0.16"
rust-embed = "8"
mime_guess = "2"
serde = { version = "1", features = ["derive"] }
serde_json = "1"
serde_urlencoded = "0.7"
uuid = { version = "1", features = ["v4", "serde"] }
chrono = { version = "0.4", features = ["serde"] }
rust_decimal = "1"
thiserror = "2"
tracing = "0.1"
hmac = "0.12"
sha2 = "0.10"
hex = "0.4"
bytes = "1"
axum = "0.8"
tower = "0.5"
actix-web = "4"

[workspace.lints.rust]
unsafe_code = "forbid"
missing_docs = "warn"

[workspace.lints.clippy]
unwrap_used = "deny"
expect_used = "deny"
```

Member:

```toml
[dependencies]
sqlx.workspace = true
askama.workspace = true
```

**When to use:** From the first commit. Retrofitting workspace inheritance across five crates is churn.

**Trade-offs / rules:**
- **Path + version together** for publishable crates: `{ path = "../sqlx-admin-core", version = "0.1.0" }`. Cargo strips the path on publish and resolves the registry version.
- **Publish order:** core -> axum/actix/macros -> umbrella. A publish cannot depend on an unpublished crate.
- **SQLx feature unification:** SQLx runtime features are mutually exclusive; enabling `runtime-tokio` in core while another crate enables `runtime-async-std` breaks the build. Both Axum and Actix run on Tokio, so `runtime-tokio` is the correct single choice; document it and avoid `default-features = true`. TLS features are additive but bloat the binary; pick `tls-rustls` per SPEC.
- **Re-export `sqlx` from core** (`pub use sqlx;`) so users construct `PgPool` from the same version the panel expects. Type identity across duplicate versions is a common integration failure.
- **Duplicate detection:** `cargo tree -d` in CI; deny duplicates of `sqlx`, `axum`, `actix-web`, `tokio`, `serde`, `askama`.
- **Proc-macro crate:** `proc-macro = true`, no `sqlx`/`axum` deps. Expansion should reference `::sqlx_admin::...` by default with an escape hatch attribute (`#[admin(crate = ...)]`), because a transitive dependency is not in the consumer's extern prelude.
- **Dev-dependencies** may pull both frameworks (e2e crate); that is fine in the workspace but must not leak into published library manifests.

## Data Flow

### Startup Flow

```text
AdminPanel::builder(pool)
    ↓ config (title, masks, read-only, audit, tables)
    ↓ introspect: catalog SQL inside REPEATABLE READ transaction
SchemaGraph (immutable)
    ↓ wrap
Arc<RwLock<SchemaGraph>>  (or RwLock<Arc<SchemaGraph>>)
    ↓
AdminPanel { Arc<AdminState { pool, config, schema, csrf_key }> }
    ↓ mount
adapter router/scope  →  app serves /admin
```

Builder is `async` because introspection hits PostgreSQL (`build().await -> Result<AdminPanel, AdminError>`). Cheaper alternative for tests: `AdminPanel::from_graph(pool, config, graph)`.

### Request Flow

```text
HTTP request
    ↓
Adapter: native request -> AdminRequest
   method, relative path, query, headers, cookies, body Bytes, actor
    ↓
AdminPanel::handle(&self, req) -> Result<AdminResponse, AdminError>
    ↓
route.rs: parse path -> Route enum        (unknown -> NotFound)
    ↓
security: method gate (read-only), CSRF on mutations, allow/deny lists
    ↓
dispatch:
   Dashboard/List/Detail  -> query::list/read  -> PgPool -> PgRow -> RowView
   New/Edit/Form          -> forms/type-map    -> ColumnKind -> HTML controls
   Create/Update/Delete   -> query::write      -> transaction { mutate + audit }
   FkLookup               -> query::lookup     -> JSON
   Asset                  -> rust-embed       -> bytes + mime + etag
   RefreshSchema          -> introspect       -> write-lock swap
    ↓
render: Askama view struct -> String (HTML) or serde_json -> String
    ↓
AdminResponse { status, headers (incl. Set-Cookie), body }
    ↓
Adapter: AdminResponse -> native response
```

### Mutation + Audit Flow

```text
POST /{table}/{pk}
    ↓ CSRF verify (HMAC, constant time) + Origin/Sec-Fetch-Site check
    ↓ parse form (serde_urlencoded) -> raw field strings
    ↓ SchemaGraph: table/columns allowlisted, masked columns rejected
    ↓ ColumnKind: parse each value -> PgValue (typed)
    ↓ PgPool.begin() -> Transaction
        ├─ SELECT ... FOR UPDATE (before snapshot, only audit-relevant columns)
        ├─ UPDATE ... WHERE pk = $n (QueryBuilder, bound values)
        └─ INSERT INTO _admin_audit_logs (actor, table, pk, before_json, after_json)
       commit
    ↓ 303 See Other -> /{table}/{pk}  (or re-render form with field errors)
    ↓ constraint error? rollback -> map SQLSTATE -> form-level messages
```

The audit insert shares the mutation transaction (SPEC §2/§4.4): either both happen or neither does.

### State Management

```text
AdminState (Arc)
├── PgPool            Clone, Send+Sync, internal Arc
├── AdminConfig       immutable after build (Arc if large)
├── schema            RwLock<SchemaGraph>  (read-mostly; swap on refresh)
└── csrf_key          immutable secret

Request tasks: clone AdminPanel -> read config/schema snapshot -> own request data
Cross-request mutation: only the schema swap and the database itself
```

No `static mut`, no global registry, no per-request `RefCell` shared across tasks. `AdminPanel` is a handle; cloning it per request is the intended usage in both `State<AdminPanel>` (Axum) and `web::Data<AdminPanel>` (Actix).

### Key Data Flows

1. **Identifier flow:** HTTP string -> `SchemaGraph` lookup -> validated newtype -> quoted SQL identifier. A value that fails the lookup becomes `AdminError::TableNotAllowed`/`ColumnNotAllowed` before SQL exists.
2. **Value flow:** HTTP string -> `ColumnKind` parser -> `PgValue` -> `push_bind` (never SQL text).
3. **Schema flow:** catalog rows -> `SchemaGraph` -> allowlist + form/type metadata -> UI. One source of truth for SQL safety and rendering.
4. **Error flow:** `sqlx::Error` -> SQLSTATE classification -> `ConstraintError`/`AdminError` -> core presentation -> adapter native response. Logs keep detail; HTML gets friendly text.
5. **Asset flow:** `rust-embed` set -> exact lookup -> MIME allowlist -> bytes + ETag -> adapter response.
6. **Actor flow:** app middleware inserts `AdminActor` into extensions -> adapter copies it into `AdminRequest` -> audit rows record it. The panel never authenticates anyone.

## Scaling Considerations

"Scale" here means schema size, table size and admin concurrency - not public consumer traffic.

| Scale | Architecture Adjustments |
|-------|--------------------------|
| 1-25 tables, < 100k rows | Full introspection at startup; exact counts where cheap; plain `LIMIT/OFFSET`; everything in memory. |
| 25-200 tables, 100k-10M rows | Sidebar grouping/search; approximate counts from `pg_class.reltuples`; indexes assumed; per-table metadata lookups O(1); snapshot reads. |
| 200+ tables, 10M+ rows | On-demand introspection per schema; virtualized/filterable sidebar; keyset pagination; statement timeouts; cached rendered fragments; `persistent(false)` for dynamic queries. |
| Many concurrent admins | Read-mostly schema lock (or `ArcSwap`), bounded PgPool, no write lock on request paths, single-flight refresh. |
| Binary size / compile time | Feature-gated adapters; icons as SVG sprite; `debug-embed` only in dev; macros optional; avoid heavyweight transitive features. |

### Scaling Priorities

1. **First bottleneck: lock/`Send` mistakes on the schema graph.** Fix by snapshotting before awaits; then by `RwLock<Arc<SchemaGraph>>` or `ArcSwap`.
2. **Second: query-shape explosion in SQLx's statement cache.** Every sort/filter combination is a distinct SQL string. Call `.persistent(false)` on built queries; cap filter count; reuse `QueryBuilder` allocations where safe.
3. **Third: huge tables.** Approximate counts, keyset pagination, `LIMIT` caps, server-side timeouts. Never `SELECT *` without a limit.
4. **Fourth: bind-parameter limits (65535 on PostgreSQL).** Bulk operations and giant `IN` filters must be chunked; the admin UI rarely needs them, but CSV import in v0.2 will.
5. **Fifth: introspection cost.** Catalog queries are cheap at startup, noticeable on refresh for hundreds of tables; do it off the request path, in one transaction, single-flight.

## Anti-Patterns

### Anti-Pattern 1: Leaking framework types into core

**What people do:** Put `axum::Response` or `actix_web::HttpResponse` in core "just for the error type", or add `axum` as an optional core dependency.
**Why it's wrong:** It breaks the framework-separation rule, forces feature unification of both frameworks into every consumer, and makes core untestable without a web server.
**Do this instead:** Core-owned `AdminRequest`/`AdminResponse`; adapters convert. If an error needs a native representation, wrap it in an adapter-local newtype.

### Anti-Pattern 2: Business logic in adapters

**What's wrong:** One adapter strips a mount prefix, parses cookies or validates CSRF slightly differently from the other. The two frameworks then diverge in behavior and security.
**Do this instead:** Adapters only translate types and mount routes. Anything both adapters need lives in core. Enforce with the shared e2e suite and a line-count check (< 500 LOC).

### Anti-Pattern 3: Holding a lock guard across `.await`

**What people do:** `let graph = self.schema.read().unwrap();` then query the database while the guard is alive.
**Why it's wrong:** `RwLockReadGuard` is `!Send`; the future becomes `!Send` and Axum handlers fail to compile (or you reach for `tokio::sync::RwLock` and hold a lock across I/O, serializing requests).
**Do this instead:** Clone the snapshot (`Arc` or small struct), drop the guard, then await.

### Anti-Pattern 4: Generic `AdminPanel<T>` or `async_trait` everywhere

**What people do:** Parameterize the panel over a user type or hook trait, then fight object safety, `Send` bounds and adapter generics.
**Why it's wrong:** Adapters must store one concrete type in framework state; generics infect every route and make the public API unstable.
**Do this instead:** One concrete `AdminPanel` over `Arc<AdminState>`; closed enums internally; `Arc<dyn Hook + Send + Sync>` only at explicit extension seams.

### Anti-Pattern 5: Interpolating identifiers with `format!`

**What people do:** `format!("SELECT * FROM {} WHERE id = {}", table, id)`.
**Why it's wrong:** SQL injection, even with a "validated" table name if the validation is elsewhere and can be bypassed.
**Do this instead:** Newtypes only constructible from `SchemaGraph`; identifiers rendered through a quoting `Display`; values through `push_bind`.

### Anti-Pattern 6: Default features that pull in both adapters

**What people do:** `default = ["axum", "actix"]` in the umbrella, or non-empty defaults in leaf crates.
**Why it's wrong:** Every user compiles both frameworks and their dependency trees; feature unification hides missing feature wiring; crates.io metadata lies about what is optional.
**Do this instead:** Defaults only for non-adapter features (`audit-log`, `macros`); adapters opt-in; CI matrix tests each combination with `--no-default-features`.

### Anti-Pattern 7: Rendering raw database errors

**What people do:** `format!("{}", sqlx_error)` into the form page.
**Why it's wrong:** Leaks SQL, table/column names, and sometimes bound values (PII) to the browser.
**Do this instead:** Classify SQLSTATE into friendly constraint errors; log the full error server-side with a request id; render generic 500 text.

### Anti-Pattern 8: `|safe` on user data or JSON inside `<script>`

**What people do:** `{{ row.name|safe }}` to "fix" escaping, or `<script>const rows = {{ rows_json|safe }};</script>`.
**Why it's wrong:** XSS. HTML escaping is not JavaScript escaping, and `|safe` disables the only automatic protection Askama gives.
**Do this instead:** Keep auto-escaping; pass JSON through `data-*` attributes or a fetch endpoint; validate URL schemes before placing values in `href`/`src`.

### Anti-Pattern 9: Proc-macro crate depending on the engine

**What people do:** `sqlx-admin-macros` depends on `sqlx-admin-core` to use its types while expanding.
**Why it's wrong:** Core optionally depends on macros (default feature) -> dependency cycle; publish order becomes impossible.
**Do this instead:** Emit token paths (`::sqlx_admin::...`) from the macro; keep the macro crate dependency-free apart from `syn`/`quote`/`proc-macro2`; test the expansion in an integration test crate that depends on both.

### Anti-Pattern 10: Version drift across manifests

**What people do:** Each crate pins its own `sqlx = "0.8"` / `"0.9"`, `askama = "0.14"` / `"0.16"`, or duplicate `serde` versions.
**Why it's wrong:** Duplicate types (`PgPool` from two SQLx versions are different types), huge build times, confusing trait errors.
**Do this instead:** `[workspace.dependencies]` + `.workspace = true`; `cargo tree -d` in CI; re-export `sqlx` from core.

## Integration Points

### External Services

| Service | Integration Pattern | Notes |
|---------|---------------------|-------|
| PostgreSQL | `sqlx::PgPool`; catalog queries + user-table queries + audit table | Only database for v0.1. Bind schema/table values; never interpolate. Use a `REPEATABLE READ` transaction for introspection. Ephemeral DB in tests. |
| crates.io | Five published crates, in dependency order | Path+version deps; `v0.0.1` placeholders first; publish after green CI. |
| docs.rs | `[package.metadata.docs.rs] all-features = true` | Docs build must not require a database; builder docs use `no_run` examples. |
| GitHub Actions | Postgres service container; fmt, clippy `-D warnings`, test matrix, `cargo-semver-checks`, `cargo-audit` | Matrix over feature combinations; dual-adapter e2e. |
| Browser | Vendored Alpine.js + CSS via embedded assets; native `fetch()` | No CDN, no npm. CSP-friendly: no inline scripts except the small bootstrap that reads meta tags; consider a nonce if CSP is documented. |

### Internal Boundaries

| Boundary | Communication | Notes |
|----------|---------------|-------|
| Adapter ↔ Core | `AdminRequest` -> `AdminPanel::handle` -> `AdminResponse`/`AdminError` | Owned DTOs only. No framework types cross. Adapters wrap errors locally (orphan rule). |
| Adapter ↔ App | Extension traits (`AdminPanelAxumExt`, `AdminPanelActixExt`), `AdminActor` in extensions | Inherent methods cannot be added to core types from adapter crates. |
| Core ↔ SQLx | `PgPool`, `QueryBuilder`, `PgRow` | Re-export `sqlx`; one version; `runtime-tokio` only. |
| Core ↔ Askama | View structs ↔ templates at compile time | Escaping automatic; no HTML in Rust; no user data `safe`. |
| Core ↔ Assets | `rust-embed` derive over a crate-local folder | Exact-name lookup; MIME allowlist; ETag. |
| Umbrella ↔ Adapters | Cargo feature flags + `pub use` | Additive; no adapter defaults; prelude re-exports extension traits. |
| Macros ↔ Core | Generated tokens resolved in consumer crate | No compile-time dependency; path escape hatch. |
| Examples ↔ Umbrella | Demo crates depend on umbrella with one adapter each | Keep each example single-framework so feature unification does not mask bugs. |

## Build Order

Dependency graph (what must exist before what):

```text
Workspace skeleton + toolchain + CI fmt/clippy
        │
        ▼
Core contract: AdminRequest/AdminResponse/AdminError/Route/AdminPanel skeleton
        │
        ├──▶ Axum adapter ─┐
        │                  ├──▶ dual-framework walking skeleton (stub HTML)
        └──▶ Actix adapter ┘
        │
        ▼
Introspection: SchemaGraph + catalog SQL  ──▶  Query read paths (list/read)
        │                                              │
        │                                              ▼
        └──────────────────────────────▶  Render: Askama layout/partials + rust-embed assets + list UI
                                                       │
                                                       ▼
                                    Forms/type mapping + CRUD + FK lookup
                                                       │
                                                       ▼
                                  Security (CSRF, read-only, masking, allowlists)
                                                       │
                                                       ▼
                                  Audit logging + audit viewer
                                                       │
                                                       ▼
                                  Macros (independent after core trait stabilizes)
                                                       │
                                                       ▼
                                  Umbrella feature wiring + examples + docs + release
```

Suggested waves:

1. **Wave 1 - foundation:** workspace manifests, lints, toolchain, CI skeleton; core DTOs, error, route parser, panel skeleton. No database needed. Ends with unit tests for path parsing and error mapping.
2. **Wave 2 - walking skeleton:** both adapters mounted in test harnesses, returning a static page; identical e2e assertions. This proves the boundary before any SQL exists and is the highest-leverage step.
3. **Wave 3 - data:** introspection + `SchemaGraph` tests against ephemeral PostgreSQL; read-only list/detail query paths.
4. **Wave 4 - UI:** Askama layout/partials, embedded assets, list/detail/dashboard views. Can overlap Wave 3 once view structs are agreed.
5. **Wave 5 - write paths:** form rendering, type codecs, insert/update/delete, constraint error surfacing, FK lookup, composite keys.
6. **Wave 6 - hardening:** CSRF, read-only mode, masking, allow/deny lists; audit log + viewer. Security must be designed into the DTO/config from Wave 1 even if enforced here.
7. **Wave 7 - polish and release:** macros, umbrella wiring, examples, rustdoc, docs pages, CI matrix, publish.

Parallelization notes: adapters are independent once the DTO is frozen; introspection and template scaffolding are independent after the panel skeleton; macros can start as soon as the `AdminResource` trait shape is stable; the e2e harness should be built in Wave 2, not at the end.

## Sources

- In-repo: `SPEC.md` §2-§4 (master blueprint), `.planning/PROJECT.md`, `docs/architecture.md`, `docs/frontend.md`, `AGENTS.md`.
- docs.rs, Askama 0.16.1 crate docs (auto-escaping behavior, `Template` derive, `DynTemplate`): <https://docs.rs/askama/latest/askama/>
- docs.rs, rust-embed 8.14.0 crate docs (`RustEmbed`, `EmbeddedFile`, `Metadata`, `Filenames`): <https://docs.rs/rust-embed/latest/rust_embed/>
- docs.rs, SQLx 0.9.1 `QueryBuilder` (`push`, `push_bind`, `separated`, `push_values`, bind-limit notes): <https://docs.rs/sqlx/latest/sqlx/query_builder/struct.QueryBuilder.html>
- docs.rs, actix-web 4.24.2 `Cargo.toml.orig` (feature map): <https://docs.rs/crate/actix-web/latest/source/Cargo.toml.orig>
- docs.rs, actix-http 3.23.3 `Cargo.toml.orig` (depends on `http = "0.2.7"`): <https://docs.rs/crate/actix-http/latest/source/Cargo.toml.orig>
- Ecosystem precedents from general Rust knowledge (tower, utoipa, askama_web, tracing) - HIGH confidence, not re-verified in this run.

---

*Architecture research for: sqlx-admin - framework-agnostic admin UI for SQLx/PostgreSQL on Axum and Actix-web*
*Researched: 2026-12-20*
