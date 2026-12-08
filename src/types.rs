//! Core domain types, request/result models, and library error definitions.

use std::fmt;
use std::path::PathBuf;
use std::str::FromStr;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Minimum permitted crawl request timeout (1 second).
pub const MIN_TIMEOUT: Duration = Duration::from_secs(1);

/// Default crawl request timeout (30 seconds).
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(30);

/// Maximum permitted crawl request timeout (300 seconds).
pub const MAX_TIMEOUT: Duration = Duration::from_secs(300);

/// Clamp a request timeout into the valid `[MIN_TIMEOUT, MAX_TIMEOUT]` range.
#[must_use]
pub fn clamp_timeout(timeout: Duration) -> Duration {
    timeout.clamp(MIN_TIMEOUT, MAX_TIMEOUT)
}

/// Structured machine-readable error code emitted by the CLI and APIs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[non_exhaustive]
pub enum ErrorCode {
    /// Invalid user input, URL, format, strategy, route configuration, or schema name.
    InvalidInput,
    /// Target URL was blocked by SSRF protection rules.
    SsrfBlocked,
    /// Local SQLite cache failure.
    DbError,
    /// Upstream network, HTTP, parsing, timeout, or subprocess failure.
    UpstreamError,
}

impl ErrorCode {
    /// Return the canonical `SCREAMING_SNAKE_CASE` code string.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::InvalidInput => "INVALID_INPUT",
            Self::SsrfBlocked => "SSRF_BLOCKED",
            Self::DbError => "DB_ERROR",
            Self::UpstreamError => "UPSTREAM_ERROR",
        }
    }
}

impl fmt::Display for ErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Error returned when parsing an unrecognized enum variant string.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("invalid {kind} '{value}': expected {expected}")]
pub struct InvalidVariantError {
    kind: &'static str,
    value: String,
    expected: &'static str,
}

impl InvalidVariantError {
    #[must_use]
    fn new(kind: &'static str, value: impl Into<String>, expected: &'static str) -> Self {
        Self {
            kind,
            value: value.into(),
            expected,
        }
    }
}

/// Structured result of a completed crawl operation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrawlResult {
    /// The URL that was crawled.
    pub url: String,
    /// Extracted page or media title, if available.
    pub title: Option<String>,
    /// Extracted and sanitized content body.
    pub content: String,
    /// Requested output format.
    pub format: OutputFormat,
    /// Detected source category for the crawled content.
    pub source_type: SourceType,
    /// Whether the response was served from the local cache.
    pub cached: bool,
    /// UTC timestamp in RFC 3339 format when this result was returned.
    pub fetched_at: String,
}

/// Output representation requested by the caller.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
pub enum OutputFormat {
    /// Clean Markdown text (default).
    #[default]
    Markdown,
    /// Full structured JSON (`CrawlResult`).
    Json,
    /// Raw passthrough output.
    Raw,
}

impl OutputFormat {
    /// Return the lowercase string representation of this format.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Markdown => "markdown",
            Self::Json => "json",
            Self::Raw => "raw",
        }
    }
}

impl fmt::Display for OutputFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for OutputFormat {
    type Err = InvalidVariantError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "markdown" => Ok(Self::Markdown),
            "json" => Ok(Self::Json),
            "raw" => Ok(Self::Raw),
            other => Err(InvalidVariantError::new(
                "format",
                other,
                "markdown, json, or raw",
            )),
        }
    }
}

/// High-level content category produced by the crawl pipeline.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum SourceType {
    /// General web article extracted via readability.
    Article,
    /// Academic paper metadata and abstract (e.g. arXiv).
    Academic,
    /// Social media post (e.g. Reddit, X/Twitter).
    Social,
    /// Video or audio transcript (e.g. YouTube).
    Transcript,
    /// Unclassified or cached raw content.
    Raw,
}

impl SourceType {
    /// Return the `snake_case` name of this source type.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Article => "article",
            Self::Academic => "academic",
            Self::Social => "social",
            Self::Transcript => "transcript",
            Self::Raw => "raw",
        }
    }
}

impl fmt::Display for SourceType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Mechanism used to retrieve content for a URL.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum FetchStrategy {
    /// Direct HTTP GET request.
    #[default]
    Static,
    /// Headless browser rendering (not yet implemented).
    Headless,
    /// Platform-specific API or external tool extractor.
    Api,
}

impl FetchStrategy {
    /// Return the lowercase string name of this fetch strategy.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Static => "static",
            Self::Headless => "headless",
            Self::Api => "api",
        }
    }
}

impl fmt::Display for FetchStrategy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for FetchStrategy {
    type Err = InvalidVariantError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "static" => Ok(Self::Static),
            "api" => Ok(Self::Api),
            "headless" => Ok(Self::Headless),
            other => Err(InvalidVariantError::new(
                "strategy",
                other,
                "static, api, or headless",
            )),
        }
    }
}

/// Parser selected to turn fetched payloads into Markdown.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum ParseStrategy {
    /// Readability-based article parser.
    #[default]
    Article,
    /// Academic paper parser (arXiv).
    Academic,
    /// Social media post parser.
    Social,
    /// Video transcript parser.
    Transcript,
    /// Raw passthrough parser.
    Raw,
}

impl ParseStrategy {
    /// Return the `snake_case` name of this parse strategy.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Article => "article",
            Self::Academic => "academic",
            Self::Social => "social",
            Self::Transcript => "transcript",
            Self::Raw => "raw",
        }
    }
}

impl fmt::Display for ParseStrategy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for ParseStrategy {
    type Err = InvalidVariantError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "article" => Ok(Self::Article),
            "academic" => Ok(Self::Academic),
            "social" => Ok(Self::Social),
            "transcript" => Ok(Self::Transcript),
            "raw" => Ok(Self::Raw),
            other => Err(InvalidVariantError::new(
                "parse strategy",
                other,
                "article, academic, social, transcript, or raw",
            )),
        }
    }
}

/// Platform-specific API or session routing selector.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum AuthMethod {
    /// Public vxtwitter JSON API for X/Twitter posts.
    XVxtwitter,
    /// Threads browser session (reserved for headless fetching).
    ThreadsSession,
    /// Reddit public JSON endpoint.
    Reddit,
    /// No special authentication or API adapter.
    #[default]
    None,
}

impl AuthMethod {
    /// Return the `snake_case` name of this auth method.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::XVxtwitter => "x_vxtwitter",
            Self::ThreadsSession => "threads_session",
            Self::Reddit => "reddit",
            Self::None => "none",
        }
    }
}

impl fmt::Display for AuthMethod {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for AuthMethod {
    type Err = InvalidVariantError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "x_vxtwitter" => Ok(Self::XVxtwitter),
            "threads_session" => Ok(Self::ThreadsSession),
            "reddit" => Ok(Self::Reddit),
            "none" => Ok(Self::None),
            other => Err(InvalidVariantError::new(
                "auth method",
                other,
                "x_vxtwitter, threads_session, reddit, or none",
            )),
        }
    }
}

/// Resolved routing decision for a URL.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RouteMatch {
    /// Primary fetch strategy.
    pub fetch: FetchStrategy,
    /// Parser strategy for the fetched content.
    pub parse: ParseStrategy,
    /// Platform adapter or session method.
    pub auth: AuthMethod,
    /// Optional fallback fetch strategy.
    pub fallback: Option<FetchStrategy>,
}

/// Parameters controlling a single crawl invocation.
///
/// # Examples
///
/// ```
/// use std::time::Duration;
/// use ucrawl::types::{CrawlRequest, FetchStrategy, OutputFormat};
///
/// let req = CrawlRequest::new("https://example.com")
///     .with_format(OutputFormat::Json)
///     .with_no_cache(true)
///     .with_strategy(Some(FetchStrategy::Static))
///     .with_timeout(Duration::from_secs(15));
///
/// assert_eq!(req.format, OutputFormat::Json);
/// assert!(req.no_cache);
/// assert_eq!(req.timeout, Duration::from_secs(15));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrawlRequest {
    /// Target HTTP/HTTPS URL to crawl.
    pub url: String,
    /// Desired output format.
    pub format: OutputFormat,
    /// Bypass the local cache when `true`.
    pub no_cache: bool,
    /// Optional fetch strategy override.
    pub strategy: Option<FetchStrategy>,
    /// Request timeout (clamped to `1s..=300s`). Default: 30s.
    pub timeout: Duration,
}

impl CrawlRequest {
    /// Create a crawl request with defaults (`Markdown`, cache enabled, 30s timeout).
    #[must_use]
    pub fn new(url: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            ..Self::default()
        }
    }

    /// Set the desired output format.
    #[must_use]
    pub const fn with_format(mut self, format: OutputFormat) -> Self {
        self.format = format;
        self
    }

    /// Set whether to bypass the local cache.
    #[must_use]
    pub const fn with_no_cache(mut self, no_cache: bool) -> Self {
        self.no_cache = no_cache;
        self
    }

    /// Override the routed fetch strategy.
    #[must_use]
    pub const fn with_strategy(mut self, strategy: Option<FetchStrategy>) -> Self {
        self.strategy = strategy;
        self
    }

    /// Set the request timeout, clamped to `[MIN_TIMEOUT, MAX_TIMEOUT]`.
    #[must_use]
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = clamp_timeout(timeout);
        self
    }
}

impl Default for CrawlRequest {
    fn default() -> Self {
        Self {
            url: String::new(),
            format: OutputFormat::Markdown,
            no_cache: false,
            strategy: None,
            timeout: DEFAULT_TIMEOUT,
        }
    }
}

/// Errors produced by the `ucrawl` library crate.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum CrawlError {
    /// Invalid input supplied by the caller.
    #[error("invalid input: {0}")]
    InvalidInput(String),
    /// URL validation or SSRF hardening failure.
    #[error(transparent)]
    Hardening(#[from] crate::hardening::HardeningError),
    /// Routing configuration error.
    #[error(transparent)]
    Router(#[from] crate::router::RouterError),
    /// Content retrieval failure (HTTP error, unsupported strategy, subprocess failure).
    #[error("fetch error: {0}")]
    Fetch(String),
    /// Content parsing or decoding failure.
    #[error("parse error: {0}")]
    Parse(String),
    /// Authentication or session failure.
    #[error("auth error: {0}")]
    Auth(String),
    /// Per-domain rate limit exceeded.
    #[error("rate limit exceeded for domain: {0}")]
    RateLimit(String),
    /// SQLite cache query or open error.
    #[error("cache error: {0}")]
    Cache(#[from] rusqlite::Error),
    /// Internal cache mutex was poisoned.
    #[error("cache lock poisoned")]
    CacheLock,
    /// Filesystem error while preparing the cache directory.
    #[error("failed to prepare cache directory for {path}: {source}")]
    CacheIo {
        /// Cache path whose parent directory could not be created.
        path: PathBuf,
        /// Underlying OS I/O error.
        #[source]
        source: std::io::Error,
    },
    /// HTTP client or transport error.
    #[error("network error: {0}")]
    Network(#[from] reqwest::Error),
    /// Operation exceeded its configured timeout.
    #[error("request timed out after {0:?}")]
    Timeout(Duration),
    /// Upstream HTTP response body exceeded the safety cap.
    #[error("response body exceeded maximum size of {limit_bytes} bytes")]
    ResponseTooLarge {
        /// Maximum allowed response body size in bytes.
        limit_bytes: usize,
    },
    /// MCP server transport or lifecycle error.
    #[error("MCP server error: {0}")]
    Mcp(String),
    /// Generic filesystem or process I/O error.
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
}

impl CrawlError {
    /// Classify this error into a structured [`ErrorCode`].
    #[must_use]
    pub const fn error_code(&self) -> ErrorCode {
        match self {
            Self::Hardening(h) => h.error_code(),
            Self::InvalidInput(_) | Self::Router(_) => ErrorCode::InvalidInput,
            Self::Cache(_) | Self::CacheLock | Self::CacheIo { .. } => ErrorCode::DbError,
            Self::Fetch(_)
            | Self::Parse(_)
            | Self::Auth(_)
            | Self::RateLimit(_)
            | Self::Network(_)
            | Self::Timeout(_)
            | Self::ResponseTooLarge { .. }
            | Self::Mcp(_)
            | Self::Io(_) => ErrorCode::UpstreamError,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn output_format_round_trip() {
        for fmt in [
            OutputFormat::Markdown,
            OutputFormat::Json,
            OutputFormat::Raw,
        ] {
            let parsed: OutputFormat = fmt.as_str().parse().unwrap();
            assert_eq!(parsed, fmt);
            assert_eq!(fmt.to_string(), fmt.as_str());
        }
        let err = "xml".parse::<OutputFormat>().unwrap_err();
        assert_eq!(
            err.to_string(),
            "invalid format 'xml': expected markdown, json, or raw"
        );
    }

    #[test]
    fn fetch_strategy_round_trip() {
        for strat in [
            FetchStrategy::Static,
            FetchStrategy::Api,
            FetchStrategy::Headless,
        ] {
            let parsed: FetchStrategy = strat.as_str().parse().unwrap();
            assert_eq!(parsed, strat);
            assert_eq!(strat.to_string(), strat.as_str());
        }
        let err = "browser".parse::<FetchStrategy>().unwrap_err();
        assert_eq!(
            err.to_string(),
            "invalid strategy 'browser': expected static, api, or headless"
        );
    }

    #[test]
    fn clamp_timeout_enforces_bounds() {
        assert_eq!(clamp_timeout(Duration::ZERO), MIN_TIMEOUT);
        assert_eq!(
            clamp_timeout(Duration::from_secs(45)),
            Duration::from_secs(45)
        );
        assert_eq!(clamp_timeout(Duration::from_secs(999)), MAX_TIMEOUT);
    }
}
