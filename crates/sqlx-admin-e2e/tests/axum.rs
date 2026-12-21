//! Axum 0.8 side of the shared parity suite: the same table as core.

// axum/tower use http 1.x while actix-web/actix-http still use http 0.2; both
// majors are inside this test's graph and are a documented skip in deny.toml.
#![allow(clippy::multiple_crate_versions)]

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
use sqlx_admin_e2e::{Case, Observed, cases, mount_prefixes};
use tower::ServiceExt;

/// A panel with the default configuration; the adapter rewrites its base path.
fn panel() -> AdminPanel {
    AdminPanel::new(AdminConfig::default())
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
    Ok(Observed {
        status,
        content_type: header(&headers, CONTENT_TYPE.as_str()),
        allow: header(&headers, ALLOW.as_str()),
        location: header(&headers, LOCATION.as_str()),
        body,
    })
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
