//! vxtwitter API client for extracting X/Twitter post data.

use std::time::Duration;

use serde::Deserialize;

use crate::fetch::http::{MAX_RESPONSE_BYTES, read_bounded_json, ssrf_safe_redirect_policy};
use crate::types::CrawlError;

/// `User-Agent` header sent by [`VxTwitterClient`].
pub const USER_AGENT: &str = concat!("ucrawl/", env!("CARGO_PKG_VERSION"));

const DEFAULT_API_TIMEOUT: Duration = Duration::from_secs(15);

/// Deserialized post payload from `api.vxtwitter.com`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct VxTwitterPost {
    /// Post text body.
    pub text: Option<String>,
    /// Display name of the author (`user_name` in the API response).
    #[serde(rename = "user_name")]
    pub author: Option<String>,
    /// Creation timestamp string from the API.
    pub created_at: Option<String>,
    /// Like count, if reported.
    pub likes: Option<u64>,
    /// Retweet/repost count, if reported.
    pub retweets: Option<u64>,
}

/// Asynchronous client for the public vxtwitter JSON API.
#[derive(Debug, Clone)]
pub struct VxTwitterClient {
    client: reqwest::Client,
}

impl VxTwitterClient {
    /// Create a new [`VxTwitterClient`] with a reusable `reqwest::Client`.
    ///
    /// # Errors
    ///
    /// Returns [`CrawlError::Network`] if the HTTP client fails to initialize.
    pub fn new() -> Result<Self, CrawlError> {
        let client = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .timeout(DEFAULT_API_TIMEOUT)
            .redirect(ssrf_safe_redirect_policy())
            .build()?;
        Ok(Self { client })
    }

    /// Fetch an X/Twitter post by URL using the default timeout.
    ///
    /// # Errors
    ///
    /// Returns [`CrawlError`] if the tweet ID cannot be extracted or the API request fails.
    pub async fn fetch(&self, x_url: &str) -> Result<VxTwitterPost, CrawlError> {
        self.fetch_with_timeout(x_url, DEFAULT_API_TIMEOUT).await
    }

    /// Fetch an X/Twitter post by URL with an explicit per-request `timeout`.
    ///
    /// # Errors
    ///
    /// Returns [`CrawlError`] if the tweet ID cannot be extracted or the API request fails.
    pub async fn fetch_with_timeout(
        &self,
        x_url: &str,
        timeout: Duration,
    ) -> Result<VxTwitterPost, CrawlError> {
        let tweet_id = extract_tweet_id(x_url)
            .ok_or_else(|| CrawlError::Fetch(format!("failed to extract tweet ID: {x_url}")))?;

        let api_url = format!("https://api.vxtwitter.com/Twitter/status/{tweet_id}");
        let resp = self
            .client
            .get(&api_url)
            .timeout(timeout)
            .send()
            .await
            .map_err(CrawlError::Network)?;

        if resp.status() == 404 {
            return Err(CrawlError::Fetch(format!("post not found: {tweet_id}")));
        }
        if !resp.status().is_success() {
            return Err(CrawlError::Fetch(format!(
                "vxtwitter HTTP {}",
                resp.status()
            )));
        }

        read_bounded_json(resp, MAX_RESPONSE_BYTES, "vxtwitter JSON").await
    }
}

/// Extract the numeric tweet ID following `status/` in an X/Twitter URL.
fn extract_tweet_id(url: &str) -> Option<&str> {
    let marker = "status/";
    let idx = url.find(marker)?;
    let rest = &url[idx + marker.len()..];
    let digit_len = rest.bytes().take_while(u8::is_ascii_digit).count();
    if digit_len == 0 {
        None
    } else {
        Some(&rest[..digit_len])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_tweet_id_from_x_and_twitter_urls() {
        assert_eq!(
            extract_tweet_id("https://x.com/user/status/1234567890?s=20"),
            Some("1234567890")
        );
        assert_eq!(
            extract_tweet_id("https://twitter.com/user/status/98765"),
            Some("98765")
        );
        assert_eq!(extract_tweet_id("https://x.com/user/status/"), None);
        assert_eq!(extract_tweet_id("https://x.com/user"), None);
    }
}
