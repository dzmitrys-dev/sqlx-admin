//! Actix-web 4 side of the shared parity suite: the same table as core.

// axum/tower use http 1.x while actix-web/actix-http still use http 0.2; both
// majors are inside this test's graph and are a documented skip in deny.toml.
#![allow(clippy::multiple_crate_versions)]

mod support;

use std::error::Error;

use actix_web::{
    App,
    http::{
        Method,
        header::{ALLOW, CONTENT_TYPE, HeaderMap, LOCATION},
    },
    test::{self, TestRequest},
};
use sqlx_admin_actix::AdminPanelActixExt;
use sqlx_admin_core::{AdminConfig, AdminPanel};
use sqlx_admin_e2e::{Observed, cases, core_response_db, db_cases, mount_prefixes};
use support::TestDb;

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

#[tokio::test]
async fn actix_matches_core_for_every_case_and_prefix() -> Result<(), Box<dyn Error>> {
    for prefix in mount_prefixes() {
        // URLs are built from the NORMALIZED prefix, so "/admin/" is mounted
        // and requested exactly like "/admin" (never "/admin//users").
        let config = AdminConfig::new().base_path(prefix);
        let base = config.base_path_value();
        let app = test::init_service(App::new().service(panel().into_actix_scope(base))).await;
        for case in cases() {
            let method = Method::from_bytes(case.method.as_str().as_bytes())
                .map_err(|error| error.to_string())?;
            let uri = format!("{base}{}", case.path);
            let request = TestRequest::default()
                .method(method)
                .uri(&uri)
                .set_payload(case.body.to_vec())
                .to_request();
            let response = test::call_service(&app, request).await;
            let status = response.status().as_u16();
            let headers = response.headers().clone();
            let body = test::read_body(response).await.to_vec();
            let mut observed = Observed {
                status,
                content_type: header(&headers, CONTENT_TYPE.as_str()),
                allow: header(&headers, ALLOW.as_str()),
                location: header(&headers, LOCATION.as_str()),
                body,
            };
            observed.normalize_csrf();
            observed.assert_matches_core(base, &case).await?;
        }
    }
    Ok(())
}

#[tokio::test]
async fn actix_matches_core_for_every_db_case_and_prefix() -> Result<(), Box<dyn Error>> {
    let Some(db) = TestDb::setup().await else {
        return Ok(());
    };
    for prefix in mount_prefixes() {
        let config = sqlx_admin_e2e::extension_config()
            .base_path(prefix)
            .allowed_schemas(vec![db.schema().to_owned()]);
        let base = config.base_path_value().to_owned();
        let panel = AdminPanel::connect(config, db.pool().clone()).await?;
        let app = test::init_service(App::new().service(panel.into_actix_scope(&base))).await;
        for case in db_cases() {
            let method = Method::from_bytes(case.method.as_str().as_bytes())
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
            let mut observed = Observed {
                status,
                content_type: header(&headers, CONTENT_TYPE.as_str()),
                allow: header(&headers, ALLOW.as_str()),
                location: header(&headers, LOCATION.as_str()),
                body,
            };
            observed.normalize_csrf();
            let expected = core_response_db(db.pool(), db.schema(), &base, &case).await?;
            assert_eq!(
                observed, expected,
                "actix != core for {} {base}{}",
                case.method, case.path
            );
        }
    }
    db.teardown().await;
    Ok(())
}
