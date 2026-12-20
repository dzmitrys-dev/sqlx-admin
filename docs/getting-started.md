---
title: Getting started
description: Mount sqlx-admin in an Axum 0.8 or Actix-web 4 application.
nav: getting-started
---

# Getting started

This page shows the v0.1 API as designed in `SPEC.md`. The crates are not on
crates.io yet - the panel ships with the first release. Until then, work from a
checkout once the workspace exists.

## Prerequisites

- Rust 1.94 or newer (`rustup toolchain install stable`).
- PostgreSQL reachable through `DATABASE_URL`, for example
  `postgres://user:password@localhost:5432/mydb`.
- A database role that can read `pg_catalog` and the tables you want to manage.

## 1. Add the dependency

```shell
cargo add sqlx-admin --features axum    # or: --features actix
```

## 2. Build the panel

The panel is framework-agnostic: build it once and mount it wherever you like.

```rust
use sqlx::PgPool;
use sqlx_admin::{AdminPanel, TableConfig};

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
```

`build()` runs schema introspection and returns an error if the database cannot
be read. See [Configuration](configuration.md) for every builder option.

## 3a. Mount in Axum 0.8

```rust
let admin = create_admin(pool.clone()).await?;
let app = axum::Router::new().merge(admin.into_axum_router("/admin"));
```

## 3b. Mount in Actix-web 4

```rust
let admin = create_admin(pool.clone()).await?;
let server = actix_web::HttpServer::new(move || {
    actix_web::App::new().service(admin.into_actix_scope("/admin"))
});
```

## 4. Open the panel

Start your application and visit <http://localhost:3000/admin>.

The mount prefix is whatever you pass to the mount call: `/admin`,
`/internal/db` or anything else. The adapter normalizes it, writes it into the
panel, and renders links and redirects from that single value, so they stay
consistent under any prefix.

## 5. Protect it

`sqlx-admin` does not ship authentication. Wrap the admin routes in your own
auth middleware (for example `axum-login` or `tower-sessions` for Axum,
`actix-identity` or `actix-session` for Actix-web), then inject an `AdminActor`
into request extensions so mutations can be attributed:

```rust
// Axum: ordinary Tower middleware
req.extensions_mut().insert(AdminActor::new("admin@acme.com"));

// Actix-web: request extensions
req.extensions_mut().insert(AdminActor::new("admin@acme.com"));
```

Read [Security](security.md) before exposing the panel outside your network.
The safest first deployment is `read_only(true)` behind your existing auth.

## Next

- [Configuration](configuration.md)
- [Security](security.md)
- [Frontend & UI](frontend.md)
