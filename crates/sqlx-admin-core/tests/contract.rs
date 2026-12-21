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
async fn get_root_dispatches_dashboard_and_renders_an_empty_501() {
    let panel = AdminPanel::new(AdminConfig::default());

    let error = panel.handle(request(Method::GET, "/")).await.unwrap_err();
    assert!(matches!(
        error,
        AdminError::NotImplemented {
            route: Route::Dashboard
        }
    ));

    let response = error.into_response();
    assert_eq!(response.status, StatusCode::NOT_IMPLEMENTED);
    assert_eq!(response.body, ResponseBody::Empty);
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
        ("/", Route::Dashboard),
        (
            "/assets/css/app.css",
            Route::Asset {
                path: vec!["css".to_owned(), "app.css".to_owned()],
            },
        ),
        (
            "/users",
            Route::List {
                table: "users".to_owned(),
            },
        ),
        (
            "/users/new",
            Route::New {
                table: "users".to_owned(),
            },
        ),
        (
            "/users/42",
            Route::Row {
                table: "users".to_owned(),
                pk: "42".to_owned(),
            },
        ),
        (
            "/api/fk-lookup/users",
            Route::FkLookup {
                table: "users".to_owned(),
            },
        ),
        ("/audit-logs", Route::AuditLogs),
        ("/schema/refresh", Route::SchemaRefresh),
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
}

#[tokio::test]
async fn non_canonical_path_redirects_with_location() {
    let panel = AdminPanel::new(AdminConfig::default());

    let response = panel.handle(request(Method::GET, "/users/")).await.unwrap();
    assert_eq!(response.status, StatusCode::MOVED_PERMANENTLY);
    assert_eq!(response.headers.get(LOCATION).unwrap(), "/users");
    assert_eq!(response.body, ResponseBody::Empty);

    // The redirect target re-parses to a route, never to another redirect.
    let target = panel.handle(request(Method::GET, "/users")).await;
    assert!(matches!(
        target,
        Err(AdminError::NotImplemented {
            route: Route::List { .. }
        })
    ));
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
