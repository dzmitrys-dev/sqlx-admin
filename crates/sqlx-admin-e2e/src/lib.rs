//! Shared end-to-end HTTP harness for the `sqlx-admin` adapters.
//!
//! One request table ([`cases`]) runs unchanged against every adapter under
//! every mount prefix ([`mount_prefixes`]), and each adapter's normalized
//! response ([`Observed`]) is compared with the oracle:
//! [`AdminPanel::handle`](sqlx_admin_core::AdminPanel::handle) called directly
//! on the equivalent [`AdminRequest`]
//! ([`core_response`]). No network, no live server, no PostgreSQL - parity is
//! proven in process (D-05, D-06).

// axum/tower use http 1.x while actix-web/actix-http still use http 0.2; both
// majors are inside the workspace graph and are a documented skip in deny.toml.
#![allow(clippy::multiple_crate_versions)]

use http::{
    HeaderMap, Method,
    header::{ALLOW, CONTENT_TYPE, LOCATION},
};
use sqlx::PgPool;
use sqlx_admin_core::{
    AdminConfig, AdminError, AdminPanel, AdminRequest, AdminResponse,
    ext::{BulkAction, CustomView, FieldRenderer, Html, RowAction, Widget},
};

/// One request in the shared table, expressed relative to the mount point.
#[derive(Debug, Clone)]
pub struct Case {
    /// The HTTP method.
    pub method: Method,
    /// The request path relative to the mount, starting with `/`.
    pub path: &'static str,
    /// The raw request body.
    pub body: &'static [u8],
}

/// One `GET` case with an empty body.
fn get(path: &'static str) -> Case {
    Case {
        method: Method::GET,
        path,
        body: b"",
    }
}

/// One `POST` case carrying `body`.
fn post(path: &'static str, body: &'static [u8]) -> Case {
    Case {
        method: Method::POST,
        path,
        body,
    }
}

/// One `HEAD` case with an empty body.
fn head(path: &'static str) -> Case {
    Case {
        method: Method::HEAD,
        path,
        body: b"",
    }
}

/// One `OPTIONS` case with an empty body.
fn options(path: &'static str) -> Case {
    Case {
        method: Method::OPTIONS,
        path,
        body: b"",
    }
}

/// The extension registrations every panel in this suite shares.
///
/// The oracle and both adapters build their panels from this one config, so a
/// divergence between them cannot hide behind different registrations. Every
/// surface here renders without extra setup: a custom view, a danger `POST`
/// row action, a bulk action, a no-database widget and a field renderer.
#[must_use]
pub fn extension_config() -> AdminConfig {
    AdminConfig::new()
        .custom_view(CustomView::new("reports", "Reports", |ctx| async move {
            ctx.page("<p>reports</p>")
        }))
        .row_action(
            RowAction::new("users", "refund", "Refund", |ctx| async move {
                Ok(ctx.redirect_to_row())
            })
            .post()
            .danger()
            .confirm("Refund?"),
        )
        .bulk_action(BulkAction::new(
            "users",
            "archive",
            "Archive",
            |ctx| async move { Ok(ctx.redirect_to_list()) },
        ))
        .dashboard_widget(Widget::link("Docs", "Extension guide", "/docs"))
        .field_renderer(FieldRenderer::new("users", "name", |cell, _table| {
            Html::text(format!("name: {cell}"))
        }))
}

/// The mount prefixes every case runs under.
///
/// Callers normalize each prefix through
/// [`AdminConfig::base_path`](sqlx_admin_core::AdminConfig::base_path) before
/// building a URL: `"/admin/"` collapses to `"/admin"`, so the last entry
/// proves the normalization instead of accidentally requesting
/// `"/admin//users"`.
#[must_use]
pub fn mount_prefixes() -> [&'static str; 4] {
    ["", "/admin", "/internal/db", "/admin/"]
}

/// The shared request table: the D-07 parity matrix.
///
/// Eight routes, an encoded slash, a query, a wrong method, a route that
/// accepts POST, three non-canonical redirects, a malformed escape, an
/// unknown path, the custom-view and row-action routes, HEAD and OPTIONS. No
/// expected answer is ever hardcoded here: [`core_response`] is the oracle,
/// and both frameworks run this table unchanged - no case is filtered,
/// skipped or reordered per adapter.
#[must_use]
pub fn cases() -> Vec<Case> {
    vec![
        // The eight documented routes: recognized, not yet implemented (501).
        get("/"),
        get("/assets/css/app.css"),
        get("/users"),
        get("/users/new"),
        get("/users/42"),
        get("/api/fk-lookup/users"),
        get("/audit-logs"),
        get("/schema/refresh"),
        // An encoded slash stays one segment; a query is stripped by the parser.
        get("/users/a%2Fb"),
        get("/users?page=2"),
        // Wrong method (405 + Allow) and a route that accepts POST (501).
        post("/", b"{}"),
        post("/schema/refresh", b"{}"),
        // Non-canonical paths: 301 to the canonical form, the last one keeps
        // the query string the adapter delivers separately.
        get("/users/"),
        get("//users"),
        get("/users/?page=2"),
        // A malformed escape (400) and an unknown path (404).
        get("/users/%ZZ"),
        get("/nope/x/y/z"),
        // The extension surfaces run against the shared extension config: the
        // registered custom view renders, and get("/") above now carries the
        // registered widget grid.
        get("/views/reports"),
        get("/users/42/actions/inspect"),
        // No table in the graph: both adapters answer the same not-found page
        // for a row action, whatever the method. The POST-only 405 gate and
        // the CSRF gate are proven by the core panel tests
        // (`a_post_row_action_needs_the_post_method`, `a_post_row_action_requires_csrf`).
        get("/users/42/actions/refund"),
        post("/users/42/actions/refund", b""),
        // The bulk route is POST-only and the method gate runs before the
        // graph resolves: a GET answers 405 with Allow: POST on both adapters.
        get("/users/actions/archive"),
        // No table in the graph, so post reaches the same not-found page; the
        // bulk CSRF gate is proven by the core bulk tests added in 07-05.
        post("/users/actions/archive", b""),
        // HEAD is checked like GET; OPTIONS is 405 with the Allow list.
        head("/users"),
        options("/"),
    ]
}

/// The observable parts of one response that every adapter must agree on.
///
/// `PartialEq` lets a later test compare two adapters directly, and `Debug`
/// renders the diff when a comparison fails (D-06).
#[derive(Debug, PartialEq, Eq)]
pub struct Observed {
    /// The response status code.
    pub status: u16,
    /// The `Content-Type` header, when present and valid.
    pub content_type: Option<String>,
    /// The `Allow` header, when present and valid.
    pub allow: Option<String>,
    /// The `Location` header, when present and valid.
    pub location: Option<String>,
    /// The response body bytes.
    pub body: Vec<u8>,
}

impl Observed {
    /// Normalizes a core response into the comparable form.
    #[must_use]
    pub fn from_admin(response: AdminResponse) -> Self {
        let mut observed = Self {
            status: response.status.as_u16(),
            content_type: header(&response.headers, CONTENT_TYPE.as_str()),
            allow: header(&response.headers, ALLOW.as_str()),
            location: header(&response.headers, LOCATION.as_str()),
            body: response.body.into_bytes(),
        };
        observed.normalize_csrf();
        observed
    }

    /// Replaces the random CSRF token in an HTML body with a placeholder.
    ///
    /// Every panel issues a fresh token per browser, so two independent
    /// panels (adapter and oracle) render different values for identical
    /// behavior; the token itself is covered by core's CSRF tests.
    pub fn normalize_csrf(&mut self) {
        let Ok(text) = std::str::from_utf8(&self.body) else {
            return;
        };
        let mut normalized = text.to_owned();
        for marker in [
            "<meta name=\"csrf-token\" content=\"",
            "name=\"_csrf\" value=\"",
        ] {
            normalized = redact_after(&normalized, marker);
        }
        self.body = normalized.into_bytes();
    }

    /// Checks this adapter response against the core oracle for one case.
    ///
    /// Returns a diff message instead of panicking, so the caller decides how
    /// to report it; `base` and `case` identify the request in the message.
    pub async fn assert_matches_core(&self, base: &str, case: &Case) -> Result<(), String> {
        let expected = core_response(base, case).await;
        if self == &expected {
            Ok(())
        } else {
            Err(format!(
                "adapter diverged from core for {} {base}{}: observed {self:?}, expected {expected:?}",
                case.method, case.path
            ))
        }
    }
}

/// The DB-backed request table: real rows through a connected panel.
///
/// The fixture schema (see `tests/support`) has a table with an enum and an
/// FK, a composite-key table and a hostile-named table, so the cases exercise
/// the list, the detail by simple and composite key, an asset and a refresh.
#[must_use]
pub fn db_cases() -> Vec<Case> {
    vec![
        get("/"),
        get("/users"),
        get("/users?page=1&per_page=2&sort=name&dir=desc"),
        get("/users?q=ada&filter[feeling][contains]=hap"),
        get("/users/1"),
        get("/users/1/edit"),
        get("/orders/1~2"),
        get("/api/fk-lookup/teams?q=a"),
        get("/assets/css/admin.css"),
        get("/schema/refresh"),
        post("/schema/refresh", b""),
    ]
}

/// The oracle: dispatches `case` through [`AdminPanel::handle`] directly.
///
/// The request is built exactly like an adapter builds it - the path relative
/// to the mount, the raw query string split off at `?`, no headers and no body
/// beyond the case's - and errors are converted with
/// [`AdminError::into_response`](sqlx_admin_core::AdminError::into_response),
/// the same mapping the adapters use.
#[must_use]
pub async fn core_response(base: &str, case: &Case) -> Observed {
    let panel = AdminPanel::new(extension_config().base_path(base));
    response_for(&panel, case).await
}

/// The DB-backed oracle: a panel connected to `pool` (scoped to `schema`) at
/// `base`, dispatched like [`core_response`].
///
/// # Errors
///
/// Returns the introspection error when the fixture schema cannot be read.
pub async fn core_response_db(
    pool: &PgPool,
    schema: &str,
    base: &str,
    case: &Case,
) -> Result<Observed, AdminError> {
    let panel = AdminPanel::connect(
        extension_config()
            .base_path(base)
            .allowed_schemas(vec![schema.to_owned()]),
        pool.clone(),
    )
    .await?;
    Ok(response_for(&panel, case).await)
}

/// Dispatches one case through `panel` and normalizes the response.
async fn response_for(panel: &AdminPanel, case: &Case) -> Observed {
    let (path, query_string) = case
        .path
        .split_once('?')
        .map_or((case.path, None), |(path, query)| {
            (path, Some(query.to_owned()))
        });
    let request = AdminRequest::new(
        case.method.clone(),
        path,
        query_string,
        HeaderMap::new(),
        case.body.to_vec(),
        None,
    );
    let response = match panel.handle(request).await {
        Ok(response) => response,
        Err(error) => error.into_response(),
    };
    let mut observed = Observed::from_admin(response);
    // HTTP forbids a message body on a HEAD response; the server drops it, so
    // the oracle observes none either and status/headers stay comparable.
    if case.method == Method::HEAD {
        observed.body.clear();
    }
    observed
}

/// One header rendered as a string, when it is present and valid UTF-8.
fn header(headers: &HeaderMap, name: &str) -> Option<String> {
    headers
        .get(name)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned)
}

/// Replaces every quoted value that follows `marker` with the word TOKEN.
fn redact_after(text: &str, marker: &str) -> String {
    let mut result = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((before, tail)) = rest.split_once(marker) {
        result.push_str(before);
        result.push_str(marker);
        result.push_str("TOKEN");
        if let Some((_, after)) = tail.split_once('"') {
            result.push('"');
            rest = after;
        } else {
            rest = tail;
            break;
        }
    }
    result.push_str(rest);
    result
}
