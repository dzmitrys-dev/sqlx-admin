//! Thin Actix-web 4 adapter for `sqlx-admin`.
//!
//! [`AdminPanelActixExt::into_actix_scope`] consumes an
//! [`AdminPanel`](sqlx_admin_core::AdminPanel) and returns an
//! [`actix_web::Scope`] already mounted at the requested base path. The
//! adapter only extracts Actix request parts, converts the http 0.2 types
//! Actix speaks into the http 1.x types of the core
//! [`AdminRequest`](sqlx_admin_core::AdminRequest), and converts the core
//! [`AdminResponse`](sqlx_admin_core::AdminResponse) back into an
//! [`HttpResponse`]: routing, status codes, headers and bodies all come from
//! `sqlx-admin-core`.
//!
//! Inside a scope [`HttpRequest::path`] is the full request path, not the path
//! relative to the mount, so the relative path comes from
//! [`AdminConfig::strip_mount`](sqlx_admin_core::AdminConfig::strip_mount) -
//! the same helper the Axum adapter uses (D-04). Actix-web's `http` 0.2 types
//! never cross into core: the boundary conversion lives here (D-10).
//!
//! The request body is capped by [`web::PayloadConfig`] at
//! [`MAX_BODY_BYTES`], the same limit the Axum adapter passes to `to_bytes`;
//! response parity for an over-limit body is deferred to Phase 4, where bodies
//! are actually used.
//!
//! See <https://github.com/dzmitrys-dev/sqlx-admin>.

// axum/tower use http 1.x while actix-web/actix-http still use http 0.2; both
// majors are inside the workspace graph and are a documented skip in deny.toml.
#![allow(clippy::multiple_crate_versions)]

use actix_web::{
    HttpMessage, HttpRequest, HttpResponse, Scope,
    http::{
        StatusCode as ActixStatusCode,
        header::{
            HeaderMap as ActixHeaderMap, HeaderName as ActixHeaderName,
            HeaderValue as ActixHeaderValue, SET_COOKIE,
        },
    },
    web,
};
use sqlx_admin_core::{
    AdminActor, AdminConfig, AdminError, AdminPanel, AdminRequest, AdminResponse,
    request::MAX_BODY_BYTES,
};

/// Mounts an [`AdminPanel`] into an Actix-web 4 application.
pub trait AdminPanelActixExt {
    /// Consumes the panel and returns a scope already mounted at `base_path`.
    ///
    /// `base_path` is normalized through [`AdminConfig`] and written into the
    /// panel, so the stripped prefix and the rendered links can never drift
    /// (D-03). An empty base path mounts the panel at the root.
    fn into_actix_scope(self, base_path: &str) -> Scope;
}

impl AdminPanelActixExt for AdminPanel {
    fn into_actix_scope(self, base_path: &str) -> Scope {
        let base = AdminConfig::new().base_path(base_path);
        // Re-mount via `with_base_path` instead of rebuilding from the config:
        // a rebuild would silently discard the panel's runtime state (pool,
        // schema graph) once it exists (RESEARCH Pattern 2).
        let panel = self.with_base_path(base.base_path_value());
        web::scope(base.base_path_value())
            .app_data(web::Data::new(panel))
            // The same limit the Axum adapter passes to `to_bytes`.
            .app_data(web::PayloadConfig::new(MAX_BODY_BYTES))
            .default_service(web::to(handle))
    }
}

/// The single Actix entry point: extract, translate, dispatch, convert.
async fn handle(req: HttpRequest, body: web::Bytes, panel: web::Data<AdminPanel>) -> HttpResponse {
    // `req.path()` is the full path even inside a scope (RESEARCH Pitfall 4).
    let path = panel
        .config()
        .strip_mount(req.path())
        .unwrap_or_else(|| req.path());
    let Ok(method) = req.method().as_str().parse::<http::Method>() else {
        // No core type exists for the raw token, so this is the only error the
        // adapter names itself; everything else goes through core.
        return into_actix_response(
            AdminError::BadRequest {
                message: "invalid HTTP method".to_owned(),
            }
            .into_response(),
            false,
        );
    };
    let query = req.query_string();
    let query_string = if query.is_empty() {
        None
    } else {
        Some(query.to_owned())
    };
    let headers = convert_headers(req.headers());
    // `extensions()` comes from `HttpMessage` (RESEARCH Pitfall 10); the actor
    // defaults to `None` when the embedding app injects nothing (D-11).
    let actor = req.extensions().get::<AdminActor>().cloned();
    let is_head = method == http::Method::HEAD;
    let admin_request =
        AdminRequest::new(method, path, query_string, headers, body.to_vec(), actor);
    let response = match panel.handle(admin_request).await {
        Ok(response) => response,
        Err(error) => error.into_response(),
    };
    into_actix_response(response, is_head)
}

/// Converts Actix's http 0.2 headers into the core's http 1.x map (D-10).
///
/// Only validating constructors are used: an entry with an invalid name or
/// value is skipped instead of forwarded, and duplicates are preserved with
/// `append`.
fn convert_headers(headers: &ActixHeaderMap) -> http::HeaderMap {
    let mut converted = http::HeaderMap::new();
    for (name, value) in headers {
        let (Ok(name), Ok(value)) = (
            http::HeaderName::from_bytes(name.as_str().as_bytes()),
            http::HeaderValue::from_bytes(value.as_bytes()),
        ) else {
            continue;
        };
        converted.append(name, value);
    }
    converted
}

/// Converts the core response into an Actix response.
///
/// The status is rebuilt with `from_u16` (never an `as` cast) and falls back to
/// `500`; every core header is converted with validating constructors and
/// appended, so `Content-Type` and `Location` are never rebuilt by the adapter
/// (D-12, D-14). Cookies are appended as separate `Set-Cookie` headers, and an
/// invalid value is skipped instead of injected. A `HEAD` response keeps its
/// status and headers but never carries a body (RFC 9110).
fn into_actix_response(response: AdminResponse, is_head: bool) -> HttpResponse {
    let AdminResponse {
        status,
        headers,
        cookies,
        body,
    } = response;
    let status = ActixStatusCode::from_u16(status.as_u16())
        .unwrap_or(ActixStatusCode::INTERNAL_SERVER_ERROR);
    let mut builder = HttpResponse::build(status);
    for (name, value) in &headers {
        let (Ok(name), Ok(value)) = (
            ActixHeaderName::from_bytes(name.as_str().as_bytes()),
            ActixHeaderValue::from_bytes(value.as_bytes()),
        ) else {
            continue;
        };
        builder.append_header((name, value));
    }
    for cookie in cookies {
        if let Ok(value) = ActixHeaderValue::from_str(&cookie) {
            builder.append_header((SET_COOKIE, value));
        }
    }
    let body = if is_head {
        Vec::new()
    } else {
        body.into_bytes()
    };
    builder.body(body)
}
