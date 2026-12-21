//! End-to-end tracer test: one request through the public core API only.

// Same documented exception as the library: sqlx 0.9 brings two hashbrown
// majors into the dependency graph (see src/lib.rs).
#![allow(clippy::multiple_crate_versions)]

use http::{
    Method, StatusCode,
    header::{ALLOW, LOCATION},
};
use sqlx_admin_core::{AdminConfig, AdminError, AdminPanel, AdminRequest, ResponseBody, Route};

/// Builds a minimal owned request for `method` + `path`.
fn request(method: Method, path: &str) -> AdminRequest {
    AdminRequest {
        method,
        path: path.to_owned(),
        query_string: None,
        headers: http::HeaderMap::new(),
        cookies: Vec::new(),
        body_bytes: Vec::new(),
        actor: None,
    }
}

#[tokio::test]
async fn get_root_renders_the_dashboard() {
    let panel = AdminPanel::new(AdminConfig::default());

    let response = panel
        .handle(request(Method::GET, "/"))
        .await
        .expect("the dashboard renders");
    assert_eq!(response.status, StatusCode::OK);
    assert!(matches!(
        &response.body,
        ResponseBody::Html(html) if html.contains("No tables in the allowed schemas.")
    ));
}

#[tokio::test]
async fn unknown_path_maps_to_404() {
    let panel = AdminPanel::new(AdminConfig::default());

    let error = panel
        .handle(request(Method::GET, "/no-such-page/1/2"))
        .await
        .unwrap_err();
    assert!(matches!(error, AdminError::NotFound { .. }));

    let response = error.into_response();
    assert_eq!(response.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn wrong_method_maps_to_405_with_allow_header() {
    let panel = AdminPanel::new(AdminConfig::default());

    let error = panel.handle(request(Method::POST, "/")).await.unwrap_err();
    assert!(matches!(error, AdminError::MethodNotAllowed { .. }));

    let response = error.into_response();
    assert_eq!(response.status, StatusCode::METHOD_NOT_ALLOWED);
    let allow = response.headers.get(ALLOW).unwrap().to_str().unwrap();
    assert_eq!(allow, "GET");
}

#[tokio::test]
async fn every_documented_route_answers_501() {
    let panel = AdminPanel::new(AdminConfig::default());

    let cases = [
        (
            "/api/fk-lookup/users",
            Route::FkLookup {
                table: "users".to_owned(),
            },
        ),
        ("/audit-logs", Route::AuditLogs),
    ];

    for (path, expected) in cases {
        let error = panel.handle(request(Method::GET, path)).await.unwrap_err();
        assert!(
            matches!(&error, AdminError::NotImplemented { route } if *route == expected),
            "{path} did not reach the dispatcher: {error:?}"
        );
        let response = error.into_response();
        assert_eq!(response.status, StatusCode::NOT_IMPLEMENTED, "{path}");
        assert_eq!(response.body, ResponseBody::Empty, "{path}");
    }

    // Table routes resolve through the graph first: an empty graph owns no
    // name, so they render the 404 error page - never 501, never SQL.
    for path in ["/users", "/users/new", "/users/42"] {
        let response = panel
            .handle(request(Method::GET, path))
            .await
            .expect("the error page renders");
        assert_eq!(response.status, StatusCode::NOT_FOUND, "{path}");
        assert!(
            matches!(&response.body, ResponseBody::Html(html) if html.contains("not found")),
            "{path}"
        );
    }

    // /schema/refresh has a real handler: without a pool it renders the
    // refresh error page with a 500, never a 501.
    for method in [Method::GET, Method::POST] {
        let response = panel
            .handle(request(method, "/schema/refresh"))
            .await
            .expect("the refresh handler renders its error page");
        assert_eq!(response.status, StatusCode::INTERNAL_SERVER_ERROR);
        assert!(matches!(
            &response.body,
            ResponseBody::Html(html) if html.contains("Schema refresh failed")
        ));
    }

    // The embedded asset map answers the documented stylesheet and 404s a miss.
    let asset = panel
        .handle(request(Method::GET, "/assets/css/admin.css"))
        .await
        .unwrap();
    assert_eq!(asset.status, StatusCode::OK);
    let missing = panel
        .handle(request(Method::GET, "/assets/css/app.css"))
        .await
        .unwrap_err();
    assert!(matches!(missing, AdminError::NotFound { .. }));
}

#[tokio::test]
async fn non_canonical_path_redirects_with_location() {
    let panel = AdminPanel::new(AdminConfig::default());

    let response = panel.handle(request(Method::GET, "/users/")).await.unwrap();
    assert_eq!(response.status, StatusCode::MOVED_PERMANENTLY);
    assert_eq!(response.headers.get(LOCATION).unwrap(), "/users");
    assert_eq!(response.body, ResponseBody::Empty);

    // The redirect target re-parses to a route, never to another redirect:
    // with an empty graph the table route renders the 404 error page.
    let target = panel.handle(request(Method::GET, "/users")).await;
    assert!(matches!(target, Ok(response) if response.status == StatusCode::NOT_FOUND));
}

#[tokio::test]
async fn malformed_path_is_a_typed_400() {
    let panel = AdminPanel::new(AdminConfig::default());

    let error = panel
        .handle(request(Method::GET, "/users/%ZZ"))
        .await
        .unwrap_err();
    assert!(matches!(&error, AdminError::BadRequest { .. }));

    let response = error.into_response();
    assert_eq!(response.status, StatusCode::BAD_REQUEST);
}
