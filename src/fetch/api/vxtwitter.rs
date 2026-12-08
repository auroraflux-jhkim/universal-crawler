//! vxtwitter API client for extracting X/Twitter post data.
use crate::types::CrawlError;
use regex::Regex;
use serde::Deserialize;
use std::sync::LazyLock;

pub const USER_AGENT: &str = concat!("ucrawl/", env!("CARGO_PKG_VERSION"));

static TWEET_ID_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"status/(\d+)").expect("tweet ID regex"));

#[derive(Debug, Deserialize)]
pub struct VxTwitterPost {
    pub text: Option<String>,
    #[serde(rename = "user_name")]
    pub author: Option<String>,
    pub created_at: Option<String>,
    pub likes: Option<u64>,
    pub retweets: Option<u64>,
}

pub struct VxTwitterClient {
    client: reqwest::Client,
}

impl VxTwitterClient {
    pub fn new() -> anyhow::Result<Self> {
        let client = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .timeout(std::time::Duration::from_secs(15))
            .build()?;
        Ok(Self { client })
    }

    pub async fn fetch(&self, x_url: &str) -> Result<VxTwitterPost, CrawlError> {
        let tweet_id = extract_tweet_id(x_url)
            .ok_or_else(|| CrawlError::Fetch(format!("failed to extract tweet ID: {x_url}")))?;

        let api_url = format!("https://api.vxtwitter.com/Twitter/status/{tweet_id}");
        let resp = self
            .client
            .get(&api_url)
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

        resp.json::<VxTwitterPost>()
            .await
            .map_err(|e| CrawlError::Parse(format!("vxtwitter JSON: {e}")))
    }
}

fn extract_tweet_id(url: &str) -> Option<&str> {
    // https://x.com/user/status/123456 or https://twitter.com/...
    TWEET_ID_RE
        .find(url)
        .and_then(|m| url.get(m.start() + "status/".len()..m.end()))
}

impl Default for VxTwitterClient {
    fn default() -> Self {
        Self::new().expect("failed to initialize VxTwitterClient")
    }
}
