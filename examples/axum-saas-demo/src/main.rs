//! Axum demo: mount the panel at `/admin` over a seeded `SaaS` schema.
//!
//! ```text
//! docker compose up -d
//! DATABASE_URL=postgres://postgres:postgres@localhost:5433/postgres cargo run -p axum-saas-demo
//! ```
//!
//! Then open <http://127.0.0.1:3000/admin>.

// The combined axum+sqlx graph carries several crate majors; they are in the
// dependencies, not this crate, and are documented skips in deny.toml.
#![allow(clippy::multiple_crate_versions)]
// A demo prints its listening address on purpose.
#![allow(clippy::print_stdout)]

use std::net::SocketAddr;

use sqlx::PgPool;
use sqlx_admin::{
    AdminConfig, AdminError, AdminPanel, AdminPanelAxumExt,
    ext::{CustomView, RowAction},
};

/// The enum type must exist before the tables that use it are parsed.
const ENSURE_ENUM: &str = "
DO $$
BEGIN
    IF to_regtype('mood') IS NULL THEN
        CREATE TYPE mood AS ENUM ('sad', 'ok', 'happy');
    END IF;
END
$$;
";

/// Idempotent seed: organizations, users (FK + enum) and orders (composite PK).
const SEED: &str = "
CREATE TABLE IF NOT EXISTS organizations (
    id bigint PRIMARY KEY,
    name text NOT NULL
);
CREATE TABLE IF NOT EXISTS users (
    id bigint PRIMARY KEY,
    organization_id bigint REFERENCES organizations (id),
    name text NOT NULL,
    email text NOT NULL UNIQUE,
    feeling mood NOT NULL DEFAULT 'ok'
);
CREATE TABLE IF NOT EXISTS orders (
    organization_id bigint NOT NULL,
    order_no bigint NOT NULL,
    total numeric(10, 2) NOT NULL,
    PRIMARY KEY (organization_id, order_no)
);
INSERT INTO organizations (id, name) VALUES (1, 'Acme'), (2, 'Globex')
    ON CONFLICT DO NOTHING;
INSERT INTO users (id, organization_id, name, email, feeling) VALUES
    (1, 1, 'Ada', 'ada@acme.test', 'happy'),
    (2, 1, 'Bob', 'bob@acme.test', 'ok'),
    (3, 2, 'Cy', 'cy@globex.test', 'sad')
    ON CONFLICT DO NOTHING;
INSERT INTO orders (organization_id, order_no, total) VALUES
    (1, 1, 10.00), (1, 2, 20.50), (2, 1, 7.25)
    ON CONFLICT DO NOTHING;
";

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let database_url = std::env::var("DATABASE_URL")?;
    let pool = PgPool::connect(&database_url).await?;
    sqlx::raw_sql(sqlx::AssertSqlSafe(ENSURE_ENUM))
        .execute(&pool)
        .await?;
    sqlx::raw_sql(sqlx::AssertSqlSafe(SEED))
        .execute(&pool)
        .await?;
    let config = AdminConfig::new()
        .base_path("/admin")
        // A custom page in the sidebar: it queries the pool and renders HTML.
        .custom_view(CustomView::new("insights", "Insights", |ctx| async move {
            let Some(pool) = ctx.pool() else {
                return ctx.page("<p class=\"muted\">No database connection.</p>");
            };
            let users: i64 = sqlx::query_scalar("SELECT count(*) FROM users")
                .fetch_one(pool)
                .await?;
            let orders: i64 = sqlx::query_scalar("SELECT count(*) FROM orders")
                .fetch_one(pool)
                .await?;
            let base = ctx.base_path();
            let body = format!(
                "<p class=\"summary\">{users} users, {orders} orders</p>\
                 <ul class=\"table-index\">\
                   <li><a href=\"{base}/users\">users</a> <span class=\"muted\">{users} rows</span></li>\
                   <li><a href=\"{base}/orders\">orders</a> <span class=\"muted\">{orders} rows</span></li>\
                 </ul>"
            );
            ctx.page(&body)
        }))
        // A row action: a CSRF-checked POST that mutates and redirects back.
        .row_action(
            RowAction::new("users", "promote", "Promote", |ctx| async move {
                let Some(pool) = ctx.pool() else {
                    return Err(AdminError::Internal {
                        message: "the demo panel has no pool".to_owned(),
                    });
                };
                let Some(part) = ctx.primary_key().parts().first() else {
                    return Err(AdminError::BadRequest {
                        message: "missing primary key".to_owned(),
                    });
                };
                let id: i64 = part.parse().map_err(|_| AdminError::BadRequest {
                    message: "the user id is not a number".to_owned(),
                })?;
                sqlx::query("UPDATE users SET feeling = 'happy' WHERE id = $1")
                    .bind(id)
                    .execute(pool)
                    .await?;
                Ok(ctx.redirect_to_row())
            })
            .post()
            .confirm("Mark this user as happy?"),
        );
    let panel = AdminPanel::connect(config, pool).await?;
    let app = panel.into_axum_router("/admin");
    let address = SocketAddr::from(([127, 0, 0, 1], 3000));
    let listener = tokio::net::TcpListener::bind(address).await?;
    println!("sqlx-admin demo listening on http://{address}/admin");
    axum::serve(listener, app).await?;
    Ok(())
}
