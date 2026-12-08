// Cache tests: cache hits on repeated URLs and TTL expiration.
// Verify: cargo test -- cache
// Expected: first request misses -> put -> subsequent request hits; expires after TTL.

use ucrawl::cache::Cache;

#[test]
fn test_cache_miss_on_first_request() {
    let cache = Cache::open_in_memory(3600).unwrap();
    let result = cache.get("https://example.com/article", false).unwrap();
    assert!(result.is_none(), "new URL should be a cache miss");
}

#[test]
fn test_cache_hit_on_second_request() {
    let cache = Cache::open_in_memory(3600).unwrap();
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
    let cache = Cache::open_in_memory(0).unwrap(); // TTL=0 -> expires immediately
    let url = "https://example.com/expired";
    cache.put(url, "content", "text/html").unwrap();

    // With TTL=0, the next get treats the entry as expired
    std::thread::sleep(std::time::Duration::from_millis(10));
    let result = cache.get(url, false).unwrap();
    assert!(
        result.is_none(),
        "request after TTL expiry should be a cache miss"
    );
}

#[test]
fn test_cache_respects_no_cache_flag() {
    let cache = Cache::open_in_memory(3600).unwrap();
    let url = "https://example.com/nocache";
    cache.put(url, "cached content", "text/html").unwrap();

    let result = cache.get(url, true).unwrap(); // no_cache=true
    assert!(result.is_none(), "no_cache=true should bypass the cache");
}

#[test]
fn test_cache_clear_by_domain() {
    let cache = Cache::open_in_memory(3600).unwrap();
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
    let cache = Cache::open_in_memory(0).unwrap(); // expires immediately
    cache
        .put("https://example.com/old", "old", "text/html")
        .unwrap();

    std::thread::sleep(std::time::Duration::from_millis(10));
    let deleted = cache.clear_expired().unwrap();
    assert!(deleted >= 1, "should delete expired cache entries");
}

#[test]
fn test_cache_stats() {
    let cache = Cache::open_in_memory(3600).unwrap();
    cache
        .put("https://example.com/a", "hello", "text/html")
        .unwrap();
    cache
        .put("https://example.com/b", "world", "text/html")
        .unwrap();

    let stats = cache.stats().unwrap();
    assert_eq!(stats.total, 2, "should have 2 total entries");
    assert!(stats.size_bytes > 0, "size_bytes > 0");
}

// Rate limiter tests: per-domain request throttling.
// Verify: cargo test -- rate_limit
// Expected: excess requests are throttled; domains are isolated from each other.

use std::num::NonZeroU32;
use ucrawl::rate_limit::DomainRateLimiter;

#[test]
fn test_rate_limiter_blocks_excess_requests() {
    let rps = NonZeroU32::new(1).unwrap();
    let limiter = DomainRateLimiter::new(rps);
    // First request is allowed
    assert!(
        limiter.check("example.com"),
        "first request should be allowed"
    );
    // Immediate second request is throttled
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

#[test]
fn test_rate_limiter_recovers_after_window() {
    let rps = NonZeroU32::new(10).unwrap(); // 10 rps -> 100ms interval
    let limiter = DomainRateLimiter::new(rps);
    limiter.check("recover.com");
    // Wait long enough for quota replenishment
    std::thread::sleep(std::time::Duration::from_millis(200));
    assert!(
        limiter.check("recover.com"),
        "limiter should recover after window elapses"
    );
}
