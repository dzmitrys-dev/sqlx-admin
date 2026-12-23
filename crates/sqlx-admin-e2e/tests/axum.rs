//! Axum 0.8 side of the shared parity suite: the same table as core.

// axum/tower use http 1.x while actix-web/actix-http still use http 0.2; both
// majors are inside this test's graph and are a documented skip in deny.toml.
#![allow(clippy::multiple_crate_versions)]

mod support;

use std::error::Error;

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{
        HeaderMap, Request,
        header::{ALLOW, CONTENT_TYPE, LOCATION},
    },
};
use sqlx_admin_axum::AdminPanelAxumExt;
use sqlx_admin_core::{AdminConfig, AdminPanel};
use sqlx_admin_e2e::{Case, Observed, cases, core_response_db, db_cases, mount_prefixes};
use support::TestDb;
use tower::ServiceExt;

/// A panel with the shared extension configuration; the adapter rewrites its
/// base path.
fn panel() -> AdminPanel {
    AdminPanel::new(sqlx_admin_e2e::extension_config())
}

/// One header rendered as a string, when it is present and valid UTF-8.
fn header(headers: &HeaderMap, name: &str) -> Option<String> {
    headers
        .get(name)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned)
}

/// Runs one case through the mounted router and normalizes the native response.
async fn send(router: &Router, case: &Case, base: &str) -> Result<Observed, Box<dyn Error>> {
    let request = Request::builder()
        .method(case.method.clone())
        .uri(format!("{base}{}", case.path))
        .body(Body::from(case.body.to_vec()))?;
    let response = router.clone().oneshot(request).await?;
    let status = response.status().as_u16();
    let headers = response.headers().clone();
    let body = to_bytes(response.into_body(), usize::MAX).await?.to_vec();
    let mut observed = Observed {
        status,
        content_type: header(&headers, CONTENT_TYPE.as_str()),
        allow: header(&headers, ALLOW.as_str()),
        location: header(&headers, LOCATION.as_str()),
        body,
    };
    observed.normalize_csrf();
    Ok(observed)
}

#[tokio::test]
async fn axum_matches_core_for_every_case_and_prefix() -> Result<(), Box<dyn Error>> {
    for prefix in mount_prefixes() {
        // URLs are built from the NORMALIZED prefix, so "/admin/" is mounted
        // and requested exactly like "/admin" (never "/admin//users").
        let config = AdminConfig::new().base_path(prefix);
        let base = config.base_path_value();
        let router = panel().into_axum_router(base);
        for case in cases() {
            let observed = send(&router, &case, base).await?;
            observed.assert_matches_core(base, &case).await?;
        }
    }
    Ok(())
}

#[tokio::test]
async fn axum_matches_core_for_every_db_case_and_prefix() -> Result<(), Box<dyn Error>> {
    let Some(db) = TestDb::setup().await else {
        return Ok(());
    };
    for prefix in mount_prefixes() {
        let config = sqlx_admin_e2e::extension_config()
            .base_path(prefix)
            .allowed_schemas(vec![db.schema().to_owned()]);
        let base = config.base_path_value().to_owned();
        let panel = AdminPanel::connect(config, db.pool().clone()).await?;
        let router = panel.into_axum_router(&base);
        for case in db_cases() {
            let observed = send(&router, &case, &base).await?;
            let expected = core_response_db(db.pool(), db.schema(), &base, &case).await?;
            assert_eq!(
                observed, expected,
                "axum != core for {} {base}{}",
                case.method, case.path
            );
        }
    }
    db.teardown().await;
    Ok(())
}
