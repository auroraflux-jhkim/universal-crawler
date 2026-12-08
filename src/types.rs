use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CrawlResult {
    pub url: String,
    pub title: Option<String>,
    pub content: String,
    pub format: OutputFormat,
    pub source_type: SourceType,
    pub cached: bool,
    pub fetched_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum OutputFormat {
    Markdown,
    Json,
    Raw,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum SourceType {
    Article,
    Academic,
    Social,
    Transcript,
    Raw,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum FetchStrategy {
    Static,
    Headless,
    Api,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum ParseStrategy {
    Article,
    Academic,
    Social,
    Transcript,
    Raw,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuthMethod {
    XVxtwitter,
    ThreadsSession,
    Reddit,
    None,
}

#[derive(Debug, Clone)]
pub struct RouteMatch {
    pub fetch: FetchStrategy,
    pub parse: ParseStrategy,
    pub auth: AuthMethod,
    pub fallback: Option<FetchStrategy>,
}

#[derive(Debug, Clone)]
pub struct CrawlRequest {
    pub url: String,
    pub format: OutputFormat,
    pub no_cache: bool,
    pub strategy: Option<FetchStrategy>,
    /// Request timeout in seconds (1..=300). Default: 30.
    pub timeout_secs: u64,
}

impl Default for CrawlRequest {
    fn default() -> Self {
        Self {
            url: String::new(),
            format: OutputFormat::Markdown,
            no_cache: false,
            strategy: None,
            timeout_secs: 30,
        }
    }
}

#[derive(Debug, Error)]
pub enum CrawlError {
    #[error("fetch error: {0}")]
    Fetch(String),
    #[error("parse error: {0}")]
    Parse(String),
    #[error("auth error: {0}")]
    Auth(String),
    #[error("rate limit exceeded for domain: {0}")]
    RateLimit(String),
    #[error("cache error: {0}")]
    Cache(#[from] rusqlite::Error),
    #[error("network error: {0}")]
    Network(#[from] reqwest::Error),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
}
