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

use sqlx_admin_core::{
    config::AdminConfig,
    introspect::{RelationKind, TableInfo},
    panel::AdminPanel,
};
use support::TestDb;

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
