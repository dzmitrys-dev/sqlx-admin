//! Actix-web 4 side of the shared parity suite: the same table as core.

// axum/tower use http 1.x while actix-web/actix-http still use http 0.2; both
// majors are inside this test's graph and are a documented skip in deny.toml.
#![allow(clippy::multiple_crate_versions)]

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
use sqlx_admin_e2e::{Observed, cases, mount_prefixes};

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
            let observed = Observed {
                status,
                content_type: header(&headers, CONTENT_TYPE.as_str()),
                allow: header(&headers, ALLOW.as_str()),
                location: header(&headers, LOCATION.as_str()),
                body,
            };
            observed.assert_matches_core(base, &case).await?;
        }
    }
    Ok(())
}
