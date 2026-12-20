//! The framework-agnostic dispatcher every adapter calls into.

use http::Method;

use crate::{
    config::AdminConfig,
    error::AdminError,
    request::AdminRequest,
    response::AdminResponse,
    route::{ParseError, ParsedPath, parse_path},
};

/// The admin panel: configuration plus the single dispatch entry point.
///
/// Adapters own exactly one instance and forward every request to
/// [`AdminPanel::handle`]; routing, rendering and error mapping all happen
/// here, so both frameworks observe identical behavior.
#[derive(Debug, Clone)]
pub struct AdminPanel {
    config: AdminConfig,
}

impl AdminPanel {
    /// Builds a panel from its configuration.
    #[must_use]
    pub fn new(config: AdminConfig) -> Self {
        Self { config }
    }

    /// Borrows the panel configuration.
    #[must_use]
    pub fn config(&self) -> &AdminConfig {
        &self.config
    }

    /// Dispatches one owned request to its handler.
    ///
    /// Returns the rendered response on success, or a typed [`AdminError`]
    /// that adapters turn into a response with [`AdminError::into_response`].
    ///
    /// `HEAD` is treated as `GET` for the allow-list decision: an HTTP `HEAD`
    /// is a `GET` without a body, so a route that answers `GET` must not
    /// answer `405` to it (the adapter drops the body).
    pub fn handle(&self, request: AdminRequest) -> Result<AdminResponse, AdminError> {
        let AdminRequest {
            method,
            path,
            query_string,
            ..
        } = request;
        // Compute the effective method instead of mutating the request.
        let effective = if method == Method::HEAD {
            Method::GET
        } else {
            method
        };
        match parse_path(&path) {
            Ok(ParsedPath::Redirect(to)) => {
                // Adapters deliver the query separately; a query already
                // embedded in the path must never be appended twice.
                let location = match query_string {
                    Some(query) if !query.is_empty() && !to.contains('?') => {
                        format!("{to}?{query}")
                    },
                    _ => to,
                };
                Ok(AdminResponse::redirect(&format!(
                    "{}{location}",
                    self.config.base_path_value()
                )))
            },
            Ok(ParsedPath::Route(route)) => {
                if !route.allows(&effective) {
                    return Err(AdminError::MethodNotAllowed {
                        allowed: route.allowed_methods().to_vec(),
                    });
                }
                Err(AdminError::NotImplemented { route })
            },
            Err(ParseError::NotFound) => Err(AdminError::NotFound { path }),
            Err(other) => Err(AdminError::BadRequest {
                message: other.to_string(),
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::AdminPanel;
    use crate::{
        config::AdminConfig, error::AdminError, request::AdminRequest, response::ResponseBody,
        route::Route,
    };
    use http::{
        HeaderMap, Method, StatusCode,
        header::{ALLOW, CONTENT_TYPE, LOCATION},
    };

    /// Builds a minimal owned request for `method` + `path`.
    fn request(method: Method, path: &str) -> AdminRequest {
        AdminRequest {
            method,
            path: path.to_owned(),
            query_string: None,
            headers: HeaderMap::new(),
            cookies: Vec::new(),
            body_bytes: Vec::new(),
            actor: None,
        }
    }

    /// Builds a minimal owned request carrying an adapter-shaped query string.
    fn request_with_query(method: Method, path: &str, query: Option<&str>) -> AdminRequest {
        AdminRequest {
            query_string: query.map(str::to_owned),
            ..request(method, path)
        }
    }

    /// A panel with the default configuration (mounted at the root).
    fn panel() -> AdminPanel {
        AdminPanel::new(AdminConfig::default())
    }

    #[test]
    fn every_documented_route_reaches_the_dispatcher() {
        let cases = [
            ("/", Route::Dashboard),
            (
                "/assets/css/app.css",
                Route::Asset {
                    path: vec!["css".to_owned(), "app.css".to_owned()],
                },
            ),
            (
                "/users",
                Route::List {
                    table: "users".to_owned(),
                },
            ),
            (
                "/users/new",
                Route::New {
                    table: "users".to_owned(),
                },
            ),
            (
                "/users/42",
                Route::Row {
                    table: "users".to_owned(),
                    pk: "42".to_owned(),
                },
            ),
            (
                "/api/fk-lookup/users",
                Route::FkLookup {
                    table: "users".to_owned(),
                },
            ),
            ("/audit-logs", Route::AuditLogs),
            ("/schema/refresh", Route::SchemaRefresh),
        ];
        for (path, expected) in cases {
            let result = panel().handle(request(Method::GET, path));
            assert!(
                matches!(&result, Err(AdminError::NotImplemented { route }) if *route == expected),
                "{path} did not reach the dispatcher: {result:?}"
            );
        }
    }

    #[test]
    fn a_wrong_method_is_405_with_an_allow_header() {
        let error = panel().handle(request(Method::POST, "/")).unwrap_err();
        assert!(
            matches!(&error, AdminError::MethodNotAllowed { allowed } if allowed.as_slice() == [Method::GET]),
            "expected MethodNotAllowed with [GET], got {error:?}"
        );
        let response = error.into_response();
        assert_eq!(response.status, StatusCode::METHOD_NOT_ALLOWED);
        assert_eq!(response.headers.get(ALLOW).unwrap(), "GET");
    }

    #[test]
    fn head_is_treated_like_get() {
        let error = panel().handle(request(Method::HEAD, "/")).unwrap_err();
        assert!(matches!(
            error,
            AdminError::NotImplemented {
                route: Route::Dashboard
            }
        ));
    }

    #[test]
    fn options_is_405_with_the_routes_allow_list() {
        let error = panel().handle(request(Method::OPTIONS, "/")).unwrap_err();
        assert!(matches!(error, AdminError::MethodNotAllowed { .. }));
        let response = error.into_response();
        assert_eq!(response.status, StatusCode::METHOD_NOT_ALLOWED);
        assert_eq!(response.headers.get(ALLOW).unwrap(), "GET");
    }

    #[test]
    fn schema_refresh_accepts_post() {
        let error = panel()
            .handle(request(Method::POST, "/schema/refresh"))
            .unwrap_err();
        assert!(matches!(
            error,
            AdminError::NotImplemented {
                route: Route::SchemaRefresh
            }
        ));
    }

    #[test]
    fn a_non_canonical_path_redirects() {
        let response = panel().handle(request(Method::GET, "/users/")).unwrap();
        assert_eq!(response.status, StatusCode::MOVED_PERMANENTLY);
        assert_eq!(response.headers.get(LOCATION).unwrap(), "/users");
        assert_eq!(response.body, ResponseBody::Empty);
    }

    #[test]
    fn a_redirect_preserves_the_adapter_query_string() {
        let response = panel()
            .handle(request_with_query(Method::GET, "/users/", Some("page=2")))
            .unwrap();
        assert_eq!(response.status, StatusCode::MOVED_PERMANENTLY);
        assert_eq!(response.headers.get(LOCATION).unwrap(), "/users?page=2");
    }

    #[test]
    fn a_redirect_renders_the_base_path_before_the_query() {
        let panel = AdminPanel::new(AdminConfig::default().base_path("/admin"));
        let response = panel
            .handle(request_with_query(Method::GET, "/users/", Some("page=2")))
            .unwrap();
        assert_eq!(response.status, StatusCode::MOVED_PERMANENTLY);
        assert_eq!(
            response.headers.get(LOCATION).unwrap(),
            "/admin/users?page=2"
        );
    }

    #[test]
    fn an_inline_query_survives_a_redirect_without_a_query_string() {
        let response = panel()
            .handle(request_with_query(Method::GET, "/users/?page=2", None))
            .unwrap();
        assert_eq!(response.headers.get(LOCATION).unwrap(), "/users?page=2");
    }

    #[test]
    fn an_inline_query_is_never_duplicated() {
        let response = panel()
            .handle(request_with_query(
                Method::GET,
                "/users/?page=2",
                Some("page=3"),
            ))
            .unwrap();
        assert_eq!(response.headers.get(LOCATION).unwrap(), "/users?page=2");
    }

    #[test]
    fn an_empty_query_string_is_ignored() {
        let response = panel()
            .handle(request_with_query(Method::GET, "/users/", Some("")))
            .unwrap();
        assert_eq!(response.headers.get(LOCATION).unwrap(), "/users");
    }

    #[test]
    fn a_malformed_path_is_a_typed_400() {
        let error = panel()
            .handle(request(Method::GET, "/users/%ZZ"))
            .unwrap_err();
        assert!(matches!(&error, AdminError::BadRequest { .. }));
        assert_eq!(error.status_code(), StatusCode::BAD_REQUEST);
    }

    #[test]
    fn an_unknown_path_is_a_typed_404() {
        let error = panel()
            .handle(request(Method::GET, "/nope/x/y/z"))
            .unwrap_err();
        assert!(matches!(&error, AdminError::NotFound { .. }));
        let response = error.into_response();
        assert_eq!(response.status, StatusCode::NOT_FOUND);
        assert_eq!(
            response.headers.get(CONTENT_TYPE).unwrap(),
            "text/plain; charset=utf-8"
        );
        assert!(
            matches!(&response.body, ResponseBody::Html(body) if body.starts_with("404 not_found: ")),
            "expected a text body starting with the status and code, got {:?}",
            response.body
        );
    }
}
