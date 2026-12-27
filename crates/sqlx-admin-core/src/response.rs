//! Owned response DTO: adapters convert it into their native response.

use http::{
    HeaderMap, HeaderValue, StatusCode,
    header::{CONTENT_TYPE, LOCATION},
};

/// The response payload, typed so adapters can map it without guessing.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum ResponseBody {
    /// No body at all, for example a `501` or a redirect.
    Empty,
    /// Rendered HTML markup.
    Html(String),
    /// A JSON value.
    Json(serde_json::Value),
    /// Opaque bytes such as an embedded asset.
    Bytes(Vec<u8>),
}

/// One framework-agnostic HTTP response.
#[derive(Debug, Clone)]
pub struct AdminResponse {
    /// The HTTP status code.
    pub status: StatusCode,
    /// Response headers.
    pub headers: HeaderMap,
    /// `Set-Cookie` header values, ready to append verbatim.
    pub cookies: Vec<String>,
    /// The typed body.
    pub body: ResponseBody,
}

impl ResponseBody {
    /// Renders the body as raw bytes for a native response.
    ///
    /// `Content-Type` is already set by the [`AdminResponse`] constructors, so
    /// nothing is re-derived here (D-12). The enum is `#[non_exhaustive]`, so
    /// the match needs one wildcard arm anyway; it covers [`Self::Empty`] and
    /// any future variant, which render as an empty body until an adapter
    /// needs them (a separate `Empty` arm would trip `clippy::match_same_arms`).
    #[must_use]
    pub fn into_bytes(self) -> Vec<u8> {
        match self {
            Self::Html(text) => text.into_bytes(),
            Self::Json(value) => value.to_string().into_bytes(),
            Self::Bytes(bytes) => bytes,
            // `Empty` and future variants render as an empty body.
            _ => Vec::new(),
        }
    }
}

impl AdminResponse {
    /// Builds an empty response with the given status.
    #[must_use]
    pub fn empty(status: StatusCode) -> Self {
        Self {
            status,
            headers: HeaderMap::new(),
            cookies: Vec::new(),
            body: ResponseBody::Empty,
        }
    }

    /// Builds a response with a `text/plain; charset=utf-8` string body.
    ///
    /// [`ResponseBody`] has no dedicated text variant (D-11): the string is
    /// stored as [`ResponseBody::Html`] and the `Content-Type` header decides
    /// how adapters render it.
    #[must_use]
    pub fn text(status: StatusCode, body: impl Into<String>) -> Self {
        let mut response = Self::empty(status);
        response.headers.insert(
            CONTENT_TYPE,
            HeaderValue::from_static("text/plain; charset=utf-8"),
        );
        response.body = ResponseBody::Html(body.into());
        response
    }

    /// Builds a response with a `text/html; charset=utf-8` body.
    #[must_use]
    pub fn html(status: StatusCode, body: impl Into<String>) -> Self {
        let mut response = Self::empty(status);
        response.headers.insert(
            CONTENT_TYPE,
            HeaderValue::from_static("text/html; charset=utf-8"),
        );
        response.body = ResponseBody::Html(body.into());
        response
    }

    /// Builds a response with an `application/json` body.
    #[must_use]
    pub fn json(status: StatusCode, value: serde_json::Value) -> Self {
        let mut response = Self::empty(status);
        response
            .headers
            .insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
        response.body = ResponseBody::Json(value);
        response
    }

    /// Builds a `301 Moved Permanently` redirect to `location`.
    ///
    /// The location is parsed into a [`HeaderValue`], so CR/LF and other
    /// invalid header bytes are rejected instead of injected. An invalid value
    /// is dropped: the response keeps its status but carries no `Location`
    /// header rather than an unsafe one.
    #[must_use]
    pub fn redirect(location: &str) -> Self {
        let mut response = Self::empty(StatusCode::MOVED_PERMANENTLY);
        if let Ok(value) = HeaderValue::from_str(location) {
            response.headers.insert(LOCATION, value);
        }
        response
    }

    /// Builds a response from opaque bytes and a content type.
    ///
    /// The content type is parsed into a [`HeaderValue`]; an invalid value is
    /// dropped instead of injected.
    #[must_use]
    pub fn bytes(status: StatusCode, content_type: &str, body: Vec<u8>) -> Self {
        let mut response = Self::empty(status);
        if let Ok(value) = HeaderValue::from_str(content_type) {
            response.headers.insert(CONTENT_TYPE, value);
        }
        response.body = ResponseBody::Bytes(body);
        response
    }
}

#[cfg(test)]
mod tests {
    use super::{AdminResponse, ResponseBody};
    use http::{
        StatusCode,
        header::{CONTENT_TYPE, LOCATION},
    };
    use serde_json::json;

    #[test]
    fn empty_has_no_headers_and_no_body() {
        let response = AdminResponse::empty(StatusCode::NO_CONTENT);
        assert_eq!(response.status, StatusCode::NO_CONTENT);
        assert!(response.headers.is_empty());
        assert_eq!(response.body, ResponseBody::Empty);
    }

    #[test]
    fn text_sets_the_plain_text_content_type() {
        let response = AdminResponse::text(StatusCode::BAD_REQUEST, "boom");
        assert_eq!(response.status, StatusCode::BAD_REQUEST);
        assert_eq!(
            response.headers.get(CONTENT_TYPE).unwrap(),
            "text/plain; charset=utf-8"
        );
        assert_eq!(response.body, ResponseBody::Html("boom".to_owned()));
    }

    #[test]
    fn html_sets_the_html_content_type() {
        let response = AdminResponse::html(StatusCode::OK, "<h1>hi</h1>");
        assert_eq!(response.status, StatusCode::OK);
        assert_eq!(
            response.headers.get(CONTENT_TYPE).unwrap(),
            "text/html; charset=utf-8"
        );
        assert_eq!(response.body, ResponseBody::Html("<h1>hi</h1>".to_owned()));
    }

    #[test]
    fn json_sets_the_json_content_type() {
        let value = json!({ "ok": true });
        let response = AdminResponse::json(StatusCode::OK, value.clone());
        assert_eq!(response.status, StatusCode::OK);
        assert_eq!(
            response.headers.get(CONTENT_TYPE).unwrap(),
            "application/json"
        );
        assert_eq!(response.body, ResponseBody::Json(value));
    }

    #[test]
    fn redirect_is_301_with_the_location() {
        let response = AdminResponse::redirect("/admin/users");
        assert_eq!(response.status, StatusCode::MOVED_PERMANENTLY);
        assert_eq!(response.headers.get(LOCATION).unwrap(), "/admin/users");
        assert_eq!(response.body, ResponseBody::Empty);
    }

    #[test]
    fn redirect_drops_a_header_injection_attempt() {
        let response = AdminResponse::redirect("/users\r\nSet-Cookie: evil=1");
        assert_eq!(response.status, StatusCode::MOVED_PERMANENTLY);
        assert!(response.headers.get(LOCATION).is_none());
    }

    #[test]
    fn bytes_carry_the_supplied_content_type() {
        let response = AdminResponse::bytes(StatusCode::OK, "image/png", vec![1, 2, 3]);
        assert_eq!(response.status, StatusCode::OK);
        assert_eq!(response.headers.get(CONTENT_TYPE).unwrap(), "image/png");
        assert_eq!(response.body, ResponseBody::Bytes(vec![1, 2, 3]));
    }

    #[test]
    fn bytes_drop_an_invalid_content_type() {
        let response = AdminResponse::bytes(StatusCode::OK, "text/plain\r\nX-Evil: 1", Vec::new());
        assert!(response.headers.get(CONTENT_TYPE).is_none());
        assert_eq!(response.body, ResponseBody::Bytes(Vec::new()));
    }

    #[test]
    fn empty_body_renders_no_bytes() {
        assert_eq!(ResponseBody::Empty.into_bytes(), [0_u8; 0]);
    }

    #[test]
    fn html_body_renders_utf8_bytes() {
        assert_eq!(
            ResponseBody::Html("<h1>hi</h1>".to_owned()).into_bytes(),
            b"<h1>hi</h1>".to_vec()
        );
    }

    #[test]
    fn json_body_renders_its_serialized_form() {
        assert_eq!(
            ResponseBody::Json(json!({ "ok": true })).into_bytes(),
            br#"{"ok":true}"#.to_vec()
        );
    }

    #[test]
    fn bytes_body_passes_through_unchanged() {
        assert_eq!(
            ResponseBody::Bytes(vec![1, 2, 3]).into_bytes(),
            vec![1, 2, 3]
        );
    }
}
