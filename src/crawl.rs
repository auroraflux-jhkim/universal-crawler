//! Crawl pipeline orchestrator.
//! Router -> Fetch -> Parse -> Cache -> CrawlResult

use std::num::NonZeroU32;
use std::path::Path;
use std::time::Duration;

use chrono::Utc;
use url::Url;

use crate::{
    cache::Cache,
    config::AppConfig,
    fetch::{
        api::{reddit::RedditClient, vxtwitter::VxTwitterClient, youtube::YoutubeClient},
        static_fetch::StaticFetcher,
    },
    parse::{academic::AcademicParser, article::ArticleParser, social, transcript},
    rate_limit::DomainRateLimiter,
    router::Router,
    sanitize,
    types::{
        AuthMethod, CrawlError, CrawlRequest, CrawlResult, FetchStrategy, ParseStrategy, SourceType,
    },
};

pub struct Crawler {
    router: Router,
    cache: Cache,
    limiter: DomainRateLimiter,
    fetcher: StaticFetcher,
}

impl Crawler {
    pub fn new(config: &AppConfig) -> anyhow::Result<Self> {
        let router = match &config.routes_path {
            Some(p) => Router::from_toml(p)?,
            None => Router::from_default(),
        };
        let cache_path = &config.cache.path;
        if let Some(parent) = Path::new(cache_path).parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)?;
        }
        let cache = Cache::open(cache_path, config.cache.ttl_secs)
            .map_err(|e| anyhow::anyhow!("failed to open cache: {e}"))?;
        let rps = NonZeroU32::new(config.rate_limit.requests_per_second)
            .unwrap_or(NonZeroU32::new(2).unwrap());
        Ok(Self {
            router,
            cache,
            limiter: DomainRateLimiter::new(rps),
            fetcher: StaticFetcher::new()?,
        })
    }

    pub async fn crawl(&self, req: CrawlRequest) -> Result<CrawlResult, CrawlError> {
        let domain = Url::parse(&req.url)
            .map(|u| u.host_str().unwrap_or("").to_string())
            .unwrap_or_default();

        // Check cache
        if !req.no_cache
            && let Ok(Some(entry)) = self.cache.get(&req.url, false)
        {
            let (content, _) = sanitize::sanitize(&entry.content);
            return Ok(CrawlResult {
                url: req.url,
                title: None,
                content,
                format: req.format,
                source_type: SourceType::Raw,
                cached: true,
                fetched_at: Utc::now().to_rfc3339(),
            });
        }

        // Apply per-domain rate limit
        self.limiter.wait(&domain).await;

        // Resolve route and fetch strategy
        let route = self.router.route(&req.url);
        let strategy = req.strategy.clone().unwrap_or_else(|| route.fetch.clone());

        // Fetch + Parse
        let timeout = Duration::from_secs(req.timeout_secs.clamp(1, 300));
        let (title, content, source_type) = match strategy {
            FetchStrategy::Static => {
                self.fetch_static_and_parse(&req.url, &route.parse, timeout)
                    .await?
            }
            FetchStrategy::Api => match (&route.parse, &route.auth) {
                (ParseStrategy::Social, AuthMethod::Reddit) => {
                    let client =
                        RedditClient::new().map_err(|e| CrawlError::Fetch(e.to_string()))?;
                    let post = client.fetch_post(&req.url).await?;
                    let parsed = social::from_reddit(&post);
                    (None, social::to_markdown(&parsed), SourceType::Social)
                }
                (ParseStrategy::Social, _) => {
                    let client =
                        VxTwitterClient::new().map_err(|e| CrawlError::Fetch(e.to_string()))?;
                    let post = client.fetch(&req.url).await?;
                    let parsed = social::from_vxtwitter(&post);
                    (None, social::to_markdown(&parsed), SourceType::Social)
                }
                (ParseStrategy::Transcript, _) => {
                    let t = YoutubeClient::fetch_transcript(&req.url).await?;
                    let parsed = transcript::from_youtube(&t);
                    let title = parsed.title.clone();
                    (
                        title,
                        transcript::to_markdown(&parsed),
                        SourceType::Transcript,
                    )
                }
                _ => {
                    self.fetch_static_and_parse(&req.url, &route.parse, timeout)
                        .await?
                }
            },
            FetchStrategy::Headless => {
                return Err(CrawlError::Fetch(
                    "headless strategy is not yet implemented".into(),
                ));
            }
        };

        // Sanitize content against LLM prompt injection
        let (content, sanitize_warnings) = sanitize::sanitize(&content);
        if !sanitize_warnings.is_empty() {
            tracing::warn!(url = %req.url, warnings = ?sanitize_warnings, "content sanitized");
        }

        // Store in cache
        let _ = self.cache.put(&req.url, &content, "text/markdown");

        Ok(CrawlResult {
            url: req.url,
            title,
            content,
            format: req.format,
            source_type,
            cached: false,
            fetched_at: Utc::now().to_rfc3339(),
        })
    }

    async fn fetch_static_and_parse(
        &self,
        url: &str,
        parse: &ParseStrategy,
        timeout: Duration,
    ) -> Result<(Option<String>, String, SourceType), CrawlError> {
        let resp = self.fetcher.fetch_with_timeout(url, timeout).await?;
        match parse {
            ParseStrategy::Academic => {
                let parsed = AcademicParser::parse_arxiv(&resp.html, url)?;
                Ok((parsed.title, parsed.markdown, SourceType::Academic))
            }
            _ => {
                let parsed = ArticleParser::parse(&resp.html, url)?;
                Ok((parsed.title, parsed.markdown, SourceType::Article))
            }
        }
    }
}
