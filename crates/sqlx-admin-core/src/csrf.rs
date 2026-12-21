//! CSRF tokens: a per-browser value in an `HttpOnly` cookie, signed into the
//! `<meta name="csrf-token">` token with HMAC-SHA256 (SEC-01).
//!
//! The page token alone is useless: verification requires the matching
//! `SameSite=Strict; HttpOnly` cookie, which a cross-site document cannot read
//! or send.

use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;
use uuid::Uuid;

use crate::{config::AdminConfig, error::AdminError};

/// The cookie carrying the raw CSRF value.
pub const CSRF_COOKIE: &str = "sqlx_admin_csrf";
/// The header carrying the signed token on mutations.
pub const CSRF_HEADER: &str = "x-csrf-token";

type HmacSha256 = Hmac<Sha256>;

/// The token pair of one request: what the page shows and what it sets.
#[derive(Debug, Clone)]
pub struct CsrfContext {
    token: String,
    set_cookie: Option<String>,
}

impl CsrfContext {
    /// Derives the context from the request cookies, issuing a value when none
    /// is present.
    ///
    /// # Errors
    ///
    /// Returns [`AdminError::Internal`] if the HMAC signer rejects the key
    /// length (it cannot for HMAC, but the constructor is fallible).
    pub fn from_request(
        config: &AdminConfig,
        cookies: &[(String, String)],
    ) -> Result<Self, AdminError> {
        let secret = config.csrf_secret_value();
        let existing = cookies
            .iter()
            .find(|(name, _)| name == CSRF_COOKIE)
            .map(|(_, value)| value.clone());
        if let Some(value) = existing {
            return Ok(Self {
                token: sign(secret, &value)?,
                set_cookie: None,
            });
        }
        let value = fresh_value();
        Ok(Self {
            token: sign(secret, &value)?,
            set_cookie: Some(format!(
                "{CSRF_COOKIE}={value}; Path=/; HttpOnly; SameSite=Strict"
            )),
        })
    }

    /// The signed token for the `<meta>` tag.
    #[must_use]
    pub fn token(&self) -> &str {
        &self.token
    }

    /// The `Set-Cookie` value when this response must issue the cookie.
    #[must_use]
    pub fn set_cookie(&self) -> Option<&str> {
        self.set_cookie.as_deref()
    }
}

/// Verifies a mutation's token against the cookie it must match.
///
/// The comparison is constant time (`Hmac::verify_slice`).
///
/// # Errors
///
/// Returns [`AdminError::CsrfInvalid`] when either part is absent, the token
/// is not hex, or it does not match the cookie value's signature.
pub fn verify(
    secret: &[u8],
    cookies: &[(String, String)],
    token: Option<&str>,
) -> Result<(), AdminError> {
    let cookie = cookies
        .iter()
        .find(|(name, _)| name == CSRF_COOKIE)
        .map(|(_, value)| value.as_str());
    let (Some(cookie), Some(token)) = (cookie, token) else {
        return Err(AdminError::CsrfInvalid);
    };
    let Ok(submitted) = hex::decode(token) else {
        return Err(AdminError::CsrfInvalid);
    };
    let mut mac = HmacSha256::new_from_slice(secret).map_err(|_| AdminError::CsrfInvalid)?;
    mac.update(cookie.as_bytes());
    mac.verify_slice(&submitted)
        .map_err(|_| AdminError::CsrfInvalid)
}

/// Signs `value` with the secret, hex-encoded.
fn sign(secret: &[u8], value: &str) -> Result<String, AdminError> {
    let mut mac = HmacSha256::new_from_slice(secret).map_err(|_| AdminError::Internal {
        message: "the CSRF signer rejected the configured secret".to_owned(),
    })?;
    mac.update(value.as_bytes());
    Ok(hex::encode(mac.finalize().into_bytes()))
}

/// A fresh cookie value: 256 bits from two `UUIDv4` drawings.
fn fresh_value() -> String {
    format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple())
}

#[cfg(test)]
mod tests {
    use super::{CSRF_COOKIE, CsrfContext, verify};
    use crate::config::AdminConfig;

    fn cookie(value: &str) -> Vec<(String, String)> {
        vec![(CSRF_COOKIE.to_owned(), value.to_owned())]
    }

    #[test]
    fn a_context_token_verifies_against_its_cookie() {
        let config = AdminConfig::default();
        let context = CsrfContext::from_request(&config, &[]).expect("issues");
        let set_cookie = context
            .set_cookie()
            .expect("a fresh context sets the cookie");
        let value = set_cookie
            .strip_prefix("sqlx_admin_csrf=")
            .and_then(|rest| rest.split(';').next())
            .expect("the cookie carries its value");
        assert!(
            verify(
                config.csrf_secret_value(),
                &cookie(value),
                Some(context.token())
            )
            .is_ok()
        );
    }

    #[test]
    fn an_existing_cookie_is_reused_without_a_new_set_cookie() {
        let config = AdminConfig::default();
        let first = CsrfContext::from_request(&config, &[]).expect("issues");
        let set_cookie = first.set_cookie().expect("fresh");
        let value = set_cookie
            .strip_prefix("sqlx_admin_csrf=")
            .and_then(|rest| rest.split(';').next())
            .expect("value");
        let second = CsrfContext::from_request(&config, &cookie(value)).expect("re-derives");
        assert_eq!(second.token(), first.token());
        assert!(second.set_cookie().is_none());
    }

    #[test]
    fn every_mismatch_is_csrf_invalid() {
        use crate::error::AdminError;

        let config = AdminConfig::default();
        let context = CsrfContext::from_request(&config, &[]).expect("issues");
        let token = context.token();
        let other = CsrfContext::from_request(&config, &[]).expect("issues");
        let truncated: String = token.chars().take(token.len() / 2).collect();
        let cases = [
            (Vec::new(), Some(token)),
            (cookie("value"), None),
            (cookie("value"), Some(other.token())),
            (cookie("value"), Some("not-hex")),
            (cookie("value"), Some(truncated.as_str())),
        ];
        for (cookies, submitted) in cases {
            assert!(matches!(
                verify(config.csrf_secret_value(), &cookies, submitted),
                Err(AdminError::CsrfInvalid)
            ));
        }
    }

    #[test]
    fn different_values_never_share_a_token() {
        let config = AdminConfig::default();
        let a = CsrfContext::from_request(&config, &[]).expect("issues");
        let b = CsrfContext::from_request(&config, &[]).expect("issues");
        assert_ne!(a.token(), b.token());
    }
}
