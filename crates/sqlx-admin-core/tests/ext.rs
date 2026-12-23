//! The layered write API of row actions, proven against PostgreSQL.
//!
//! The DB-backed tests need PostgreSQL (the compose service in the repository
//! root):
//!
//! ```text
//! docker compose up -d
//! DATABASE_URL=postgres://postgres:postgres@localhost:5433/postgres \
//!     cargo test -p sqlx-admin-core --test ext
//! ```
//!
//! Without `DATABASE_URL` the tests skip cleanly.

mod support;

use http::{HeaderMap, Method, StatusCode};
use sqlx_admin_core::{
    AdminActor, AdminConfig, AdminError, AdminPanel, AdminRequest, AdminResponse, ResponseBody,
    ext::{ActionContext, RowAction},
    form::{FieldValue, FormField},
    query::write::WriteError,
};
use support::TestDb;

/// The fixture every test starts from: one writable row with a maskable column.
const FIXTURE: &str = "
CREATE TABLE gadgets (id bigint PRIMARY KEY, name text NOT NULL, secret text);
INSERT INTO gadgets (id, name, secret) VALUES (1, 'original', 'original-secret');
";

/// Builds a minimal owned request for `method` + `path`.
fn request(method: Method, path: &str) -> AdminRequest {
    AdminRequest::new(method, path, None, HeaderMap::new(), Vec::new(), None)
}

/// Connects a panel to the test schema with `config`.
async fn connected_panel(
    db: &TestDb,
    config: AdminConfig,
) -> Result<AdminPanel, Box<dyn std::error::Error>> {
    let config = config.allowed_schemas(vec![db.schema().to_owned()]);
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

/// Maps a write failure into the handler's typed error.
fn into_admin(error: WriteError) -> AdminError {
    match error {
        WriteError::Admin(error) => error,
        WriteError::Constraint(messages) => AdminError::BadRequest {
            message: format!("constraint: {messages:?}"),
        },
    }
}

/// The current `name` of row 1.
async fn stored_name(db: &TestDb) -> Result<String, sqlx::Error> {
    sqlx::query_scalar("SELECT name FROM gadgets WHERE id = 1")
        .fetch_one(db.pool())
        .await
}

/// The status of a dispatcher answer: the response's, or the error's.
fn status_of(response: Result<AdminResponse, AdminError>) -> StatusCode {
    match response {
        Ok(response) => response.status,
        Err(error) => error.into_response().status,
    }
}

/// A GET action handler that tries to write.
async fn write_from_get(ctx: ActionContext) -> Result<AdminResponse, AdminError> {
    ctx.write(|tx| {
        Box::pin(async move {
            sqlx::query("UPDATE gadgets SET name = 'leaked' WHERE id = 1")
                .execute(&mut **tx)
                .await?;
            Ok(())
        })
    })
    .await?;
    Ok(ctx.redirect_to_row())
}

/// `ctx.write` commits on `Ok` and rolls the update back on `Err`.
#[tokio::test]
async fn write_commits_on_ok_and_rolls_back_on_err() -> Result<(), Box<dyn std::error::Error>> {
    let Some(db) = TestDb::setup().await else {
        return Ok(());
    };
    db.apply(FIXTURE).await?;
    let panel = connected_panel(
        &db,
        AdminConfig::default()
            .row_action(
                RowAction::new("gadgets", "write-commit", "Commit", |ctx| async move {
                    ctx.write(|tx| {
                        Box::pin(async move {
                            sqlx::query("UPDATE gadgets SET name = 'committed' WHERE id = 1")
                                .execute(&mut **tx)
                                .await?;
                            Ok(())
                        })
                    })
                    .await?;
                    Ok(ctx.redirect_to_row())
                })
                .post(),
            )
            .row_action(
                RowAction::new("gadgets", "write-abort", "Abort", |ctx| async move {
                    ctx.write(|tx| {
                        Box::pin(async move {
                            sqlx::query("UPDATE gadgets SET name = 'aborted' WHERE id = 1")
                                .execute(&mut **tx)
                                .await?;
                            Err::<(), AdminError>(AdminError::BadRequest {
                                message: "aborted on purpose".to_owned(),
                            })
                        })
                    })
                    .await?;
                    Ok(ctx.redirect_to_row())
                })
                .post(),
            ),
    )
    .await?;
    let (cookie, token) = csrf_pair(&panel).await?;

    let response = panel
        .handle(post_form(
            "/gadgets/1/actions/write-commit",
            &cookie,
            &[("_csrf", &token)],
        ))
        .await?;
    assert_eq!(response.status, StatusCode::SEE_OTHER);
    assert_eq!(stored_name(&db).await?, "committed");

    let error = panel
        .handle(post_form(
            "/gadgets/1/actions/write-abort",
            &cookie,
            &[("_csrf", &token)],
        ))
        .await
        .unwrap_err();
    assert!(matches!(error, AdminError::BadRequest { .. }), "{error:?}");
    assert_eq!(
        stored_name(&db).await?,
        "committed",
        "the aborted update rolled back"
    );

    db.teardown().await;
    Ok(())
}

/// A GET action cannot write: read-only rejects first, the method gate second.
#[tokio::test]
async fn a_get_action_cannot_write() -> Result<(), Box<dyn std::error::Error>> {
    let Some(db) = TestDb::setup().await else {
        return Ok(());
    };
    db.apply(FIXTURE).await?;

    // Read-only: the helper returns ReadOnly even from a GET action.
    let read_only = connected_panel(
        &db,
        AdminConfig::default()
            .read_only(true)
            .row_action(RowAction::new(
                "gadgets",
                "get-write",
                "Write",
                write_from_get,
            )),
    )
    .await?;
    let response = read_only
        .handle(request(Method::GET, "/gadgets/1/actions/get-write"))
        .await;
    assert_eq!(status_of(response), StatusCode::FORBIDDEN);
    assert_eq!(stored_name(&db).await?, "original");

    // Writable: the same GET action is refused by the POST-only gate.
    let writable = connected_panel(
        &db,
        AdminConfig::default().row_action(RowAction::new(
            "gadgets",
            "get-write",
            "Write",
            write_from_get,
        )),
    )
    .await?;
    let response = writable
        .handle(request(Method::GET, "/gadgets/1/actions/get-write"))
        .await;
    assert_eq!(status_of(response), StatusCode::METHOD_NOT_ALLOWED);
    assert_eq!(stored_name(&db).await?, "original");

    db.teardown().await;
    Ok(())
}

/// A typed create writes the row and exactly one attributed audit row.
#[tokio::test]
async fn typed_create_writes_one_attributed_audit_row() -> Result<(), Box<dyn std::error::Error>> {
    let Some(db) = TestDb::setup().await else {
        return Ok(());
    };
    db.apply(FIXTURE).await?;
    let panel = connected_panel(
        &db,
        AdminConfig::default().row_action(
            RowAction::new("gadgets", "typed-create", "Create", |ctx| async move {
                let fields = ctx.form_fields();
                let values = ctx.parse_form(&fields)?;
                ctx.create(&fields, &values).await.map_err(into_admin)?;
                Ok(ctx.redirect_to_list())
            })
            .post(),
        ),
    )
    .await?;
    let (cookie, token) = csrf_pair(&panel).await?;

    let mut create = post_form(
        "/gadgets/1/actions/typed-create",
        &cookie,
        &[("_csrf", &token), ("f_id", "2"), ("f_name", "created")],
    );
    create.actor = Some(AdminActor::new("ada"));
    let response = panel.handle(create).await?;
    assert_eq!(response.status, StatusCode::SEE_OTHER);

    let count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM gadgets WHERE id = 2 AND name = 'created'")
            .fetch_one(db.pool())
            .await?;
    assert_eq!(count, 1);

    let audit_count: i64 = sqlx::query_scalar("SELECT count(*) FROM _admin_audit_logs")
        .fetch_one(db.pool())
        .await?;
    assert_eq!(audit_count, 1);
    let (actor, action, record_pk): (Option<String>, String, String) =
        sqlx::query_as("SELECT actor_id, action, record_pk FROM _admin_audit_logs")
            .fetch_one(db.pool())
            .await?;
    assert_eq!(actor.as_deref(), Some("ada"));
    assert_eq!(action, "create");
    assert_eq!(record_pk, "2");

    db.teardown().await;
    Ok(())
}

/// The typed update refuses a masked column and leaves the value untouched.
#[tokio::test]
async fn masked_update_is_rejected() -> Result<(), Box<dyn std::error::Error>> {
    let Some(db) = TestDb::setup().await else {
        return Ok(());
    };
    db.apply(FIXTURE).await?;
    let panel = connected_panel(
        &db,
        AdminConfig::default()
            .mask_columns(vec![("gadgets".to_owned(), "secret".to_owned())])
            .row_action(
                RowAction::new("gadgets", "masked-update", "Update", |ctx| async move {
                    let fields = ctx.form_fields();
                    let values = ctx.parse_form(&fields)?;
                    ctx.update(ctx.primary_key(), &fields, &values)
                        .await
                        .map_err(into_admin)?;
                    Ok(ctx.redirect_to_row())
                })
                .post(),
            ),
    )
    .await?;
    let (cookie, token) = csrf_pair(&panel).await?;

    let error = panel
        .handle(post_form(
            "/gadgets/1/actions/masked-update",
            &cookie,
            &[("_csrf", &token), ("f_secret", "changed")],
        ))
        .await
        .unwrap_err();
    assert!(matches!(error, AdminError::MaskedColumn), "{error:?}");
    let secret: Option<String> = sqlx::query_scalar("SELECT secret FROM gadgets WHERE id = 1")
        .fetch_one(db.pool())
        .await?;
    assert_eq!(secret.as_deref(), Some("original-secret"));

    db.teardown().await;
    Ok(())
}

/// The form API round-trips the tri-state values and prefills from the record.
#[tokio::test]
async fn form_round_trip() -> Result<(), Box<dyn std::error::Error>> {
    let Some(db) = TestDb::setup().await else {
        return Ok(());
    };
    db.apply(FIXTURE).await?;
    let panel = connected_panel(
        &db,
        AdminConfig::default().row_action(
            RowAction::new("gadgets", "form-round-trip", "Form", |ctx| async move {
                let fields = ctx.form_fields();
                let names: Vec<&str> = fields.iter().map(FormField::name).collect();
                assert_eq!(names, ["id", "name", "secret"]);
                let values = ctx.parse_form(&fields)?;
                assert_eq!(values.get(1), Some(&FieldValue::Value("x".to_owned())));
                assert_eq!(values.get(2), Some(&FieldValue::Missing));
                let prefilled = ctx.record_fields().await?;
                assert_eq!(
                    prefilled.get(1).map(FormField::value_text),
                    Some("original")
                );
                Ok(ctx.redirect_to_row())
            })
            .post(),
        ),
    )
    .await?;
    let (cookie, token) = csrf_pair(&panel).await?;

    let response = panel
        .handle(post_form(
            "/gadgets/1/actions/form-round-trip",
            &cookie,
            &[("_csrf", &token), ("f_name", "x")],
        ))
        .await?;
    assert_eq!(response.status, StatusCode::SEE_OTHER);

    db.teardown().await;
    Ok(())
}

/// `ctx.audit` writes one attributed row with the masked placeholder.
#[tokio::test]
async fn audit_helper_writes_one_attributed_masked_row() -> Result<(), Box<dyn std::error::Error>> {
    let Some(db) = TestDb::setup().await else {
        return Ok(());
    };
    db.apply(FIXTURE).await?;
    let panel = connected_panel(
        &db,
        AdminConfig::default()
            .mask_columns(vec![("gadgets".to_owned(), "secret".to_owned())])
            .row_action(
                RowAction::new("gadgets", "audit-helper", "Audit", |ctx| async move {
                    // The write closure cannot move `ctx` while `write`
                    // borrows it, so the audit row is written through a clone.
                    let audit_context = ctx.clone();
                    ctx.write(move |tx| {
                        Box::pin(async move {
                            let after = serde_json::json!({
                                "name": "after",
                                "secret": "SENTINEL_AUDIT_SECRET",
                            });
                            audit_context.audit(tx, "refund", None, Some(after)).await?;
                            Ok(())
                        })
                    })
                    .await?;
                    Ok(ctx.redirect_to_list())
                })
                .post(),
            ),
    )
    .await?;
    let (cookie, token) = csrf_pair(&panel).await?;

    let mut audit = post_form(
        "/gadgets/1/actions/audit-helper",
        &cookie,
        &[("_csrf", &token)],
    );
    audit.actor = Some(AdminActor::new("ada"));
    let response = panel.handle(audit).await?;
    assert_eq!(response.status, StatusCode::SEE_OTHER);

    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM _admin_audit_logs")
        .fetch_one(db.pool())
        .await?;
    assert_eq!(count, 1);
    let (actor, action, after): (Option<String>, String, serde_json::Value) =
        sqlx::query_as("SELECT actor_id, action, after_json FROM _admin_audit_logs")
            .fetch_one(db.pool())
            .await?;
    assert_eq!(actor.as_deref(), Some("ada"));
    assert_eq!(action, "refund");
    let after_text = after.to_string();
    assert!(after_text.contains("********"), "{after_text}");
    assert!(
        !after_text.contains("SENTINEL_AUDIT_SECRET"),
        "{after_text}"
    );

    db.teardown().await;
    Ok(())
}

/// `ctx.write_owned` leaves commit to the closure: a dropped transaction
/// rolls back, an explicit commit persists.
#[tokio::test]
async fn write_owned_commits_manually() -> Result<(), Box<dyn std::error::Error>> {
    let Some(db) = TestDb::setup().await else {
        return Ok(());
    };
    db.apply(FIXTURE).await?;
    let panel = connected_panel(
        &db,
        AdminConfig::default()
            .row_action(
                RowAction::new("gadgets", "write-owned-drop", "Drop", |ctx| async move {
                    ctx.write_owned(|mut tx| async move {
                        sqlx::query("UPDATE gadgets SET name = 'dropped' WHERE id = 1")
                            .execute(&mut *tx)
                            .await?;
                        Ok(())
                    })
                    .await?;
                    Ok(ctx.redirect_to_list())
                })
                .post(),
            )
            .row_action(
                RowAction::new(
                    "gadgets",
                    "write-owned-commit",
                    "Commit",
                    |ctx| async move {
                        ctx.write_owned(|mut tx| async move {
                            sqlx::query("UPDATE gadgets SET name = 'owned' WHERE id = 1")
                                .execute(&mut *tx)
                                .await?;
                            tx.commit().await.map_err(AdminError::from)
                        })
                        .await?;
                        Ok(ctx.redirect_to_list())
                    },
                )
                .post(),
            ),
    )
    .await?;
    let (cookie, token) = csrf_pair(&panel).await?;

    panel
        .handle(post_form(
            "/gadgets/1/actions/write-owned-drop",
            &cookie,
            &[("_csrf", &token)],
        ))
        .await?;
    assert_eq!(stored_name(&db).await?, "original", "no commit, no change");

    panel
        .handle(post_form(
            "/gadgets/1/actions/write-owned-commit",
            &cookie,
            &[("_csrf", &token)],
        ))
        .await?;
    assert_eq!(
        stored_name(&db).await?,
        "owned",
        "the manual commit persisted"
    );

    db.teardown().await;
    Ok(())
}
