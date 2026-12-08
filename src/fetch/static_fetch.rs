//! Static HTTP fetcher with SSRF-safe redirects and bounded response buffering.

use std::time::Duration;

use reqwest::Client;

use crate::fetch::http::{MAX_RESPONSE_BYTES, read_bounded_text, ssrf_safe_redirect_policy};
use crate::types::{CrawlError, DEFAULT_TIMEOUT};

/// `User-Agent` header sent by [`StaticFetcher`].
pub const USER_AGENT: &str = concat!(
    "Mozilla/5.0 (compatible; ucrawl/",
    env!("CARGO_PKG_VERSION"),
    ")"
);

/// Asynchronous static HTTP client backed by a reusable `reqwest::Client`.
#[derive(Debug, Clone)]
pub struct StaticFetcher {
    client: Client,
}

/// Raw HTTP response returned by [`StaticFetcher`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FetchResponse {
    /// Final URL after following redirects.
    pub url: String,
    /// Decoded response body text.
    pub html: String,
    /// Response `Content-Type` header value (defaults to `"text/html"`).
    pub content_type: String,
    /// HTTP status code.
    pub status: u16,
}

impl StaticFetcher {
    /// Build a new [`StaticFetcher`] with gzip, SSRF-safe redirects, and default timeout.
    ///
    /// # Errors
    ///
    /// Returns [`CrawlError::Network`] if the underlying HTTP client fails to initialize.
    pub fn new() -> Result<Self, CrawlError> {
        let client = Client::builder()
            .timeout(DEFAULT_TIMEOUT)
            .user_agent(USER_AGENT)
            .redirect(ssrf_safe_redirect_policy())
            .gzip(true)
            .build()?;
        Ok(Self { client })
    }

    /// Fetch `url` using the default 30-second timeout.
    ///
    /// # Errors
    ///
    /// Returns [`CrawlError::Network`], [`CrawlError::Fetch`], or [`CrawlError::ResponseTooLarge`].
    pub async fn fetch(&self, url: &str) -> Result<FetchResponse, CrawlError> {
        self.fetch_with_timeout(url, DEFAULT_TIMEOUT).await
    }

    /// Fetch `url` with an explicit per-request `timeout`.
    ///
    /// # Errors
    ///
    /// Returns [`CrawlError::Network`], [`CrawlError::Fetch`], or [`CrawlError::ResponseTooLarge`].
    pub async fn fetch_with_timeout(
        &self,
        url: &str,
        timeout: Duration,
    ) -> Result<FetchResponse, CrawlError> {
        let resp = self
            .client
            .get(url)
            .timeout(timeout)
            .send()
            .await
            .map_err(CrawlError::Network)?;

        let status = resp.status().as_u16();
        let final_url = resp.url().to_string();
        let content_type = resp
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("text/html")
            .to_string();

        if status == 403 || status == 429 {
            return Err(CrawlError::Fetch(format!(
                "HTTP {status} — headless fallback required"
            )));
        }
        if status >= 400 {
            return Err(CrawlError::Fetch(format!("HTTP {status}")));
        }

        let html = read_bounded_text(resp, MAX_RESPONSE_BYTES).await?;

        Ok(FetchResponse {
            url: final_url,
            html,
            content_type,
            status,
        })
    }
}
