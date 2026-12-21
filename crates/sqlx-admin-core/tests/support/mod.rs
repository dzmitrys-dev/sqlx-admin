//! Shared database harness for the `sqlx-admin-core` integration suites.
//!
//! Tests that need PostgreSQL call [`TestDb::setup`]. The harness connects to
//! `DATABASE_URL` only - never to a developer's real database - creates a
//! uniquely named schema for the test, and drops it with `CASCADE` on
//! [`TestDb::teardown`].
//!
//! Run the DB-backed suites against the ephemeral compose database:
//!
//! ```text
//! docker compose up -d
//! DATABASE_URL=postgres://postgres:postgres@localhost:5433/postgres \
//!     cargo test -p sqlx-admin-core
//! ```
//!
//! Without `DATABASE_URL` every test skips cleanly and the no-database run
//! stays green.

use std::{
    sync::atomic::{AtomicU64, Ordering},
    time::Duration,
};

use sqlx::{PgPool, postgres::PgPoolOptions};

/// Keeps schema names unique inside one test process.
static SCHEMA_COUNTER: AtomicU64 = AtomicU64::new(0);

/// One test database: a pool with the test's own schema on the search path.
pub(crate) struct TestDb {
    pool: PgPool,
    schema: String,
}

impl TestDb {
    /// Connects to `DATABASE_URL` and creates a fresh schema for this test.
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
            "test_{}_{}",
            std::process::id(),
            SCHEMA_COUNTER.fetch_add(1, Ordering::Relaxed)
        );
        let search_path = schema.clone();
        let pool = match PgPoolOptions::new()
            .max_connections(2)
            .acquire_timeout(Duration::from_secs(5))
            // Every pooled connection starts with the test schema first on
            // the search path, so unqualified fixture SQL stays isolated.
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
        // The search path may name a schema that does not exist yet: create it.
        let create = format!("CREATE SCHEMA \"{schema}\"");
        if let Err(error) = sqlx::raw_sql(sqlx::AssertSqlSafe(create.as_str()))
            .execute(&pool)
            .await
        {
            skip(&format!("cannot create the test schema: {error}"));
            pool.close().await;
            return None;
        }
        Some(Self { pool, schema })
    }

    /// The pool every query of this test runs on.
    #[must_use]
    pub(crate) fn pool(&self) -> &PgPool {
        &self.pool
    }

    /// The unique schema this test owns.
    #[must_use]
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
    ///
    /// Explicit rather than `Drop`: dropping a schema is async and `Drop`
    /// cannot await.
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
    eprintln!("skipping the DB-backed test: {reason}");
}
