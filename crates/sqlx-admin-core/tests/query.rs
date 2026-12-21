//! Query builder and decoder suites.
//!
//! The DB-backed tests need PostgreSQL (the compose service in the repository
//! root):
//!
//! ```text
//! docker compose up -d
//! DATABASE_URL=postgres://postgres:postgres@localhost:5433/postgres \
//!     cargo test -p sqlx-admin-core --test query
//! ```
//!
//! Without `DATABASE_URL` the tests skip cleanly.

mod support;

use http::{HeaderMap, Method};
use sqlx::PgPool;
use sqlx_admin_core::{
    AdminConfig, AdminError, AdminPanel, AdminRequest,
    introspect::{SchemaGraph, TableInfo},
    query::{Cell, ListParams, SelectQuery, decode_row},
};
use support::TestDb;

/// Connects a panel to the test schema and snapshots its graph.
async fn browsable_graph(db: &TestDb) -> Result<SchemaGraph, Box<dyn std::error::Error>> {
    let config = AdminConfig::default().allowed_schemas(vec![db.schema().to_owned()]);
    let panel = AdminPanel::connect(config, db.pool().clone()).await?;
    Ok(panel.schema_snapshot()?)
}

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

/// Runs one list query and collects the first (id) cell of every row.
async fn selected_ids(
    table: &TableInfo,
    raw: &str,
    search_columns: &[String],
    pool: &PgPool,
) -> Result<Vec<i64>, Box<dyn std::error::Error>> {
    let params = ListParams::parse(Some(raw))?;
    let mut query = SelectQuery::new(table);
    query.with_search_columns(search_columns);
    query.with_params(&params)?;
    let rows = query.fetch_all(pool).await?;
    let mut ids = Vec::new();
    for row in &rows {
        if let Some(Cell::Int(id)) = decode_row(row)?.first() {
            ids.push(*id);
        }
    }
    Ok(ids)
}

/// A real SELECT from graph-owned identifiers executes and decodes typed cells,
/// NULL included.
#[tokio::test]
async fn selects_and_decodes_one_page() -> Result<(), Box<dyn std::error::Error>> {
    let Some(db) = TestDb::setup().await else {
        return Ok(());
    };
    db.apply(
        "CREATE TABLE widgets (
             id bigint PRIMARY KEY,
             name text NOT NULL,
             note text
         );
         INSERT INTO widgets (id, name, note) VALUES
             (1, 'first', 'hello'), (2, 'second', NULL), (3, 'third', 'bye');",
    )
    .await?;
    let graph = browsable_graph(&db).await?;
    let table = graph.table("widgets").expect("widgets must be browsable");

    let params = ListParams::parse(Some("per_page=2")).expect("the query string parses");
    let mut query = SelectQuery::new(table);
    query.with_params(&params).expect("the query builds");
    let rows = query.fetch_all(db.pool()).await?;
    assert_eq!(rows.len(), 2);
    assert_eq!(
        decode_row(rows.first().expect("two rows"))?,
        [
            Cell::Int(1),
            Cell::Text("first".to_owned()),
            Cell::Text("hello".to_owned()),
        ]
    );
    assert_eq!(
        decode_row(rows.get(1).expect("two rows"))?,
        [Cell::Int(2), Cell::Text("second".to_owned()), Cell::Null]
    );

    db.teardown().await;
    Ok(())
}

/// The SQL text carries only graph-owned identifiers and never a submitted
/// value; every placeholder has exactly one bind.
#[tokio::test]
async fn sql_uses_graph_identifiers_and_never_values() -> Result<(), Box<dyn std::error::Error>> {
    let Some(db) = TestDb::setup().await else {
        return Ok(());
    };
    db.apply(
        "CREATE TYPE order_status AS ENUM ('pending', 'paid');
         CREATE TABLE entries (
             id bigint PRIMARY KEY,
             name text NOT NULL,
             status order_status NOT NULL
         );",
    )
    .await?;
    let graph = browsable_graph(&db).await?;
    let table = graph.table("entries").expect("entries must be browsable");

    let params = ListParams::parse(Some(
        "q=SENTINEL_SEARCH&filter[name]=SENTINEL_EQ&filter[id][gt]=987654&sort=name&dir=desc",
    ))
    .expect("the query string parses");
    let mut query = SelectQuery::new(table);
    query.with_params(&params).expect("the query builds");
    let (sql, binds) = query.build();

    for identifier in [
        "\"name\"",
        "\"id\"",
        "\"status\"::text AS \"status\"",
        "ESCAPE",
        "ORDER BY",
        " DESC ",
    ] {
        assert!(sql.contains(identifier), "missing {identifier:?} in {sql}");
    }
    for value in ["SENTINEL_SEARCH", "SENTINEL_EQ", "987654"] {
        assert!(
            !sql.contains(value),
            "the value {value:?} leaked into {sql}"
        );
    }
    assert_eq!(sql.matches('$').count(), binds.len());

    db.teardown().await;
    Ok(())
}

/// Both D-08 search sources execute: configured columns when set, every
/// string-typed column otherwise.
#[tokio::test]
async fn both_search_sources_are_reachable() -> Result<(), Box<dyn std::error::Error>> {
    let Some(db) = TestDb::setup().await else {
        return Ok(());
    };
    db.apply(
        "CREATE TABLE documents (
             id bigint PRIMARY KEY,
             title text NOT NULL,
             body text NOT NULL
         );
         INSERT INTO documents (id, title, body) VALUES
             (1, 'alpha', 'needle'), (2, 'needle', 'haystack');",
    )
    .await?;
    let graph = browsable_graph(&db).await?;
    let table = graph
        .table("documents")
        .expect("documents must be browsable");

    let title_only = vec!["title".to_owned()];
    assert_eq!(
        selected_ids(table, "q=needle", &title_only, db.pool()).await?,
        [2]
    );
    assert!(
        selected_ids(table, "q=haystack", &title_only, db.pool())
            .await?
            .is_empty(),
        "a configured search never falls back to other columns"
    );
    assert_eq!(
        selected_ids(table, "q=haystack", &[], db.pool()).await?,
        [2]
    );
    assert_eq!(
        selected_ids(table, "q=needle", &[], db.pool()).await?,
        [1, 2]
    );

    db.teardown().await;
    Ok(())
}

/// LIKE metacharacters in the search term match literally.
#[tokio::test]
async fn percent_search_matches_only_the_literal_percent_row()
-> Result<(), Box<dyn std::error::Error>> {
    let Some(db) = TestDb::setup().await else {
        return Ok(());
    };
    db.apply(
        "CREATE TABLE labels (id bigint PRIMARY KEY, name text NOT NULL);
         INSERT INTO labels (id, name) VALUES (1, '100% done'), (2, '100x done');",
    )
    .await?;
    let graph = browsable_graph(&db).await?;
    let table = graph.table("labels").expect("labels must be browsable");

    assert_eq!(selected_ids(table, "q=100%25", &[], db.pool()).await?, [1]);

    db.teardown().await;
    Ok(())
}

/// An enum column is selected through `::text` and decodes as text.
#[tokio::test]
async fn enum_columns_select_as_text() -> Result<(), Box<dyn std::error::Error>> {
    let Some(db) = TestDb::setup().await else {
        return Ok(());
    };
    db.apply(
        "CREATE TYPE mood AS ENUM ('sad', 'ok', 'happy');
         CREATE TABLE people (id bigint PRIMARY KEY, feeling mood NOT NULL);
         INSERT INTO people (id, feeling) VALUES (1, 'happy');",
    )
    .await?;
    let graph = browsable_graph(&db).await?;
    let table = graph.table("people").expect("people must be browsable");

    let mut sql_query = SelectQuery::new(table);
    sql_query
        .with_params(&ListParams::default())
        .expect("the query builds");
    let (sql, _) = sql_query.build();
    assert!(
        sql.contains("\"feeling\"::text AS \"feeling\""),
        "the enum must be cast: {sql}"
    );

    let mut query = SelectQuery::new(table);
    query
        .with_params(&ListParams::default())
        .expect("the query builds");
    let rows = query.fetch_all(db.pool()).await?;
    assert_eq!(
        decode_row(rows.first().expect("one row"))?,
        [Cell::Int(1), Cell::Text("happy".to_owned())]
    );

    db.teardown().await;
    Ok(())
}

/// Filters restrict rows and the sort direction is applied.
#[tokio::test]
async fn filters_and_sorting_apply() -> Result<(), Box<dyn std::error::Error>> {
    let Some(db) = TestDb::setup().await else {
        return Ok(());
    };
    db.apply(
        "CREATE TABLE gadgets (id bigint PRIMARY KEY, name text NOT NULL);
         INSERT INTO gadgets (id, name) VALUES (1, 'b'), (2, 'a'), (3, 'c');",
    )
    .await?;
    let graph = browsable_graph(&db).await?;
    let table = graph.table("gadgets").expect("gadgets must be browsable");

    assert_eq!(
        selected_ids(table, "filter[id][gt]=1", &[], db.pool()).await?,
        [2, 3]
    );
    assert_eq!(
        selected_ids(table, "sort=name&dir=desc", &[], db.pool()).await?,
        [3, 1, 2]
    );

    db.teardown().await;
    Ok(())
}

/// A composite primary key follows the sort column as ordered tiebreakers.
#[tokio::test]
async fn primary_key_tiebreakers_are_appended() -> Result<(), Box<dyn std::error::Error>> {
    let Some(db) = TestDb::setup().await else {
        return Ok(());
    };
    db.apply(
        "CREATE TABLE lines (
             org_id bigint NOT NULL,
             line_no bigint NOT NULL,
             label text NOT NULL,
             PRIMARY KEY (org_id, line_no)
         );",
    )
    .await?;
    let graph = browsable_graph(&db).await?;
    let table = graph.table("lines").expect("lines must be browsable");

    let params = ListParams::parse(Some("sort=label")).expect("the query string parses");
    let mut query = SelectQuery::new(table);
    query.with_params(&params).expect("the query builds");
    let (sql, _) = query.build();

    assert!(sql.contains("ORDER BY \"label\" ASC"), "{sql}");
    assert!(sql.contains(", \"org_id\" ASC"), "{sql}");
    assert!(sql.contains(", \"line_no\" ASC"), "{sql}");
    let label_at = sql.find("ORDER BY \"label\"").expect("the sort column");
    let org_at = sql.find(", \"org_id\"").expect("the first tiebreaker");
    assert!(label_at < org_at, "tiebreakers follow the sort column");

    db.teardown().await;
    Ok(())
}

/// Hostile names are 404/400 before SQL; legitimate identifiers are quoted and
/// every value stays a bind.
#[tokio::test]
async fn hostile_identifiers_never_reach_sql() -> Result<(), Box<dyn std::error::Error>> {
    let Some(db) = TestDb::setup().await else {
        return Ok(());
    };
    db.apply(
        "CREATE TABLE \"weird table\" (\"select\" text, \"col\"\"quote\" text);
         CREATE TABLE widgets (id bigint PRIMARY KEY);",
    )
    .await?;
    let config = AdminConfig::default().allowed_schemas(vec![db.schema().to_owned()]);
    let panel = AdminPanel::connect(config, db.pool().clone()).await?;
    let graph = panel.schema_snapshot()?;

    // A hostile table name that is not graph-owned is a 404 before any SQL.
    let hostile = "evil\"; DROP TABLE widgets; --";
    assert!(graph.table(hostile).is_none());
    let path = "/evil%22%3B%20DROP%20TABLE%20widgets%3B%20--";
    let error = panel.handle(request(Method::GET, path)).await.unwrap_err();
    assert!(
        matches!(error, AdminError::NotFound { .. }),
        "the hostile table must 404, got {error:?}"
    );

    // A hostile sort or filter column is a typed 400, never SQL.
    let table = graph
        .table("weird table")
        .expect("the hostile-named table is browsable");
    for raw in [
        "sort=missing; DROP TABLE widgets; --",
        "filter[missing; DROP TABLE widgets; --]=1",
    ] {
        let params = ListParams::parse(Some(raw)).expect("the query string parses");
        let mut query = SelectQuery::new(table);
        assert!(
            matches!(
                query.with_params(&params),
                Err(AdminError::BadRequest { .. })
            ),
            "{raw} must be rejected"
        );
    }

    // Legitimate identifiers are quoted; submitted values exist only as binds.
    let params = ListParams::parse(Some(
        "q=SENTINEL_SEARCH&filter[select][contains]=SENTINEL_FILTER",
    ))
    .expect("the query string parses");
    let mut query = SelectQuery::new(table);
    query.with_params(&params).expect("the query builds");
    let (sql, binds) = query.build();
    assert!(sql.contains("\"select\""), "{sql}");
    assert!(sql.contains("\"col\"\"quote\""), "{sql}");
    assert!(sql.contains("ESCAPE"), "{sql}");
    assert!(!sql.contains("SENTINEL_SEARCH"), "{sql}");
    assert!(!sql.contains("SENTINEL_FILTER"), "{sql}");
    assert_eq!(sql.matches('$').count(), binds.len());

    db.teardown().await;
    Ok(())
}
