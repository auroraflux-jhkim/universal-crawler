//! Cache and rate limiter integration tests.

use std::num::NonZeroU32;
use std::time::Duration;

use ucrawl::cache::Cache;
use ucrawl::rate_limit::DomainRateLimiter;

const ONE_HOUR: Duration = Duration::from_secs(3600);

#[test]
fn test_cache_miss_on_first_request() {
    let cache = Cache::open_in_memory(ONE_HOUR).unwrap();
    let result = cache.get("https://example.com/article", false).unwrap();
    assert!(result.is_none(), "new URL should be a cache miss");
}

#[test]
fn test_cache_hit_on_second_request() {
    let cache = Cache::open_in_memory(ONE_HOUR).unwrap();
    let url = "https://example.com/article";
    cache
        .put(url, "# Hello World\n\nContent here.", "text/html")
        .unwrap();

    let result = cache.get(url, false).unwrap();
    assert!(result.is_some(), "request after put should be a cache hit");
    assert_eq!(result.unwrap().content, "# Hello World\n\nContent here.");
}

#[test]
fn test_cache_miss_after_ttl_expiry() {
    let cache = Cache::open_in_memory(Duration::ZERO).unwrap(); // TTL=0 -> expires immediately
    let url = "https://example.com/expired";
    cache.put(url, "content", "text/html").unwrap();

    let result = cache.get(url, false).unwrap();
    assert!(
        result.is_none(),
        "request after TTL expiry should be a cache miss"
    );
}

#[test]
fn test_cache_respects_no_cache_flag() {
    let cache = Cache::open_in_memory(ONE_HOUR).unwrap();
    let url = "https://example.com/nocache";
    cache.put(url, "cached content", "text/html").unwrap();

    let result = cache.get(url, true).unwrap();
    assert!(result.is_none(), "no_cache=true should bypass the cache");
}

#[test]
fn test_cache_clear_by_domain() {
    let cache = Cache::open_in_memory(ONE_HOUR).unwrap();
    cache
        .put("https://example.com/a", "a", "text/html")
        .unwrap();
    cache
        .put("https://example.com/b", "b", "text/html")
        .unwrap();
    cache.put("https://other.com/c", "c", "text/html").unwrap();

    let deleted = cache.clear_by_domain("example.com").unwrap();
    assert_eq!(deleted, 2, "should delete 2 entries for example.com");

    assert!(cache.get("https://example.com/a", false).unwrap().is_none());
    assert!(cache.get("https://other.com/c", false).unwrap().is_some());
}

#[test]
fn test_cache_clear_expired() {
    let cache = Cache::open_in_memory(Duration::ZERO).unwrap();
    cache
        .put("https://example.com/old", "old", "text/html")
        .unwrap();

    let deleted = cache.clear_expired().unwrap();
    assert!(deleted >= 1, "should delete expired cache entries");
}

#[test]
fn test_cache_stats() {
    let cache = Cache::open_in_memory(ONE_HOUR).unwrap();
    cache
        .put("https://example.com/a", "hello", "text/html")
        .unwrap();
    cache
        .put("https://example.com/b", "world", "text/html")
        .unwrap();

    let stats = cache.stats().unwrap();
    assert_eq!(stats.total, 2, "should have 2 total entries");
    assert_eq!(stats.size_bytes, 10, "size_bytes should equal 5 + 5");
}

#[tokio::test]
async fn test_cache_async_put_and_get() {
    let cache = Cache::open_in_memory(ONE_HOUR).unwrap();
    let url = "https://example.com/async".to_string();
    cache
        .put_async(url.clone(), "async payload".to_string(), "text/markdown")
        .await
        .unwrap();

    let hit = cache.get_async(url, false).await.unwrap();
    assert_eq!(hit.map(|e| e.content), Some("async payload".to_string()));
}

#[test]
fn test_rate_limiter_blocks_excess_requests() {
    let rps = NonZeroU32::new(1).unwrap();
    let limiter = DomainRateLimiter::new(rps);
    assert!(
        limiter.check("example.com"),
        "first request should be allowed"
    );
    assert!(
        !limiter.check("example.com"),
        "immediate second request should be throttled"
    );
}

#[test]
fn test_rate_limiter_independent_per_domain() {
    let rps = NonZeroU32::new(1).unwrap();
    let limiter = DomainRateLimiter::new(rps);
    assert!(
        limiter.check("domain-a.com"),
        "first request to domain-a should be allowed"
    );
    assert!(
        !limiter.check("domain-a.com"),
        "second request to domain-a should be throttled"
    );
    assert!(
        limiter.check("domain-b.com"),
        "domain-b is independent and should be allowed"
    );
}

#[tokio::test]
async fn test_rate_limiter_recovers_after_window() {
    let rps = NonZeroU32::new(50).unwrap(); // 50 rps -> 20ms replenishment interval
    let limiter = DomainRateLimiter::new(rps);
    // Exhaust the full burst capacity for this domain.
    for _ in 0..50 {
        assert!(limiter.check("recover.com"));
    }
    assert!(
        !limiter.check("recover.com"),
        "burst exhausted; next immediate request should be throttled"
    );
    // Async wait sleeps the exact replenishment interval and then succeeds.
    limiter.wait("recover.com").await;
    limiter.retain_recent();
}
