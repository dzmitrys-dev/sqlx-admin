//! DB fixture harness for the e2e suites.
//!
//! Duplicated from `sqlx-admin-core/tests/support` on purpose: the adapters are
//! dev-dependencies of test targets only, so nothing shared can live in the e2e
//! lib (the Phase 2 duplication precedent).
//!
//! Run the DB-backed suites against the ephemeral compose database:
//!
//! ```text
//! docker compose up -d
//! DATABASE_URL=postgres://postgres:postgres@localhost:5433/postgres \
//!     cargo test -p sqlx-admin-e2e
//! ```
//!
//! Without `DATABASE_URL` every DB-backed test skips cleanly.

use std::{
    sync::atomic::{AtomicU64, Ordering},
    time::Duration,
};

use sqlx::{PgPool, postgres::PgPoolOptions};

/// The fixture every DB-backed e2e case runs against: an enum, an FK, a
/// composite primary key and a hostile-named table.
const FIXTURE: &str = "
CREATE TYPE mood AS ENUM ('sad', 'ok', 'happy');
CREATE TABLE teams (id bigint PRIMARY KEY, name text NOT NULL);
CREATE TABLE users (
    id bigint PRIMARY KEY,
    team_id bigint REFERENCES teams (id),
    name text NOT NULL,
    feeling mood NOT NULL
);
CREATE TABLE orders (
    org_id bigint NOT NULL,
    order_no bigint NOT NULL,
    label text NOT NULL,
    PRIMARY KEY (org_id, order_no)
);
CREATE TABLE \"weird table\" (\"select\" text, \"col\"\"quote\" text);
INSERT INTO teams (id, name) VALUES (1, 'alpha'), (2, 'beta');
INSERT INTO users (id, team_id, name, feeling) VALUES
    (1, 1, 'ada', 'happy'), (2, NULL, 'bob', 'ok'), (3, 2, 'cy', 'sad');
INSERT INTO orders (org_id, order_no, label) VALUES
    (1, 1, 'first'), (1, 2, 'second'), (2, 1, 'third');
";

/// Keeps schema names unique inside one test process.
static SCHEMA_COUNTER: AtomicU64 = AtomicU64::new(0);

/// One e2e database: a pool with the fixture in the test's own schema.
pub(crate) struct TestDb {
    pool: PgPool,
    schema: String,
}

impl TestDb {
    /// Connects to `DATABASE_URL`, creates a fresh schema and applies the
    /// fixture.
    ///
    /// Returns `None` - after a note on stderr - when `DATABASE_URL` is unset
    /// or the database cannot be reached, so a run without a database skips
    /// instead of failing.
    pub(crate) async fn setup() -> Option<Self> {
        let Ok(url) = std::env::var("DATABASE_URL") else {
            skip("DATABASE_URL is not set");
            return None;
        };
        let schema = format!(
            "e2e_{}_{}",
            std::process::id(),
            SCHEMA_COUNTER.fetch_add(1, Ordering::Relaxed)
        );
        let search_path = schema.clone();
        let pool = match PgPoolOptions::new()
            .max_connections(2)
            .acquire_timeout(Duration::from_secs(5))
            .after_connect(move |connection, _metadata| {
                let search_path = search_path.clone();
                let statement = format!("SET search_path TO \"{search_path}\"");
                Box::pin(async move {
                    sqlx::raw_sql(sqlx::AssertSqlSafe(statement.as_str()))
                        .execute(connection)
                        .await?;
                    Ok(())
                })
            })
            .connect(&url)
            .await
        {
            Ok(pool) => pool,
            Err(error) => {
                skip(&format!("cannot connect to DATABASE_URL: {error}"));
                return None;
            },
        };
        let create = format!("CREATE SCHEMA \"{schema}\"");
        if let Err(error) = sqlx::raw_sql(sqlx::AssertSqlSafe(create.as_str()))
            .execute(&pool)
            .await
        {
            skip(&format!("cannot create the test schema: {error}"));
            pool.close().await;
            return None;
        }
        let db = Self { pool, schema };
        if let Err(error) = db.apply(FIXTURE).await {
            skip(&format!("cannot apply the fixture: {error}"));
            db.teardown().await;
            return None;
        }
        Some(db)
    }

    /// The pool every query of this test runs on.
    pub(crate) fn pool(&self) -> &PgPool {
        &self.pool
    }

    /// The unique schema this test owns.
    pub(crate) fn schema(&self) -> &str {
        &self.schema
    }

    /// Runs `sql` (one or more statements) against this test's schema.
    pub(crate) async fn apply(&self, sql: &str) -> Result<(), sqlx::Error> {
        sqlx::raw_sql(sqlx::AssertSqlSafe(sql))
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// Drops the schema with everything in it, then closes the pool.
    pub(crate) async fn teardown(self) {
        let drop = format!("DROP SCHEMA \"{}\" CASCADE", self.schema);
        if let Err(error) = sqlx::raw_sql(sqlx::AssertSqlSafe(drop.as_str()))
            .execute(&self.pool)
            .await
        {
            skip(&format!("cannot drop the test schema: {error}"));
        }
        self.pool.close().await;
    }
}

/// Reports why a DB-backed test skipped; a skip must never fail the run.
#[allow(clippy::print_stderr)] // A skip note belongs on stderr; libtest has no skip API.
fn skip(reason: &str) {
    eprintln!("skipping the DB-backed e2e test: {reason}");
}
