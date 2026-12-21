//! Embedded static assets: the panel's CSS, fonts and icons.
//!
//! `rust-embed` compiles the crate's `assets/` directory into the binary
//! (`debug-embed`), so serving never touches the filesystem and `cargo package`
//! ships the files with the crate.

use http::{HeaderName, HeaderValue, StatusCode};
use rust_embed::RustEmbed;

use crate::{error::AdminError, response::AdminResponse};

/// Every file under the crate's `assets/` directory.
#[derive(RustEmbed)]
#[folder = "assets/"]
pub struct Assets;

/// Serves one embedded asset by its decoded path segments.
///
/// The segments are joined and looked up exactly in the embedded map: the URL
/// is never a filesystem path.
///
/// # Errors
///
/// Returns [`AdminError::NotFound`] when no embedded file has that path.
pub fn serve_asset(path: &[String]) -> Result<AdminResponse, AdminError> {
    let joined = path.join("/");
    let Some(asset) = Assets::get(&joined) else {
        return Err(AdminError::NotFound {
            path: format!("/assets/{joined}"),
        });
    };
    let mut response = AdminResponse::bytes(
        StatusCode::OK,
        &content_type(&joined),
        asset.data.into_owned(),
    );
    response.headers.insert(
        HeaderName::from_static("x-content-type-options"),
        HeaderValue::from_static("nosniff"),
    );
    Ok(response)
}

/// The response content type: the guessed MIME, with a charset for text.
fn content_type(path: &str) -> String {
    let guessed = mime_guess::from_path(path).first_or_octet_stream();
    let essence = guessed.essence_str();
    if essence.starts_with("text/") {
        format!("{essence}; charset=utf-8")
    } else {
        essence.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use http::{StatusCode, header::CONTENT_TYPE};

    use super::{content_type, serve_asset};
    use crate::error::AdminError;

    #[test]
    fn css_is_text_with_charset_and_nosniff() {
        let response = serve_asset(&["css".to_owned(), "admin.css".to_owned()])
            .expect("admin.css is embedded");
        assert_eq!(response.status, StatusCode::OK);
        assert_eq!(
            response.headers.get(CONTENT_TYPE).unwrap(),
            "text/css; charset=utf-8"
        );
        assert_eq!(
            response.headers.get("x-content-type-options").unwrap(),
            "nosniff"
        );
    }

    #[test]
    fn svg_is_image_svg() {
        let response =
            serve_asset(&["icons".to_owned(), "eye.svg".to_owned()]).expect("eye.svg is embedded");
        assert_eq!(response.headers.get(CONTENT_TYPE).unwrap(), "image/svg+xml");
    }

    #[test]
    fn woff2_is_a_font() {
        assert_eq!(
            content_type("fonts/geist-sans-latin-400-normal.woff2"),
            "font/woff2"
        );
    }

    #[test]
    fn an_unknown_extension_is_octet_stream() {
        assert_eq!(
            content_type("misc/sample.unknownext"),
            "application/octet-stream"
        );
    }

    #[test]
    fn a_miss_is_not_found() {
        let error = serve_asset(&["nope".to_owned(), "missing.css".to_owned()]).unwrap_err();
        assert!(matches!(error, AdminError::NotFound { .. }));
    }
}
