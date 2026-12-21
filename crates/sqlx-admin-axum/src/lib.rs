//! Thin Axum 0.8 adapter for `sqlx-admin`.
//!
//! [`AdminPanelAxumExt::into_axum_router`] consumes an
//! [`AdminPanel`](sqlx_admin_core::AdminPanel) and returns an [`axum::Router`]
//! already mounted at the requested base path. The adapter only extracts Axum
//! request parts, builds the core
//! [`AdminRequest`](sqlx_admin_core::AdminRequest) and converts the core
//! [`AdminResponse`](sqlx_admin_core::AdminResponse) back into an Axum
//! response: routing, status codes, headers and bodies all come from
//! `sqlx-admin-core`.
//!
//! Mounting uses [`Router::nest_service`] rather than [`Router::nest`]: `nest`
//! does not match the trailing-slash URL (`/admin/`), while Actix's
//! `web::scope` does. This is a documented deviation from D-03's literal
//! wording, kept because D-03's invariant - one source of truth for the
//! stripped prefix and the rendered links - is preserved and both adapters
//! must answer the most common panel URL identically.
//!
//! See <https://github.com/dzmitrys-dev/sqlx-admin>.

// axum/tower use http 1.x while actix-web/actix-http still use http 0.2; both
// majors are inside the workspace graph and are a documented skip in deny.toml.
#![allow(clippy::multiple_crate_versions)]

use axum::{
    Router,
    body::{Body, to_bytes},
    extract::{OriginalUri, Request, State},
    http::{HeaderValue, header::SET_COOKIE},
    response::Response,
};
use sqlx_admin_core::{
    AdminActor, AdminConfig, AdminPanel, AdminRequest, AdminResponse, request::MAX_BODY_BYTES,
};

/// Mounts an [`AdminPanel`] into an Axum 0.8 application.
pub trait AdminPanelAxumExt {
    /// Consumes the panel and returns a router already mounted at `base_path`.
    ///
    /// `base_path` is normalized through [`AdminConfig`] and written into the
    /// panel, so the stripped prefix and the rendered links can never drift
    /// (D-03). An empty base path mounts the panel at the root.
    fn into_axum_router(self, base_path: &str) -> Router;
}

impl AdminPanelAxumExt for AdminPanel {
    fn into_axum_router(self, base_path: &str) -> Router {
        let base = AdminConfig::new().base_path(base_path);
        // Re-mount via `with_base_path` instead of rebuilding from the config:
        // a rebuild would silently discard the panel's runtime state (pool,
        // schema graph) once it exists (RESEARCH Pattern 2).
        let panel = self.with_base_path(base.base_path_value());
        let mounted = base.base_path_value().to_owned();
        let router = Router::new().fallback(handle).with_state(panel);
        if mounted.is_empty() {
            // `nest_service` panics at the root, so the inner router is the mount.
            router
        } else {
            Router::new().nest_service(&mounted, router)
        }
    }
}

/// The single Axum entry point: extract, translate, dispatch, convert.
async fn handle(
    State(panel): State<AdminPanel>,
    OriginalUri(original_uri): OriginalUri,
    request: Request,
) -> Response {
    let (parts, body) = request.into_parts();
    // `OriginalUri` keeps the unstripped path: `StripPrefix` collapses a
    // double slash at the mount boundary, which Actix does not (Pitfall 3).
    let path = panel
        .config()
        .strip_mount(original_uri.path())
        .unwrap_or_else(|| original_uri.path())
        .to_owned();
    let body_bytes = to_bytes(body, MAX_BODY_BYTES)
        .await
        .map(|bytes| bytes.to_vec())
        .unwrap_or_default();
    let admin_request = AdminRequest::new(
        parts.method,
        path,
        parts.uri.query().map(str::to_owned),
        parts.headers,
        body_bytes,
        parts.extensions.get::<AdminActor>().cloned(),
    );
    let response = match panel.handle(admin_request).await {
        Ok(response) => response,
        Err(error) => error.into_response(),
    };
    into_axum_response(response)
}

/// Converts the core response into an Axum response.
///
/// Axum and core are both on `http` 1.x, so the status and every header pass
/// through verbatim; the adapter never rebuilds `Content-Type` or `Location`
/// (D-12, D-14). Cookies are appended as separate `Set-Cookie` headers, and an
/// invalid value is skipped instead of injected.
fn into_axum_response(response: AdminResponse) -> Response {
    let AdminResponse {
        status,
        headers,
        cookies,
        body,
    } = response;
    let mut native = Response::new(Body::from(body.into_bytes()));
    *native.status_mut() = status;
    *native.headers_mut() = headers;
    for cookie in cookies {
        if let Ok(value) = HeaderValue::from_str(&cookie) {
            native.headers_mut().append(SET_COOKIE, value);
        }
    }
    native
}
