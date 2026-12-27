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
    ext::{
        BulkAction, CustomView, FieldRenderer, Html, RowAction, Widget, WidgetSlot,
        kit::{BadgeTone, Page, badge, schema_table, toolbar},
    },
    form::{FieldValue, FormField},
    query::write::WriteError,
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

/// Maps a write failure to the handler's typed error.
fn into_admin(error: WriteError) -> AdminError {
    match error {
        WriteError::Admin(error) => error,
        WriteError::Constraint(messages) => AdminError::BadRequest {
            message: messages
                .iter()
                .map(|message| format!("{}: {}", message.column, message.message))
                .collect::<Vec<_>>()
                .join("; "),
        },
    }
}

/// The submitted values that set `feeling = 'happy'` and leave every other column alone.
fn happy_values(fields: &[FormField]) -> Vec<FieldValue> {
    fields
        .iter()
        .map(|field| match field.name() {
            "feeling" => FieldValue::Value("happy".to_owned()),
            _ => FieldValue::Missing,
        })
        .collect()
}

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
            let base = Html::text(ctx.base_path());
            let counts = Html::raw(format!(
                "<p class=\"summary\">{} users, {} orders</p>",
                Html::text(users),
                Html::text(orders),
            ));
            let links = toolbar(vec![
                Html::raw(format!(r#"<a href="{base}/users">users</a>"#)),
                Html::raw(format!(r#"<a href="{base}/orders">orders</a>"#)),
            ]);
            let page = Page::new()
                .section("Counts", counts)
                .section("Links", links)
                .section("users", schema_table(ctx.graph(), "users")?)
                .render();
            ctx.page_html(page)
        }))
        // A dashboard widget: the user counter in the narrow column.
        .dashboard_widget(Widget::counter("Users", "users").slot(WidgetSlot::Side))
        // A row action: a CSRF-checked POST through the typed, audited write path.
        .row_action(
            RowAction::new("users", "promote", "Promote", |ctx| async move {
                let fields = ctx.form_fields();
                let values = happy_values(&fields);
                ctx.update(ctx.primary_key(), &fields, &values)
                    .await
                    .map_err(into_admin)?;
                Ok(ctx.redirect_to_row())
            })
            .post()
            .danger()
            .confirm("Mark this user as happy?"),
        )
        // A bulk action over every selected row.
        .bulk_action(
            BulkAction::new("users", "promote", "Promote selected", |ctx| async move {
                let fields = ctx.form_fields();
                let values = happy_values(&fields);
                // Each typed update commits on its own: a bulk handler chooses
                // its atomicity. Use ctx.write when the batch must be all-or-nothing.
                for key in ctx.keys() {
                    ctx.update(key, &fields, &values)
                        .await
                        .map_err(into_admin)?;
                }
                Ok(ctx.redirect_to_list())
            })
            .danger()
            .confirm("Mark every selected user as happy?"),
        )
        // A field renderer: the mood column as a badge.
        .field_renderer(FieldRenderer::new("users", "feeling", |cell, _table| {
            let tone = if cell.to_string() == "sad" {
                BadgeTone::Danger
            } else {
                BadgeTone::Neutral
            };
            badge(cell, tone)
        }));
    let panel = AdminPanel::connect(config, pool).await?;
    let app = panel.into_axum_router("/admin");
    let address = SocketAddr::from(([127, 0, 0, 1], 3000));
    let listener = tokio::net::TcpListener::bind(address).await?;
    println!("sqlx-admin demo listening on http://{address}/admin");
    axum::serve(listener, app).await?;
    Ok(())
}
