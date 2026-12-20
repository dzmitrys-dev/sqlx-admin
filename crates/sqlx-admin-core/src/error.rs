//! The typed error enum every fallible core operation returns.

use http::{
    HeaderValue, Method, StatusCode,
    header::{ALLOW, CONTENT_TYPE},
};

use crate::{
    response::{AdminResponse, ResponseBody},
    route::Route,
};

/// Every failure in the admin core, mapped to one HTTP response by core itself.
///
/// Adapters never match on variants; they convert the [`AdminResponse`]
/// produced by [`AdminError::into_response`] into their native response type.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum AdminError {
    /// The request could not be understood (malformed path, bad parameter, ...).
    #[error("{message}")]
    BadRequest {
        /// Human-readable explanation of what was wrong.
        message: String,
    },
    /// No route matches the requested path.
    #[error("no route matches {path}")]
    NotFound {
        /// The path that matched nothing.
        path: String,
    },
    /// The path is known but the HTTP method is not allowed for it.
    #[error("method not allowed")]
    MethodNotAllowed {
        /// The methods the route accepts, rendered into the `Allow` header.
        allowed: Vec<Method>,
    },
    /// The route is recognized but its handler arrives in a later phase.
    #[error("no handler implemented for {route:?}")]
    NotImplemented {
        /// The recognized route.
        route: Route,
    },
}

impl AdminError {
    /// A stable machine-readable code, safe to show to clients.
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Self::BadRequest { .. } => "bad_request",
            Self::NotFound { .. } => "not_found",
            Self::MethodNotAllowed { .. } => "method_not_allowed",
            Self::NotImplemented { .. } => "not_implemented",
        }
    }

    /// The HTTP status code this error maps to.
    #[must_use]
    pub fn status_code(&self) -> StatusCode {
        match self {
            Self::BadRequest { .. } => StatusCode::BAD_REQUEST,
            Self::NotFound { .. } => StatusCode::NOT_FOUND,
            Self::MethodNotAllowed { .. } => StatusCode::METHOD_NOT_ALLOWED,
            Self::NotImplemented { .. } => StatusCode::NOT_IMPLEMENTED,
        }
    }

    /// Renders the error into the response adapters send to the client.
    ///
    /// Recognized-but-unimplemented routes answer `501` with an empty body.
    /// Every other error answers a `text/plain` body of the form
    /// `{status} {code}: {message}`; raw database error text never appears.
    #[must_use]
    pub fn into_response(self) -> AdminResponse {
        let status = self.status_code();
        if matches!(self, Self::NotImplemented { .. }) {
            return AdminResponse::empty(status);
        }
        let mut response = AdminResponse::empty(status);
        response.headers.insert(
            CONTENT_TYPE,
            HeaderValue::from_static("text/plain; charset=utf-8"),
        );
        if let Self::MethodNotAllowed { allowed } = &self {
            let allow = allowed
                .iter()
                .map(Method::as_str)
                .collect::<Vec<_>>()
                .join(", ");
            if let Ok(value) = HeaderValue::from_str(&allow) {
                response.headers.insert(ALLOW, value);
            }
        }
        response.body = ResponseBody::Bytes(
            format!("{} {}: {self}", status.as_u16(), self.code()).into_bytes(),
        );
        response
    }
}
