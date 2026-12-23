# AGENTS.md

Operating instructions for AI coding agents (Claude Code, Codex, Cursor, Gemini CLI, OpenCode,
Windsurf, Copilot, ...) working in this repository. Humans are welcome to follow it too.

This project follows the open [AGENTS.md](https://agents.md) format: plain Markdown, no required
fields, nearest file wins.

## What this project is

`sqlx-admin` is a drop-in, zero-config Admin UI for Rust web applications built on SQLx
(PostgreSQL), with first-class adapters for both Axum and Actix-web. It is a Cargo workspace of
five crates plus two demo examples. It is an independent community project, not affiliated with
LaunchBadge or the SQLx team.

- **Human docs:** `README.md` and `docs/` (published to GitHub Pages).
- **Machine index:** `llms.txt` (repository) and `docs/llms.txt` (published site).
- **Planning state:** `.planning/` (GSD artifacts: PROJECT, REQUIREMENTS, ROADMAP, STATE, research).
  Run `/gsd-progress` to see the next GSD step; the roadmap and requirements there are the source
  of truth for product scope.

## Repository layout

Current state - documentation-first bootstrap:

```text
sqlx-admin/
├── AGENTS.md                  # this file
├── README.md                  # human + agent friendly project entry point
├── llms.txt                   # machine-readable index of the repository
├── Cargo.toml                 # virtual workspace root: metadata + lint policy
├── .gitignore
├── docs/                      # GitHub Pages site (Jekyll, published from docs/)
│   ├── _config.yml
│   ├── _data/navigation.yml
│   ├── _layouts/default.html
│   ├── assets/css/style.css
│   ├── llms.txt
│   └── *.md                   # one page per topic
├── .github/workflows/         # pages.yml (docs deploy), quality.yml (all linters)
└── .planning/                 # GSD planning artifacts
```

Target workspace:

```text
crates/sqlx-admin/             # umbrella facade, feature-gated re-exports
crates/sqlx-admin-core/        # framework-agnostic engine
crates/sqlx-admin-axum/        # thin Axum 0.8 adapter
crates/sqlx-admin-actix/       # thin Actix-web 4 adapter
crates/sqlx-admin-macros/      # #[derive(AdminResource)]
assets/                        # vendored alpine.min.js + CSS
examples/axum-saas-demo/
examples/actix-saas-demo/
```

## Commands

### Everything

```shell
scripts/lint.sh               # every linter available locally; skips missing tools
```

The authoritative matrix runs in CI (`.github/workflows/quality.yml`).

### Documentation (available now)

```shell
# Preview the GitHub Pages site locally
cd docs && bundle install && bundle exec jekyll serve

# Node-based linters (after npm install)
npm run lint
npm run hooks                  # install git hooks (lefthook)

# Python-based YAML linter
yamllint .
```

Keep `llms.txt`, `docs/llms.txt` and the docs pages in sync (see the documentation contract).

### Rust workspace (available once Phase 1 scaffolds it)

```shell
cargo build --workspace --all-features
cargo fmt --all --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-features
cargo deny check
cargo audit
docker compose up -d   # ephemeral PostgreSQL for integration tests
DATABASE_URL=postgres://postgres:postgres@localhost:5433/postgres cargo test --all-features
cargo run --example axum-saas-demo
cargo run --example actix-saas-demo
```

If a command in this file no longer exists, fix this file in the same change.

## Engineering rules (non-negotiable)

1. **Zero-panic library code.** No `.unwrap()` or `.expect()` outside tests and examples.
   Propagate errors through `AdminError` (`thiserror`) in core; convert to `IntoResponse` (Axum) or
   `ResponseError` (Actix) only in the adapter crates.
2. **Framework separation.** `sqlx-admin-core` must never depend on `axum` or `actix-web`.
   Adapters stay thin (routing, extraction, response conversion; < 500 LOC each) and share the same
   core dispatcher.
3. **SQL injection prevention.** Every table, column, sort field and filter identifier coming from
   HTTP must be validated against the in-memory `SchemaGraph` allowlist, quoted as an identifier,
   and every value bound with `sqlx::QueryBuilder::push_bind()`. Never interpolate user input into
   SQL.
4. **Templates and assets in core.** HTML via Askama; CSS, Alpine.js and icons embedded with
   `rust-embed`. No Node.js build step for the product.
5. **Toolchain.** Rust 1.94+ (SQLx 0.9 MSRV), edition 2024. `cargo fmt`, `cargo clippy -D warnings`
   and `cargo test` must pass before a change is done.
6. **Dual-framework verification.** Run the identical end-to-end HTTP suite against both the Axum
   and Actix-web test servers before claiming a milestone complete.

## Quality gates and linting

Every surface of the repository is linted. The policy lives in config files at the root; never
loosen a rule to make a change pass.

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

- Every new crate must add `[lints] workspace = true` to its `Cargo.toml`.
- Fix the cause; do not add `#[allow(...)]` unless genuinely unavoidable - and then with a comment
  explaining why. Config-level exceptions live in the config file with a rationale.
- New toolchains, file types or generated directories must be added to the matching config and to
  `scripts/lint.sh` in the same change.
- Node.js is development tooling only (`package.json`). The product build must never depend on it.

## Documentation maintenance contract

Documentation is part of the product. A change is not done until its docs are updated **in the
same pull request**:

- **`README.md`** - keep it readable for humans and agents: stable headings, accurate quickstarts,
  no dead links. Never remove the creator credit or the project links.
- **`llms.txt` and `docs/llms.txt`** - follow the [llms.txt spec](https://llmstxt.org) (H1, one-line
  blockquote summary, optional `Base URL:`, H2 sections of `[name](url): notes`). Update both
  whenever pages, crates, features or entry points change.
- **`docs/*.md`** - one page per topic, with `title`, `description` and `nav` front matter. Add new
  pages to `docs/_data/navigation.yml`.
- If you add a crate, feature flag, config option, route, security control or dependency, update
  the README, both llms.txt files and the relevant docs page in the same commit.

## UI work

**Every piece of interface work goes through both design references - no exceptions.** This
covers any component or page, in the product UI, the docs site or the demos, and it applies to
*editing* as much as to new work: changing a template, a style, a token, a label, an
interaction, an icon or an accessibility detail is UI work.

1. **ui-ux-pro-max** - the design intelligence skill:

   <https://github.com/nextlevelbuilder/ui-ux-pro-max-skill>

   Install it in the project with one of:

   ```shell
   npx ui-ux-pro-max-cli init --ai claude
   # or, inside Claude Code:
   # /plugin marketplace add nextlevelbuilder/ui-ux-pro-max-skill
   # /plugin install ui-ux-pro-max@ui-ux-pro-max-skill
   ```

   Use it to choose style, palette, typography and to run its pre-delivery checklist (contrast
   4.5:1, visible focus states, 44x44 touch targets, `prefers-reduced-motion`, responsive checks
   at 375/768/1024/1440 px).

2. **Open UI** - the interaction reference collection:

   <https://github.com/21ar/open-ui>

   Read `AI.md`, look the relevant interaction up in `guides/index.json`, and study at least two
   matching examples (their recording and `DESIGN.md`). Identify the trigger, what stays
   anchored and how the transition settles, then adapt the pattern to this project's components
   and tokens.

Finish the job: an interface change is done only when the result is polished to perfection -
every state (hover, focus, active, disabled, loading, empty, error), light and dark themes,
touch and keyboard and reduced motion, at every breakpoint. If something cannot be verified
here (a real device, a screen reader, haptics), say so explicitly instead of claiming it.

Record durable design decisions in `docs/frontend.md` and interaction rules in
`docs/interactions.md`. Do not hand-roll a new visual language for the product UI or the docs
site.

## Code style

- Respect the crate boundaries: core owns the engine, adapters stay thin.
- Document public items (`#![warn(missing_docs)]`); rustdoc examples must compile.
- Errors are typed (`thiserror`), never strings, in public APIs.
- Templates live in core; adapters never contain HTML string literals.
- Prefer small, focused modules and deep interfaces over framework-specific duplication.

## Testing

- Unit tests live next to the module; integration tests in `tests/`.
- Every bug fix gets a regression test.
- Tests that need PostgreSQL use an ephemeral database (docker compose or `sqlx::test`). Never point
  tests at a real developer database.
- Tests must not depend on network access beyond PostgreSQL.

## Security

- Never commit secrets, `.env` files, keys, database dumps or customer data.
- Treat table and column names from HTTP as hostile until allowlisted.
- Audit changes to query building, CSRF, masking and audit logging carefully, and update
  `docs/security.md` with them.
- Report vulnerabilities privately as described in the docs, not in public issues.

## Git and pull requests

- Conventional Commits: `feat:`, `fix:`, `docs:`, `chore:`, `refactor:`, `test:`, `build:`, `ci:`.
- Keep commits atomic. Docs updates belong with the code they describe (a directly following
  `docs:` commit in the same PR is fine).
- PR description: behavior change, linked issue, and a docs checklist (README / llms.txt / docs -
  or "not needed because ...").
- Never force-push shared branches; never rewrite history on `main`.

## Do not

- Do not add Node.js, npm, webpack or Vite to the product build.
- Do not add `axum` or `actix-web` dependencies to `sqlx-admin-core`.
- Do not bypass failing tests or clippy warnings without maintainer approval.
- Do not commit build output (`target/`, `docs/_site/`) or generated agent state.
