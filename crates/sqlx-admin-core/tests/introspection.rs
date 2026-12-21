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
