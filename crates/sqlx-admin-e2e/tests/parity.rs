//! D-06 cross-adapter check: Axum, Actix-web and core agree on every case.
//!
//! `tests/axum.rs` and `tests/actix.rs` each prove one adapter equals the core
//! oracle; this file runs the SAME request through both adapters in one test,
//! so a shared-but-wrong normalization in the two per-adapter files cannot
//! hide a divergence between the frameworks.
//!
//! The DB-backed test is the regression net for an adapter that drops the
//! panel's pool or schema graph: it would answer 500 while core answers 200.

// axum/tower use http 1.x while actix-web/actix-http still use http 0.2; both
// majors are inside this test's graph and are a documented skip in deny.toml.
#![allow(clippy::multiple_crate_versions)]

mod support;

use std::error::Error;

use actix_web::{
    App,
    http::{
        Method as ActixMethod,
        header::{
            ALLOW as ACTIX_ALLOW, CONTENT_TYPE as ACTIX_CONTENT_TYPE, HeaderMap as ActixHeaderMap,
            LOCATION as ACTIX_LOCATION,
        },
    },
    test::{self, TestRequest},
};
use axum::{
    body::{Body, to_bytes},
    http::{
        HeaderMap, Request,
        header::{ALLOW, CONTENT_TYPE, LOCATION},
    },
};
use sqlx_admin_actix::AdminPanelActixExt;
use sqlx_admin_axum::AdminPanelAxumExt;
use sqlx_admin_core::{AdminConfig, AdminPanel};
use sqlx_admin_e2e::{
    Case, Observed, cases, core_response, core_response_db, db_cases, mount_prefixes,
};
use support::TestDb;
use tower::ServiceExt;

/// A panel with the shared extension configuration; each adapter rewrites its
/// base path.
fn panel() -> AdminPanel {
    AdminPanel::new(sqlx_admin_e2e::extension_config())
}

/// One http 1.x header rendered as a string, when present and valid UTF-8.
fn header(headers: &HeaderMap, name: &str) -> Option<String> {
    headers
        .get(name)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned)
}

/// One http 0.2 header rendered as a string, when present and valid UTF-8.
fn actix_header(headers: &ActixHeaderMap, name: &str) -> Option<String> {
    headers
        .get(name)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned)
}

/// Runs `cases` through the Axum router mounted at `base`.
///
/// The runner is duplicated from `tests/axum.rs` on purpose: framework
/// runners cannot live in the shared lib because the adapters are
/// dev-dependencies of test targets only.
async fn axum_observations(
    panel: &AdminPanel,
    base: &str,
    cases: &[Case],
) -> Result<Vec<Observed>, Box<dyn Error>> {
    let router = panel.clone().into_axum_router(base);
    let mut observed = Vec::new();
    for case in cases {
        let request = Request::builder()
            .method(case.method.clone())
            .uri(format!("{base}{}", case.path))
            .body(Body::from(case.body.to_vec()))?;
        let response = router.clone().oneshot(request).await?;
        let status = response.status().as_u16();
        let headers = response.headers().clone();
        let body = to_bytes(response.into_body(), usize::MAX).await?.to_vec();
        let mut normalized = Observed {
            status,
            content_type: header(&headers, CONTENT_TYPE.as_str()),
            allow: header(&headers, ALLOW.as_str()),
            location: header(&headers, LOCATION.as_str()),
            body,
        };
        normalized.normalize_csrf();
        observed.push(normalized);
    }
    Ok(observed)
}

/// Runs `cases` through the Actix service mounted at `base`.
///
/// Duplicated on purpose, mirroring [`axum_observations`].
async fn actix_observations(
    panel: &AdminPanel,
    base: &str,
    cases: &[Case],
) -> Result<Vec<Observed>, Box<dyn Error>> {
    let app = test::init_service(App::new().service(panel.clone().into_actix_scope(base))).await;
    let mut observed = Vec::new();
    for case in cases {
        let method = ActixMethod::from_bytes(case.method.as_str().as_bytes())
            .map_err(|error| error.to_string())?;
        let request = TestRequest::default()
            .method(method)
            .uri(&format!("{base}{}", case.path))
            .set_payload(case.body.to_vec())
            .to_request();
        let response = test::call_service(&app, request).await;
        let status = response.status().as_u16();
        let headers = response.headers().clone();
        let body = test::read_body(response).await.to_vec();
        let mut normalized = Observed {
            status,
            content_type: actix_header(&headers, ACTIX_CONTENT_TYPE.as_str()),
            allow: actix_header(&headers, ACTIX_ALLOW.as_str()),
            location: actix_header(&headers, ACTIX_LOCATION.as_str()),
            body,
        };
        normalized.normalize_csrf();
        observed.push(normalized);
    }
    Ok(observed)
}

/// D-06: for every case and prefix, Axum == Actix == `AdminPanel::handle`.
#[tokio::test]
async fn parity_axum_actix_and_core_agree_on_every_case_and_prefix() -> Result<(), Box<dyn Error>> {
    for prefix in mount_prefixes() {
        let config = AdminConfig::new().base_path(prefix);
        let base = config.base_path_value();
        let cases = cases();
        let panel = panel();
        let actix = actix_observations(&panel, base, &cases).await?;
        let axum = axum_observations(&panel, base, &cases).await?;
        for (case, (axum, actix)) in cases.iter().zip(axum.into_iter().zip(actix)) {
            let expected = core_response(base, case).await;
            assert_eq!(
                axum, expected,
                "axum != core for {} {base}{}",
                case.method, case.path
            );
            assert_eq!(
                actix, expected,
                "actix != core for {} {base}{}",
                case.method, case.path
            );
            assert_eq!(
                axum, actix,
                "axum != actix for {} {base}{}",
                case.method, case.path
            );
        }
    }
    Ok(())
}

/// The same equality over the DB-backed table: real rows through one connected
/// panel mounted in both frameworks.
#[tokio::test]
async fn parity_on_every_db_case_and_prefix() -> Result<(), Box<dyn Error>> {
    let Some(db) = TestDb::setup().await else {
        return Ok(());
    };
    for prefix in mount_prefixes() {
        let config = sqlx_admin_e2e::extension_config()
            .base_path(prefix)
            .allowed_schemas(vec![db.schema().to_owned()]);
        let base = config.base_path_value().to_owned();
        let panel = AdminPanel::connect(config, db.pool().clone()).await?;
        let cases = db_cases();
        let actix = actix_observations(&panel, &base, &cases).await?;
        let axum = axum_observations(&panel, &base, &cases).await?;
        for (case, (axum, actix)) in cases.iter().zip(axum.into_iter().zip(actix)) {
            let expected = core_response_db(db.pool(), db.schema(), &base, case).await?;
            assert_eq!(
                axum, expected,
                "axum != core for {} {base}{}",
                case.method, case.path
            );
            assert_eq!(
                actix, expected,
                "actix != core for {} {base}{}",
                case.method, case.path
            );
            assert_eq!(
                axum, actix,
                "axum != actix for {} {base}{}",
                case.method, case.path
            );
        }
    }
    db.teardown().await;
    Ok(())
}
