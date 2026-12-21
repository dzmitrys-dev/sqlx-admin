//! DB-backed introspection suites.
//!
//! Needs PostgreSQL (the compose service in the repository root):
//!
//! ```text
//! docker compose up -d
//! DATABASE_URL=postgres://postgres:postgres@localhost:5433/postgres \
//!     cargo test -p sqlx-admin-core --test introspection
//! ```
//!
//! Without `DATABASE_URL` the tests skip cleanly. The real introspection
//! suites land in 03-04; this file currently proves the harness end to end.

mod support;

use http::{HeaderMap, Method, StatusCode, header::LOCATION};
use sqlx_admin_core::{
    AdminRequest, ResponseBody,
    config::AdminConfig,
    introspect::{ColumnInfo, RelationKind, SchemaGraph, TableInfo},
    panel::AdminPanel,
};
use support::TestDb;

/// Builds a minimal owned request for `method` + `path`.
fn request(method: Method, path: &str) -> AdminRequest {
    AdminRequest {
        method,
        path: path.to_owned(),
        query_string: None,
        headers: HeaderMap::new(),
        cookies: Vec::new(),
        body_bytes: Vec::new(),
        actor: None,
    }
}

/// The harness round-trips SQL: unique schema, applied fixture, read back,
/// teardown.
#[tokio::test]
async fn fixture_schema_round_trips() -> Result<(), sqlx::Error> {
    let Some(db) = TestDb::setup().await else {
        return Ok(());
    };
    db.apply(
        "CREATE TABLE widgets (id bigint PRIMARY KEY, name text NOT NULL);
         INSERT INTO widgets (id, name) VALUES (1, 'first');",
    )
    .await?;
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM widgets")
        .fetch_one(db.pool())
        .await?;
    assert_eq!(count, 1, "the fixture row must round-trip");
    let current: String = sqlx::query_scalar("SELECT current_schema()")
        .fetch_one(db.pool())
        .await?;
    assert_eq!(
        current,
        db.schema(),
        "every query must run in the test's own schema"
    );
    db.teardown().await;
    Ok(())
}

/// Only the allowed-schema relations the role can read are browsable: no
/// internal tables and no partition children.
#[tokio::test]
async fn discovers_only_browsable_relations() -> Result<(), Box<dyn std::error::Error>> {
    let Some(db) = TestDb::setup().await else {
        return Ok(());
    };
    db.apply(
        "CREATE TABLE widgets (id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY, name text NOT NULL);
         CREATE VIEW widget_names AS SELECT name FROM widgets;
         CREATE MATERIALIZED VIEW widget_count AS SELECT count(*) AS total FROM widgets;
         CREATE TABLE _sqlx_migrations (version bigint PRIMARY KEY);
         CREATE TABLE _admin_audit_logs (id bigint PRIMARY KEY);
         CREATE TABLE events (id bigint, occurred_on date NOT NULL) PARTITION BY RANGE (occurred_on);
         CREATE TABLE events_2026 PARTITION OF events
             FOR VALUES FROM ('2026-01-01') TO ('2027-01-01');",
    )
    .await?;

    let config = AdminConfig::default().allowed_schemas(vec![db.schema().to_owned()]);
    let panel = AdminPanel::connect(config, db.pool().clone()).await?;
    let graph = panel.schema_snapshot()?;

    let kind = |name: &str| graph.table(name).map(TableInfo::kind);
    assert_eq!(kind("widgets"), Some(RelationKind::Table));
    assert_eq!(kind("widget_names"), Some(RelationKind::View));
    assert_eq!(kind("widget_count"), Some(RelationKind::MaterializedView));
    assert_eq!(kind("events"), Some(RelationKind::Table));
    for excluded in ["_sqlx_migrations", "_admin_audit_logs", "events_2026"] {
        assert!(
            graph.table(excluded).is_none(),
            "{excluded} must never be browsable"
        );
    }
    assert!(
        graph
            .tables()
            .all(|table| table.id().schema() == db.schema()),
        "introspection must stay inside the allowed schema"
    );

    db.teardown().await;
    Ok(())
}

/// Column metadata round-trips the catalog: readable type, udt name,
/// nullability, default, primary-key flag and declared length.
#[tokio::test]
async fn column_metadata_is_complete() -> Result<(), Box<dyn std::error::Error>> {
    let Some(db) = TestDb::setup().await else {
        return Ok(());
    };
    db.apply(
        "CREATE TYPE order_status AS ENUM ('pending', 'paid', 'shipped');
         CREATE TABLE orders (
             id bigint PRIMARY KEY,
             code varchar(64) NOT NULL,
             note text DEFAULT 'n/a',
             status order_status NOT NULL
         );",
    )
    .await?;
    let config = AdminConfig::default().allowed_schemas(vec![db.schema().to_owned()]);
    let panel = AdminPanel::connect(config, db.pool().clone()).await?;
    let graph = panel.schema_snapshot()?;
    let orders = graph.table("orders").expect("orders must be browsable");

    let code = orders.column("code").expect("code column");
    assert_eq!(code.data_type(), "character varying(64)");
    assert_eq!(code.max_length(), Some(64_i32));

    let note = orders.column("note").expect("note column");
    assert!(note.is_nullable());
    assert_eq!(note.column_default(), Some("'n/a'::text"));

    let status = orders.column("status").expect("status column");
    assert_eq!(status.udt_name(), "order_status");
    assert_eq!(status.data_type(), "order_status");

    let id = orders.column("id").expect("id column");
    assert!(id.is_primary_key());
    assert_eq!(orders.primary_key().len(), 1);
    assert_eq!(orders.primary_key().first().map(String::as_str), Some("id"));

    db.teardown().await;
    Ok(())
}

/// Foreign keys keep their child/parent column order, composite included, and
/// the parent carries a display column.
#[tokio::test]
async fn foreign_keys_map_to_parents() -> Result<(), Box<dyn std::error::Error>> {
    let Some(db) = TestDb::setup().await else {
        return Ok(());
    };
    db.apply(
        "CREATE TABLE organizations (
             id bigint NOT NULL,
             owner_id bigint NOT NULL,
             name text NOT NULL,
             PRIMARY KEY (id, owner_id)
         );
         CREATE TABLE customers (id bigint PRIMARY KEY, name text NOT NULL);
         CREATE TABLE orders (
             id bigint PRIMARY KEY,
             customer_id bigint NOT NULL REFERENCES customers (id),
             org_id bigint NOT NULL,
             owner_id bigint NOT NULL,
             CONSTRAINT orders_org_fk
                 FOREIGN KEY (org_id, owner_id) REFERENCES organizations (id, owner_id)
         );",
    )
    .await?;
    let config = AdminConfig::default().allowed_schemas(vec![db.schema().to_owned()]);
    let panel = AdminPanel::connect(config, db.pool().clone()).await?;
    let graph = panel.schema_snapshot()?;
    let orders = graph.table("orders").expect("orders must be browsable");

    let single = orders
        .foreign_keys()
        .iter()
        .find(|fk| fk.constraint_name() == "orders_customer_id_fkey")
        .expect("the single-column FK must be introspected");
    assert_eq!(single.columns().to_vec(), ["customer_id"]);
    assert_eq!(single.parent_columns().to_vec(), ["id"]);
    assert_eq!(single.parent().name(), "customers");
    assert_eq!(single.parent().schema(), db.schema());

    let composite = orders
        .foreign_keys()
        .iter()
        .find(|fk| fk.constraint_name() == "orders_org_fk")
        .expect("the composite FK must be introspected");
    assert_eq!(composite.columns().to_vec(), ["org_id", "owner_id"]);
    assert_eq!(composite.parent_columns().to_vec(), ["id", "owner_id"]);
    assert_eq!(composite.parent().name(), "organizations");

    let organizations = graph
        .table("organizations")
        .expect("organizations must be browsable");
    assert_eq!(
        organizations.display_column().map(ColumnInfo::name),
        Some("name")
    );

    db.teardown().await;
    Ok(())
}

/// Enum variants keep `enumsortorder` (declared order, not alphabetical) and an
/// unused enum never reaches the graph.
#[tokio::test]
async fn enum_variants_are_ordered() -> Result<(), Box<dyn std::error::Error>> {
    let Some(db) = TestDb::setup().await else {
        return Ok(());
    };
    db.apply(
        "CREATE TYPE order_status AS ENUM ('pending', 'paid', 'shipped');
         CREATE TYPE unused_status AS ENUM ('on', 'off');
         CREATE TABLE orders (id bigint PRIMARY KEY, status order_status NOT NULL);
         CREATE TABLE tickets (id bigint PRIMARY KEY, status order_status NOT NULL);",
    )
    .await?;
    let config = AdminConfig::default().allowed_schemas(vec![db.schema().to_owned()]);
    let panel = AdminPanel::connect(config, db.pool().clone()).await?;
    let graph = panel.schema_snapshot()?;

    let variants: Vec<&str> = graph
        .enum_variants("order_status")
        .expect("order_status is used by two tables")
        .iter()
        .map(String::as_str)
        .collect();
    assert_eq!(variants, ["pending", "paid", "shipped"]);
    assert!(
        graph.enum_variants("unused_status").is_none(),
        "an enum no browsable column uses stays out of the graph"
    );

    db.teardown().await;
    Ok(())
}

/// A successful refresh swaps the graph; a failed rebuild keeps the old one.
#[tokio::test]
async fn refresh_swaps_atomically() -> Result<(), Box<dyn std::error::Error>> {
    let Some(db) = TestDb::setup().await else {
        return Ok(());
    };
    let url = std::env::var("DATABASE_URL")?;
    let panel_pool = sqlx::PgPool::connect(&url).await?;
    let config = AdminConfig::default().allowed_schemas(vec![db.schema().to_owned()]);
    let panel = AdminPanel::connect(config, panel_pool.clone()).await?;
    assert!(panel.schema_snapshot()?.table("late_widgets").is_none());

    db.apply("CREATE TABLE late_widgets (id bigint PRIMARY KEY);")
        .await?;
    let response = panel
        .handle(request(Method::GET, "/schema/refresh"))
        .await?;
    assert_eq!(response.status, StatusCode::SEE_OTHER);
    assert_eq!(response.headers.get(LOCATION).unwrap(), "/?refreshed=1");
    let refreshed = panel.schema_snapshot()?;
    assert!(refreshed.table("late_widgets").is_some());

    // A closed pool makes the rebuild fail: the previous graph stays active.
    panel_pool.close().await;
    let response = panel
        .handle(request(Method::POST, "/schema/refresh"))
        .await
        .expect("the refresh error page renders");
    assert_eq!(response.status, StatusCode::INTERNAL_SERVER_ERROR);
    assert!(matches!(
        response.body,
        ResponseBody::Html(ref html) if html.contains("Schema refresh failed")
    ));
    assert_eq!(panel.schema_snapshot()?, refreshed);

    db.teardown().await;
    Ok(())
}

/// Connects a panel with an include/exclude configuration and snapshots it.
async fn graph_with(
    db: &TestDb,
    include: Vec<String>,
    exclude: Vec<String>,
) -> Result<SchemaGraph, Box<dyn std::error::Error>> {
    let config = AdminConfig::default()
        .allowed_schemas(vec![db.schema().to_owned()])
        .include_tables(include)
        .exclude_tables(exclude);
    let panel = AdminPanel::connect(config, db.pool().clone()).await?;
    Ok(panel.schema_snapshot()?)
}

/// Include and exclude lists scope the graph itself - and therefore every
/// route.
#[tokio::test]
async fn table_lists_scope_the_graph() -> Result<(), Box<dyn std::error::Error>> {
    let Some(db) = TestDb::setup().await else {
        return Ok(());
    };
    db.apply(
        "CREATE TABLE alpha (id bigint PRIMARY KEY);
         CREATE TABLE beta (id bigint PRIMARY KEY);",
    )
    .await?;

    let included = graph_with(&db, vec!["alpha".to_owned()], Vec::new()).await?;
    assert!(included.table("alpha").is_some());
    assert!(included.table("beta").is_none());

    let excluded = graph_with(&db, Vec::new(), vec!["beta".to_owned()]).await?;
    assert!(excluded.table("alpha").is_some());
    assert!(excluded.table("beta").is_none());

    let both = graph_with(
        &db,
        vec!["alpha".to_owned(), "beta".to_owned()],
        vec!["beta".to_owned()],
    )
    .await?;
    assert!(both.table("alpha").is_some());
    assert!(both.table("beta").is_none());

    db.teardown().await;
    Ok(())
}
