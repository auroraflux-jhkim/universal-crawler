// URL router tests: verify pattern matching returns the expected strategy.
// Verify: cargo test -- router
// Expected: every supported source URL maps to the right fetch and parse strategy.

use ucrawl::router::Router;
use ucrawl::types::{FetchStrategy, ParseStrategy};

#[test]
fn test_arxiv_url_routes_to_static_academic() {
    let router = Router::from_default();
    let m = router.route("https://arxiv.org/abs/2401.00001");
    assert_eq!(m.fetch, FetchStrategy::Static);
    assert_eq!(m.parse, ParseStrategy::Academic);
}

#[test]
fn test_x_url_routes_to_api_vxtwitter() {
    let router = Router::from_default();
    let m = router.route("https://x.com/user/status/123456");
    assert_eq!(m.fetch, FetchStrategy::Api);
    assert_eq!(m.parse, ParseStrategy::Social);
    assert!(m.fallback.is_some(), "X should have a headless fallback");
}

#[test]
fn test_threads_url_routes_to_headless_social() {
    let router = Router::from_default();
    let m = router.route("https://www.threads.net/@user/post/abc123");
    assert_eq!(m.fetch, FetchStrategy::Headless);
    assert_eq!(m.parse, ParseStrategy::Social);
}

#[test]
fn test_reddit_url_routes_to_api_social() {
    let router = Router::from_default();
    let m = router.route("https://reddit.com/r/rust/comments/abc");
    assert_eq!(m.fetch, FetchStrategy::Api);
    assert_eq!(m.parse, ParseStrategy::Social);
}

#[test]
fn test_youtube_url_routes_to_api_transcript() {
    let router = Router::from_default();
    let m = router.route("https://www.youtube.com/watch?v=abc123");
    assert_eq!(m.fetch, FetchStrategy::Api);
    assert_eq!(m.parse, ParseStrategy::Transcript);
}

#[test]
fn test_unknown_url_routes_to_static_article() {
    let router = Router::from_default();
    let m = router.route("https://blog.example.com/some-article");
    assert_eq!(m.fetch, FetchStrategy::Static);
    assert_eq!(m.parse, ParseStrategy::Article);
}

#[test]
fn test_arxiv_pdf_url_routes_to_static_academic() {
    let router = Router::from_default();
    let m = router.route("https://arxiv.org/pdf/2401.00001");
    assert_eq!(m.fetch, FetchStrategy::Static);
    assert_eq!(m.parse, ParseStrategy::Academic);
}

#[test]
fn test_twitter_com_routes_to_api() {
    let router = Router::from_default();
    let m = router.route("https://twitter.com/user/status/123");
    assert_eq!(m.fetch, FetchStrategy::Api);
}

#[test]
fn test_youtu_be_short_url_routes_to_transcript() {
    let router = Router::from_default();
    let m = router.route("https://youtu.be/abc123");
    assert_eq!(m.parse, ParseStrategy::Transcript);
}
