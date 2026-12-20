//! Shared end-to-end HTTP harness for the `sqlx-admin` adapters.
//!
//! One request table ([`cases`]) runs unchanged against every adapter, and
//! each adapter's normalized response ([`Observed`]) is compared with the
//! oracle: [`AdminPanel::handle`](sqlx_admin_core::AdminPanel::handle) called
//! directly on the equivalent [`AdminRequest`](sqlx_admin_core::AdminRequest)
//! ([`core_response`]). No network, no live server, no PostgreSQL - parity is
//! proven in process (D-05, D-06).

// axum/tower use http 1.x while actix-web/actix-http still use http 0.2; both
// majors are inside the workspace graph and are a documented skip in deny.toml.
#![allow(clippy::multiple_crate_versions)]

use http::{
    HeaderMap, Method,
    header::{ALLOW, CONTENT_TYPE, LOCATION},
};
use sqlx_admin_core::{AdminConfig, AdminPanel, AdminRequest, AdminResponse};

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

/// The shared request table.
///
/// The walking skeleton proves one entry point; the full route matrix (eight
/// routes, 405, 301, 400, 404) grows here in 02-03 without touching either
/// adapter test.
#[must_use]
pub fn cases() -> Vec<Case> {
    vec![Case {
        method: Method::GET,
        path: "/",
        body: b"",
    }]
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
        Self {
            status: response.status.as_u16(),
            content_type: header(&response.headers, CONTENT_TYPE.as_str()),
            allow: header(&response.headers, ALLOW.as_str()),
            location: header(&response.headers, LOCATION.as_str()),
            body: response.body.into_bytes(),
        }
    }

    /// Checks this adapter response against the core oracle for one case.
    ///
    /// Returns a diff message instead of panicking, so the caller decides how
    /// to report it; `base` and `case` identify the request in the message.
    pub fn assert_matches_core(&self, base: &str, case: &Case) -> Result<(), String> {
        let expected = core_response(base, case);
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

/// The oracle: dispatches `case` through [`AdminPanel::handle`] directly.
///
/// The request is built exactly like an adapter builds it - the path relative
/// to the mount, the raw query string split off at `?`, no headers and no body
/// beyond the case's - and errors are converted with
/// [`AdminError::into_response`](sqlx_admin_core::AdminError::into_response),
/// the same mapping the adapters use.
#[must_use]
pub fn core_response(base: &str, case: &Case) -> Observed {
    let panel = AdminPanel::new(AdminConfig::new().base_path(base));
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
    let response = match panel.handle(request) {
        Ok(response) => response,
        Err(error) => error.into_response(),
    };
    Observed::from_admin(response)
}

/// One header rendered as a string, when it is present and valid UTF-8.
fn header(headers: &HeaderMap, name: &str) -> Option<String> {
    headers
        .get(name)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned)
}
