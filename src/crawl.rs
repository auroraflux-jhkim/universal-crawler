//! Crawl pipeline orchestrator: `Validate -> Cache -> RateLimit -> Route -> Fetch -> Parse -> Sanitize`.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::{
    cache::Cache,
    config::AppConfig,
    fetch::{
        api::{reddit::RedditClient, vxtwitter::VxTwitterClient, youtube::YoutubeClient},
        static_fetch::StaticFetcher,
    },
    hardening::ValidatedUrl,
    parse::{academic::AcademicParser, article::ArticleParser, social, transcript},
    rate_limit::DomainRateLimiter,
    router::Router,
    sanitize,
    types::{
        AuthMethod, CrawlError, CrawlRequest, CrawlResult, FetchStrategy, ParseStrategy,
        SourceType, clamp_timeout,
    },
};

/// End-to-end web crawler combining routing, caching, rate limiting, fetching,
/// parsing, and prompt-injection sanitization.
///
/// `Crawler` is `Send + Sync` and safe to share concurrently across tasks via `Arc<Crawler>`.
#[derive(Debug)]
pub struct Crawler {
    router: Router,
    cache: Cache,
    limiter: DomainRateLimiter,
    fetcher: StaticFetcher,
    reddit: RedditClient,
    vxtwitter: VxTwitterClient,
}

impl Crawler {
    /// Construct a new [`Crawler`] from `config`, initializing the router, SQLite cache,
    /// per-domain rate limiter, and reusable HTTP clients.
    ///
    /// # Errors
    ///
    /// Returns [`CrawlError::Router`], [`CrawlError::Cache`], [`CrawlError::CacheIo`],
    /// or [`CrawlError::Network`] if initialization fails.
    pub fn new(config: &AppConfig) -> Result<Self, CrawlError> {
        let router = match &config.routes_path {
            Some(path) => Router::from_toml(path)?,
            None => Router::from_default(),
        };
        let cache = Cache::open(&config.cache.path, config.cache.ttl())?;
        Ok(Self {
            router,
            cache,
            limiter: DomainRateLimiter::new(config.rate_limit.requests_per_second),
            fetcher: StaticFetcher::new()?,
            reddit: RedditClient::new()?,
            vxtwitter: VxTwitterClient::new()?,
        })
    }

    /// Execute the full crawl pipeline for `req`.
    ///
    /// # Errors
    ///
    /// Returns [`CrawlError`] if URL validation fails, the fetch/parse step errors,
    /// or a timeout/size limit is exceeded.
    pub async fn crawl(&self, req: CrawlRequest) -> Result<CrawlResult, CrawlError> {
        // Defense-in-depth URL validation even for direct library callers.
        let validated = ValidatedUrl::parse(&req.url)?;
        let domain = validated.host_str().to_owned();

        // Check local cache without blocking the async runtime.
        if !req.no_cache
            && let Ok(Some(entry)) = self.cache.get_async(req.url.clone(), false).await
        {
            let (content, _) = sanitize::sanitize(&entry.content);
            return Ok(CrawlResult {
                url: req.url,
                title: None,
                content,
                format: req.format,
                source_type: SourceType::Raw,
                cached: true,
                fetched_at: now_utc_rfc3339(),
            });
        }

        // Apply per-domain rate limit.
        self.limiter.wait(&domain).await;

        // Resolve route and fetch strategy.
        let route = self.router.route(&req.url);
        let strategy = req.strategy.unwrap_or(route.fetch);

        // Fetch and parse with bounded timeout.
        let timeout = clamp_timeout(req.timeout);
        let (title, content, source_type) = match strategy {
            FetchStrategy::Static => {
                self.fetch_static_and_parse(&req.url, route.parse, timeout)
                    .await?
            }
            FetchStrategy::Api => match (route.parse, route.auth) {
                (ParseStrategy::Social, AuthMethod::Reddit) => {
                    let post = self
                        .reddit
                        .fetch_post_with_timeout(&req.url, timeout)
                        .await?;
                    let parsed = social::from_reddit(&post);
                    (None, social::to_markdown(&parsed), SourceType::Social)
                }
                (ParseStrategy::Social, _) => {
                    let post = self.vxtwitter.fetch_with_timeout(&req.url, timeout).await?;
                    let parsed = social::from_vxtwitter(&post);
                    (None, social::to_markdown(&parsed), SourceType::Social)
                }
                (ParseStrategy::Transcript, _) => {
                    let t = YoutubeClient::fetch_transcript_with_timeout(&req.url, timeout).await?;
                    let parsed = transcript::from_youtube(&t);
                    let title = parsed.title.clone();
                    (
                        title,
                        transcript::to_markdown(&parsed),
                        SourceType::Transcript,
                    )
                }
                _ => {
                    self.fetch_static_and_parse(&req.url, route.parse, timeout)
                        .await?
                }
            },
            FetchStrategy::Headless => {
                return Err(CrawlError::Fetch(
                    "headless strategy is not yet implemented".into(),
                ));
            }
        };

        // Sanitize content against LLM prompt injection.
        let (content, sanitize_warnings) = sanitize::sanitize(&content);
        if !sanitize_warnings.is_empty() {
            tracing::warn!(url = %req.url, warnings = ?sanitize_warnings, "content sanitized");
        }

        // Persist sanitized content to cache without blocking async worker threads.
        let _ = self
            .cache
            .put_async(req.url.clone(), content.clone(), "text/markdown")
            .await;

        Ok(CrawlResult {
            url: req.url,
            title,
            content,
            format: req.format,
            source_type,
            cached: false,
            fetched_at: now_utc_rfc3339(),
        })
    }

    async fn fetch_static_and_parse(
        &self,
        url: &str,
        parse: ParseStrategy,
        timeout: Duration,
    ) -> Result<(Option<String>, String, SourceType), CrawlError> {
        let resp = self.fetcher.fetch_with_timeout(url, timeout).await?;
        let url_owned = url.to_owned();
        let html = resp.html;

        tokio::task::spawn_blocking(move || {
            if parse == ParseStrategy::Academic {
                let parsed = AcademicParser::parse_arxiv(&html, &url_owned)?;
                Ok((parsed.title, parsed.markdown, SourceType::Academic))
            } else {
                let parsed = ArticleParser::parse(&html, &url_owned)?;
                Ok((parsed.title, parsed.markdown, SourceType::Article))
            }
        })
        .await
        .map_err(|e| CrawlError::Parse(format!("parser task failed: {e}")))?
    }
}

/// Format the current UTC wall-clock time as an RFC 3339 timestamp (`YYYY-MM-DDTHH:MM:SSZ`).
fn now_utc_rfc3339() -> String {
    format_utc_rfc3339(SystemTime::now())
}

/// Convert a [`SystemTime`] to an RFC 3339 UTC timestamp string without external date crates.
fn format_utc_rfc3339(time: SystemTime) -> String {
    let secs = time
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let days = i64::try_from(secs / 86_400).unwrap_or(0);
    let secs_of_day = secs % 86_400;
    let hour = secs_of_day / 3_600;
    let minute = (secs_of_day % 3_600) / 60;
    let second = secs_of_day % 60;

    // Howard Hinnant's civil_from_days algorithm (days since 1970-01-01).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = u64::try_from(z.rem_euclid(146_097)).unwrap_or(0);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = i64::try_from(yoe).unwrap_or(0) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if month <= 2 { y + 1 } else { y };

    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_send_sync<T: Send + Sync>() {}

    #[test]
    fn crawler_is_send_and_sync() {
        assert_send_sync::<Crawler>();
    }

    #[test]
    fn format_utc_rfc3339_known_dates() {
        assert_eq!(format_utc_rfc3339(UNIX_EPOCH), "1970-01-01T00:00:00Z");

        // 2000-02-29T12:34:56Z (leap day on century divisible by 400)
        let y2k_leap = UNIX_EPOCH + Duration::from_secs(951_827_696);
        assert_eq!(format_utc_rfc3339(y2k_leap), "2000-02-29T12:34:56Z");

        // 2024-02-29T23:59:59Z
        let leap_2024 = UNIX_EPOCH + Duration::from_secs(1_709_251_199);
        assert_eq!(format_utc_rfc3339(leap_2024), "2024-02-29T23:59:59Z");

        // 2026-12-08T17:20:01Z
        let dec_2026 = UNIX_EPOCH + Duration::from_secs(1_796_750_401);
        assert_eq!(format_utc_rfc3339(dec_2026), "2026-12-08T17:20:01Z");
    }
}
