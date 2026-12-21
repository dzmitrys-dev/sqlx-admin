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

The crates are not published yet; depend on the workspace by path until the
first release.

## 2. Build the panel

The panel is framework-agnostic: build it once and mount it wherever you like.

```rust
use sqlx_admin_core::{AdminConfig, AdminPanel};

pub async fn create_admin(
    pool: sqlx::PgPool,
) -> Result<AdminPanel, sqlx_admin_core::AdminError> {
    AdminPanel::connect(
        AdminConfig::new()
            .base_path("/admin")
            .allowed_schemas(vec!["public".to_owned()])
            .mask_columns(vec![("users".to_owned(), "password_hash".to_owned())])
            .read_only(false),
        pool,
    )
    .await
}
```

`AdminPanel::connect` runs schema introspection and returns an error if the
database cannot be read. See [Configuration](configuration.md) for every
option.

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

You can list, search, sort and page tables, open a record, create one at
`/{table}/new`, edit it at `/{table}/{pk}/edit`, and delete it with the
confirmed delete action (`POST /{table}/{pk}/delete`). Every mutation carries
the CSRF token; `read_only(true)` turns all of them into `403`.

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
