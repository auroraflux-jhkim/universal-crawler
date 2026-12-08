//! URL security validation: SSRF protection, scheme restriction, and length limits.

use std::net::IpAddr;

use url::Url;

const MAX_URL_LEN: usize = 2048;

#[derive(Debug, thiserror::Error)]
pub enum HardeningError {
    #[error("INVALID_INPUT: {0}")]
    InvalidInput(String),
    #[error("SSRF_BLOCKED: {0}")]
    SsrfBlocked(String),
}

impl HardeningError {
    pub fn error_code(&self) -> &'static str {
        match self {
            HardeningError::InvalidInput(_) => "INVALID_INPUT",
            HardeningError::SsrfBlocked(_) => "SSRF_BLOCKED",
        }
    }
}

pub fn validate_url(raw: &str) -> Result<Url, HardeningError> {
    // Length check
    if raw.len() > MAX_URL_LEN {
        return Err(HardeningError::InvalidInput(format!(
            "URL exceeds {MAX_URL_LEN} characters (got {})",
            raw.len()
        )));
    }

    // Reject empty string
    if raw.is_empty() {
        return Err(HardeningError::InvalidInput("URL must not be empty".into()));
    }

    // Reject control characters (0x00-0x1F, 0x7F)
    if raw.chars().any(|c| (c as u32) < 0x20 || c as u32 == 0x7F) {
        return Err(HardeningError::InvalidInput(
            "URL contains control characters".into(),
        ));
    }

    let url =
        Url::parse(raw).map_err(|e| HardeningError::InvalidInput(format!("invalid URL: {e}")))?;

    // Scheme check
    match url.scheme() {
        "http" | "https" => {}
        s => {
            return Err(HardeningError::InvalidInput(format!(
                "unsupported scheme '{s}': only http/https allowed"
            )));
        }
    }

    // Extract host
    let host = url
        .host_str()
        .ok_or_else(|| HardeningError::InvalidInput("URL has no host".into()))?;

    // Check host allowlist environment variable.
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
        return Ok(url);
    }

    // SSRF protection: check parsed IP hosts (handles IPv4, bracketed IPv6, and IPv4-mapped IPv6)
    match url.host() {
        Some(url::Host::Ipv4(v4)) => check_ssrf_ip(IpAddr::V4(v4))?,
        Some(url::Host::Ipv6(v6)) => check_ssrf_ip(IpAddr::V6(v6))?,
        _ => {}
    }

    // Also block localhost hostname (with or without trailing DNS root dot)
    if host.trim_end_matches('.') == "localhost" {
        return Err(HardeningError::SsrfBlocked(format!(
            "host '{host}' is not allowed"
        )));
    }

    Ok(url)
}

fn is_blocked_ipv4(v4: std::net::Ipv4Addr) -> bool {
    let octets = v4.octets();
    matches!(octets[0], 127)                                        // 127.0.0.0/8
        || matches!(octets[0], 10)                                  // 10.0.0.0/8
        || (octets[0] == 172 && octets[1] >= 16 && octets[1] <= 31) // 172.16.0.0/12
        || (octets[0] == 192 && octets[1] == 168)                   // 192.168.0.0/16
        || (octets[0] == 169 && octets[1] == 254)                   // 169.254.0.0/16
        || v4.is_broadcast()                                        // 255.255.255.255
        || v4.is_unspecified() // 0.0.0.0
}

fn check_ssrf_ip(ip: IpAddr) -> Result<(), HardeningError> {
    let blocked = match ip {
        IpAddr::V4(v4) => is_blocked_ipv4(v4),
        IpAddr::V6(v6) => {
            v6.is_loopback()
                || v6.is_unspecified()
                || v6.to_ipv4_mapped().is_some_and(is_blocked_ipv4)
        }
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
        assert_eq!(err.error_code(), "INVALID_INPUT");
    }

    #[test]
    fn reject_file_scheme() {
        let err = validate_url("file:///etc/passwd").unwrap_err();
        assert_eq!(err.error_code(), "INVALID_INPUT");
    }

    #[test]
    fn reject_empty_string() {
        let err = validate_url("").unwrap_err();
        assert_eq!(err.error_code(), "INVALID_INPUT");
    }

    #[test]
    fn reject_url_too_long() {
        let long_url = format!("https://example.com/{}", "a".repeat(2040));
        let err = validate_url(&long_url).unwrap_err();
        assert_eq!(err.error_code(), "INVALID_INPUT");
    }

    #[test]
    fn accept_url_at_limit() {
        // A URL of exactly 2048 characters should pass
        let path_len = 2048 - "https://example.com/".len();
        let url = format!("https://example.com/{}", "a".repeat(path_len));
        assert_eq!(url.len(), 2048);
        assert!(validate_url(&url).is_ok());
    }

    #[test]
    fn reject_ssrf_loopback() {
        let err = validate_url("http://127.0.0.1").unwrap_err();
        assert_eq!(err.error_code(), "SSRF_BLOCKED");
    }

    #[test]
    fn reject_ssrf_class_a_private() {
        let err = validate_url("http://10.0.0.1").unwrap_err();
        assert_eq!(err.error_code(), "SSRF_BLOCKED");
    }

    #[test]
    fn reject_ssrf_class_c_private() {
        let err = validate_url("http://192.168.1.1").unwrap_err();
        assert_eq!(err.error_code(), "SSRF_BLOCKED");
    }

    #[test]
    fn reject_ssrf_class_b_private() {
        let err = validate_url("http://172.16.0.1").unwrap_err();
        assert_eq!(err.error_code(), "SSRF_BLOCKED");
    }

    #[test]
    fn reject_ssrf_link_local() {
        let err = validate_url("http://169.254.169.254").unwrap_err();
        assert_eq!(err.error_code(), "SSRF_BLOCKED");
    }

    #[test]
    fn reject_control_characters() {
        let err = validate_url("http://example.com/\x00path").unwrap_err();
        assert_eq!(err.error_code(), "INVALID_INPUT");
    }

    #[test]
    fn reject_localhost() {
        let err = validate_url("http://localhost/admin").unwrap_err();
        assert_eq!(err.error_code(), "SSRF_BLOCKED");
    }

    #[test]
    fn reject_localhost_trailing_dot() {
        let err = validate_url("http://localhost./admin").unwrap_err();
        assert_eq!(err.error_code(), "SSRF_BLOCKED");
    }

    #[test]
    fn reject_ssrf_ipv6_loopback() {
        let err = validate_url("http://[::1]/admin").unwrap_err();
        assert_eq!(err.error_code(), "SSRF_BLOCKED");
    }

    #[test]
    fn reject_ssrf_ipv6_unspecified() {
        let err = validate_url("http://[::]/").unwrap_err();
        assert_eq!(err.error_code(), "SSRF_BLOCKED");
    }

    #[test]
    fn reject_ssrf_ipv4_mapped_ipv6() {
        let err = validate_url("http://[::ffff:127.0.0.1]/").unwrap_err();
        assert_eq!(err.error_code(), "SSRF_BLOCKED");
    }
}
