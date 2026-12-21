---
title: Development
description: Toolchain, quality gates, dual-framework verification and roadmap for sqlx-admin.
nav: development
---

# Development

## Toolchain

| Tool | Version | Notes |
| --- | --- | --- |
| Rust | 1.94+ | MSRV matches SQLx 0.9; edition 2024. `rust-toolchain.toml` follows stable. |
| PostgreSQL | current stable | The only supported database in v0.1. |
| Node.js | 20+ | Development tooling only (linting) - the product never needs it. |
| Ruby + `github-pages` gem | only for docs | Preview the Jekyll site locally. |
| Python 3 | for `yamllint` / `sqlfluff` | CI installs them; locally optional. |

## Quality gates

Every surface of the repository is linted. Run everything locally with:

```shell
npm install                   # once
scripts/lint.sh               # all available linters; missing tools are skipped
```

The authoritative matrix runs in CI (`.github/workflows/quality.yml`):

| Surface | Tool | Config |
| --- | --- | --- |
| Rust formatting | `cargo fmt` | `rustfmt.toml` |
| Rust lints | `clippy` + rustc lints | `clippy.toml`, `[workspace.lints]` in `Cargo.toml` |
| Rust dependencies | `cargo-deny` | `deny.toml` |
| Rust advisories | `cargo-audit` | - |
| Rust MSRV | `cargo check` on 1.94 | `rust-toolchain.toml`, CI `msrv` job |
| Markdown | `markdownlint-cli2` | `.markdownlint-cli2.jsonc` |
| YAML | `yamllint` | `.yamllint.yml` |
| TOML | `taplo` | `.taplo.toml` |
| CSS | `stylelint` | `stylelint.config.mjs` |
| JavaScript | `eslint` | `eslint.config.mjs` |
| HTML | `htmlhint` | `.htmlhintrc` |
| Shell | `shellcheck` | `.shellcheckrc` |
| SQL | `sqlfluff` | `.sqlfluff` |
| Links | `lychee` | `lychee.toml` |
| Secrets | `gitleaks` | `.gitleaks.toml` |
| Spelling | `typos` | `_typos.toml` |
| Commit messages | `commitlint` | `commitlint.config.mjs` |
| Editor defaults | EditorConfig | `.editorconfig` |

Rules:

- Fix the cause; suppressing a lint requires a comment with the reason.
- Every new crate adds `[lints] workspace = true` to its `Cargo.toml`.
- New file types must be wired into the configs and `scripts/lint.sh` in the same change.

Install the git hooks (lefthook) to run the same checks before commits:

```shell
npm run hooks
```

## Workspace commands

```shell
cargo build --workspace --all-features
cargo fmt --all --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-features
cargo test -p sqlx-admin-e2e            # shared parity suite: one table, both frameworks
# Framework separation (CORE-03): core's normal and dev edges must stay free of
# both frameworks. The same guarded check runs in CI.
out=$(cargo tree -p sqlx-admin-core -e normal,dev) && ! grep -Eq ' (axum|actix-web) v[0-9]' <<<"$out"
cargo deny check
cargo audit
docker compose up -d                     # ephemeral PostgreSQL for integration tests
DATABASE_URL=postgres://postgres:postgres@localhost:5433/postgres cargo test --all-features
cargo run -p axum-saas-demo               # http://127.0.0.1:3000/admin
cargo run -p actix-saas-demo              # http://127.0.0.1:3001/admin
```

Integration tests that need a database use an ephemeral PostgreSQL instance. Never point them at a
real developer or production database.

The database-backed suites (introspection, list/detail pages, DB-backed adapter parity) skip
cleanly without `DATABASE_URL`; with the compose service running:

```shell
DATABASE_URL=postgres://postgres:postgres@localhost:5433/postgres cargo test -p sqlx-admin-core
DATABASE_URL=postgres://postgres:postgres@localhost:5433/postgres cargo test -p sqlx-admin-e2e
```

Askama templates and the embedded frontend assets live inside
`crates/sqlx-admin-core` (`templates/`, `assets/`) so `cargo package` ships them with the crate - a
documented deviation from the top-level `assets/` sketch in `SPEC.md`.

## Dual-framework verification

A milestone is not complete until the **same** end-to-end HTTP suite passes against both the Axum
and the Actix-web test server. The suite lives in `crates/sqlx-admin-e2e`: one request table runs
unchanged through both adapters, and `tests/parity.rs` also asserts that Axum and Actix-web agree
with `AdminPanel::handle` directly. The core dispatcher is shared - if behavior differs between
adapters, one of them has leaked logic that belongs in core.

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

Documentation is part of the product: update `README.md`, both `llms.txt` files and the relevant
docs page in the same pull request as your change. See [Contributing](contributing.md) for the
exact contract.

## Repository conventions

- Conventional Commits (`feat:`, `fix:`, `docs:`, ...).
- One logical change per commit; docs with the code they describe.
- No secrets, no generated build output, no `.env` files.
- UI work goes through the
  [ui-ux-pro-max skill](https://github.com/nextlevelbuilder/ui-ux-pro-max-skill).

## Known dev-tooling advisories

`npm audit` reports moderate/low advisories in transitive development dependencies of
`markdownlint-cli2` (katex) and `htmlhint` (glob/minimatch). They are development-only, never
shipped and have no runtime exposure; `npm audit --omit=dev` is clean. The suggested fixes downgrade
the tools to older majors, so we track upstream releases instead and re-check at every dependency
bump.
