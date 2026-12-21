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

use http::{HeaderMap, Method, StatusCode, header::LOCATION};
use sqlx::PgPool;
use sqlx_admin_core::{
    AdminActor, AdminConfig, AdminError, AdminPanel, AdminRequest, ResponseBody,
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

/// Builds one request carrying an adapter-shaped query string.
fn request_with_query(path: &str, query: Option<&str>) -> AdminRequest {
    AdminRequest {
        query_string: query.map(str::to_owned),
        ..request(Method::GET, path)
    }
}

/// Connects a panel to the test schema's graph.
async fn connected_panel(db: &TestDb) -> Result<AdminPanel, Box<dyn std::error::Error>> {
    let config = AdminConfig::default().allowed_schemas(vec![db.schema().to_owned()]);
    Ok(AdminPanel::connect(config, db.pool().clone()).await?)
}

/// The CSRF cookie value and its matching meta token from a fresh page.
async fn csrf_pair(panel: &AdminPanel) -> Result<(String, String), Box<dyn std::error::Error>> {
    let response = panel.handle(request(Method::GET, "/")).await?;
    let cookie = response
        .cookies
        .first()
        .and_then(|cookie| cookie.split(';').next())
        .and_then(|pair| pair.split_once('='))
        .map(|(_, value)| value.to_owned())
        .ok_or("no CSRF cookie")?;
    let ResponseBody::Html(html) = &response.body else {
        return Err("expected HTML".into());
    };
    let token = html
        .split("<meta name=\"csrf-token\" content=\"")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .ok_or("no CSRF token")?
        .to_owned();
    Ok((cookie, token))
}

/// Percent-encodes one form key or value.
fn encode(value: &str) -> String {
    percent_encoding::utf8_percent_encode(value, percent_encoding::NON_ALPHANUMERIC).to_string()
}

/// Builds a urlencoded POST carrying the cookie and the given pairs.
fn post_form(path: &str, cookie: &str, pairs: &[(&str, &str)]) -> AdminRequest {
    let body = pairs
        .iter()
        .map(|(key, value)| format!("{}={}", encode(key), encode(value)))
        .collect::<Vec<_>>()
        .join("&");
    let mut request = request(Method::POST, path);
    request.body_bytes = body.into_bytes();
    request.headers.insert(
        http::header::CONTENT_TYPE,
        http::HeaderValue::from_static("application/x-www-form-urlencoded"),
    );
    request.cookies = vec![("sqlx_admin_csrf".to_owned(), cookie.to_owned())];
    request
}

/// Handles one request and returns the HTML body of a 200.
async fn page_html(
    panel: &AdminPanel,
    path: &str,
    query: Option<&str>,
) -> Result<String, Box<dyn std::error::Error>> {
    let response = panel.handle(request_with_query(path, query)).await?;
    assert_eq!(response.status, StatusCode::OK, "{path} must render");
    match response.body {
        ResponseBody::Html(html) => Ok(html),
        other => Err(format!("expected an HTML body, got {other:?}").into()),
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
    let response = panel
        .handle(request(Method::GET, path))
        .await
        .expect("the error page renders");
    assert_eq!(
        response.status,
        StatusCode::NOT_FOUND,
        "the hostile table must 404"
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

/// One record opens by primary key into a definition list; missing and
/// malformed keys stay typed errors.
#[tokio::test]
async fn detail_renders_one_record() -> Result<(), Box<dyn std::error::Error>> {
    let Some(db) = TestDb::setup().await else {
        return Ok(());
    };
    db.apply(
        "CREATE TABLE members (id uuid PRIMARY KEY, name text NOT NULL, note text);
         INSERT INTO members (id, name, note) VALUES
             ('6f1c2a54-3d1e-4f8a-9b7c-2d3e4f5a6b7c', 'ada', NULL);",
    )
    .await?;
    let panel = connected_panel(&db).await?;

    let html = page_html(
        &panel,
        "/members/6f1c2a54-3d1e-4f8a-9b7c-2d3e4f5a6b7c",
        None,
    )
    .await?;
    assert!(html.contains("ada"), "{html}");
    assert!(
        html.contains("6f1c2a54-3d1e-4f8a-9b7c-2d3e4f5a6b7c"),
        "{html}"
    );
    assert!(html.contains("title=\"SQL NULL\""), "{html}");

    let missing = panel
        .handle(request_with_query(
            "/members/00000000-0000-0000-0000-000000000000",
            None,
        ))
        .await
        .unwrap_err();
    assert!(matches!(missing, AdminError::NotFound { .. }));

    let malformed = panel
        .handle(request_with_query("/members/a~b", None))
        .await
        .unwrap_err();
    assert!(matches!(malformed, AdminError::BadRequest { .. }));

    db.teardown().await;
    Ok(())
}

/// The FK lookup returns graph-gated JSON id/label pairs.
#[tokio::test]
async fn fk_lookup_returns_id_and_label() -> Result<(), Box<dyn std::error::Error>> {
    let Some(db) = TestDb::setup().await else {
        return Ok(());
    };
    db.apply(
        "CREATE TABLE teams (id bigint PRIMARY KEY, name text NOT NULL);
         INSERT INTO teams (id, name) VALUES (1, 'alpha'), (2, 'beta');",
    )
    .await?;
    let panel = connected_panel(&db).await?;

    let response = panel
        .handle(request_with_query("/api/fk-lookup/teams", Some("q=al")))
        .await?;
    assert_eq!(response.status, StatusCode::OK);
    let ResponseBody::Json(value) = &response.body else {
        return Err("expected JSON".into());
    };
    assert_eq!(value, &serde_json::json!([{ "id": "1", "label": "alpha" }]));

    let missing = panel
        .handle(request_with_query("/api/fk-lookup/nope", None))
        .await
        .unwrap_err();
    assert!(matches!(missing, AdminError::NotFound { .. }));

    db.teardown().await;
    Ok(())
}

/// Composite keys survive update, delete and lookup.
#[tokio::test]
async fn composite_keys_work_on_every_write_route() -> Result<(), Box<dyn std::error::Error>> {
    let Some(db) = TestDb::setup().await else {
        return Ok(());
    };
    db.apply(
        "CREATE TABLE lines (
             org_id bigint NOT NULL,
             line_no bigint NOT NULL,
             label text NOT NULL,
             PRIMARY KEY (org_id, line_no)
         );
         INSERT INTO lines (org_id, line_no, label) VALUES
             (1, 1, 'one'), (1, 2, 'two'), (2, 1, 'three');",
    )
    .await?;
    let panel = connected_panel(&db).await?;
    let (cookie, token) = csrf_pair(&panel).await?;

    let response = panel
        .handle(post_form(
            "/lines/1~2",
            &cookie,
            &[("_csrf", &token), ("f_label", "changed")],
        ))
        .await?;
    assert_eq!(response.status, StatusCode::SEE_OTHER);
    assert_eq!(
        response
            .headers
            .get(LOCATION)
            .and_then(|value| value.to_str().ok()),
        Some("/lines/1~2")
    );
    let labels: Vec<String> =
        sqlx::query_scalar("SELECT label FROM lines ORDER BY org_id, line_no")
            .fetch_all(db.pool())
            .await?;
    assert_eq!(labels, ["one", "changed", "three"]);

    let response = panel
        .handle(post_form(
            "/lines/1~2/delete",
            &cookie,
            &[("_csrf", &token)],
        ))
        .await?;
    assert_eq!(response.status, StatusCode::SEE_OTHER);
    assert_eq!(
        response
            .headers
            .get(LOCATION)
            .and_then(|value| value.to_str().ok()),
        Some("/lines")
    );
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM lines")
        .fetch_one(db.pool())
        .await?;
    assert_eq!(count, 2);

    let lookup = panel
        .handle(request_with_query("/api/fk-lookup/lines", Some("q=")))
        .await?;
    let ResponseBody::Json(value) = &lookup.body else {
        return Err("expected JSON".into());
    };
    let ids: Vec<&str> = value
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.get("id").and_then(serde_json::Value::as_str))
                .collect()
        })
        .unwrap_or_default();
    assert_eq!(ids, ["1~1", "2~1"]);

    db.teardown().await;
    Ok(())
}

/// Masked columns reject every submitted write.
#[tokio::test]
async fn masked_columns_reject_writes() -> Result<(), Box<dyn std::error::Error>> {
    let Some(db) = TestDb::setup().await else {
        return Ok(());
    };
    db.apply(
        "CREATE TABLE secrets (
             id bigint PRIMARY KEY,
             name text NOT NULL,
             token text
         );
         INSERT INTO secrets (id, name, token) VALUES (1, 'kept', 'original');",
    )
    .await?;
    let config = AdminConfig::default()
        .allowed_schemas(vec![db.schema().to_owned()])
        .mask_columns(vec![("secrets".to_owned(), "token".to_owned())]);
    let panel = AdminPanel::connect(config, db.pool().clone()).await?;
    let (cookie, token) = csrf_pair(&panel).await?;

    let error = panel
        .handle(post_form(
            "/secrets/new",
            &cookie,
            &[
                ("_csrf", &token),
                ("f_id", "2"),
                ("f_name", "x"),
                ("f_token", "leak"),
            ],
        ))
        .await
        .unwrap_err();
    assert!(matches!(error, AdminError::MaskedColumn));
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM secrets")
        .fetch_one(db.pool())
        .await?;
    assert_eq!(count, 1);

    let error = panel
        .handle(post_form(
            "/secrets/1",
            &cookie,
            &[("_csrf", &token), ("f_token", "changed")],
        ))
        .await
        .unwrap_err();
    assert!(matches!(error, AdminError::MaskedColumn));
    let stored: String = sqlx::query_scalar("SELECT token FROM secrets WHERE id = 1")
        .fetch_one(db.pool())
        .await?;
    assert_eq!(stored, "original");

    let response = panel
        .handle(post_form(
            "/secrets/new",
            &cookie,
            &[("_csrf", &token), ("f_id", "2"), ("f_name", "ok")],
        ))
        .await?;
    assert_eq!(response.status, StatusCode::SEE_OTHER);

    db.teardown().await;
    Ok(())
}

/// An empty control for a non-text column is omitted, so identity and
/// default columns work from the browser form.
#[tokio::test]
async fn empty_controls_are_omitted() -> Result<(), Box<dyn std::error::Error>> {
    let Some(db) = TestDb::setup().await else {
        return Ok(());
    };
    db.apply(
        "CREATE TABLE gadgets (
             id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
             name text NOT NULL,
             qty integer
         );",
    )
    .await?;
    let panel = connected_panel(&db).await?;
    let (cookie, token) = csrf_pair(&panel).await?;

    let response = panel
        .handle(post_form(
            "/gadgets/new",
            &cookie,
            &[
                ("_csrf", &token),
                ("f_id", ""),
                ("f_name", "g"),
                ("f_qty", ""),
            ],
        ))
        .await?;
    assert_eq!(response.status, StatusCode::SEE_OTHER);
    let qty: Option<i32> = sqlx::query_scalar("SELECT qty FROM gadgets")
        .fetch_one(db.pool())
        .await?;
    assert_eq!(qty, None);

    db.teardown().await;
    Ok(())
}

/// Deleting a referenced row is a readable typed error, not an opaque 500.
#[tokio::test]
async fn deleting_a_referenced_record_is_a_typed_400() -> Result<(), Box<dyn std::error::Error>> {
    let Some(db) = TestDb::setup().await else {
        return Ok(());
    };
    db.apply(
        "CREATE TABLE parents (id bigint PRIMARY KEY);
         CREATE TABLE children (id bigint PRIMARY KEY, parent_id bigint REFERENCES parents (id));
         INSERT INTO parents (id) VALUES (1);
         INSERT INTO children (id, parent_id) VALUES (1, 1);",
    )
    .await?;
    let panel = connected_panel(&db).await?;
    let (cookie, token) = csrf_pair(&panel).await?;

    let response = panel
        .handle(post_form(
            "/parents/1/delete",
            &cookie,
            &[("_csrf", &token)],
        ))
        .await?;
    assert_eq!(response.status, StatusCode::SEE_OTHER);
    let location = response
        .headers
        .get(LOCATION)
        .and_then(|value| value.to_str().ok())
        .ok_or("no Location")?
        .to_owned();
    assert!(location.starts_with("/parents/1?error="), "{location}");
    let (path, query) = location.split_once('?').unwrap_or((&location, ""));
    let html = page_html(&panel, path, Some(query)).await?;
    assert!(
        html.contains("the record is still referenced by other rows"),
        "{html}"
    );

    db.teardown().await;
    Ok(())
}

/// A masked value appears in no response body of any route.
#[tokio::test]
async fn masked_values_never_render() -> Result<(), Box<dyn std::error::Error>> {
    const SENTINEL: &str = "SENTINEL_SECRET_VALUE";
    let Some(db) = TestDb::setup().await else {
        return Ok(());
    };
    db.apply(&format!(
        "CREATE TABLE vault (
             id bigint PRIMARY KEY,
             name text NOT NULL,
             secret text NOT NULL
         );
         INSERT INTO vault (id, name, secret) VALUES (1, 'visible-name', '{SENTINEL}');"
    ))
    .await?;
    let config = AdminConfig::default()
        .allowed_schemas(vec![db.schema().to_owned()])
        .mask_columns(vec![("vault".to_owned(), "secret".to_owned())]);
    let panel = AdminPanel::connect(config, db.pool().clone()).await?;

    for raw in [
        "/vault",
        "/vault/1",
        "/vault/1/edit",
        "/api/fk-lookup/vault",
        "/vault?q=SENTINEL",
        "/vault?filter[secret]=SENTINEL",
        "/vault?sort=secret",
        "/",
    ] {
        let (path, query) = raw.split_once('?').unwrap_or((raw, ""));
        let request = request_with_query(path, (!query.is_empty()).then_some(query));
        let response = panel.handle(request).await?;
        let body = match response.body {
            ResponseBody::Html(html) => html,
            ResponseBody::Json(value) => value.to_string(),
            other => format!("{other:?}"),
        };
        assert!(!body.contains(SENTINEL), "the sentinel leaked from {raw}");
    }

    db.teardown().await;
    Ok(())
}

/// Every successful mutation writes exactly one attributed audit row.
#[tokio::test]
async fn mutations_write_one_audit_row() -> Result<(), Box<dyn std::error::Error>> {
    let Some(db) = TestDb::setup().await else {
        return Ok(());
    };
    db.apply(
        "CREATE TABLE items (id bigint PRIMARY KEY, name text NOT NULL);
         INSERT INTO items (id, name) VALUES (1, 'old');",
    )
    .await?;
    let panel = connected_panel(&db).await?;
    let (cookie, token) = csrf_pair(&panel).await?;

    let mut request = post_form("/items/1", &cookie, &[("_csrf", &token), ("f_name", "new")]);
    request.actor = Some(AdminActor::new("ada"));
    let response = panel.handle(request).await?;
    assert_eq!(response.status, StatusCode::SEE_OTHER);

    let row: (Option<String>, String, String, Option<String>) = sqlx::query_as(
        "SELECT actor_id, action, record_pk, after_json->>'name' FROM _admin_audit_logs",
    )
    .fetch_one(db.pool())
    .await?;
    assert_eq!(
        row,
        (
            Some("ada".to_owned()),
            "update".to_owned(),
            "1".to_owned(),
            Some("new".to_owned())
        )
    );

    db.teardown().await;
    Ok(())
}

/// An update stores both images; a delete stores the removed row only.
#[tokio::test]
async fn update_and_delete_write_their_diffs() -> Result<(), Box<dyn std::error::Error>> {
    let Some(db) = TestDb::setup().await else {
        return Ok(());
    };
    db.apply(
        "CREATE TABLE items (id bigint PRIMARY KEY, name text NOT NULL);
         INSERT INTO items (id, name) VALUES (1, 'old'), (2, 'gone');",
    )
    .await?;
    let panel = connected_panel(&db).await?;
    let (cookie, token) = csrf_pair(&panel).await?;

    panel
        .handle(post_form(
            "/items/1",
            &cookie,
            &[("_csrf", &token), ("f_name", "new")],
        ))
        .await?;
    panel
        .handle(post_form("/items/2/delete", &cookie, &[("_csrf", &token)]))
        .await?;

    let updated: (Option<String>, Option<String>) = sqlx::query_as(
        "SELECT before_json->>'name', after_json->>'name' FROM _admin_audit_logs WHERE action = 'update'",
    )
    .fetch_one(db.pool())
    .await?;
    assert_eq!(updated, (Some("old".to_owned()), Some("new".to_owned())));

    let deleted: (String, Option<String>, Option<String>) = sqlx::query_as(
        "SELECT action, before_json->>'name', after_json::text FROM _admin_audit_logs WHERE record_pk = '2'",
    )
    .fetch_one(db.pool())
    .await?;
    assert_eq!(
        deleted,
        ("delete".to_owned(), Some("gone".to_owned()), None)
    );

    db.teardown().await;
    Ok(())
}

/// A rejected mutation leaves no audit row.
#[tokio::test]
async fn a_failed_mutation_writes_no_audit_row() -> Result<(), Box<dyn std::error::Error>> {
    let Some(db) = TestDb::setup().await else {
        return Ok(());
    };
    db.apply(
        "CREATE TABLE dups (id bigint PRIMARY KEY, name text NOT NULL);
         INSERT INTO dups (id, name) VALUES (1, 'kept');",
    )
    .await?;
    let panel = connected_panel(&db).await?;
    let (cookie, token) = csrf_pair(&panel).await?;

    let response = panel
        .handle(post_form(
            "/dups/new",
            &cookie,
            &[("_csrf", &token), ("f_id", "1"), ("f_name", "dup")],
        ))
        .await?;
    assert_eq!(response.status, StatusCode::BAD_REQUEST);
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM _admin_audit_logs")
        .fetch_one(db.pool())
        .await?;
    assert_eq!(count, 0);

    db.teardown().await;
    Ok(())
}

/// Masked values are redacted in the stored before/after JSON.
#[tokio::test]
async fn masked_values_are_redacted_in_the_audit_json() -> Result<(), Box<dyn std::error::Error>> {
    const SENTINEL: &str = "SENTINEL_AUDIT_SECRET";
    let Some(db) = TestDb::setup().await else {
        return Ok(());
    };
    db.apply(&format!(
        "CREATE TABLE vault (id bigint PRIMARY KEY, name text NOT NULL, secret text NOT NULL);
         INSERT INTO vault (id, name, secret) VALUES (1, 'visible', '{SENTINEL}');"
    ))
    .await?;
    let config = AdminConfig::default()
        .allowed_schemas(vec![db.schema().to_owned()])
        .mask_columns(vec![("vault".to_owned(), "secret".to_owned())]);
    let panel = AdminPanel::connect(config, db.pool().clone()).await?;
    let (cookie, token) = csrf_pair(&panel).await?;

    panel
        .handle(post_form(
            "/vault/1",
            &cookie,
            &[("_csrf", &token), ("f_name", "changed")],
        ))
        .await?;

    let (before, after): (serde_json::Value, serde_json::Value) =
        sqlx::query_as("SELECT before_json, after_json FROM _admin_audit_logs")
            .fetch_one(db.pool())
            .await?;
    for image in [&before, &after] {
        let text = image.to_string();
        assert!(
            !text.contains(SENTINEL),
            "the audit JSON leaked the sentinel"
        );
        assert!(
            text.contains("********"),
            "the masked value is redacted: {text}"
        );
    }

    db.teardown().await;
    Ok(())
}

/// The audit viewer lists mutations and filters them by action.
#[tokio::test]
async fn audit_logs_list_recorded_mutations() -> Result<(), Box<dyn std::error::Error>> {
    let Some(db) = TestDb::setup().await else {
        return Ok(());
    };
    db.apply(
        "CREATE TABLE items (id bigint PRIMARY KEY, name text NOT NULL);
         INSERT INTO items (id, name) VALUES (1, 'a'), (2, 'b');",
    )
    .await?;
    let panel = connected_panel(&db).await?;
    let (cookie, token) = csrf_pair(&panel).await?;
    panel
        .handle(post_form(
            "/items/1",
            &cookie,
            &[("_csrf", &token), ("f_name", "changed")],
        ))
        .await?;
    panel
        .handle(post_form("/items/2/delete", &cookie, &[("_csrf", &token)]))
        .await?;

    let html = page_html(&panel, "/audit-logs", None).await?;
    assert!(html.contains(">update<"), "{html}");
    assert!(html.contains(">delete<"), "{html}");
    assert!(html.contains("data-before="), "{html}");

    let filtered = page_html(&panel, "/audit-logs", Some("action=delete")).await?;
    assert!(filtered.contains(">delete<"), "{filtered}");
    assert!(!filtered.contains(">update<"), "{filtered}");

    db.teardown().await;
    Ok(())
}

/// A composite key round-trips through the URL and opens the right record:
/// the WHERE binds one value per key column in ordinal order.
#[tokio::test]
async fn detail_by_composite_key() -> Result<(), Box<dyn std::error::Error>> {
    let Some(db) = TestDb::setup().await else {
        return Ok(());
    };
    db.apply(
        "CREATE TABLE lines (
             org_id bigint NOT NULL,
             line_no bigint NOT NULL,
             label text NOT NULL,
             PRIMARY KEY (org_id, line_no)
         );
         INSERT INTO lines (org_id, line_no, label) VALUES
             (1, 1, 'first'), (1, 2, 'second'), (2, 1, 'third');",
    )
    .await?;
    let panel = connected_panel(&db).await?;

    let html = page_html(&panel, "/lines/1~2", None).await?;
    assert!(html.contains("second"), "{html}");
    assert!(!html.contains("first") && !html.contains("third"), "{html}");

    let wrong_arity = panel
        .handle(request_with_query("/lines/1", None))
        .await
        .unwrap_err();
    assert!(matches!(wrong_arity, AdminError::BadRequest { .. }));

    db.teardown().await;
    Ok(())
}

/// The list's primary-key cell links to the detail page through the codec.
#[tokio::test]
async fn list_pk_cell_links_to_detail() -> Result<(), Box<dyn std::error::Error>> {
    let Some(db) = TestDb::setup().await else {
        return Ok(());
    };
    db.apply(
        "CREATE TABLE lines (
             org_id bigint NOT NULL,
             line_no bigint NOT NULL,
             label text NOT NULL,
             PRIMARY KEY (org_id, line_no)
         );
         INSERT INTO lines (org_id, line_no, label) VALUES (1, 2, 'second');",
    )
    .await?;
    let panel = connected_panel(&db).await?;

    let html = page_html(&panel, "/lines", None).await?;
    assert!(html.contains("href=\"/lines/1~2\""), "{html}");
    assert!(
        html.contains("aria-label=\"Open lines record 1~2\""),
        "{html}"
    );

    let detail = page_html(&panel, "/lines/1~2", None).await?;
    assert!(detail.contains("second"), "{detail}");

    db.teardown().await;
    Ok(())
}

/// FK values link to the parent record; a deleted parent shows the badge with
/// no link.
#[tokio::test]
async fn detail_resolves_foreign_keys() -> Result<(), Box<dyn std::error::Error>> {
    let Some(db) = TestDb::setup().await else {
        return Ok(());
    };
    db.apply(
        "CREATE TABLE organizations (id bigint PRIMARY KEY, name text NOT NULL);
         CREATE TABLE members (
             id bigint PRIMARY KEY,
             org_id bigint NOT NULL REFERENCES organizations (id)
         );
         INSERT INTO organizations (id, name) VALUES (1, 'Acme');
         INSERT INTO members (id, org_id) VALUES (1, 1);",
    )
    .await?;
    let panel = connected_panel(&db).await?;

    let html = page_html(&panel, "/members/1", None).await?;
    assert!(html.contains("href=\"/organizations/1\""), "{html}");
    assert!(html.contains(">Acme</a>"), "{html}");

    db.apply(
        "ALTER TABLE members DROP CONSTRAINT members_org_id_fkey;
         DELETE FROM organizations;",
    )
    .await?;
    let dangling = page_html(&panel, "/members/1", None).await?;
    assert!(dangling.contains("badge-missing"), "{dangling}");
    assert!(
        !dangling.contains("href=\"/organizations/1\""),
        "{dangling}"
    );

    db.teardown().await;
    Ok(())
}

/// A JSON value renders a one-line preview plus an escaped details block.
#[tokio::test]
async fn detail_renders_json_as_a_details_block() -> Result<(), Box<dyn std::error::Error>> {
    let Some(db) = TestDb::setup().await else {
        return Ok(());
    };
    db.apply(
        "CREATE TABLE documents (id bigint PRIMARY KEY, meta jsonb NOT NULL);
         INSERT INTO documents (id, meta) VALUES (1, '{\"nested\": {\"ok\": true}}');",
    )
    .await?;
    let panel = connected_panel(&db).await?;

    let html = page_html(&panel, "/documents/1", None).await?;
    assert!(html.contains("Show JSON"), "{html}");
    assert!(html.contains("<details>"), "{html}");
    assert!(html.contains("nested"), "{html}");
    assert!(
        !html.contains("\"nested\": {"),
        "the JSON is escaped: {html}"
    );

    db.teardown().await;
    Ok(())
}

/// A relation without a primary key cannot be opened as a record, while its
/// list page still works.
#[tokio::test]
async fn detail_rejects_a_relation_without_a_primary_key() -> Result<(), Box<dyn std::error::Error>>
{
    let Some(db) = TestDb::setup().await else {
        return Ok(());
    };
    db.apply(
        "CREATE TABLE source (id bigint PRIMARY KEY, name text NOT NULL);
         INSERT INTO source (id, name) VALUES (1, 'visible');
         CREATE VIEW source_view AS SELECT name FROM source;",
    )
    .await?;
    let panel = connected_panel(&db).await?;

    let detail = panel
        .handle(request_with_query("/source_view/anything", None))
        .await
        .unwrap_err();
    assert!(matches!(detail, AdminError::BadRequest { .. }));

    let list = page_html(&panel, "/source_view", None).await?;
    assert!(list.contains("visible"), "{list}");

    db.teardown().await;
    Ok(())
}

/// The create form renders one control per type; the edit form is prefilled
/// from the record; missing records and PK-less relations are typed errors.
#[tokio::test]
async fn edit_form_is_prefilled() -> Result<(), Box<dyn std::error::Error>> {
    let Some(db) = TestDb::setup().await else {
        return Ok(());
    };
    db.apply(
        "CREATE TYPE mood AS ENUM ('happy', 'sad');
         CREATE TABLE accounts (
             id bigint PRIMARY KEY,
             email text NOT NULL,
             feeling mood NOT NULL,
             note text
         );
         INSERT INTO accounts (id, email, feeling, note)
             VALUES (1, 'ada@example.com', 'happy', NULL);
         CREATE VIEW account_view AS SELECT email FROM accounts;",
    )
    .await?;
    let panel = connected_panel(&db).await?;

    let create = page_html(&panel, "/accounts/new", None).await?;
    assert!(create.contains("name=\"f_email\""), "{create}");
    assert!(create.contains("name=\"f_feeling\""), "{create}");
    assert!(create.contains(">happy</option>"), "{create}");
    assert!(create.contains("name=\"_csrf\""), "{create}");

    let edit = page_html(&panel, "/accounts/1/edit", None).await?;
    assert!(edit.contains("ada@example.com"), "{edit}");
    assert!(edit.contains("Edit accounts 1"), "{edit}");
    assert!(edit.contains("checked"), "the NULL note is marked: {edit}");

    let missing = panel
        .handle(request_with_query("/accounts/9/edit", None))
        .await
        .unwrap_err();
    assert!(matches!(missing, AdminError::NotFound { .. }));

    let no_pk = panel
        .handle(request_with_query("/account_view/x/edit", None))
        .await
        .unwrap_err();
    assert!(matches!(no_pk, AdminError::BadRequest { .. }));

    db.teardown().await;
    Ok(())
}

/// One insert in one transaction, redirecting to the created record.
#[tokio::test]
async fn create_inserts_one_record() -> Result<(), Box<dyn std::error::Error>> {
    let Some(db) = TestDb::setup().await else {
        return Ok(());
    };
    db.apply(
        "CREATE TABLE notes (
             id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
             title text NOT NULL,
             body text
         );",
    )
    .await?;
    let panel = connected_panel(&db).await?;
    let (cookie, token) = csrf_pair(&panel).await?;

    let response = panel
        .handle(post_form(
            "/notes/new",
            &cookie,
            &[("_csrf", &token), ("f_title", "hello"), ("f_body", "world")],
        ))
        .await?;
    assert_eq!(response.status, StatusCode::SEE_OTHER);
    let location = response
        .headers
        .get(LOCATION)
        .and_then(|value| value.to_str().ok())
        .ok_or("no Location")?
        .to_owned();
    assert!(location.starts_with("/notes/"), "{location}");

    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM notes WHERE title = 'hello'")
        .fetch_one(db.pool())
        .await?;
    assert_eq!(count, 1);
    let html = page_html(&panel, &location, None).await?;
    assert!(html.contains("hello"), "{html}");

    db.teardown().await;
    Ok(())
}

/// One update in one transaction, redirecting to the record.
#[tokio::test]
async fn update_changes_one_record() -> Result<(), Box<dyn std::error::Error>> {
    let Some(db) = TestDb::setup().await else {
        return Ok(());
    };
    db.apply(
        "CREATE TABLE notes (id bigint PRIMARY KEY, title text NOT NULL);
         INSERT INTO notes (id, title) VALUES (1, 'before'), (2, 'other');",
    )
    .await?;
    let panel = connected_panel(&db).await?;
    let (cookie, token) = csrf_pair(&panel).await?;

    let response = panel
        .handle(post_form(
            "/notes/1",
            &cookie,
            &[("_csrf", &token), ("f_title", "after")],
        ))
        .await?;
    assert_eq!(response.status, StatusCode::SEE_OTHER);
    assert_eq!(
        response
            .headers
            .get(LOCATION)
            .and_then(|value| value.to_str().ok()),
        Some("/notes/1")
    );

    let titles: Vec<String> = sqlx::query_scalar("SELECT title FROM notes ORDER BY id")
        .fetch_all(db.pool())
        .await?;
    assert_eq!(titles, ["after", "other"]);

    db.teardown().await;
    Ok(())
}

/// One delete in one transaction, redirecting to the list.
#[tokio::test]
async fn delete_removes_one_record() -> Result<(), Box<dyn std::error::Error>> {
    let Some(db) = TestDb::setup().await else {
        return Ok(());
    };
    db.apply(
        "CREATE TABLE notes (id bigint PRIMARY KEY, title text NOT NULL);
         INSERT INTO notes (id, title) VALUES (1, 'gone'), (2, 'kept');",
    )
    .await?;
    let panel = connected_panel(&db).await?;
    let (cookie, token) = csrf_pair(&panel).await?;

    let response = panel
        .handle(post_form("/notes/1/delete", &cookie, &[("_csrf", &token)]))
        .await?;
    assert_eq!(response.status, StatusCode::SEE_OTHER);
    assert_eq!(
        response
            .headers
            .get(LOCATION)
            .and_then(|value| value.to_str().ok()),
        Some("/notes")
    );
    let ids: Vec<i64> = sqlx::query_scalar("SELECT id FROM notes ORDER BY id")
        .fetch_all(db.pool())
        .await?;
    assert_eq!(ids, [2]);

    db.teardown().await;
    Ok(())
}

/// Every write route refuses a missing or mismatched CSRF token first.
#[tokio::test]
async fn csrf_is_required_for_every_mutation() -> Result<(), Box<dyn std::error::Error>> {
    let Some(db) = TestDb::setup().await else {
        return Ok(());
    };
    db.apply(
        "CREATE TABLE notes (id bigint PRIMARY KEY, title text NOT NULL);
         INSERT INTO notes (id, title) VALUES (1, 'kept');",
    )
    .await?;
    let panel = connected_panel(&db).await?;
    let (cookie, _token) = csrf_pair(&panel).await?;

    for path in ["/notes/new", "/notes/1", "/notes/1/delete"] {
        let error = panel
            .handle(post_form(path, &cookie, &[("f_title", "x")]))
            .await
            .unwrap_err();
        assert!(
            matches!(error, AdminError::CsrfInvalid),
            "{path}: {error:?}"
        );
        let error = panel
            .handle(post_form(path, &cookie, &[("_csrf", "deadbeef")]))
            .await
            .unwrap_err();
        assert!(
            matches!(error, AdminError::CsrfInvalid),
            "{path}: {error:?}"
        );
    }
    let title: String = sqlx::query_scalar("SELECT title FROM notes WHERE id = 1")
        .fetch_one(db.pool())
        .await?;
    assert_eq!(title, "kept");

    db.teardown().await;
    Ok(())
}

/// `read_only` rejects every write route with 403 even with a valid token.
#[tokio::test]
async fn read_only_rejects_every_mutation() -> Result<(), Box<dyn std::error::Error>> {
    let Some(db) = TestDb::setup().await else {
        return Ok(());
    };
    db.apply(
        "CREATE TABLE notes (id bigint PRIMARY KEY, title text NOT NULL);
         INSERT INTO notes (id, title) VALUES (1, 'kept');",
    )
    .await?;
    let config = AdminConfig::default()
        .allowed_schemas(vec![db.schema().to_owned()])
        .read_only(true);
    let panel = AdminPanel::connect(config, db.pool().clone()).await?;
    let (cookie, token) = csrf_pair(&panel).await?;

    for path in ["/notes/new", "/notes/1", "/notes/1/delete"] {
        let error = panel
            .handle(post_form(
                path,
                &cookie,
                &[("_csrf", &token), ("f_title", "x")],
            ))
            .await
            .unwrap_err();
        assert!(matches!(error, AdminError::ReadOnly), "{path}: {error:?}");
    }
    let title: String = sqlx::query_scalar("SELECT title FROM notes WHERE id = 1")
        .fetch_one(db.pool())
        .await?;
    assert_eq!(title, "kept");

    db.teardown().await;
    Ok(())
}

/// A constraint violation rolls the whole transaction back.
#[tokio::test]
async fn a_failed_insert_rolls_back() -> Result<(), Box<dyn std::error::Error>> {
    let Some(db) = TestDb::setup().await else {
        return Ok(());
    };
    db.apply(
        "CREATE TABLE dups (id bigint PRIMARY KEY, name text NOT NULL);
         INSERT INTO dups (id, name) VALUES (1, 'kept');",
    )
    .await?;
    let panel = connected_panel(&db).await?;
    let (cookie, token) = csrf_pair(&panel).await?;

    let response = panel
        .handle(post_form(
            "/dups/new",
            &cookie,
            &[("_csrf", &token), ("f_id", "1"), ("f_name", "dup")],
        ))
        .await?;
    assert_eq!(response.status, StatusCode::BAD_REQUEST);
    let ResponseBody::Html(html) = &response.body else {
        return Err("expected HTML".into());
    };
    assert!(html.contains("This value is already taken."), "{html}");

    let name: String = sqlx::query_scalar("SELECT name FROM dups WHERE id = 1")
        .fetch_one(db.pool())
        .await?;
    assert_eq!(name, "kept");

    db.teardown().await;
    Ok(())
}

/// An enum column updates and inserts through the text cast.
#[tokio::test]
async fn enum_columns_write() -> Result<(), Box<dyn std::error::Error>> {
    let Some(db) = TestDb::setup().await else {
        return Ok(());
    };
    db.apply(
        "CREATE TYPE mood AS ENUM ('happy', 'sad');
         CREATE TABLE people (id bigint PRIMARY KEY, feeling mood NOT NULL);
         INSERT INTO people (id, feeling) VALUES (1, 'happy');",
    )
    .await?;
    let panel = connected_panel(&db).await?;
    let (cookie, token) = csrf_pair(&panel).await?;

    let response = panel
        .handle(post_form(
            "/people/1",
            &cookie,
            &[("_csrf", &token), ("f_feeling", "sad")],
        ))
        .await?;
    assert_eq!(response.status, StatusCode::SEE_OTHER);
    let feeling: String = sqlx::query_scalar("SELECT feeling::text FROM people WHERE id = 1")
        .fetch_one(db.pool())
        .await?;
    assert_eq!(feeling, "sad");

    let response = panel
        .handle(post_form(
            "/people/new",
            &cookie,
            &[("_csrf", &token), ("f_id", "2"), ("f_feeling", "happy")],
        ))
        .await?;
    assert_eq!(response.status, StatusCode::SEE_OTHER);

    db.teardown().await;
    Ok(())
}

/// Constraint violations come back as the same form: 400, a field message and
/// the submitted value kept.
#[tokio::test]
async fn constraint_errors_render_on_the_field() -> Result<(), Box<dyn std::error::Error>> {
    let Some(db) = TestDb::setup().await else {
        return Ok(());
    };
    db.apply(
        "CREATE TABLE accounts (
             id bigint PRIMARY KEY,
             email text NOT NULL UNIQUE
         );
         INSERT INTO accounts (id, email) VALUES (1, 'ada@example.com');",
    )
    .await?;
    let panel = connected_panel(&db).await?;
    let (cookie, token) = csrf_pair(&panel).await?;

    let response = panel
        .handle(post_form(
            "/accounts/new",
            &cookie,
            &[
                ("_csrf", &token),
                ("f_id", "2"),
                ("f_email", "ada@example.com"),
            ],
        ))
        .await?;
    assert_eq!(response.status, StatusCode::BAD_REQUEST);
    let ResponseBody::Html(html) = &response.body else {
        return Err("expected HTML".into());
    };
    assert!(html.contains("This value is already taken."), "{html}");
    assert!(
        html.contains("ada@example.com"),
        "the submitted value is kept: {html}"
    );

    let response = panel
        .handle(post_form(
            "/accounts/new",
            &cookie,
            &[("_csrf", &token), ("f_id", "3"), ("n_email", "1")],
        ))
        .await?;
    assert_eq!(response.status, StatusCode::BAD_REQUEST);
    let ResponseBody::Html(html) = &response.body else {
        return Err("expected HTML".into());
    };
    assert!(html.contains("This field is required."), "{html}");

    db.teardown().await;
    Ok(())
}

/// A foreign-key violation names the child FK column.
#[tokio::test]
async fn foreign_key_violation_names_the_child_column() -> Result<(), Box<dyn std::error::Error>> {
    let Some(db) = TestDb::setup().await else {
        return Ok(());
    };
    db.apply(
        "CREATE TABLE parents (id bigint PRIMARY KEY);
         CREATE TABLE children (
             id bigint PRIMARY KEY,
             parent_id bigint REFERENCES parents (id)
         );",
    )
    .await?;
    let panel = connected_panel(&db).await?;
    let (cookie, token) = csrf_pair(&panel).await?;

    let response = panel
        .handle(post_form(
            "/children/new",
            &cookie,
            &[("_csrf", &token), ("f_id", "1"), ("f_parent_id", "99")],
        ))
        .await?;
    assert_eq!(response.status, StatusCode::BAD_REQUEST);
    let ResponseBody::Html(html) = &response.body else {
        return Err("expected HTML".into());
    };
    assert!(html.contains("No matching parent record."), "{html}");

    db.teardown().await;
    Ok(())
}

/// The list page is a real vertical slice: HTTP -> graph -> SQL -> rows -> HTML.
#[tokio::test]
async fn list_page_renders_rows_over_http() -> Result<(), Box<dyn std::error::Error>> {
    let Some(db) = TestDb::setup().await else {
        return Ok(());
    };
    db.apply(
        "CREATE TABLE gadgets (id bigint PRIMARY KEY, name text NOT NULL);
         INSERT INTO gadgets (id, name) VALUES (1, 'alpha'), (2, 'beta'), (3, 'gamma');",
    )
    .await?;
    let panel = connected_panel(&db).await?;

    let html = page_html(&panel, "/gadgets", None).await?;
    assert!(html.contains("3 rows"), "{html}");
    assert!(html.contains("alpha") && html.contains("gamma"), "{html}");
    assert!(html.contains("aria-current=\"page\""), "{html}");
    assert!(
        !html.contains("class=\"pagination\""),
        "one page, no widget"
    );

    db.teardown().await;
    Ok(())
}

/// A big planner estimate renders the approximate label instead of COUNT(*).
#[tokio::test]
async fn list_count_is_approximate_for_big_estimates() -> Result<(), Box<dyn std::error::Error>> {
    let Some(db) = TestDb::setup().await else {
        return Ok(());
    };
    db.apply(
        "CREATE TABLE big (id bigint PRIMARY KEY, name text NOT NULL);
         INSERT INTO big (id, name) VALUES (1, 'only'), (2, 'two');
         UPDATE pg_class SET reltuples = 200000 WHERE oid = 'big'::regclass;",
    )
    .await?;
    let panel = connected_panel(&db).await?;

    let html = page_html(&panel, "/big", None).await?;
    assert!(html.contains("~200000 rows"), "{html}");
    assert!(html.contains("only"), "the rows still render: {html}");

    db.teardown().await;
    Ok(())
}

/// An empty table and a filtered-empty page use their two documented bodies.
#[tokio::test]
async fn empty_states_use_the_documented_copy() -> Result<(), Box<dyn std::error::Error>> {
    let Some(db) = TestDb::setup().await else {
        return Ok(());
    };
    db.apply(
        "CREATE TABLE blanks (id bigint PRIMARY KEY, name text NOT NULL);
         INSERT INTO blanks (id, name) VALUES (1, 'one');",
    )
    .await?;
    let panel = connected_panel(&db).await?;

    let empty = page_html(&panel, "/blanks", Some("page=5")).await?;
    assert!(empty.contains("No rows found"), "{empty}");
    assert!(!empty.contains("This table is empty."), "{empty}");
    assert!(empty.contains("Page 5 is past the last page"), "{empty}");
    assert!(empty.contains("Back to page 1"), "{empty}");

    let filtered = page_html(&panel, "/blanks", Some("q=zzz")).await?;
    assert!(
        filtered.contains("No rows match your search or filters. Clear them to see every row."),
        "{filtered}"
    );

    db.teardown().await;
    Ok(())
}

/// Pagination links keep the whole query string and only move the page.
#[tokio::test]
async fn pagination_links_follow_the_url_state() -> Result<(), Box<dyn std::error::Error>> {
    let Some(db) = TestDb::setup().await else {
        return Ok(());
    };
    db.apply(
        "CREATE TABLE many (id bigint PRIMARY KEY, name text NOT NULL);
         INSERT INTO many (id, name) SELECT n, 'row' FROM generate_series(1, 30) AS n;",
    )
    .await?;
    let panel = connected_panel(&db).await?;

    let first = page_html(&panel, "/many", Some("per_page=10")).await?;
    assert!(first.contains("30 rows"), "{first}");
    assert!(first.contains("page=2"), "{first}");
    assert!(first.contains("aria-disabled=\"true\">Previous"), "{first}");

    let second = page_html(&panel, "/many", Some("per_page=10&page=2")).await?;
    assert!(second.contains("page=3"), "{second}");
    assert!(second.contains("page=1"), "{second}");

    db.teardown().await;
    Ok(())
}

/// A view without a primary key lists fine (the sort falls back to its first
/// column).
#[tokio::test]
async fn view_without_primary_key_lists() -> Result<(), Box<dyn std::error::Error>> {
    let Some(db) = TestDb::setup().await else {
        return Ok(());
    };
    db.apply(
        "CREATE TABLE source (id bigint PRIMARY KEY, name text NOT NULL);
         INSERT INTO source (id, name) VALUES (1, 'visible');
         CREATE VIEW source_view AS SELECT name FROM source;",
    )
    .await?;
    let panel = connected_panel(&db).await?;

    let html = page_html(&panel, "/source_view", None).await?;
    assert!(html.contains("visible"), "{html}");

    db.teardown().await;
    Ok(())
}

/// A deep page switches to keyset and the response states the mode.
#[tokio::test]
async fn deep_page_uses_keyset() -> Result<(), Box<dyn std::error::Error>> {
    let Some(db) = TestDb::setup().await else {
        return Ok(());
    };
    db.apply(
        "CREATE TABLE many (id bigint PRIMARY KEY, name text NOT NULL);
         INSERT INTO many (id, name) SELECT n, 'row' FROM generate_series(1, 10050) AS n;",
    )
    .await?;
    let panel = connected_panel(&db).await?;

    let html = page_html(&panel, "/many", Some("page=101&per_page=100")).await?;
    assert!(html.contains("keyset mode"), "{html}");
    assert!(
        html.contains("after="),
        "the next hop carries a cursor: {html}"
    );

    db.teardown().await;
    Ok(())
}

/// A NULL-filled sort column loses no row at the keyset boundary: the page
/// matches PostgreSQL's own `ORDER BY ... NULLS LAST` window exactly.
#[tokio::test]
async fn keyset_keeps_null_rows_across_the_boundary() -> Result<(), Box<dyn std::error::Error>> {
    let Some(db) = TestDb::setup().await else {
        return Ok(());
    };
    db.apply(
        "CREATE TABLE scored (id bigint PRIMARY KEY, score integer);
         INSERT INTO scored (id, score)
             SELECT n, CASE WHEN n % 7 = 0 THEN NULL ELSE (n % 13) END
             FROM generate_series(1, 10150) AS n;",
    )
    .await?;
    let panel = connected_panel(&db).await?;

    let html = page_html(&panel, "/scored", Some("page=101&per_page=100&sort=score")).await?;
    let expected: Vec<i64> = sqlx::query_scalar(
        "SELECT id FROM scored ORDER BY score ASC NULLS LAST, id ASC OFFSET 10000 LIMIT 100",
    )
    .fetch_all(db.pool())
    .await?;
    assert_eq!(expected.len(), 100);
    for id in expected {
        let label = format!("Open scored record {id}");
        assert_eq!(html.matches(&label).count(), 1, "row {id} must appear once");
    }

    db.teardown().await;
    Ok(())
}

/// A hostile database value renders escaped inside the page.
#[tokio::test]
async fn hostile_db_values_render_escaped() -> Result<(), Box<dyn std::error::Error>> {
    let Some(db) = TestDb::setup().await else {
        return Ok(());
    };
    db.apply(
        "CREATE TABLE payloads (id bigint PRIMARY KEY, body text NOT NULL);
         INSERT INTO payloads (id, body) VALUES (1, '<script>alert(1)</script>');",
    )
    .await?;
    let panel = connected_panel(&db).await?;

    let html = page_html(&panel, "/payloads", None).await?;
    assert!(!html.contains("<script>alert(1)</script>"), "{html}");
    assert!(html.contains("&#60;script&#62;"), "{html}");

    db.teardown().await;
    Ok(())
}
