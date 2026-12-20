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
    /// A database operation failed.
    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),
    /// The CSRF token was missing or did not match.
    #[error("invalid CSRF token")]
    CsrfInvalid,
    /// The panel is read-only and the request tried to write.
    #[error("the panel is read-only")]
    ReadOnly,
    /// The column is masked and cannot be read directly.
    #[error("column is masked")]
    MaskedColumn,
    /// The actor is authenticated but not allowed to perform this action.
    #[error("forbidden")]
    Forbidden,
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
    /// An unexpected internal failure.
    ///
    /// The message is diagnostic only: it is logged, never rendered into the
    /// response body.
    #[error("internal error: {message}")]
    Internal {
        /// Diagnostic detail kept for logging.
        message: String,
    },
}

impl AdminError {
    /// A stable machine-readable code, safe to show to clients.
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Self::Database(_) => "database_error",
            Self::CsrfInvalid => "csrf_invalid",
            Self::ReadOnly => "read_only",
            Self::MaskedColumn => "masked_column",
            Self::Forbidden => "forbidden",
            Self::BadRequest { .. } => "bad_request",
            Self::NotFound { .. } => "not_found",
            Self::MethodNotAllowed { .. } => "method_not_allowed",
            Self::NotImplemented { .. } => "not_implemented",
            Self::Internal { .. } => "internal_error",
        }
    }

    /// The HTTP status code this error maps to.
    #[must_use]
    pub fn status_code(&self) -> StatusCode {
        match self {
            Self::Database(_) | Self::Internal { .. } => StatusCode::INTERNAL_SERVER_ERROR,
            Self::CsrfInvalid | Self::ReadOnly | Self::MaskedColumn | Self::Forbidden => {
                StatusCode::FORBIDDEN
            },
            Self::BadRequest { .. } => StatusCode::BAD_REQUEST,
            Self::NotFound { .. } => StatusCode::NOT_FOUND,
            Self::MethodNotAllowed { .. } => StatusCode::METHOD_NOT_ALLOWED,
            Self::NotImplemented { .. } => StatusCode::NOT_IMPLEMENTED,
        }
    }

    /// The client-safe message rendered into the body.
    ///
    /// `Database` and `Internal` deliberately drop their payload: the source
    /// text is for logs only and never reaches a response (D-15).
    fn public_message(&self) -> String {
        match self {
            Self::Database(_) => "database error".to_owned(),
            Self::Internal { .. } => "internal error".to_owned(),
            Self::CsrfInvalid => "invalid CSRF token".to_owned(),
            Self::ReadOnly => "the panel is read-only".to_owned(),
            Self::MaskedColumn => "column is masked".to_owned(),
            Self::Forbidden => "forbidden".to_owned(),
            Self::BadRequest { message } => message.clone(),
            Self::NotFound { path } => format!("no route matches {path}"),
            Self::MethodNotAllowed { .. } => "method not allowed".to_owned(),
            Self::NotImplemented { .. } => "not implemented".to_owned(),
        }
    }

    /// Renders the error into the response adapters send to the client.
    ///
    /// Recognized-but-unimplemented routes answer `501` with an empty body.
    /// `405` additionally carries an `Allow` header. Every other error answers
    /// a `text/plain` body of the form `{status} {code}: {message}`; raw
    /// database error text never appears.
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
        let code = self.code();
        let message = self.public_message();
        response.body =
            ResponseBody::Bytes(format!("{} {code}: {message}", status.as_u16()).into_bytes());
        response
    }
}

#[cfg(test)]
mod tests {
    use super::AdminError;
    use crate::{
        response::{AdminResponse, ResponseBody},
        route::Route,
    };
    use http::{
        Method, StatusCode,
        header::{ALLOW, CONTENT_TYPE},
    };

    /// Renders whatever the body variant holds as text.
    fn body_text(response: &AdminResponse) -> String {
        match &response.body {
            ResponseBody::Html(text) => text.clone(),
            ResponseBody::Bytes(bytes) => String::from_utf8_lossy(bytes).into_owned(),
            other => format!("{other:?}"),
        }
    }

    #[test]
    fn every_variant_maps_to_its_status_and_code() {
        let cases = [
            (
                AdminError::Database(sqlx::Error::RowNotFound),
                StatusCode::INTERNAL_SERVER_ERROR,
                "database_error",
            ),
            (
                AdminError::CsrfInvalid,
                StatusCode::FORBIDDEN,
                "csrf_invalid",
            ),
            (AdminError::ReadOnly, StatusCode::FORBIDDEN, "read_only"),
            (
                AdminError::MaskedColumn,
                StatusCode::FORBIDDEN,
                "masked_column",
            ),
            (AdminError::Forbidden, StatusCode::FORBIDDEN, "forbidden"),
            (
                AdminError::BadRequest {
                    message: "boom".to_owned(),
                },
                StatusCode::BAD_REQUEST,
                "bad_request",
            ),
            (
                AdminError::NotFound {
                    path: "/nope".to_owned(),
                },
                StatusCode::NOT_FOUND,
                "not_found",
            ),
            (
                AdminError::MethodNotAllowed {
                    allowed: vec![Method::GET],
                },
                StatusCode::METHOD_NOT_ALLOWED,
                "method_not_allowed",
            ),
            (
                AdminError::NotImplemented {
                    route: Route::Dashboard,
                },
                StatusCode::NOT_IMPLEMENTED,
                "not_implemented",
            ),
            (
                AdminError::Internal {
                    message: "secret detail".to_owned(),
                },
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal_error",
            ),
        ];
        for (error, status, code) in cases {
            assert_eq!(error.status_code(), status, "{code}");
            assert_eq!(error.code(), code);
        }
    }

    #[test]
    fn error_bodies_are_plain_text_status_code_and_message() {
        let response = AdminError::BadRequest {
            message: "boom".to_owned(),
        }
        .into_response();
        assert_eq!(response.status, StatusCode::BAD_REQUEST);
        assert_eq!(
            response.headers.get(CONTENT_TYPE).unwrap(),
            "text/plain; charset=utf-8"
        );
        assert_eq!(body_text(&response), "400 bad_request: boom");
    }

    #[test]
    fn not_found_body_names_the_path() {
        let response = AdminError::NotFound {
            path: "/nope".to_owned(),
        }
        .into_response();
        assert_eq!(
            body_text(&response),
            "404 not_found: no route matches /nope"
        );
    }

    #[test]
    fn method_not_allowed_renders_a_single_method_allow_header() {
        let response = AdminError::MethodNotAllowed {
            allowed: vec![Method::GET],
        }
        .into_response();
        assert_eq!(response.status, StatusCode::METHOD_NOT_ALLOWED);
        assert_eq!(response.headers.get(ALLOW).unwrap(), "GET");
    }

    #[test]
    fn method_not_allowed_joins_every_allowed_method() {
        let response = AdminError::MethodNotAllowed {
            allowed: vec![Method::GET, Method::POST],
        }
        .into_response();
        assert_eq!(response.headers.get(ALLOW).unwrap(), "GET, POST");
    }

    #[test]
    fn not_implemented_is_501_with_an_empty_body() {
        let response = AdminError::NotImplemented {
            route: Route::AuditLogs,
        }
        .into_response();
        assert_eq!(response.status, StatusCode::NOT_IMPLEMENTED);
        assert_eq!(response.body, ResponseBody::Empty);
        assert!(response.headers.get(CONTENT_TYPE).is_none());
    }

    #[test]
    fn database_errors_never_leak_the_source_text() {
        let error = AdminError::Database(sqlx::Error::Protocol("SQLX_SECRET_SENTINEL".to_owned()));
        let response = error.into_response();
        assert_eq!(response.status, StatusCode::INTERNAL_SERVER_ERROR);
        let body = body_text(&response);
        assert!(
            !body.contains("SQLX_SECRET_SENTINEL"),
            "body leaked the sqlx source text: {body}"
        );
    }

    #[test]
    fn internal_errors_render_a_generic_message() {
        let response = AdminError::Internal {
            message: "SQLX_SECRET_SENTINEL".to_owned(),
        }
        .into_response();
        let body = body_text(&response);
        assert!(
            !body.contains("SQLX_SECRET_SENTINEL"),
            "body leaked the internal message: {body}"
        );
    }
}
