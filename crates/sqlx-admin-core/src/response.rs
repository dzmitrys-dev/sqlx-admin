//! Owned response DTO: adapters convert it into their native response.

use http::{HeaderMap, HeaderValue, StatusCode, header::LOCATION};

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
}
