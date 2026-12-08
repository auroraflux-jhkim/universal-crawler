//! Shared HTTP utilities: bounded response body readers and SSRF-safe redirect policy.

use serde::de::DeserializeOwned;

use crate::hardening::validate_url;
use crate::types::CrawlError;

/// Maximum response body size buffered into memory (10 MiB).
pub(crate) const MAX_RESPONSE_BYTES: usize = 10 * 1024 * 1024;

/// Maximum number of HTTP redirects followed per request.
pub(crate) const MAX_REDIRECTS: usize = 10;

/// Build a `reqwest` redirect policy that caps hops at [`MAX_REDIRECTS`] and
/// validates every redirect target against [`validate_url`] to prevent SSRF via redirects.
pub(crate) fn ssrf_safe_redirect_policy() -> reqwest::redirect::Policy {
    reqwest::redirect::Policy::custom(|attempt| {
        if attempt.previous().len() >= MAX_REDIRECTS {
            attempt.error("too many redirects")
        } else if let Err(err) = validate_url(attempt.url().as_str()) {
            attempt.error(err)
        } else {
            attempt.follow()
        }
    })
}

/// Stream an HTTP response body into a byte vector while enforcing a hard `max_bytes` cap.
pub(crate) async fn read_bounded_bytes(
    mut resp: reqwest::Response,
    max_bytes: usize,
) -> Result<Vec<u8>, CrawlError> {
    if let Some(len) = resp.content_length()
        && usize::try_from(len).map_or(true, |n| n > max_bytes)
    {
        return Err(CrawlError::ResponseTooLarge {
            limit_bytes: max_bytes,
        });
    }

    let initial_cap = resp
        .content_length()
        .and_then(|n| usize::try_from(n).ok())
        .map_or(0, |n| n.min(max_bytes));
    let mut buf = Vec::with_capacity(initial_cap);

    while let Some(chunk) = resp.chunk().await.map_err(CrawlError::Network)? {
        if buf.len().saturating_add(chunk.len()) > max_bytes {
            return Err(CrawlError::ResponseTooLarge {
                limit_bytes: max_bytes,
            });
        }
        buf.extend_from_slice(&chunk);
    }

    Ok(buf)
}

/// Read a bounded UTF-8 response body (falling back to lossy UTF-8 conversion for
/// non-UTF-8 pages, matching `reqwest::Response::text` ergonomics).
pub(crate) async fn read_bounded_text(
    resp: reqwest::Response,
    max_bytes: usize,
) -> Result<String, CrawlError> {
    let bytes = read_bounded_bytes(resp, max_bytes).await?;
    Ok(match String::from_utf8(bytes) {
        Ok(s) => s,
        Err(err) => String::from_utf8_lossy(err.as_bytes()).into_owned(),
    })
}

/// Read and deserialize a bounded JSON response body.
pub(crate) async fn read_bounded_json<T: DeserializeOwned>(
    resp: reqwest::Response,
    max_bytes: usize,
    context: &str,
) -> Result<T, CrawlError> {
    let bytes = read_bounded_bytes(resp, max_bytes).await?;
    serde_json::from_slice(&bytes).map_err(|e| CrawlError::Parse(format!("{context}: {e}")))
}
