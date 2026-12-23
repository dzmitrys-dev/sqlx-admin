# sqlx-admin

**Drop-in, zero-config Admin UI for Rust (Axum & Actix-web + SQLx).**
**Single binary, zero Node.js, safe by default.**

[![status: v0.2.0](https://img.shields.io/badge/status-v0.2.0-22c55e?style=flat-square)](#project-status)
[![rust: 1.94+](https://img.shields.io/badge/rust-1.94%2B-dea584?style=flat-square)](https://www.rust-lang.org)
[![database: PostgreSQL](https://img.shields.io/badge/database-PostgreSQL-4169e1?style=flat-square)](https://www.postgresql.org)
[![Axum 0.8](https://img.shields.io/badge/axum-0.8-0f172a?style=flat-square)](https://github.com/tokio-rs/axum)
[![Actix-web 4](https://img.shields.io/badge/actix--web-4-0f172a?style=flat-square)](https://actix.rs)
[![license: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-22c55e?style=flat-square)](#license)

[Documentation](https://dzmitrys-dev.github.io/sqlx-admin/) ·
[llms.txt](llms.txt) ·
[AGENTS.md](AGENTS.md)

> **Independent community crate built for SQLx - not officially affiliated with LaunchBadge /
> the core SQLx team.**

`sqlx-admin` gives your Rust web app the Django Admin experience without an ORM rewrite. Mount one
router and get a secure, server-rendered dashboard to browse, filter, edit and audit your PostgreSQL
records - in one binary, with no Node.js toolchain and no separate service to deploy.

![sqlx-admin in action: dashboard, list, filters, detail, edit and the audit diff drawer](docs/assets/images/admin-demo.gif)

## Quickstart

Build the framework-agnostic panel once, mount it wherever you like:

```rust
let admin = AdminPanel::builder(pool)
    .title("Acme Internal Admin")
    .mask_columns([("users", "password_hash")])
    .build()
    .await?;
```

### Axum 0.8

```rust
use sqlx_admin::AdminPanel;

let admin = AdminPanel::builder(pool).build().await?;
let app = axum::Router::new().merge(admin.into_axum_router("/admin"));
```

### Actix-web 4

```rust
use sqlx_admin::AdminPanel;

let admin = AdminPanel::builder(pool).build().await?;
let server = actix_web::HttpServer::new(move || actix_web::App::new()
    .service(admin.into_actix_scope("/admin")));
```

The mount prefix is up to you (`/admin`, `/internal/db`, ...) - the panel adapts. The latest
release is **v0.2.0** on GitHub; crates.io carries `0.1.0` until the next publication. See
[Project status](#project-status).

## What you get

- **Schema-aware UI, zero config** - tables, columns, primary keys, foreign keys and PostgreSQL
  enums are discovered from the catalog at startup, and the read-only browser lists and opens
  them with paging, sorting, search and filters.
- **Two frameworks, one engine** - a framework-agnostic core with thin Axum and Actix-web adapters;
  no duplicated templates or SQL.
- **Safe by default** - identifiers allowlisted against the schema graph, values bound with
  `push_bind`, HMAC-signed CSRF tokens, read-only mode, column masking and audit logging.
- **Write paths, guarded** - create, edit and delete through type-aware forms with tri-state
  nullable fields, a foreign-key combobox, field-level constraint messages, HMAC CSRF on every
  mutation and masked columns that reject writes.
- **Zero build step** - Askama templates and `rust-embed` assets (CSS, Alpine.js, icons) compile
  into your binary. No Node.js, npm, webpack or Vite.
- **ORM-free** - works with your existing SQLx `PgPool`; keep your data layer exactly as it is.
- **Audited writes** - every mutation records an attributed before/after row in
  `_admin_audit_logs` inside the same transaction, browsable and diffable at
  `/audit-logs`.
- **Type-aware forms** - `uuid`, integers, decimals, booleans, text, timestamps, JSON/JSONB and
  enums map to the right HTML input with client-side validation.
- **Extensible** - register custom views and dashboards with an async closure, compose pages
  from an escaped HTML toolkit (`Html`, cards, badges, schema tables, a section composer) or your
  own Askama templates, and attach row actions to any table with an inline two-tap arm for danger
  actions; they render in the list's last column and on the record page.
- **Dashboards and bulk actions** - add widgets (async closures, table counters, link cards,
  badge lists, SVG charts with an accessible data table) to the default dashboard in a
  top/main/side grid, and run bulk actions over selected rows through one CSRF-checked POST form
  that works without JavaScript.
- **Custom cells** - register a field renderer per `(table, column)` to change one list or
  detail cell without forking the templates; masking runs first, so a renderer never sees a
  masked value.

## How it works

```text
HTTP request
     |
     v
+------------------+      +----------------------------------+
| sqlx-admin-axum  | ---> | sqlx-admin-core                  |
| sqlx-admin-actix |      | AdminPanel::handle(AdminRequest) |
                          | -> SchemaGraph allowlist         |
                          | -> QueryBuilder + push_bind      |
                          | -> Askama templates + assets     |
                          | -> CSRF + audit logging          |
                          +-----------------+-----------------+
                                            |
                                            v
                                    PostgreSQL (SQLx)
```

The adapters only translate HTTP types in and out (target: under 500 lines each). Every path, table
and column is resolved inside `sqlx-admin-core`.

## Workspace

| Crate | Role | Status |
| --- | --- | --- |
| `sqlx-admin` | Umbrella facade re-exporting core, the adapters and the derive behind features | Published (0.1.0) |
| `sqlx-admin-core` | Framework-agnostic engine: introspection, queries, Askama UI, assets, security, audit | Published (0.1.0) |
| `sqlx-admin-axum` | Thin Axum 0.8 adapter | Published (0.1.0) |
| `sqlx-admin-actix` | Thin Actix-web 4 adapter | Published (0.1.0) |
| `sqlx-admin-macros` | Optional `#[derive(AdminResource)]` proc macro | Published (0.1.0) |
| `sqlx-admin-e2e` | Unpublished shared parity suite: one request table runs unchanged against both adapters and must match the core dispatcher | Internal (unpublished) |

## Documentation

- **Docs site:** <https://dzmitrys-dev.github.io/sqlx-admin/> (source in [`docs/`](docs/))
- **Machine-readable index:** [`llms.txt`](llms.txt) and [`docs/llms.txt`](docs/llms.txt)
- **Agent operating rules:** [`AGENTS.md`](AGENTS.md)
- **Planning state:** [`.planning/`](.planning/) (roadmap, requirements, phase history)
- **API reference:** docs.rs - available for `v0.1.0`

## Project status

**Released: `v0.2.0`.** The panel is complete for both frameworks, and `v0.2.0`
adds the extensibility surface:

| Phase | Scope | Status |
| --- | --- | --- |
| 1 | Workspace foundation and the core contract | Released |
| 2 | Dual-framework walking skeleton | Released |
| 3 | Schema introspection and the read-only browser | Released |
| 4 | CRUD write paths, CSRF, read-only, masking | Released |
| 5 | Security guardrails and the audit trail | Released |
| 6 | Umbrella facade, derive macro, demos and `v0.1.0` | Released |
| 7 | Extensibility: view toolkit, widgets and charts, write API, bulk actions, field renderers | Released |

The five crates are published on crates.io at `0.1.0`; the repository release is
`v0.2.0`. Star or watch the repository for the next release.

## Development

Prerequisites: Rust 1.94+ (edition 2024), PostgreSQL, and - only for the docs site - Ruby with the
`github-pages` gem.

```shell
cargo fmt --all --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-features
docker compose up -d
DATABASE_URL=postgres://postgres:postgres@localhost:5433/postgres cargo test --all-features
cargo run -p axum-saas-demo     # http://127.0.0.1:3000/admin
cargo run -p actix-saas-demo    # http://127.0.0.1:3001/admin
```

The DB-backed tests (introspection, list/detail pages, adapter parity) skip cleanly when
`DATABASE_URL` is unset; `docker compose up -d` provides the ephemeral PostgreSQL on port 5433.

The core engine depends on `sqlx`, `askama`, `rust-embed`, `mime_guess`, `serde_urlencoded`,
`uuid`, `time` and `rust_decimal`.

Run every linter (Rust, docs, YAML, TOML, CSS, JS, HTML, shell, SQL, links, secrets,
spelling):

```shell
npm install
scripts/lint.sh
```

Preview this documentation locally:

```shell
cd docs && bundle install && bundle exec jekyll serve
```

Contribution rules - including the documentation maintenance contract and the UI design workflow -
live in [`AGENTS.md`](AGENTS.md) and on the
[Contributing](https://dzmitrys-dev.github.io/sqlx-admin/contributing.html) page.

## Creator

Built and maintained by **[Dzmitry Sukhau](https://www.linkedin.com/in/dzmitrys/)** - AI-Native
Solution Architect | .NET, Azure, Python, TypeScript, Rust | Enterprise AI, Cloud Architecture,
High-Load Systems.

More projects by the same maker:

- [ferrohex.com](https://ferrohex.com)
- [softchat.ru](https://softchat.ru)

## For AI agents

Read in this order: [`AGENTS.md`](AGENTS.md) for operating rules, [`llms.txt`](llms.txt) for a
map of the repository and published docs, and [`.planning/`](.planning/) for the roadmap and
requirements. Keep the documentation set in sync with your changes.

## License

Dual-licensed under [MIT](LICENSE-MIT) OR [Apache-2.0](LICENSE-APACHE), at your option - the standard
Rust ecosystem choice.
