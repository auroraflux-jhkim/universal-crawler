//! Reddit JSON API client for extracting posts and metadata.
use crate::types::CrawlError;
use serde_json::Value;

pub const USER_AGENT: &str = concat!("ucrawl/", env!("CARGO_PKG_VERSION"), " (by u/ucrawl_bot)");

#[derive(Debug)]
pub struct RedditPost {
    pub title: String,
    pub selftext: String,
    pub author: String,
    pub subreddit: String,
    pub score: i64,
    pub url: String,
}

pub struct RedditClient {
    client: reqwest::Client,
}

impl RedditClient {
    pub fn new() -> anyhow::Result<Self> {
        let client = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .timeout(std::time::Duration::from_secs(15))
            .build()?;
        Ok(Self { client })
    }

    /// Fetch post data by appending `.json` to a Reddit URL.
    pub async fn fetch_post(&self, reddit_url: &str) -> Result<RedditPost, CrawlError> {
        let json_url = to_json_url(reddit_url)?;
        let resp = self
            .client
            .get(&json_url)
            .send()
            .await
            .map_err(CrawlError::Network)?;

        if !resp.status().is_success() {
            return Err(CrawlError::Fetch(format!("Reddit HTTP {}", resp.status())));
        }

        let data: Value = resp
            .json()
            .await
            .map_err(|e| CrawlError::Parse(format!("Reddit JSON: {e}")))?;

        parse_post_json(&data)
    }

    /// Fetch a listing of posts from a subreddit page.
    pub async fn fetch_listing(&self, subreddit_url: &str) -> Result<Vec<RedditPost>, CrawlError> {
        let json_url = to_json_url(subreddit_url)?;
        let resp = self
            .client
            .get(&json_url)
            .send()
            .await
            .map_err(CrawlError::Network)?;

        if !resp.status().is_success() {
            return Err(CrawlError::Fetch(format!("Reddit HTTP {}", resp.status())));
        }

        let data: Value = resp
            .json()
            .await
            .map_err(|e| CrawlError::Parse(format!("Reddit JSON: {e}")))?;

        extract_listing(&data)
    }
}

fn to_json_url(url: &str) -> Result<String, CrawlError> {
    let clean = url.trim_end_matches('/');
    if clean.ends_with(".json") {
        return Ok(clean.to_string());
    }
    Ok(format!("{clean}.json"))
}

/// Parse a Reddit post from the JSON array returned by `<post-url>.json`.
pub fn parse_post_json(data: &Value) -> Result<RedditPost, CrawlError> {
    let post_data = data
        .get(0)
        .and_then(|l| l.get("data"))
        .and_then(|d| d.get("children"))
        .and_then(|c| c.get(0))
        .and_then(|c| c.get("data"))
        .ok_or_else(|| CrawlError::Parse("missing Reddit post data".into()))?;

    Ok(RedditPost {
        title: post_data["title"].as_str().unwrap_or("").to_string(),
        selftext: post_data["selftext"].as_str().unwrap_or("").to_string(),
        author: post_data["author"].as_str().unwrap_or("").to_string(),
        subreddit: post_data["subreddit"].as_str().unwrap_or("").to_string(),
        score: post_data["score"].as_i64().unwrap_or(0),
        url: post_data["url"].as_str().unwrap_or("").to_string(),
    })
}

fn extract_listing(data: &Value) -> Result<Vec<RedditPost>, CrawlError> {
    let children = data
        .get("data")
        .and_then(|d| d.get("children"))
        .and_then(|c| c.as_array())
        .ok_or_else(|| CrawlError::Parse("missing Reddit listing data".into()))?;

    let posts = children
        .iter()
        .filter_map(|item| {
            let d = item.get("data")?;
            Some(RedditPost {
                title: d["title"].as_str().unwrap_or("").to_string(),
                selftext: d["selftext"].as_str().unwrap_or("").to_string(),
                author: d["author"].as_str().unwrap_or("").to_string(),
                subreddit: d["subreddit"].as_str().unwrap_or("").to_string(),
                score: d["score"].as_i64().unwrap_or(0),
                url: d["url"].as_str().unwrap_or("").to_string(),
            })
        })
        .collect();

    Ok(posts)
}

impl Default for RedditClient {
    fn default() -> Self {
        Self::new().expect("failed to initialize RedditClient")
    }
}
