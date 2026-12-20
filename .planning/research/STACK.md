# Stack Research

**Domain:** Rust library workspace - embeddable, server-rendered admin UI for SQLx/PostgreSQL applications, with Axum 0.8 and Actix-web 4 adapters
**Researched:** 2026-12-20
**Confidence:** HIGH on versions (every version below was checked against crates.io/docs.rs on 2026-12-20); MEDIUM on API-level integration judgments (noted per row)

Confidence key: **HIGH** = verified against registry/docs today, or a direct project constraint; **MEDIUM** = strong ecosystem knowledge, not re-verified in this runtime; **LOW** = genuinely open, settle with a spike.

## Recommended Stack

### Core Technologies

| Technology | Version | Purpose | Why Recommended | Confidence |
|------------|---------|---------|-----------------|------------|
| Rust (MSRV) + edition 2024 | 1.94 | Toolchain baseline | `sqlx 0.9.1` declares `rust-version = 1.94.0`, so the workspace MSRV is dictated by SQLx, not by us. Edition 2024 matches Askama 0.16 and keeps the project modern. Pin MSRV in `[workspace.package]` and test it in CI. | HIGH |
| sqlx | 0.9.1 | PostgreSQL driver, dynamic `QueryBuilder`, catalog introspection, transactions | The whole product exists on raw SQLx; `QueryBuilder` + `push_bind` is the safe way to build dynamic SQL with allowlisted identifiers. 0.9 is the current stable line. Do **not** enable default features (they pull `any`, `macros`, `migrate`). | HIGH |
| axum | 0.8.9 | Axum adapter | Current 0.8 line; built on `http` 1.x and `tower` 0.5, so request/response conversion is nearly free. Adapter only - never a core dependency. | HIGH |
| actix-web | 4.24.2 | Actix-web adapter | Current 4.x line. Adapter only. Use `default-features = false` in the adapter: it needs nothing beyond `HttpRequest`, `HttpResponse`, `web::Bytes` and `Scope`. | HIGH |
| askama | 0.16.1 | Compile-time-checked HTML templates | Jinja-like, compile-time checked, zero runtime template loading, no Node build step. 0.16.1 is edition 2024, MSRV 1.88. Render to `String` inside core; do not use any framework integration. | HIGH |
| rust-embed | 8.14.0 | Embed CSS, Alpine.js, icons in the binary | Derive `Embed` on an `Assets` enum, serve bytes from `AdminResponse`. Enable its `mime-guess` feature instead of wiring `mime_guess` separately. `debug-embed` in dev for hot reload of assets. | HIGH |
| Alpine.js (vendored) | 3.17.6 | Client-side interactivity | SPEC mandates Alpine 3. Vendor `alpine.min.js` into `assets/` (with its license header), serve via rust-embed. No npm in the product build. | HIGH |
| thiserror | 2.0.21 | Typed `AdminError` | Zero-panic rule requires one typed error enum in core; adapters convert it to `IntoResponse`/`ResponseError`. thiserror 2 is current. | HIGH |
| http | 1.6.0 | Framework-neutral request/response vocabulary | Core's `AdminRequest`/`AdminResponse` should use `http::Method`, `HeaderMap`, `StatusCode`. Axum re-exports the same types (zero-cost adapter); Actix converts in a few lines. Keeps core free of both frameworks. | MEDIUM |
| tokio | 1.54.2 | Async runtime for tests/examples | `sqlx`'s `runtime-tokio` feature brings Tokio into the tree anyway; declare it explicitly only in dev-dependencies/examples (`macros`, `rt-multi-thread`). Never in core's public API. | HIGH |

### Supporting Libraries

| Library | Version | Purpose | When to Use | Confidence |
|---------|---------|---------|-------------|------------|
| serde | 1.0.230 | Derive (de)serialization | Config structs, audit diff payloads, FK lookup JSON. | HIGH |
| serde_json | 1.0.157 | JSON values and diffs | JSONB column rendering/editing and audit `before_json`/`after_json`. | HIGH |
| serde_urlencoded | 0.7.1 | Flat query/form parsing | Simple query strings and HTML form bodies (SPEC baseline). | HIGH |
| serde_html_form | 0.4.2 | Nested `filter[status]=active` parsing | Needed because serde_urlencoded cannot express bracketed/nested keys or repeated keys cleanly. Use for the list-view filter query; keep serde_urlencoded for flat forms. | MEDIUM |
| uuid | 1.29.3 | UUID PK/FK handling | With `v4`, `serde` features. Requires Rust 1.89 - below our 1.94 MSRV, fine. | HIGH |
| chrono | 0.4.46 | Date/time types | `timestamptz`, `timestamp`, `date` rendering and binding. Do not also add `time`. | HIGH |
| rust_decimal | 1.43.0 | `numeric` mapping | Accurate decimal round-trips; pairs with SQLx's `rust_decimal` feature. Do not also add `bigdecimal`. | HIGH |
| hmac | 0.13.0 | CSRF token signing | HMAC-SHA256 over a nonce/session binding; verify with `verify_slice` (constant time). | MEDIUM |
| sha2 | 0.11.3 | SHA-256 for HMAC | Must share the digest major with hmac: hmac 0.13 + sha2 0.11 (digest 0.11). SPEC pins hmac 0.12/sha2 0.10 (digest 0.10) - that pairing is equally valid; never mix across digest majors. | MEDIUM |
| hex | 0.4.3 | Token/digest encoding | CSRF token, audit correlation ids. | HIGH |
| tracing | 0.1.45 | Structured logging | Instrument introspection, query execution (never log bound values of masked columns), audit writes. | HIGH |
| tracing-subscriber | 0.3.24 | Subscriber for examples/tests | `RUST_LOG` support in demos only. | HIGH |
| percent-encoding | 2.3.2 | URL encoding | Composite primary-key segments and redirect targets. Already in Askama's tree. | HIGH |
| cookie | 0.18.4 | Cookie parsing/serialization | Build correct `Set-Cookie` for the CSRF cookie in core; parsing is trivial but serialization has edge cases. | MEDIUM |
| getrandom | 0.4.4 | OS entropy | 32-byte CSRF HMAC secret when the host does not supply one. Avoid pulling full `rand` for this. | MEDIUM |
| bytes | 1.12.2 | Request/response bodies | `AdminRequest.body` / `AdminResponse.body` as `Bytes`. | HIGH |
| mime_guess | 2.0.5 | Asset content types | Only if rust-embed's `mime-guess` feature is not used; prefer the feature. | HIGH |
| tower | 0.5.3 | Axum testing/middleware | Axum adapter dev-deps for `ServiceExt::oneshot`; matches axum 0.8's tower requirement. | HIGH |
| syn | 2.0.119 | Proc-macro parsing | `#[derive(AdminResource)]`. Prefer syn 2 over the newer syn 3.0.10: a derive needs only stable basics and syn 2 is what nearly all proc-macro docs/examples and helper crates target. | MEDIUM |
| quote | 1.0.47 | Proc-macro codegen | With syn 2. | HIGH |
| proc-macro2 | 1.0.107 | Proc-macro token types | With syn/quote. | HIGH |
| insta | 1.49.0 | Snapshot testing (dev) | Rendered HTML, error pages, audit diffs. Review snapshots (`cargo insta review`) instead of hand-asserting markup. | MEDIUM |
| http-body-util | 0.1.5 | Collect Axum test bodies (dev) | `BodyExt::collect` in adapter E2E tests. | HIGH |

### Development Tools

| Tool | Purpose | Notes |
|------|---------|-------|
| sqlx-cli 0.9.1 | Migrations, database create/drop | `sqlx database create`, `sqlx migrate run`. Matches the SQLx version. Install in CI/dev images. |
| PostgreSQL (docker compose) | Ephemeral database for examples and E2E | Pin an explicit major (e.g. `postgres:18-alpine`), never `:latest`; CI should matrix the oldest major you claim to support. Verify the current stable tag at scaffold time (MEDIUM). |
| cargo-nextest 0.9.154 | Faster, process-isolated test runner | Process-per-test suits `#[sqlx::test]` pools and prevents cross-test interference. Caveat: nextest does **not** run doctests - CI must still run `cargo test --doc --all-features`. |
| cargo-semver-checks 0.52.0 | API-breaking-change gate | Run on PRs with `--baseline-rev origin/main` once a baseline exists; meaningless before the first release. |
| cargo-deny 0.22.3 | Advisories, licenses, bans, sources | Primary supply-chain gate (`deny.toml`). Requires Rust 1.95 to run - dev tool only, does not move the library MSRV. |
| cargo-audit 0.23.0 | RustSec advisory scan | Optional local quick check; cargo-deny's advisories check already uses RustSec, so avoid duplicating it in CI. |
| cargo-hack 0.6.48 | Feature-combination testing | Essential here: `cargo hack --feature-powerset --optional-deps test` across axum/actix/audit-log/macros combinations catches feature leakage. |
| cargo-machete 0.10.1 | Unused dependency detection | Useful with many optional deps. |
| cargo-llvm-cov 0.9.4 | Coverage (optional) | Only if the team wants a coverage number; not a gate for v0.1. |
| release-plz 0.5.0 (optional) | 5-crate release automation | Changelogs + publish ordering across the 5 crates; or use cargo-release. Decide at Phase 4. |
| criterion 0.8.2 / divan 0.1.21 | Benchmarks | **Not warranted for v0.1.** The work is dominated by PostgreSQL I/O; optimize with EXPLAIN and real tables first. Add benchmarks only if a CPU-bound path (query building, template rendering) becomes suspect - then prefer divan for simplicity. |

## Installation

The workspace crates do not exist yet; external deps are added per crate:

```bash
# Core engine (no framework deps!)
cargo add sqlx@0.9.1 --no-default-features \
  --features runtime-tokio,tls-rustls,postgres,uuid,chrono,json,rust_decimal
cargo add askama@0.16.1 rust-embed@8.14.0 --features rust-embed/mime-guess
cargo add serde@1.0.230 --features derive
cargo add serde_json@1.0.157 serde_urlencoded@0.7.1 serde_html_form@0.4.2
cargo add uuid@1.29.3 --features v4,serde
cargo add chrono@0.4.46 --features serde
cargo add rust_decimal@1.43.0
cargo add thiserror@2.0.21 tracing@0.1.45
cargo add hmac@0.13.0 sha2@0.11.3 hex@0.4.3
cargo add http@1.6.0 bytes@1.12.2 cookie@0.18.4 getrandom@0.4.4 percent-encoding@2.3.2

# Axum adapter
cargo add axum@0.8.9 --no-default-features
cargo add tower@0.5.3 --dev

# Actix adapter
cargo add actix-web@4.24.2 --no-default-features

# Macros crate
cargo add syn@2.0.119 --features full
cargo add quote@1.0.47 proc-macro2@1.0.107

# Dev/test (workspace dev-dependencies)
cargo add --dev sqlx@0.9.1 --no-default-features \
  --features runtime-tokio,tls-rustls,postgres,macros,migrate,uuid,chrono,json,rust_decimal
cargo add --dev tokio@1.54.2 --features macros,rt-multi-thread
cargo add --dev insta@1.49.0 http-body-util@0.1.5
```

```bash
# Tooling
cargo install sqlx-cli@0.9.1 --no-default-features --features rustls,postgres
cargo install cargo-nextest@0.9.154 cargo-semver-checks@0.52.0 \
  cargo-deny@0.22.3 cargo-hack@0.6.48 cargo-machete@0.10.1
```

## Workspace Layout

Virtual workspace root with centralized version pinning - every dependency declared once in `[workspace.dependencies]`, every crate inheriting via `workspace = true`:

```toml
# Cargo.toml (root)
[workspace]
resolver = "3"
members = ["crates/*", "examples/*"]

[workspace.package]
edition = "2024"
rust-version = "1.94"
license = "MIT OR Apache-2.0"
repository = "https://github.com/<org>/sqlx-admin"

[workspace.dependencies]
sqlx = { version = "0.9.1", default-features = false }
askama = "0.16.1"
# ... one entry per dependency, features added by the consumer crate

[workspace.lints.rust]
missing_docs = "warn"
unsafe_code = "forbid"

[workspace.lints.clippy]
all = "warn"
pedantic = { level = "warn", priority = -1 }
```

```text
crates/
  sqlx-admin/         # facade: re-exports core; features axum, actix, audit-log, macros
  sqlx-admin-core/    # engine: no axum/actix anywhere, including dev-deps
  sqlx-admin-axum/    # adapter (< 500 LOC)
  sqlx-admin-actix/   # adapter (< 500 LOC)
  sqlx-admin-macros/  # proc-macro = true
examples/
  axum-saas-demo/     # publish = false
  actix-saas-demo/    # publish = false
```

Dependency direction (enforce in review):

- `sqlx-admin` -> `sqlx-admin-core` + optional `sqlx-admin-axum` / `sqlx-admin-actix` / `sqlx-admin-macros`
- `sqlx-admin-axum` -> `sqlx-admin-core` (+ axum)
- `sqlx-admin-actix` -> `sqlx-admin-core` (+ actix-web)
- `sqlx-admin-macros` -> nothing from the workspace (proc-macro crates cannot depend on normal libs at runtime)
- `sqlx-admin-core` -> **never** axum or actix-web, not even dev-dependencies

Put the dual-framework E2E suite in `crates/sqlx-admin/tests/` (the facade crate) or a non-published `crates/sqlx-admin-e2e/` member - both adapters plus core are visible there, and core stays clean.

Umbrella feature wiring uses `dep:` syntax so optional crates don't leak implicit features:

```toml
[features]
default = ["audit-log", "macros"]
axum = ["dep:sqlx-admin-axum"]
actix = ["dep:sqlx-admin-actix"]
audit-log = ["sqlx-admin-core/audit-log"]
macros = ["dep:sqlx-admin-macros"]
```

## SQLx Feature Selection

`sqlx 0.9.1` defaults are `["any", "macros", "migrate", "json"]`. The `any` driver is dead weight and `macros`/`migrate` should not be forced on downstream users, so:

```toml
# core
sqlx = { workspace = true, features = [
  "runtime-tokio", "tls-rustls", "postgres",
  "uuid", "chrono", "json", "rust_decimal",
] }
```

- Do **not** use `sqlx::query!` / `query_as!` in library code: they require a live `DATABASE_URL` at compile time and cannot express dynamic SQL anyway. Use `sqlx::query`, `query_as`, `query_scalar` and `QueryBuilder` at runtime.
- `tls-rustls` in 0.9 resolves to the ring provider + webpki roots; `tls-rustls-ring-native-roots` exists for system roots. Rustls providers are process-global - if a host app forces aws-lc-rs, document the conflict (MEDIUM).
- TLS features are additive across the dependency graph. Enabling `tls-rustls` in core is per SPEC (zero-config), but note in docs that the host app's provider choice wins at runtime.

## Template and Frontend Notes

- Askama 0.16: keep default features (`derive`, `config`, `std`, `urlencode`); add `serde_json` if templates need JSON values directly (audit diff drawer). Escaping is on by default - never apply `|safe` to database values.
- Templates live in `crates/sqlx-admin-core/templates/`; assets in `assets/` with `Assets::get("alpine.min.js")`.
- Vendored Alpine 3.17.6 uses `new Function`-style expression evaluation, which needs `script-src 'unsafe-eval'` under a strict CSP. For an admin panel, either document that CSP requirement or evaluate Alpine's CSP build (MEDIUM - decide in the UI phase).
- CSS: vendor PicoCSS or a hand-tuned minimal stylesheet into `assets/`; the ui-ux-pro-max skill owns the visual language (see AGENTS.md).

## Dev/Test Stack

- **Database for tests:** `#[sqlx::test]` (verified against docs.rs for sqlx 0.9.1). It creates an isolated database per test, applies migrations from `./migrations` (override with `migrations = "../../migrations"` since the path is relative to `CARGO_MANIFEST_DIR`), and optionally applies fixtures. It requires `DATABASE_URL` pointing at a superuser/CREATEDB role for Postgres, plus the `macros` and `migrate` features in dev-dependencies. Failed tests leave their databases for debugging; the next run cleans them.
- **Database for examples/E2E:** docker compose PostgreSQL, one pinned major, plus a CI service container. Use `sqlx::test` for DB behavior and compose for the full HTTP demos.
- **HTTP tests:** Axum via `tower::ServiceExt::oneshot` + `http_body_util::BodyExt::collect`; Actix via `actix_web::test::{init_service, TestRequest, call_service, read_body}`. Run the same assertion module against both.
- **Runner:** `cargo nextest run --all-features` for speed and isolation, then `cargo test --doc --all-features` because nextest skips doctests.
- **Feature matrix:** `cargo hack --feature-powerset --optional-deps test` (axum only, actix only, neither, both, audit-log off, macros off).
- **CI gates (from SPEC/AGENTS):** `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, tests above, `cargo deny check`, `cargo semver-checks` after first release.
- **Benchmarks:** skip criterion in v0.1. Revisit only when a CPU-bound hot path is identified.

## Alternatives Considered

| Recommended | Alternative | When to Use Alternative |
|-------------|-------------|-------------------------|
| Askama 0.16 | Maud 0.28 (Rust macro HTML) | If compile-time Rust-native markup is preferred over Jinja templates; but SPEC's HTML/template workflows and Askama's familiarity win here. |
| Askama 0.16 | Minijinja 3.1 / Tera 2.4 | Only if runtime-editable templates were a requirement - they are not; we ship templates in the binary. |
| rust-embed 8.14 | include_dir 0.7 / `include_bytes!` | Only for a handful of files; rust-embed gives directory embedding + mime guessing + debug reload cheaply. |
| Alpine.js 3.17.6 | htmx + server fragments | If the team prefers hypermedia-only interactions; SPEC mandates Alpine, and Alpine handles comboboxes/modals/diffs better. |
| Vendored PicoCSS/custom CSS | Compiled Tailwind | Only with a build step, which is forbidden; hand-written utility CSS or Pico keeps zero-build. |
| sqlx::test | testcontainers 0.29 / docker compose only | When CI cannot grant CREATEDB or when testing against a pinned server image matters more than per-test isolation; compose remains for examples/E2E regardless. |
| cargo nextest | plain `cargo test` | Keep plain `cargo test` for doctests and for contributors who don't want extra tools. |
| cargo-deny | cargo-audit 0.23 | cargo-audit for a quick local advisory check; cargo-deny for CI (also covers licenses/sources/bans). |
| hmac 0.13 + sha2 0.11 | hmac 0.12 + sha2 0.10 (SPEC) | Either pairing works; the SPEC's pin is battle-tested. Choose one pair at scaffold time and pin it - never mix digest majors. |
| syn 2.0.119 | syn 3.0.10 | syn 3 if starting fresh examples from its docs; syn 2 if using helper crates (darling, etc.) that lag behind. |
| serde_urlencoded | serde_html_form 0.4 | serde_html_form when parsing `filter[status]=active`, repeated keys or nested form data; serde_urlencoded for flat payloads. |
| criterion/divan (later) | - | Only after a measurable CPU-bound regression; DB-bound benchmarks are noise. |

## What NOT to Use

| Avoid | Why | Use Instead |
|-------|-----|-------------|
| `askama_axum` 0.5.0+deprecated / `askama_actix` 0.15.0+deprecated | Both are published as deprecated; they also couple rendering to a framework, violating the core/adapter split. | Askama in core, render to `String`, adapters convert to responses. |
| `askama_web` 0.16 inside core | Maintained, but it reintroduces framework coupling into `sqlx-admin-core`. | If ever needed, only in an adapter; core stays framework-free. |
| Node.js / npm / Vite / webpack | Forbidden by the zero-build value proposition. | Vendored Alpine + CSS through rust-embed. |
| SeaORM, Diesel, any ORM | The panel must run on raw SQLx; ORM lock-in is an explicit non-goal. | `sqlx::QueryBuilder` + `PgRow`. |
| `sqlx` `any` / `mysql` / `sqlite` features in v0.1 | `any` is a default feature and adds a dynamic driver; other engines are v0.2 and would dilute Postgres-specific introspection. | `postgres` only, `default-features = false`. |
| `sqlx::query!` in library code | Compile-time checked macros need a live DB at build time and cannot express dynamic SQL. | Runtime `query`/`query_as`/`QueryBuilder` in library; macros optional in examples. |
| `native-tls` / OpenSSL | System OpenSSL coupling complicates static binaries and cross-compilation. | `tls-rustls`. |
| `runtime-async-std` / `runtime-smol` | Tokio is the ecosystem default, and actix-web runs on Tokio anyway. | `runtime-tokio`. |
| `.unwrap()` / `.expect()` in library code | Zero-panic rule. | `?` with typed `AdminError`. |
| `time` crate alongside chrono / `bigdecimal` alongside rust_decimal | Duplicate date/decimal types across the SQLx boundary cause conversion friction. | One type per concept: chrono, rust_decimal. |
| Mixing RustCrypto digest majors (hmac 0.13 with sha2 0.10, etc.) | Trait mismatches - `Hmac<Sha256>` will not compile. | Pin a consistent pair. |
| Multiple rustls crypto providers | rustls requires process-level provider selection; two providers cause runtime panics/ambiguity. | Pick ring (`tls-rustls`) and document it. |
| Response compression middleware inside the library | The host app owns the server stack; double-compression and header conflicts follow. | Leave `tower-http` compression to the embedding app. |
| `postgres:latest` in compose/CI | Silent major upgrades break tests. | Pin an explicit major tag. |
| Criterion benchmarks in v0.1 | Premature: the workload is database-bound. | Profile with real queries/EXPLAIN first. |

## Stack Patterns by Variant

**If the host app is Axum:**
- Enable the umbrella's `axum` feature; mount with `admin.into_axum_router()` inside `Router::nest("/admin", ...)`.
- Axum 0.8 path syntax uses `{param}` (not `:param`) - relevant for adapter route definitions.
- Adapter dev-deps: `tower` (oneshot), `http-body-util`, `tokio`.

**If the host app is Actix-web:**
- Enable `actix`; mount with `admin.into_actix_scope("/admin")` in `web::ServiceConfig`.
- Adapter dependency: `actix-web` with `default-features = false`; host app brings its own compression/TLS.
- Tests use `actix_web::test` utilities (no extra crate).

**If both frameworks are enabled in one build (E2E workspace):**
- Keep adapters as optional deps of the umbrella; the E2E crate enables both.
- Never let this configuration leak into normal user builds - `cargo hack` powerset testing guards it.

**If `audit-log` is disabled:**
- `serde_json`, the audit templates and the `_admin_audit_logs` introspector exclusion compile out; core still needs serde for forms.

**If `macros` is disabled:**
- The umbrella must still compile without `sqlx-admin-macros`; the derive is purely optional ergonomics.

**If v0.2 adds MySQL/SQLite:**
- Add `sqlx` backend features behind core features; introspection is catalog-specific, so keep `introspect/postgres.rs` separate from future backends. Do not make `any` the default driver.

**If benchmarks become warranted:**
- Add divan 0.1 (simpler) for query-builder and template-render microbenchmarks; keep them out of CI gates.

## Version Compatibility

| Package A | Compatible With | Notes |
|-----------|-----------------|-------|
| sqlx 0.9.1 | Rust 1.94 | Declared `rust-version`; drives workspace MSRV. sqlx-cli is also 0.9.1. |
| askama 0.16.1 | Rust 1.88, edition 2024 | Below workspace MSRV; fine. |
| axum 0.8.9 | tower 0.5.x, http 1.x | Axum 0.8 is built on http 1; do not mix http 0.2 types. |
| actix-web 4.24.2 | Rust 1.89 | Its own `actix_web::http` types - convert at the adapter boundary. |
| uuid 1.29.3 | Rust 1.89, sqlx `uuid` feature | Fine under 1.94 MSRV. |
| hmac 0.13.0 | sha2 0.11.x (digest 0.11) | Paired majors must match. SPEC's hmac 0.12 + sha2 0.10 is the alternative consistent pair. |
| rust_decimal 1.43.0 | sqlx `rust_decimal` feature | NUMERIC <-> Decimal. |
| chrono 0.4.46 | sqlx `chrono` feature | timestamptz/timestamp/date. |
| serde_json 1.0.157 | sqlx `json` feature | JSONB <-> Value. |
| cargo-deny 0.22.3 | Rust 1.95 | Tool only; does not raise the library MSRV. |
| cargo-nextest 0.9.154 | Rust 1.91 | Tool only. |
| cargo-semver-checks 0.52.0 | Rust 1.93 | Tool only. |
| Alpine.js 3.17.6 | Any browser; no build step | Vendor the minified file + license. |
| PostgreSQL (pinned major) | sqlx 0.9 | Verify the current stable tag at scaffold time; CI matrix the oldest major supported. |

## Sources

- crates.io API metadata for every crate above - fetched 2026-12-20, extracted `max_stable_version`, `rust_version` and `edition` (HIGH).
- docs.rs `sqlx 0.9.1` - `#[sqlx::test]` documentation (test database management, migrations, fixtures) (HIGH).
- npm registry `alpinejs@latest` = 3.17.6 - fetched 2026-12-20 (HIGH).
- `SPEC.md` §3 - pinned dependency list and workspace layout (project constraint, HIGH).
- `PROJECT.md` - constraints, non-goals, tech stack (project constraint, HIGH).
- Ecosystem/API judgments not re-verified in this runtime (Askama 0.16 API details, Alpine CSP behavior, rustls provider interactions, syn 2 vs 3) - MEDIUM confidence, confirm during the relevant phase.

---
*Stack research for: sqlx-admin - drop-in admin UI for SQLx/PostgreSQL on Axum and Actix-web*
*Researched: 2026-12-20*
