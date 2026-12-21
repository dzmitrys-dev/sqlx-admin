# sqlx-admin

**Drop-in, zero-config Admin UI for Rust (Axum & Actix-web + SQLx).**
**Single binary, zero Node.js, safe by default.**

[![status: pre-release](https://img.shields.io/badge/status-pre--release-f59e0b?style=flat-square)](#project-status)
[![rust: 1.94+](https://img.shields.io/badge/rust-1.94%2B-dea584?style=flat-square)](https://www.rust-lang.org)
[![database: PostgreSQL](https://img.shields.io/badge/database-PostgreSQL-4169e1?style=flat-square)](https://www.postgresql.org)
[![Axum 0.8](https://img.shields.io/badge/axum-0.8-0f172a?style=flat-square)](https://github.com/tokio-rs/axum)
[![Actix-web 4](https://img.shields.io/badge/actix--web-4-0f172a?style=flat-square)](https://actix.rs)
[![license: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-22c55e?style=flat-square)](#license)

[Documentation](https://dzmitrys-dev.github.io/sqlx-admin/) ·
[llms.txt](llms.txt) ·
[AGENTS.md](AGENTS.md) ·
[SPEC.md](SPEC.md)

> **Independent community crate built for SQLx - not officially affiliated with LaunchBadge /
> the core SQLx team.**

`sqlx-admin` gives your Rust web app the Django Admin experience without an ORM rewrite. Mount one
router and get a secure, server-rendered dashboard to browse, filter, edit and audit your PostgreSQL
records - in one binary, with no Node.js toolchain and no separate service to deploy.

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

The mount prefix is up to you (`/admin`, `/internal/db`, ...) - the panel adapts. The snippets show
the v0.1 API designed in [SPEC.md](SPEC.md); the crates are not published yet (see
[Project status](#project-status)).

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
| `sqlx-admin` | Umbrella facade re-exporting core, the adapters and the derive behind features | Implemented (unpublished) |
| `sqlx-admin-core` | Framework-agnostic engine: introspection, queries, Askama UI, assets, security, audit | Implemented (unpublished) |
| `sqlx-admin-axum` | Thin Axum 0.8 adapter | Implemented (unpublished) |
| `sqlx-admin-actix` | Thin Actix-web 4 adapter | Implemented (unpublished) |
| `sqlx-admin-macros` | Optional `#[derive(AdminResource)]` proc macro | Implemented (unpublished) |
| `sqlx-admin-e2e` | Unpublished shared parity suite: one request table runs unchanged against both adapters and must match the core dispatcher | Internal (unpublished) |

## Documentation

- **Docs site:** <https://dzmitrys-dev.github.io/sqlx-admin/> (source in [`docs/`](docs/))
- **Machine-readable index:** [`llms.txt`](llms.txt) and [`docs/llms.txt`](docs/llms.txt)
- **Agent operating rules:** [`AGENTS.md`](AGENTS.md)
- **Master blueprint:** [`SPEC.md`](SPEC.md)
- **API reference:** docs.rs - coming with the first release

## Project status

Pre-release. The repository is developed spec-first: `SPEC.md` is the contract, and the Cargo
workspace follows the phased plan below.

| Phase | Scope | Status |
| --- | --- | --- |
| 0 | Namespace reservation and repository setup | In progress |
| 1 | Core engine, dual adapters, read-only browser | Planned |
| 2 | Full CRUD, type codecs, foreign-key pickers | Planned |
| 3 | Guardrails, audit logs, macro overrides | Planned |
| 4 | Polish, documentation, `v0.1.0` release | Planned |

No crate has been published to crates.io yet. Star or watch the repository to follow the release.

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

Read in this order: [`AGENTS.md`](AGENTS.md) for operating rules, [`SPEC.md`](SPEC.md) for the
architecture contract, [`llms.txt`](llms.txt) for a map of the repository and published docs. Keep
the documentation set in sync with your changes.

## License

Dual-licensed under [MIT](LICENSE-MIT) OR [Apache-2.0](LICENSE-APACHE), at your option - the standard
Rust ecosystem choice.
