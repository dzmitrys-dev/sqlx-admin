# Promotion research - sqlx-admin after v0.1.0

State at the time of writing (2026-12-22): five crates published at 0.1.0,
docs.rs built (200), 1 GitHub star, Reddit posts in r/rust and r/PostgreSQL,
two awesome-list PRs open (awesome-axum #13, awesome-sqlx #2), awesome-rust PR
closed: the maintainer confirmed the `stars > 50 | downloads > 2000` rule.

## What the research says about gatekeepers

- **awesome-rust** (61k stars) is metric-gated. Re-submit at 50 stars or 2000
  crates.io downloads; the PR text is ready in `v0.1.0-launch.md`.
- **awesome-postgres** requires "reasonably recognized and adopted" and GA
  quality - a new project is rejected, same fix (adoption first).
- **awesome-axum / awesome-sqlx** accept PRs freely; both are open.
- Curated lists follow adoption; they cannot create it.

## Channels ranked by reach x effort x eligibility

### 1. Do now - no gatekeeper, needs the maintainer's account

| Channel | What to submit | Account |
| --- | --- | --- |
| **This Week in Rust** | crate update line (ready below) via the TWiR submission form / `#this-week-in-rust` Discord | yes |
| **Show HN** | the prepared text (needs a title with no marketing tone) | HN account |
| **Bluesky / X / Mastodon** | the short post | accounts |
| **dev.to / Hashnode** | cross-post a "how I built it" article (outline below) | account |
| **PostgreSQL news** | news item at postgresql.org/about/news (community account) | free account |
| **Postgres Weekly** | email submission of the r/PostgreSQL post | email |
| **Reddit follow-ups** | r/madeinrust and r/sideprojects (Reddit itself recommended them) - wait a day so it is not cross-post spam | same account |
| **Rust Discord / SQLx, Axum, Actix Discords** | a `#showcase`/`#crates` message | account |

### 2. Product work that drives the metrics (no account needed)

- **Live demo**: deploy one demo to Fly.io / Shuttle in read-only mode and put
  the URL at the top of the README - a clickable panel converts far better than
  text. The repo already ships read-only mode and both demos.
- **A 20-second GIF** of list -> filter -> edit -> audit diff in the README.
- **Docs**: the GitHub Pages site is live; add a short "Why sqlx-admin" page and
  link it from the README.
- **Stars**: the single biggest lever for the awesome-rust threshold.

### 3. Revisit after adoption

- awesome-rust (50 stars / 2000 downloads), awesome-postgres.
- The SQLx Ecosystem wiki page (`launchbadge/sqlx` wiki) - write access only
  for the maintainers, so it needs an issue/PR suggestion.

## Ready copy

### This Week in Rust

```
sqlx-admin 0.1.0 - a drop-in admin UI for Axum/Actix-web + SQLx (PostgreSQL):
live pg_catalog introspection, a read-only browser, CRUD forms, CSRF, masking
and a transactional audit trail. https://crates.io/crates/sqlx-admin
```

### Show HN

Title: `Show HN: sqlx-admin - Admin UI for Rust/Axum/Actix apps, no ORM or Node.js`

```
I maintain sqlx-admin, an embedded admin panel for Rust web apps that use SQLx
with PostgreSQL. Mount one router and get a schema-aware UI generated from your
live catalog: list/detail pages, typed filters, CRUD forms, FK lookup, CSRF,
read-only mode, masked columns and an audit trail with before/after diffs.

The core is framework-agnostic; Axum and Actix-web adapters only translate HTTP
types. The e2e suite runs one request table against both adapters and the core
dispatcher and requires byte-identical output.

Everything is embedded in your binary (Askama templates, Alpine CSP build,
fonts, icons), so there is no Node.js step in the product.

It is v0.1.0, so expect rough edges - feedback welcome, especially on
introspection edge cases.
```

### Bluesky / X / Mastodon

```
sqlx-admin v0.1.0 is out: a drop-in admin UI for Rust web apps on Axum or
Actix-web + SQLx (PostgreSQL). Live schema introspection, guarded CRUD, CSRF,
masking, transactional audit - all in one binary, no Node.js.
https://crates.io/crates/sqlx-admin
```

### dev.to article outline

Title: `I built an admin UI that lives inside your Rust binary`

1. The problem: every Rust service grows an internal admin panel.
2. Constraints: existing PgPool, no Node, both frameworks.
3. The design: pg_catalog -> SchemaGraph -> QueryBuilder -> Askama.
4. Security is the feature: allowlist, binds, CSRF, read-only, masking, audit.
5. What I learned building it with an agent.
6. Try it: `cargo add sqlx-admin --features axum`.

## Metrics to watch

Stars, crates.io downloads per crate, docs.rs build status, Reddit/HN traffic
in the GitHub referrers. Re-submit to awesome-rust when either threshold is hit.
