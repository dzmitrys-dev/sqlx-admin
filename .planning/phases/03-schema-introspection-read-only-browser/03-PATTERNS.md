# Phase 3: Schema Introspection & Read-Only Browser - Pattern Map

**Mapped:** 2026-12-20
**Files analyzed:** 59 (25 modified, 34 created)
**Analogs found:** 49 / 59 (27 exact, 15 role-match, 7 partial; 10 no analog)

Every analog path below is git-tracked source in this repository (verified with `git ls-files`). No analog is an install/runtime mirror: the vendored Alpine build, the ui-ux-pro-max skill install and the probe crate never appear as paths to copy from - they are dependencies or external evidence only.

Two pattern sources complement the codebase analogs:
- `03-RESEARCH.md` - verified SQL catalog queries, `QueryBuilder` staging, type matrix, PK codec, keyset predicate (all run against live PostgreSQL 17 in a probe crate).
- `03-UI-SPEC.md` - the locked visual/interaction contract; `docs/frontend.md` records it after implementation.

## File Classification

### Contract migration and wiring

| New/Modified File | Role | Data Flow | Closest Analog | Match Quality |
|-------------------|------|-----------|----------------|---------------|
| `crates/sqlx-admin-core/src/panel.rs` (M) | controller (dispatcher) | request-response | itself - `handle` dispatch + inline tests | exact (in-place) |
| `crates/sqlx-admin-axum/src/lib.rs` (M) | adapter (handler + mount) | request-response | itself - `into_axum_router` + `handle` | exact (in-place) |
| `crates/sqlx-admin-actix/src/lib.rs` (M) | adapter (handler + mount) | request-response | itself - `into_actix_scope` + `handle` | exact (in-place) |
| `crates/sqlx-admin-e2e/src/lib.rs` (M) | test-support (harness) | request-response | itself - `core_response` / `Observed` | exact (in-place) |
| `crates/sqlx-admin-e2e/tests/axum.rs` (M) | test | request-response | itself | exact (in-place) |
| `crates/sqlx-admin-e2e/tests/actix.rs` (M) | test | request-response | `crates/sqlx-admin-e2e/tests/axum.rs` (symmetry) | exact |
| `crates/sqlx-admin-e2e/tests/parity.rs` (M) | test | request-response | itself - `#[tokio::test]` matrix | exact (in-place) |
| `crates/sqlx-admin-core/tests/contract.rs` (M) | test | request-response | itself - public-API tracer tests | exact (in-place) |
| `Cargo.toml` (root, M) | config (workspace) | n/a | itself - `[workspace.dependencies]` | exact (in-place) |
| `crates/sqlx-admin-core/Cargo.toml` (M) | config (manifest) | n/a | itself - `[dependencies]` | exact (in-place) |
| `crates/sqlx-admin-e2e/Cargo.toml` (M) | config (manifest) | n/a | itself - `[dev-dependencies]` | exact (in-place) |
| `deny.toml` (M) | config (policy) | n/a | itself - `[bans] skip` / `[licenses] allow` | exact (in-place) |
| `docker-compose.yml` (C) | config (dev infra) | n/a | `.github/workflows/quality.yml` postgres service | partial |

### Schema introspection (`SCHEMA-01..05`)

| New/Modified File | Role | Data Flow | Closest Analog | Match Quality |
|-------------------|------|-----------|----------------|---------------|
| `crates/sqlx-admin-core/src/introspect/mod.rs` (C) | module root | n/a | `crates/sqlx-admin-core/src/lib.rs` | role-match |
| `crates/sqlx-admin-core/src/introspect/schema_graph.rs` (C) | model (domain) | transform | `crates/sqlx-admin-core/src/route.rs` (typed model + methods) | role-match |
| `crates/sqlx-admin-core/src/introspect/catalog.rs` (C) | repository (SQL) | batch read | none - first SQL in the workspace | no analog |
| `crates/sqlx-admin-core/src/introspect/refresh.rs` (C) | service | request-response | `crates/sqlx-admin-core/src/panel.rs` (`handle`) | role-match |

### Dynamic query engine (`QUERY-01..07`)

| New/Modified File | Role | Data Flow | Closest Analog | Match Quality |
|-------------------|------|-----------|----------------|---------------|
| `crates/sqlx-admin-core/src/query/mod.rs` (C) | module root | n/a | `crates/sqlx-admin-core/src/lib.rs` | role-match |
| `crates/sqlx-admin-core/src/query/params.rs` (C) | parser | transform | `crates/sqlx-admin-core/src/route.rs` (`parse_path` + `ParseError`) | exact (role + data flow) |
| `crates/sqlx-admin-core/src/query/builder.rs` (C) | service (SQL builder) | transform | `crates/sqlx-admin-core/src/route.rs` (validated assembly) | partial |
| `crates/sqlx-admin-core/src/query/bind.rs` (C) | utility (typed parse) | transform | `crates/sqlx-admin-core/src/route.rs` (`decode_segment`) | partial |
| `crates/sqlx-admin-core/src/query/decode.rs` (C) | utility (row decode) | transform | none | no analog |
| `crates/sqlx-admin-core/src/query/list.rs` (C) | service | request-response | `crates/sqlx-admin-core/src/panel.rs` (`handle`) | role-match |
| `crates/sqlx-admin-core/src/query/detail.rs` (C) | service | request-response | `crates/sqlx-admin-core/src/panel.rs` (`handle`) | role-match |
| `crates/sqlx-admin-core/src/query/keyset.rs` (C) | utility | transform | none | no analog |
| `crates/sqlx-admin-core/src/query/primary_key.rs` (C) | utility (codec) | transform | `crates/sqlx-admin-core/src/route.rs` (`decode_segment`) | role-match |

### UI: templates, assets, interactivity (`UI-01..05`)

| New/Modified File | Role | Data Flow | Closest Analog | Match Quality |
|-------------------|------|-----------|----------------|---------------|
| `crates/sqlx-admin-core/src/ui/mod.rs` (C) | module root | n/a | `crates/sqlx-admin-core/src/lib.rs` | role-match |
| `crates/sqlx-admin-core/src/ui/templates.rs` (C) | renderer | transform | `crates/sqlx-admin-core/src/response.rs` (constructors) | role-match |
| `crates/sqlx-admin-core/src/ui/assets.rs` (C) | service | file-I/O | `crates/sqlx-admin-core/src/response.rs` (`bytes`) + `route.rs` (asset path guard) | role-match |
| `crates/sqlx-admin-core/src/ui/theme.rs` (C, only if server-side theme is needed) | utility | transform | `crates/sqlx-admin-core/src/config.rs` (builder) | partial |
| `crates/sqlx-admin-core/templates/layout.html` (C) | template | n/a | `docs/_layouts/default.html` | role-match |
| `crates/sqlx-admin-core/templates/dashboard.html` (C) | template | n/a | `docs/_layouts/default.html` | partial |
| `crates/sqlx-admin-core/templates/list.html` (C) | template | n/a | none - first data grid | no analog |
| `crates/sqlx-admin-core/templates/detail.html` (C) | template | n/a | none | no analog |
| `crates/sqlx-admin-core/templates/error.html` (C) | template | n/a | `crates/sqlx-admin-core/src/error.rs` (message mapping) | partial |
| `crates/sqlx-admin-core/assets/css/admin.css` (C) | asset (stylesheet) | n/a | `docs/assets/css/style.css` | exact (role) |
| `crates/sqlx-admin-core/assets/js/theme.js` (C) | asset (script) | event-driven | none | no analog |
| `crates/sqlx-admin-core/assets/js/admin.js` (C) | asset (script) | event-driven | none | no analog |
| `crates/sqlx-admin-core/assets/js/alpine.min.js` (C, vendored) | asset (vendor) | n/a | none | no analog |
| `crates/sqlx-admin-core/assets/icons/*.svg` (C) | asset | n/a | `docs/assets/favicon.svg` | partial |
| `crates/sqlx-admin-core/assets/fonts/*.woff2` (C) | asset (binary) | n/a | none | no analog |

### Tests and database fixtures

| New/Modified File | Role | Data Flow | Closest Analog | Match Quality |
|-------------------|------|-----------|----------------|---------------|
| `crates/sqlx-admin-core/tests/support/mod.rs` (C) | test-support | DB lifecycle | `crates/sqlx-admin-e2e/src/lib.rs` | role-match |
| `crates/sqlx-admin-core/tests/fixtures.sql` (C) | test fixture | n/a | none - `.sqlfluff` policy governs style | no analog |
| `crates/sqlx-admin-core/tests/introspection.rs` (C) | test | DB read | `crates/sqlx-admin-core/tests/contract.rs` | role-match |
| `crates/sqlx-admin-core/tests/query.rs` (C) | test | DB read | `crates/sqlx-admin-core/tests/contract.rs` | role-match |
| `crates/sqlx-admin-core/tests/ui.rs` (C) | test | render | `crates/sqlx-admin-core/tests/contract.rs` | role-match |

### Tooling and documentation

| New/Modified File | Role | Data Flow | Closest Analog | Match Quality |
|-------------------|------|-----------|----------------|---------------|
| `scripts/lint.sh` (M) | config | n/a | itself - `run_npx` block | exact (in-place) |
| `package.json` (M) | config | n/a | itself - `scripts` | exact (in-place) |
| `eslint.config.mjs` (M) | config | n/a | itself - `ignores` | exact (in-place) |
| `stylelint.config.mjs` (M, verify only) | config | n/a | itself | exact (in-place) |
| `_typos.toml` (M) | config | n/a | itself - `extend-exclude` | exact (in-place) |
| `docs/frontend.md` (M) | docs | n/a | itself - design record | exact (in-place) |
| `docs/security.md` (M) | docs | n/a | itself - SQL injection section | exact (in-place) |
| `docs/architecture.md` (M) | docs | n/a | itself | exact (in-place) |
| `docs/development.md` (M) | docs | n/a | itself - command tables | exact (in-place) |
| `README.md` (M) | docs | n/a | itself | exact (in-place) |
| `llms.txt` (M) | docs | n/a | itself | exact (in-place) |
| `docs/llms.txt` (M) | docs | n/a | itself | exact (in-place) |
| `AGENTS.md` (M, commands) | docs | n/a | itself - Commands section | exact (in-place) |

`Cargo.lock` is generated by `cargo` - never hand-edit it, not mapped here. `SPEC.md` is not edited (maintainer approval required).

---

## Pattern Assignments

### `crates/sqlx-admin-core/src/panel.rs` (controller, request-response) - async contract + real handlers

**Analog:** itself, `AdminPanel::handle` (lines 44-85) and its test module (lines 88-303).

**Dispatch pattern to preserve** (lines 44-85) - the shape stays; `handle` becomes `async fn` and the `NotImplemented` arm is replaced by graph lookup + handler calls:

```rust
    pub fn handle(&self, request: AdminRequest) -> Result<AdminResponse, AdminError> {
        let AdminRequest {
            method,
            path,
            query_string,
            ..
        } = request;
        // Compute the effective method instead of mutating the request.
        let effective = if method == Method::HEAD {
            Method::GET
        } else {
            method
        };
        match parse_path(&path) {
            Ok(ParsedPath::Redirect(to)) => {
                // ...
                Ok(AdminResponse::redirect(&format!(
                    "{}{location}",
                    self.config.base_path_value()
                )))
            },
            Ok(ParsedPath::Route(route)) => {
                if !route.allows(&effective) {
                    return Err(AdminError::MethodNotAllowed {
                        allowed: route.allowed_methods().to_vec(),
                    });
                }
                Err(AdminError::NotImplemented { route })
            },
            Err(ParseError::NotFound) => Err(AdminError::NotFound { path }),
            Err(other) => Err(AdminError::BadRequest {
                message: other.to_string(),
            }),
        }
    }
```

**Struct + constructor pattern** (lines 18-34) - extend with `pool: Option<PgPool>` and `schema: Arc<RwLock<SchemaGraph>>`; keep `new(config)` sync and add `connect(config, pool).await` / `with_base_path(self, &str)` per `03-RESEARCH.md` Pattern 2:

```rust
#[derive(Debug, Clone)]
pub struct AdminPanel {
    config: AdminConfig,
}

impl AdminPanel {
    /// Builds a panel from its configuration.
    #[must_use]
    pub fn new(config: AdminConfig) -> Self {
        Self { config }
    }

    /// Borrows the panel configuration.
    #[must_use]
    pub fn config(&self) -> &AdminConfig {
        &self.config
    }
```

**Test pattern to copy** (lines 101-124 helpers, 127-171 table-driven test):

```rust
    /// Builds a minimal owned request for `method` + `path`.
    fn request(method: Method, path: &str) -> AdminRequest {
        AdminRequest {
            method,
            path: path.to_owned(),
            query_string: None,
            headers: HeaderMap::new(),
            cookies: Vec::new(),
            body_bytes: Vec::new(),
            actor: None,
        }
    }

    /// A panel with the default configuration (mounted at the root).
    fn panel() -> AdminPanel {
        AdminPanel::new(AdminConfig::default())
    }

    #[test]
    fn every_documented_route_reaches_the_dispatcher() {
        let cases = [
            ("/", Route::Dashboard),
            // ...
        ];
        for (path, expected) in cases {
            let result = panel().handle(request(Method::GET, path));
            assert!(
                matches!(&result, Err(AdminError::NotImplemented { route }) if *route == expected),
                "{path} did not reach the dispatcher: {result:?}"
            );
        }
    }
```

All tests in this module become `#[tokio::test]` only where the handler touches the pool; config-only routes stay `#[test]` on a panel built with `AdminPanel::new`.

---

### `crates/sqlx-admin-axum/src/lib.rs` and `crates/sqlx-admin-actix/src/lib.rs` (adapter, request-response)

**Analog:** themselves. The two critical lines that must change (RESEARCH Pattern 2, Pitfall 2):

`crates/sqlx-admin-axum/src/lib.rs` (lines 46-59):

```rust
impl AdminPanelAxumExt for AdminPanel {
    fn into_axum_router(self, base_path: &str) -> Router {
        let base = AdminConfig::new().base_path(base_path);
        let panel = AdminPanel::new(self.config().clone().base_path(base.base_path_value()));
        let mounted = base.base_path_value().to_owned();
        let router = Router::new().fallback(handle).with_state(panel);
        if mounted.is_empty() {
            // `nest_service` panics at the root, so the inner router is the mount.
            router
        } else {
            Router::new().nest_service(&mounted, router)
        }
    }
}
```

`crates/sqlx-admin-axum/src/lib.rs` (lines 87-90) - add `.await`:

```rust
    let response = match panel.handle(admin_request) {
        Ok(response) => response,
        Err(error) => error.into_response(),
    };
    into_axum_response(response)
```

`crates/sqlx-admin-actix/src/lib.rs` (lines 56-66) has the identical rebuild:

```rust
impl AdminPanelActixExt for AdminPanel {
    fn into_actix_scope(self, base_path: &str) -> Scope {
        let base = AdminConfig::new().base_path(base_path);
        let panel = AdminPanel::new(self.config().clone().base_path(base.base_path_value()));
        web::scope(base.base_path_value())
            .app_data(web::Data::new(panel))
            // The same limit the Axum adapter passes to `to_bytes`.
            .app_data(web::PayloadConfig::new(MAX_BODY_BYTES))
            .default_service(web::to(handle))
    }
}
```

`crates/sqlx-admin-actix/src/lib.rs` (lines 97-101) - add `.await`. Response conversion (`into_axum_response` lines 100-116, `into_actix_response` lines 130-155) is unchanged: headers pass through verbatim, cookies append per `Set-Cookie`, invalid values are skipped.

**Guard:** `crates/sqlx-admin-axum/tests/loc.rs` (lines 19-39, 50-86) keeps both adapters SQL-free and HTML-free - the async migration must not pull `sqlx` or `askama` into an adapter manifest.

---

### `crates/sqlx-admin-e2e/src/lib.rs` (test-support, request-response) - async oracle

**Analog:** itself, `core_response` (lines 174-196):

```rust
#[must_use]
pub fn core_response(base: &str, case: &Case) -> Observed {
    let panel = AdminPanel::new(AdminConfig::new().base_path(base));
    let (path, query_string) = case
        .path
        .split_once('?')
        .map_or((case.path, None), |(path, query)| {
            (path, Some(query.to_owned()))
        });
    let request = AdminRequest::new(
        case.method.clone(),
        path,
        query_string,
        HeaderMap::new(),
        case.body.to_vec(),
        None,
    );
    let response = match panel.handle(request) {
        Ok(response) => response,
        Err(error) => error.into_response(),
    };
    Observed::from_admin(response)
}
```

It becomes `pub async fn core_response(...)` and `assert_matches_core` (lines 154-164) must await it too. `Observed` (lines 123-148) stays the comparison type; the doc convention of "returns a diff message instead of panicking" is kept.

**Case table to extend** (lines 87-117): keep the existing 20 cases; add DB-backed list/detail/asset/refresh cases behind a `DATABASE_URL` guard so the no-DB run stays green. `mount_prefixes` (lines 75-78) is unchanged.

---

### `crates/sqlx-admin-e2e/tests/parity.rs` (test, request-response) - DB-backed parity

**Analog:** itself. The `#[tokio::test]` harness (lines 116-144) is the pattern:

```rust
#[tokio::test]
async fn parity_axum_actix_and_core_agree_on_every_case_and_prefix() -> Result<(), Box<dyn Error>> {
    for prefix in mount_prefixes() {
        let config = AdminConfig::new().base_path(prefix);
        let base = config.base_path_value();
        let actix = actix_observations(base).await?;
        let axum = axum_observations(base).await?;
        for (case, (axum, actix)) in cases().iter().zip(axum.into_iter().zip(actix)) {
            let expected = core_response(base, case);
            assert_eq!(
                axum, expected,
                "axum != core for {} {base}{}",
                case.method, case.path
            );
            // ... actix and cross-adapter asserts
        }
    }
    Ok(())
}
```

The per-framework runners (lines 64-114) are deliberately duplicated from `tests/axum.rs` / `tests/actix.rs` - keep that duplication for the DB-backed variant (a shared runner cannot live in the lib because adapters are dev-dependencies of test targets only).

A DB-backed parity test is the only thing that catches the adapter silently dropping the pool/graph (RESEARCH Pitfall 2): core tests stay green while the adapter returns 500/404.

---

### `crates/sqlx-admin-core/tests/contract.rs` (test, request-response)

**Analog:** itself. Keep the public-API-only style (lines 13-24):

```rust
/// Builds a minimal owned request for `method` + `path`.
fn request(method: Method, path: &str) -> AdminRequest {
    AdminRequest {
        method,
        path: path.to_owned(),
        query_string: None,
        headers: http::HeaderMap::new(),
        cookies: Vec::new(),
        body_bytes: Vec::new(),
        actor: None,
    }
}
```

The table test `every_documented_route_answers_501` (lines 69-120) shrinks: routes that gain real handlers move out of the 501 table into route-specific tests, and `get_root_dispatches_dashboard_and_renders_an_empty_501` (lines 26-41) becomes the dashboard render test. `#[test]` becomes `#[tokio::test]` where a pool is involved.

---

### `crates/sqlx-admin-core/src/introspect/mod.rs` (module root)

**Analog:** `crates/sqlx-admin-core/src/lib.rs` (lines 15-27) - module declarations, re-exports and crate-level doc:

```rust
pub mod config;
pub mod error;
pub mod panel;
pub mod request;
pub mod response;
pub mod route;

pub use config::AdminConfig;
pub use error::AdminError;
pub use panel::AdminPanel;
pub use request::{AdminActor, AdminRequest};
pub use response::{AdminResponse, ResponseBody};
pub use route::{ParseError, ParsedPath, Route};
```

Mirror it: `mod schema_graph; mod catalog; mod refresh;` plus `pub use schema_graph::{SchemaGraph, TableId, TableInfo, ColumnInfo, ForeignKey, RelationKind};`. Add `pub mod introspect;` / `pub mod query;` / `pub mod ui;` to `src/lib.rs`.

---

### `crates/sqlx-admin-core/src/introspect/schema_graph.rs` (model, transform)

**Analog:** `crates/sqlx-admin-core/src/route.rs` - the typed model with methods (lines 15-68) - plus the `AdminActor` newtype in `request.rs` (lines 19-36).

**Newtype pattern** (`request.rs` lines 19-36) - `TableId` follows the same shape (private field, validating/deriving constructor, accessor):

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdminActor {
    id: String,
}

impl AdminActor {
    /// Creates an actor from any string-like identifier.
    #[must_use]
    pub fn new(id: impl Into<String>) -> Self {
        Self { id: id.into() }
    }

    /// Returns the actor identifier.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }
}
```

**Model-with-methods pattern** (`route.rs` lines 53-68) - `TableId::quoted()`, `TableInfo::column()`, `SchemaGraph::table()` follow this:

```rust
impl Route {
    /// The HTTP methods this route accepts.
    #[must_use]
    pub fn allowed_methods(&self) -> &'static [Method] {
        match self {
            Self::SchemaRefresh => &[Method::GET, Method::POST],
            _ => &[Method::GET],
        }
    }

    /// Whether `method` is allowed for this route.
    #[must_use]
    pub fn allows(&self, method: &Method) -> bool {
        self.allowed_methods().contains(method)
    }
}
```

**Rules for this file** (from `AGENTS.md` + workspace lints): every public field/variant is documented (`missing_docs` + `-D warnings`); `BTreeMap` (not `HashMap`) for deterministic sidebar/order and reproducible tests; `quote_ident` doubles internal quotes exactly as `03-RESEARCH.md` Pattern 1 shows; no `unwrap`/`expect`, no `as` casts, no indexing.

---

### `crates/sqlx-admin-core/src/introspect/catalog.rs` (repository, batch read) - NO ANALOG

The first SQL in the workspace. Use `03-RESEARCH.md` § Code Examples A-E as the verified queries verbatim (tables, columns, PKs, FKs, enums), bound with `$1 = allowed schemas`, `$2 = excluded relations`.

Closest structural analogs for the Rust side:
- **Manual `FromRow`**: no existing impl - follow the SQLx 0.9 docs; keep row structs private (`pub(crate)`) so `missing_docs` does not apply (RESEARCH Pitfall 17).
- **Error propagation**: `error.rs` - every `sqlx::Error` becomes `AdminError::Database(#[from] sqlx::Error)` (lines 14-16); never stringify it.
- **No `as` casts / no `unwrap`**: `Cargo.toml` `[workspace.lints.clippy]` (lines 61-83) forbids `as_conversions`, `indexing_slicing`, `arithmetic_side_effects` - convert `reltuples::bigint` with `i64::try_from(...)` and `u64::try_from(...)`, read columns with `row.try_get(...)`.

```rust
    /// A database operation failed.
    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),
```

---

### `crates/sqlx-admin-core/src/introspect/refresh.rs` (service, request-response)

**Analog:** `crates/sqlx-admin-core/src/panel.rs` `handle` (lines 44-85): destructure, resolve, return typed errors; and `error.rs` (lines 123-144) for how errors become responses once, at the boundary.

**Core pattern** (`03-RESEARCH.md` Pattern 8) - build outside the lock, swap inside it:

```rust
pub async fn refresh_schema(&self) -> Result<(), AdminError> {
    let pool = self.pool.as_ref().ok_or_else(|| AdminError::Internal {
        message: "no database pool configured".to_owned(),
    })?;
    // The expensive part runs without holding the lock.
    let fresh = introspect(pool, &self.config.allowed_schemas).await?;
    // Short critical section; a poisoned lock is a typed error, never a panic.
    let mut guard = self.schema.write().map_err(|_| AdminError::Internal {
        message: "schema lock poisoned".to_owned(),
    })?;
    *guard = fresh;
    Ok(())
}
```

The `/schema/refresh` route answers `303` to `{base_path}/?refreshed={tables}` on success (UI-SPEC § Refresh) - `AdminResponse::redirect` (response.rs lines 106-119) is the constructor, but its `301` status must be overridden to `303` (set `response.status = StatusCode::SEE_OTHER` or add a `redirect_with_status` helper following the same validating `HeaderValue` pattern).

---

### `crates/sqlx-admin-core/src/query/params.rs` (parser, transform) - the strongest analog match

**Analog:** `crates/sqlx-admin-core/src/route.rs` - this is the exact same job (parse hostile HTTP text into a typed model) with the same data flow.

**Typed error enum** (`route.rs` lines 80-98) - `ParamError` follows it (`thiserror`, one variant per failure, doc on every variant):

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ParseError {
    /// The path does not start with `/`.
    #[error("path must be absolute")]
    NotAbsolute,
    /// A `%` escape is malformed (`%ZZ`, truncated `%2`).
    #[error("malformed percent-encoding")]
    BadPercent,
    // ...
}
```

**Parser entry point** (`route.rs` lines 115-139) - take raw text, split once, validate each piece, return a typed result; never index or slice:

```rust
pub fn parse_path(path: &str) -> Result<ParsedPath, ParseError> {
    let (path, query) = path
        .split_once('?')
        .map_or((path, None), |(head, query)| (head, Some(query)));
    let Some(rest) = path.strip_prefix('/') else {
        return Err(ParseError::NotAbsolute);
    };
    let raw_segments: Vec<&str> = rest
        .split('/')
        .filter(|segment| !segment.is_empty())
        .collect();
    // ...
```

**Test style** (`route.rs` lines 225-248) - small named helpers, one behavior per test:

```rust
    /// Parses `path`, unwrapping the result (allowed in tests by clippy.toml).
    fn parsed(path: &str) -> ParsedPath {
        parse_path(path).unwrap()
    }

    /// Parses `path` and unwraps the expected error.
    fn parse_error(path: &str) -> ParseError {
        parse_path(path).unwrap_err()
    }
```

Apply to `ListParams`: `?page=0`/garbage → typed 400, `?per_page=1000` → clamped to 100 (RESEARCH Open Question 5), `?dir=sideways` → 400, unknown bare params ignored (documented). Flat pairs come from `serde_urlencoded::from_str::<Vec<(String, String)>>` (`03-RESEARCH.md` § Code Examples G) - `filter[status]` stays one flat key.

---

### `crates/sqlx-admin-core/src/query/builder.rs` (service, transform)

**Analog:** `crates/sqlx-admin-core/src/route.rs` - the only existing code that assembles an output string from validated, owned parts (canonical path assembly, lines 122-132):

```rust
    let canonical = format!("/{}", raw_segments.join("/"));
    if canonical != path {
        return Ok(ParsedPath::Redirect(match query {
            Some(query) if !query.is_empty() => format!("{canonical}?{query}"),
            _ => canonical,
        }));
    }
```

**Core pattern** (`03-RESEARCH.md` Pattern 3) - the staged `QueryBuilder`; identifiers come only from `TableInfo`/`ColumnInfo`, values only via `push_bind`:

```rust
let mut builder: QueryBuilder<'_, Postgres> = QueryBuilder::new("SELECT ");
let mut separated = builder.separated(", ");
for column in &table.columns {
    separated.push(column.select_expression()); // `"col"` or `"col"::text AS "col"`
}
separated.push_unseparated(" FROM ");
separated.push_unseparated(table.id.quoted());

if !predicates.is_empty() {
    builder.push(" WHERE ");
    let mut where_clause = builder.separated(" AND ");
    for predicate in predicates {
        predicate.push_into(&mut where_clause);
    }
}

builder.push(" ORDER BY ").push(sort_column.quoted_name()).push(sort_dir.sql());
builder.push(" LIMIT ").push_bind(limit).push(" OFFSET ").push_bind(offset);
let rows = builder.build().fetch_all(pool).await?;
```

`QueryBuilder` itself is the "don't hand-roll" answer: never `format!` a WHERE clause. Unit tests assert the generated SQL text contains the canonical identifier and never the raw request value (RESEARCH QUERY-07 test map).

---

### `crates/sqlx-admin-core/src/query/bind.rs` + `decode.rs` (utility, transform)

**Analog for `bind.rs`:** `route.rs` `decode_segment` (lines 195-210) - validate first, then convert, return a typed error:

```rust
fn decode_segment(raw: &str) -> Result<String, ParseError> {
    let mut bytes = raw.as_bytes().iter();
    while let Some(byte) = bytes.next() {
        if *byte == b'%' {
            let high = bytes.next().ok_or(ParseError::BadPercent)?;
            let low = bytes.next().ok_or(ParseError::BadPercent)?;
            if !high.is_ascii_hexdigit() || !low.is_ascii_hexdigit() {
                return Err(ParseError::BadPercent);
            }
        }
    }
    percent_encoding::percent_decode_str(raw)
        .decode_utf8()
        .map(std::borrow::Cow::into_owned)
        .map_err(|_| ParseError::BadUtf8)
}
```

`bind.rs` maps `udt_name` → typed Rust value (matrix in `03-RESEARCH.md` § Code Examples F) with `try_from`/`parse` and `map_err` to `AdminError::BadRequest`; never `as`.

**`decode.rs` - NO ANALOG.** Use `03-RESEARCH.md` Pattern 4 verbatim: match on `raw.type_info().name()`, decode known types, `::text` fallback decodes as `String`. This is the fix for RESEARCH Pitfall 3 (enum columns are not `String`).

---

### `crates/sqlx-admin-core/src/query/list.rs`, `detail.rs`, `keyset.rs` (service/utility)

**Analog for `list.rs`/`detail.rs`:** `panel.rs` `handle` (lines 44-85) - orchestration shape only: resolve graph entry → parse params → build query → fetch → map to view-model → typed error. Every step returns `Result<_, AdminError>`.

**`keyset.rs`:** NO ANALOG. Use the NULL-safe three-branch predicate from RESEARCH Pitfall 8 (verified on live PG 17):

```sql
WHERE (
    ($1 IS NOT NULL AND (sort_col > $1 OR (sort_col = $1 AND pk > $2) OR sort_col IS NULL))
 OR ($1 IS NULL AND sort_col IS NULL AND pk > $2)
)
ORDER BY sort_col ASC NULLS LAST, pk ASC
```

Page math must use `checked_mul`/`saturating_mul` and `u64::try_from` (RESEARCH Pitfall 9 - `arithmetic_side_effects` and `as_conversions` are deny).

---

### `crates/sqlx-admin-core/src/query/primary_key.rs` (utility, codec)

**Analog:** `route.rs` `decode_segment` (lines 195-210) for the in-band escaping round-trip, and the round-trip test at lines 329-345:

```rust
    #[test]
    fn redirect_targets_reparse_to_routes() {
        for path in [
            "//users",
            "/users/",
            "/assets//css/app.css",
            "/users/?page=2",
        ] {
            let target = redirect(path).unwrap();
            let head = target
                .split_once('?')
                .map_or(target.as_str(), |(head, _)| head);
            assert!(
                matches!(parse_path(head), Ok(ParsedPath::Route(_))),
                "{path:?} redirected to {target:?}, which does not re-parse to a route"
            );
        }
    }
```

Write the same shape for `PrimaryKey`: `decode(encode(pk)) == pk` for values containing `~`, `%`, `%7E`, empty parts. The codec from `03-RESEARCH.md` § Code Examples H (separator `~`, escape `%` then `~`; decode in reverse order).

---

### `crates/sqlx-admin-core/src/ui/templates.rs` + `assets.rs` (renderer/service)

**Analog:** `crates/sqlx-admin-core/src/response.rs` constructors (lines 73-133):

```rust
    /// Builds a response with a `text/html; charset=utf-8` body.
    #[must_use]
    pub fn html(status: StatusCode, body: impl Into<String>) -> Self {
        let mut response = Self::empty(status);
        response.headers.insert(
            CONTENT_TYPE,
            HeaderValue::from_static("text/html; charset=utf-8"),
        );
        response.body = ResponseBody::Html(body.into());
        response
    }

    /// Builds a response from opaque bytes and a content type.
    #[must_use]
    pub fn bytes(status: StatusCode, content_type: &str, body: Vec<u8>) -> Self {
        let mut response = Self::empty(status);
        if let Ok(value) = HeaderValue::from_str(content_type) {
            response.headers.insert(CONTENT_TYPE, value);
        }
        response.body = ResponseBody::Bytes(body);
        response
    }
```

`templates.rs` renders an `askama::Template` into `AdminResponse::html(StatusCode::OK, rendered)`; a render failure maps to `AdminError::Internal` (never a panic). `assets.rs` (RESEARCH Pattern 6) uses `AdminResponse::bytes` with `mime_guess` + `charset=utf-8` for text MIME types and sets `X-Content-Type-Options: nosniff`.

**Path safety analog** - `route.rs` already rejects traversal before `assets.rs` sees the path (`is_forbidden`, lines 215-217; test `traversal_segments_are_rejected`, lines 400-404):

```rust
fn is_forbidden(segment: &str) -> bool {
    segment.is_empty() || segment == "." || segment == ".." || segment.chars().any(char::is_control)
}
```

`assets.rs` must still treat `Assets::get(&joined)` as an exact map lookup (no filesystem access in release) and return `AdminError::NotFound` for a miss.

**Embedded-asset lint trap** (RESEARCH Pitfall 5): the `#[folder = ...]` path must work from other crates' working directories - use the relative `assets/` + `debug-embed` decision recorded in RESEARCH Open Question 4.

---

### `crates/sqlx-admin-core/templates/layout.html` (template)

**Analog:** `docs/_layouts/default.html` (the docs site layout, lines 1-84). It is Liquid, not Askama - copy the structure and semantics, translate the syntax:

```html
<!doctype html>
<html lang="{{ site.lang | default: 'en' }}">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>{% if page.title %}{{ page.title }} - {% endif %}{{ site.title }}</title>
  <meta name="description" content="{{ page.description | default: site.description | strip_newlines }}">
  <meta name="color-scheme" content="dark light">
  <!-- ... -->
</head>
<body>
  <a class="skip-link" href="#main">Skip to content</a>

  <header class="topbar">
    <div class="topbar__inner">
      <a class="brand" href="{{ '/' | relative_url }}">
        <span class="brand__mark" aria-hidden="true">sq</span>
        <span class="brand__name">sqlx-admin</span>
      </a>
      <!-- ... -->
    </div>
  </header>

  <div class="shell">
    <aside class="sidebar">
      <details class="nav" open>
        <summary>Documentation</summary>
        {% for section in site.data.navigation %}
        <section class="nav__section">
          <h2 class="nav__title">{{ section.title }}</h2>
          <ul>
            {% for item in section.items %}
            <li>
              <a href="{{ item.url | relative_url }}"{% if page.nav == item.id %} aria-current="page"{% endif %}>{{ item.title }}</a>
            </li>
            {% endfor %}
          </ul>
        </section>
        {% endfor %}
      </details>
    </aside>

    <main id="main" class="main">
      <article class="prose">
        {{ content }}
      </article>
    </main>
  </div>
</body>
</html>
```

Keep: the skip link first, `meta viewport`, `color-scheme`, brand link, `aria-current="page"` on the active nav item, the sidebar/main shell. Change for Askama: `{% extends "layout.html" %}` / `{% block content %}` (verified in `03-RESEARCH.md` Pattern 5), `{{ base_path }}` for URLs, and the theme script + `<meta name="admin-base-path">` from UI-SPEC. All UI copy comes from the UI-SPEC Copywriting Contract, not from the docs site.

`dashboard.html` reuses the same layout skeleton with a table index; `error.html` renders inside the layout (UI-SPEC § Error pages) with the status/heading/cause from `AdminError`'s client-safe message (`error.rs` `public_message`, lines 101-114).

---

### `crates/sqlx-admin-core/assets/css/admin.css` (asset, stylesheet)

**Analog:** `docs/assets/css/style.css` - same design system family (ui-ux-pro-max, Swiss minimalism, dark-first) and the same token names the UI-SPEC locks.

**Header + token pattern** (lines 1-43 and 45-67):

```css
/* ==========================================================================
   sqlx-admin documentation
   Design system generated with the ui-ux-pro-max skill
   ...
   ========================================================================== */

/* ---- Tokens -------------------------------------------------------------- */
:root {
  color-scheme: dark;

  --font-sans: "IBM Plex Sans", ui-sans-serif, system-ui, -apple-system, ...;
  --font-mono: "JetBrains Mono", ui-monospace, sfmono-regular, ...;
  --bg: #0f172a;
  --fg: #f8fafc;
  --fg-muted: #94a3b8;
  --accent: #22c55e;
  --ring: #f8fafc;
  /* ... */
}

@media (prefers-color-scheme: light) {
  :root {
    color-scheme: light;

    --bg: #f8fafc;
    --fg: #0f172a;
    /* ... */
  }
}
```

Adapt two things per UI-SPEC: theme switching is `data-theme="dark|light"` on `<html>` (not only `prefers-color-scheme`), and the token set is exactly the UI-SPEC table (`--bg`, `--surface`, `--surface-2`, `--fg`, `--muted-fg`, `--border`, `--control-border`, `--accent`, `--accent-text`, `--on-accent`, `--destructive`, `--ring`). Respect `stylelint.config.mjs`: `custom-property-pattern` (kebab-case), BEM-ish `selector-class-pattern`, `max-nesting-depth: 2`, no unknown custom properties.

---

### `crates/sqlx-admin-core/tests/support/mod.rs` + DB-backed test suites (test-support, DB lifecycle)

**Analog:** `crates/sqlx-admin-e2e/src/lib.rs` - the existing precedent for a shared, documented test harness with typed helpers (`Case`, `Observed`, `#[must_use]` accessors, doc comment on every item).

**Harness pattern** (lines 21-66):

```rust
/// One request in the shared table, expressed relative to the mount point.
#[derive(Debug, Clone)]
pub struct Case {
    /// The HTTP method.
    pub method: Method,
    /// The request path relative to the mount, starting with `/`.
    pub path: &'static str,
    /// The raw request body.
    pub body: &'static [u8],
}

/// One `GET` case with an empty body.
fn get(path: &'static str) -> Case {
    Case {
        method: Method::GET,
        path,
        body: b"",
    }
}
```

The DB helper follows this style: a `TestDb` struct (pool, unique schema name, `async fn setup() -> Result<Self, ...>`), an `async fn teardown(self)`, a `Drop`-free explicit teardown (no async drop), and helpers to create the fixture schema (tables, view, enum, FK, composite PK, hostile identifiers, partition parent, `_sqlx_migrations`, `_admin_audit_logs`). Skip cleanly when `DATABASE_URL` is unset (document the env var in the module doc). `fixtures.sql` follows `.sqlfluff` (uppercase keywords, lowercase identifiers, ≤120 columns).

Integration suites `tests/introspection.rs`, `tests/query.rs`, `tests/ui.rs` copy `tests/contract.rs` conventions: `//!` module doc, public API only, one behavior per test, table-driven where a matrix exists.

---

### Root `Cargo.toml` and `crates/sqlx-admin-core/Cargo.toml` (config, manifests)

**Analog:** themselves.

**Workspace dependency block** (`Cargo.toml` lines 19-30) - add `askama`, `mime_guess`, `rust-embed`, `serde_urlencoded`, `uuid`, `chrono`, `rust_decimal` here (versions from `03-RESEARCH.md` Standard Stack), keeping alphabetical order (`taplo` reorders keys in dependency tables):

```toml
[workspace.dependencies]
# Default features pull h2 and cookie, which carry RustSec advisories; features
# are additive, so an embedding app that enables them loses nothing.
actix-web = { version = "4", default-features = false }
axum = "0.8"
http = "1"
percent-encoding = "2"
serde_json = "1"
sqlx = { version = "0.9", default-features = false }
thiserror = "2"
tokio = { version = "1", features = ["macros", "rt"] }
tower = { version = "0.5", features = ["util"] }
```

**Core manifest** (`crates/sqlx-admin-core/Cargo.toml` lines 19-27) - add deps and enable `sqlx` features `runtime-tokio, postgres, uuid, chrono, json, rust_decimal` (TLS stays off per RESEARCH Open Question 3). Keep `[lints] workspace = true`.

---

### `deny.toml` (config, policy)

**Analog:** itself - `[bans] skip` (lines 29-36):

```toml
skip = [
    # sqlx 0.9.1 uses hashbrown 0.16 (hashlink) and 0.17 (indexmap) internally.
    { crate = "hashbrown" },
    # axum/tower use http 1.x; actix-web/actix-http/actix-router still use http 0.2.
    { crate = "http" },
    # Proc-macro host deps: derive_more-impl on syn 2, actix codegen deps on syn 3.
    { crate = "syn" },
]
```

Add a documented `{ crate = "windows-link" }` skip (and `getrandom` only if TLS is ever enabled). No license entry is needed this phase because TLS stays off (RESEARCH Open Question 3). Keep the comment-before-entry style with the reason.

---

### `docker-compose.yml` (config, dev infra)

**Analog:** `.github/workflows/quality.yml` postgres service (lines 25-38) - same image, credentials and healthcheck, expressed for local use:

```yaml
    services:
      postgres:
        image: postgres:17
        env:
          POSTGRES_USER: postgres
          POSTGRES_PASSWORD: postgres
          POSTGRES_DB: postgres
        ports:
          - 5432:5432
        options: >-
          --health-cmd "pg_isready -U postgres"
          --health-interval 10s
          --health-timeout 5s
          --health-retries 5
```

Locally: `image: postgres:17`, `healthcheck: test: ["CMD-SHELL", "pg_isready -U postgres"]`, a named volume, and the default `DATABASE_URL=postgres://postgres:postgres@localhost:5432/postgres` documented in the file and in `docs/development.md`. Must pass `yamllint` (`.yamllint.yml`).

---

### Lint tooling: `scripts/lint.sh`, `package.json`, `eslint.config.mjs`, `_typos.toml` (config)

**Analogs:** themselves.

`scripts/lint.sh` (lines 46-57) - widen the globs so the new frontend inside the crate is actually linted:

```bash
run_npx "stylelint" stylelint "docs/assets/css/**/*.css"
run_npx "eslint" eslint .
run_npx "htmlhint" htmlhint "docs/_layouts/**/*.html"
```

`package.json` (lines 9-20) mirrors the same globs:

```json
    "lint": "npm run lint:md && npm run lint:css && npm run lint:js && npm run lint:html",
    "lint:css": "stylelint \"docs/assets/css/**/*.css\"",
    "lint:js": "eslint .",
    "lint:html": "htmlhint \"docs/_layouts/**/*.html\"",
```

`eslint.config.mjs` (lines 7-18) - add the vendored Alpine build to `ignores`:

```javascript
export default [
  {
    ignores: [
      "node_modules/**",
      "target/**",
      "vendor/**",
      "docs/_site/**",
      "docs/assets/js/vendor/**",
      "package-lock.json",
    ],
  },
```

`_typos.toml` line 3 - add the vendored files to `extend-exclude`:

```toml
extend-exclude = ["target/", "vendor/", "node_modules/", "docs/_site/"]
```

Rule from `AGENTS.md`: a new file type or directory gets its lint config in the same change - so this plan must touch all four files together and keep `npm run lint` green.

---

### Documentation files (docs)

**Analogs:** themselves, plus the documentation contract in `AGENTS.md` (README, both `llms.txt`, the matching `docs/` page in the same PR).

- `docs/frontend.md` - append the UI-SPEC § Handoff record (style, tokens, typography, spacing, interaction, accessibility) to the existing sections (file ends at line 90 with "Update this section whenever a durable design decision changes").
- `docs/security.md` - extend the SQL injection section (lines 15-28) with the graph-first resolution, LIKE-wildcard escaping and asset MIME/`nosniff` notes.
- `docs/architecture.md`, `docs/development.md` - module map and the `docker compose up -d` / `DATABASE_URL` commands.
- `README.md`, `llms.txt`, `docs/llms.txt` - new dependencies, routes and capabilities.
- `AGENTS.md` - add the PostgreSQL/test commands once `docker-compose.yml` exists.

---

## Shared Patterns

### Typed errors at every boundary
**Source:** `crates/sqlx-admin-core/src/error.rs` (lines 11-144)
**Apply to:** all new modules, adapters unchanged.
Every fallible operation returns `AdminError`; adapters never match variants. If new variants are added (template/graph failures), they must update all four match points - `code()` (66-80), `status_code()` (84-95), `public_message()` (101-114) and `into_response()` (123-144) - and the table-driven test `every_variant_maps_to_its_status_and_code` (167-227). `Database`/`Internal` payloads never reach the body.

### Zero-panic idioms (workspace lints)
**Source:** root `Cargo.toml` `[workspace.lints.clippy]` (lines 61-83) + `clippy.toml` (`allow-unwrap-in-tests`).
**Apply to:** every new file. No `unwrap`/`expect`/`panic`/`todo`/`unimplemented`; no `as` casts (`i64::try_from`, `u64::try_from`); no indexing/slicing (`try_get`, iterators, `strip_prefix`); no unchecked arithmetic (`checked_mul`, `saturating_mul`). Tests may `unwrap` (clippy.toml lines 8-11).
Canonical example: `route.rs` `decode_segment` (195-210) and `is_forbidden` (215-217).

### Documentation on every public item
**Source:** `crates/sqlx-admin-core/src/request.rs` (lines 19-36) and every module `//!` header.
**Apply to:** all `pub` types, fields, variants and methods (`missing_docs` + `-D warnings`). Keep template structs and row structs `pub(crate)` to avoid documenting internals (RESEARCH Pitfall 17).

### Inline unit tests + `tests/` integration suites
**Source:** `panel.rs` (88-303), `route.rs` (219-444), `config.rs` (69-150), `tests/contract.rs`.
**Apply to:** every new module. `#[cfg(test)] mod tests` at the bottom with small named helper fns, then one `#[test]`/`#[tokio::test]` per behavior; integration tests use the public API only.

### Graph-first identifier resolution (the security invariant)
**Source:** `03-RESEARCH.md` Pattern 1 + `docs/security.md` (lines 15-28).
**Apply to:** `builder.rs`, `list.rs`, `detail.rs`, `keyset.rs`, `params.rs`.
The only path from HTTP text to SQL: `Route` → `SchemaGraph` → `TableInfo`/`ColumnInfo` → `quote_ident(graph-owned name)`. Never push a request string into `push()`. Prove it with hostile fixtures (`users"; DROP TABLE users; --`) asserting 404/400 and with SQL-text assertions that bound values never appear in the query string - modeled on the source-policy test style in `crates/sqlx-admin-axum/tests/loc.rs` (12-39, 50-86) and the traversal tests in `route.rs` (400-414).

### Askama auto-escaping is the XSS boundary
**Source:** `03-RESEARCH.md` Pattern 5 + Anti-Patterns.
**Apply to:** every template and template test. `{{ value }}` only; `|safe` only for Rust-built trusted fragments. Tests assert the raw payload is absent, not the named entity (`&lt;`), because Askama 0.16 emits numeric entities (RESEARCH Pitfall 4).

### Owned DTOs on `http` types at the boundary
**Source:** `request.rs` (42-86), `response.rs` (23-33).
**Apply to:** `templates.rs`, `assets.rs`, refresh responses. New response shapes go through `AdminResponse` constructors - adapters never rebuild `Content-Type`/`Location`.

---

## No Analog Found

Files with no close match in the codebase; the planner should use `03-RESEARCH.md` patterns instead:

| File | Role | Data Flow | Reason |
|------|------|-----------|--------|
| `crates/sqlx-admin-core/src/introspect/catalog.rs` | repository (SQL) | batch read | No SQL or `FromRow` exists in the workspace yet |
| `crates/sqlx-admin-core/src/query/decode.rs` | utility | transform | First runtime `PgRow` decoding |
| `crates/sqlx-admin-core/src/query/keyset.rs` | utility | transform | First keyset pagination |
| `crates/sqlx-admin-core/tests/fixtures.sql` | test fixture | n/a | No SQL fixtures exist; `.sqlfluff` governs style |
| `crates/sqlx-admin-core/templates/list.html` | template | n/a | First data grid / filter toolbar |
| `crates/sqlx-admin-core/templates/detail.html` | template | n/a | First record definition list |
| `crates/sqlx-admin-core/assets/js/admin.js` | asset (script) | event-driven | No product JavaScript exists yet |
| `crates/sqlx-admin-core/assets/js/theme.js` | asset (script) | event-driven | Same |
| `crates/sqlx-admin-core/assets/js/alpine.min.js` | asset (vendor) | n/a | Vendored dependency, pinned 3.17.6 with `checkpoint:human-verify` (package flagged SUS) |
| `crates/sqlx-admin-core/assets/fonts/*.woff2` | asset (binary) | n/a | Self-hosted font subsets |
| `docker-compose.yml` | config | n/a | Only the CI service block exists; local compose file is new |

Everything else has an analog listed above.

---

## Metadata

**Analog search scope:** `crates/` (all five crates), root manifests and lint configs, `docs/` (site layout, stylesheet, pages), `.github/workflows/`, `scripts/`.
**Files scanned:** all Rust sources in `crates/*/src` and `crates/*/tests`, all manifests, `deny.toml`, `clippy.toml`, `rustfmt.toml`, `.taplo.toml`, `.sqlfluff`, `_typos.toml`, `eslint.config.mjs`, `stylelint.config.mjs`, `package.json`, `scripts/lint.sh`, `docs/_layouts/default.html`, `docs/assets/css/style.css`, `docs/frontend.md`, `docs/security.md`, `.github/workflows/quality.yml`, `.gitignore`.
**Pattern extraction date:** 2026-12-20
