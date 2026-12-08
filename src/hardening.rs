//! URL security validation: SSRF protection, scheme restriction, and length limits.

use std::fmt;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::ops::Deref;

use url::Url;

use crate::types::ErrorCode;

/// Maximum permitted raw URL length in bytes.
pub const MAX_URL_LEN: usize = 2048;

/// Errors returned when a URL fails security or input validation.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum HardeningError {
    /// The URL is malformed, empty, too long, contains control bytes, uses a disallowed
    /// scheme, or is not on `UCRAWL_ALLOWED_HOSTS`.
    #[error("INVALID_INPUT: {0}")]
    InvalidInput(String),
    /// The URL resolves to a private, loopback, link-local, or reserved address.
    #[error("SSRF_BLOCKED: {0}")]
    SsrfBlocked(String),
}

impl HardeningError {
    /// Return the structured [`ErrorCode`] for this validation failure.
    #[must_use]
    pub const fn error_code(&self) -> ErrorCode {
        match self {
            Self::InvalidInput(_) => ErrorCode::InvalidInput,
            Self::SsrfBlocked(_) => ErrorCode::SsrfBlocked,
        }
    }
}

/// An HTTP/HTTPS URL that has passed length, control-byte, scheme, and SSRF validation.
///
/// # Examples
///
/// ```
/// use ucrawl::hardening::ValidatedUrl;
///
/// let url = ValidatedUrl::parse("https://example.com/docs")?;
/// assert_eq!(url.host_str(), "example.com");
/// assert!(ValidatedUrl::parse("http://127.0.0.1/admin").is_err());
/// # Ok::<(), ucrawl::hardening::HardeningError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ValidatedUrl {
    url: Url,
}

impl ValidatedUrl {
    /// Validate and parse a raw URL string.
    ///
    /// Enforces:
    /// - Non-empty input up to [`MAX_URL_LEN`] bytes
    /// - No ASCII control characters (`0x00..=0x1F`, `0x7F`)
    /// - Only `http` and `https` schemes
    /// - `UCRAWL_ALLOWED_HOSTS` allowlist (if set in the environment)
    /// - SSRF blocking for `localhost` and private/loopback/link-local/reserved IPs
    ///
    /// # Errors
    ///
    /// Returns [`HardeningError::InvalidInput`] for malformed or disallowed inputs and
    /// [`HardeningError::SsrfBlocked`] for blocked hosts or IP ranges.
    pub fn parse(raw: &str) -> Result<Self, HardeningError> {
        if raw.len() > MAX_URL_LEN {
            return Err(HardeningError::InvalidInput(format!(
                "URL exceeds {MAX_URL_LEN} characters (got {})",
                raw.len()
            )));
        }

        if raw.is_empty() {
            return Err(HardeningError::InvalidInput("URL must not be empty".into()));
        }

        if raw.bytes().any(|b| b < 0x20 || b == 0x7F) {
            return Err(HardeningError::InvalidInput(
                "URL contains control characters".into(),
            ));
        }

        let url = Url::parse(raw)
            .map_err(|e| HardeningError::InvalidInput(format!("invalid URL: {e}")))?;

        match url.scheme() {
            "http" | "https" => {}
            s => {
                return Err(HardeningError::InvalidInput(format!(
                    "unsupported scheme '{s}': only http/https allowed"
                )));
            }
        }

        let host = url
            .host_str()
            .ok_or_else(|| HardeningError::InvalidInput("URL has no host".into()))?;

        // SECURITY: Hosts listed in UCRAWL_ALLOWED_HOSTS are exempt from SSRF IP checks.
        // This environment variable is explicitly configured by the operator and trusted;
        // permitting access to internal hosts is the operator's responsibility.
        // Note that literal private IPs (e.g., 169.254.169.254) will also pass if listed.
        if let Ok(allowed) = std::env::var("UCRAWL_ALLOWED_HOSTS") {
            let is_allowed = allowed.split(',').any(|s| s.trim() == host);
            if !is_allowed {
                return Err(HardeningError::InvalidInput(format!(
                    "host '{host}' is not in UCRAWL_ALLOWED_HOSTS"
                )));
            }
            return Ok(Self { url });
        }

        match url.host() {
            Some(url::Host::Ipv4(v4)) => check_ssrf_ip(IpAddr::V4(v4))?,
            Some(url::Host::Ipv6(v6)) => check_ssrf_ip(IpAddr::V6(v6))?,
            _ => {}
        }

        if host.trim_end_matches('.').eq_ignore_ascii_case("localhost") {
            return Err(HardeningError::SsrfBlocked(format!(
                "host '{host}' is not allowed"
            )));
        }

        Ok(Self { url })
    }

    /// Borrow the underlying [`Url`].
    #[must_use]
    pub const fn as_url(&self) -> &Url {
        &self.url
    }

    /// Consume this wrapper and return the underlying [`Url`].
    #[must_use]
    pub fn into_url(self) -> Url {
        self.url
    }

    /// Return the serialized URL string.
    #[must_use]
    pub fn as_str(&self) -> &str {
        self.url.as_str()
    }

    /// Return the validated host string.
    #[must_use]
    pub fn host_str(&self) -> &str {
        self.url.host_str().unwrap_or_default()
    }
}

impl Deref for ValidatedUrl {
    type Target = Url;

    fn deref(&self) -> &Self::Target {
        &self.url
    }
}

impl AsRef<str> for ValidatedUrl {
    fn as_ref(&self) -> &str {
        self.url.as_str()
    }
}

impl fmt::Display for ValidatedUrl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.url.as_str())
    }
}

impl From<ValidatedUrl> for Url {
    fn from(value: ValidatedUrl) -> Self {
        value.url
    }
}

/// Validate a raw URL string against SSRF, scheme, and length constraints.
///
/// Convenience wrapper around [`ValidatedUrl::parse`].
///
/// # Errors
///
/// Returns [`HardeningError::InvalidInput`] or [`HardeningError::SsrfBlocked`] if validation fails.
///
/// # Examples
///
/// ```
/// use ucrawl::hardening::validate_url;
///
/// let url = validate_url("https://example.com/article")?;
/// assert_eq!(url.scheme(), "https");
/// # Ok::<(), ucrawl::hardening::HardeningError>(())
/// ```
pub fn validate_url(raw: &str) -> Result<Url, HardeningError> {
    ValidatedUrl::parse(raw).map(ValidatedUrl::into_url)
}

const fn is_blocked_ipv4(v4: Ipv4Addr) -> bool {
    v4.is_loopback()
        || v4.is_private()
        || v4.is_link_local()
        || v4.is_broadcast()
        || v4.is_unspecified()
}

const fn is_blocked_ipv6(v6: Ipv6Addr) -> bool {
    let seg0 = v6.segments()[0];
    let is_unique_local = (seg0 & 0xfe00) == 0xfc00; // fc00::/7
    let is_link_local = (seg0 & 0xffc0) == 0xfe80; // fe80::/10
    v6.is_loopback()
        || v6.is_unspecified()
        || is_unique_local
        || is_link_local
        || match v6.to_ipv4_mapped() {
            Some(v4) => is_blocked_ipv4(v4),
            None => false,
        }
}

fn check_ssrf_ip(ip: IpAddr) -> Result<(), HardeningError> {
    let blocked = match ip {
        IpAddr::V4(v4) => is_blocked_ipv4(v4),
        IpAddr::V6(v6) => is_blocked_ipv6(v6),
    };

    if blocked {
        return Err(HardeningError::SsrfBlocked(format!(
            "access to private/reserved IP {ip} is blocked"
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_http_url() {
        assert!(validate_url("http://example.com").is_ok());
    }

    #[test]
    fn valid_https_with_path() {
        assert!(validate_url("https://example.com/path?q=1").is_ok());
    }

    #[test]
    fn reject_ftp_scheme() {
        let err = validate_url("ftp://example.com").unwrap_err();
        assert_eq!(err.error_code(), ErrorCode::InvalidInput);
    }

    #[test]
    fn reject_file_scheme() {
        let err = validate_url("file:///etc/passwd").unwrap_err();
        assert_eq!(err.error_code(), ErrorCode::InvalidInput);
    }

    #[test]
    fn reject_empty_string() {
        let err = validate_url("").unwrap_err();
        assert_eq!(err.error_code(), ErrorCode::InvalidInput);
    }

    #[test]
    fn reject_url_too_long() {
        let long_url = format!("https://example.com/{}", "a".repeat(2040));
        let err = validate_url(&long_url).unwrap_err();
        assert_eq!(err.error_code(), ErrorCode::InvalidInput);
    }

    #[test]
    fn accept_url_at_limit() {
        let path_len = 2048 - "https://example.com/".len();
        let url = format!("https://example.com/{}", "a".repeat(path_len));
        assert_eq!(url.len(), 2048);
        assert!(validate_url(&url).is_ok());
    }

    #[test]
    fn reject_ssrf_loopback() {
        let err = validate_url("http://127.0.0.1").unwrap_err();
        assert_eq!(err.error_code(), ErrorCode::SsrfBlocked);
    }

    #[test]
    fn reject_ssrf_class_a_private() {
        let err = validate_url("http://10.0.0.1").unwrap_err();
        assert_eq!(err.error_code(), ErrorCode::SsrfBlocked);
    }

    #[test]
    fn reject_ssrf_class_c_private() {
        let err = validate_url("http://192.168.1.1").unwrap_err();
        assert_eq!(err.error_code(), ErrorCode::SsrfBlocked);
    }

    #[test]
    fn reject_ssrf_class_b_private() {
        let err = validate_url("http://172.16.0.1").unwrap_err();
        assert_eq!(err.error_code(), ErrorCode::SsrfBlocked);
    }

    #[test]
    fn reject_ssrf_link_local() {
        let err = validate_url("http://169.254.169.254").unwrap_err();
        assert_eq!(err.error_code(), ErrorCode::SsrfBlocked);
    }

    #[test]
    fn reject_control_characters() {
        let err = validate_url("http://example.com/\x00path").unwrap_err();
        assert_eq!(err.error_code(), ErrorCode::InvalidInput);
    }

    #[test]
    fn reject_localhost() {
        let err = validate_url("http://localhost/admin").unwrap_err();
        assert_eq!(err.error_code(), ErrorCode::SsrfBlocked);
    }

    #[test]
    fn reject_localhost_trailing_dot() {
        let err = validate_url("http://localhost./admin").unwrap_err();
        assert_eq!(err.error_code(), ErrorCode::SsrfBlocked);
    }

    #[test]
    fn reject_ssrf_ipv6_loopback() {
        let err = validate_url("http://[::1]/admin").unwrap_err();
        assert_eq!(err.error_code(), ErrorCode::SsrfBlocked);
    }

    #[test]
    fn reject_ssrf_ipv6_unspecified() {
        let err = validate_url("http://[::]/").unwrap_err();
        assert_eq!(err.error_code(), ErrorCode::SsrfBlocked);
    }

    #[test]
    fn reject_ssrf_ipv4_mapped_ipv6() {
        let err = validate_url("http://[::ffff:127.0.0.1]/").unwrap_err();
        assert_eq!(err.error_code(), ErrorCode::SsrfBlocked);
    }

    #[test]
    fn reject_ssrf_ipv6_unique_local_and_link_local() {
        assert_eq!(
            validate_url("http://[fc00::1]/").unwrap_err().error_code(),
            ErrorCode::SsrfBlocked
        );
        assert_eq!(
            validate_url("http://[fd12:3456::1]/")
                .unwrap_err()
                .error_code(),
            ErrorCode::SsrfBlocked
        );
        assert_eq!(
            validate_url("http://[fe80::1]/").unwrap_err().error_code(),
            ErrorCode::SsrfBlocked
        );
    }

    #[test]
    fn validated_url_accessors() {
        let v = ValidatedUrl::parse("https://example.com/a").unwrap();
        assert_eq!(v.host_str(), "example.com");
        assert_eq!(v.as_str(), "https://example.com/a");
        assert_eq!(v.to_string(), "https://example.com/a");
    }
}
