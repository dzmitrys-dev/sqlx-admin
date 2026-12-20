---
title: Development
description: Toolchain, commands, dual-framework verification and roadmap for contributing to sqlx-admin.
nav: development
---

# Development

## Toolchain

| Tool | Version | Notes |
| --- | --- | --- |
| Rust | 1.94+ | MSRV matches SQLx 0.9; edition 2024. |
| PostgreSQL | current stable | The only supported database in v0.1. |
| Ruby + `github-pages` gem | only for docs | Preview the Jekyll site locally. |

Every commit must pass formatting, clippy and tests:

```shell
cargo fmt --all --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-features
```

## Workspace commands

```shell
cargo build --workspace --all-features
docker compose up -d                     # ephemeral PostgreSQL for integration tests
cargo run --example axum-saas-demo        # http://localhost:3000/admin
cargo run --example actix-saas-demo       # http://localhost:3000/admin
```

Integration tests that need a database use an ephemeral PostgreSQL instance.
Never point them at a real developer or production database.

## Dual-framework verification

A milestone is not complete until the **same** end-to-end HTTP suite passes
against both the Axum and the Actix-web test server. The core dispatcher is
shared - if behavior differs between adapters, one of them has leaked logic that
belongs in core.

## Roadmap

The project follows the phases in `SPEC.md`:

| Phase | Scope |
| --- | --- |
| 0 | Namespace reservation and repository setup. |
| 1 | Core engine, dual adapters, read-only browser. |
| 2 | Full CRUD, type codecs, foreign-key pickers, composite keys. |
| 3 | Guardrails, audit logs, `#[derive(AdminResource)]`. |
| 4 | Rustdoc, integration guides, CI, `v0.1.0` release. |

`SPEC.md` is the source of truth; open an issue before starting a large change.

## Documentation

The docs site is Jekyll, deployed to GitHub Pages from `docs/` by
`.github/workflows/pages.yml`.

```shell
cd docs
bundle install
bundle exec jekyll serve          # http://localhost:4000/sqlx-admin/
```

Documentation is part of the product: update `README.md`, both `llms.txt` files
and the relevant docs page in the same pull request as your change. See
[Contributing](contributing.md) for the exact contract.

## Repository conventions

- Conventional Commits (`feat:`, `fix:`, `docs:`, ...).
- One logical change per commit; docs with the code they describe.
- No secrets, no generated build output, no `.env` files.
- UI work goes through the [ui-ux-pro-max skill](https://github.com/nextlevelbuilder/ui-ux-pro-max-skill).
