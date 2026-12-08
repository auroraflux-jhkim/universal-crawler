//! Reddit JSON API client for extracting posts and subreddit listings.

use std::time::Duration;

use serde_json::Value;

use crate::fetch::http::{MAX_RESPONSE_BYTES, read_bounded_json, ssrf_safe_redirect_policy};
use crate::types::CrawlError;

/// `User-Agent` header sent by [`RedditClient`].
pub const USER_AGENT: &str = concat!("ucrawl/", env!("CARGO_PKG_VERSION"), " (by u/ucrawl_bot)");

const DEFAULT_API_TIMEOUT: Duration = Duration::from_secs(15);

/// Extracted fields of a Reddit submission.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RedditPost {
    /// Post title.
    pub title: String,
    /// Self-post Markdown body (empty for link posts).
    pub selftext: String,
    /// Reddit username of the author.
    pub author: String,
    /// Subreddit name (without `r/` prefix).
    pub subreddit: String,
    /// Net upvote score.
    pub score: i64,
    /// Canonical or linked URL of the post.
    pub url: String,
}

/// Asynchronous client for Reddit's public `.json` endpoints.
#[derive(Debug, Clone)]
pub struct RedditClient {
    client: reqwest::Client,
}

impl RedditClient {
    /// Create a new [`RedditClient`] with a reusable `reqwest::Client`.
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

    async fn fetch_json(&self, url: &str, timeout: Duration) -> Result<Value, CrawlError> {
        let json_url = to_json_url(url);
        let resp = self
            .client
            .get(&json_url)
            .timeout(timeout)
            .send()
            .await
            .map_err(CrawlError::Network)?;

        if !resp.status().is_success() {
            return Err(CrawlError::Fetch(format!("Reddit HTTP {}", resp.status())));
        }

        read_bounded_json(resp, MAX_RESPONSE_BYTES, "Reddit JSON").await
    }

    /// Fetch post data by appending `.json` to a Reddit post URL using the default timeout.
    ///
    /// # Errors
    ///
    /// Returns [`CrawlError`] on network, HTTP, size-limit, or JSON parse failure.
    pub async fn fetch_post(&self, reddit_url: &str) -> Result<RedditPost, CrawlError> {
        self.fetch_post_with_timeout(reddit_url, DEFAULT_API_TIMEOUT)
            .await
    }

    /// Fetch post data with an explicit per-request `timeout`.
    ///
    /// # Errors
    ///
    /// Returns [`CrawlError`] on network, HTTP, size-limit, or JSON parse failure.
    pub async fn fetch_post_with_timeout(
        &self,
        reddit_url: &str,
        timeout: Duration,
    ) -> Result<RedditPost, CrawlError> {
        let data = self.fetch_json(reddit_url, timeout).await?;
        parse_post_json(&data)
    }

    /// Fetch a listing of posts from a subreddit URL using the default timeout.
    ///
    /// # Errors
    ///
    /// Returns [`CrawlError`] on network, HTTP, size-limit, or JSON parse failure.
    pub async fn fetch_listing(&self, subreddit_url: &str) -> Result<Vec<RedditPost>, CrawlError> {
        self.fetch_listing_with_timeout(subreddit_url, DEFAULT_API_TIMEOUT)
            .await
    }

    /// Fetch a listing of posts from a subreddit URL with an explicit per-request `timeout`.
    ///
    /// # Errors
    ///
    /// Returns [`CrawlError`] on network, HTTP, size-limit, or JSON parse failure.
    pub async fn fetch_listing_with_timeout(
        &self,
        subreddit_url: &str,
        timeout: Duration,
    ) -> Result<Vec<RedditPost>, CrawlError> {
        let data = self.fetch_json(subreddit_url, timeout).await?;
        extract_listing(&data)
    }
}

fn to_json_url(url: &str) -> String {
    let clean = url.trim_end_matches('/');
    if clean
        .as_bytes()
        .last_chunk::<5>()
        .is_some_and(|tail| tail.eq_ignore_ascii_case(b".json"))
    {
        clean.to_string()
    } else {
        format!("{clean}.json")
    }
}

fn extract_post_fields(data: &Value) -> RedditPost {
    RedditPost {
        title: data["title"].as_str().unwrap_or("").to_string(),
        selftext: data["selftext"].as_str().unwrap_or("").to_string(),
        author: data["author"].as_str().unwrap_or("").to_string(),
        subreddit: data["subreddit"].as_str().unwrap_or("").to_string(),
        score: data["score"].as_i64().unwrap_or(0),
        url: data["url"].as_str().unwrap_or("").to_string(),
    }
}

/// Parse a Reddit post from the JSON array returned by `<post-url>.json`.
///
/// # Errors
///
/// Returns [`CrawlError::Parse`] if the expected Reddit listing structure is missing.
pub fn parse_post_json(data: &Value) -> Result<RedditPost, CrawlError> {
    let post_data = data
        .get(0)
        .and_then(|l| l.get("data"))
        .and_then(|d| d.get("children"))
        .and_then(|c| c.get(0))
        .and_then(|c| c.get("data"))
        .ok_or_else(|| CrawlError::Parse("missing Reddit post data".into()))?;

    Ok(extract_post_fields(post_data))
}

fn extract_listing(data: &Value) -> Result<Vec<RedditPost>, CrawlError> {
    let children = data
        .get("data")
        .and_then(|d| d.get("children"))
        .and_then(|c| c.as_array())
        .ok_or_else(|| CrawlError::Parse("missing Reddit listing data".into()))?;

    let posts = children
        .iter()
        .filter_map(|item| item.get("data").map(extract_post_fields))
        .collect();

    Ok(posts)
}
