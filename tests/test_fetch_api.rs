// Social API unit tests (vxtwitter + Reddit JSON API) and YouTube VTT transcript parsing.

use ucrawl::fetch::api::reddit::{self, RedditPost};
use ucrawl::fetch::api::vxtwitter::{self, VxTwitterPost};
use ucrawl::fetch::api::youtube;
use ucrawl::fetch::static_fetch;
use ucrawl::parse::social;

// ── User-Agent version strings ──

#[test]
fn test_user_agents_use_package_version() {
    let version = env!("CARGO_PKG_VERSION");
    let expected_token = format!("ucrawl/{version}");
    assert!(
        static_fetch::USER_AGENT.contains(&expected_token),
        "static_fetch USER_AGENT mismatch: {}",
        static_fetch::USER_AGENT
    );
    assert!(
        reddit::USER_AGENT.contains(&expected_token),
        "reddit USER_AGENT mismatch: {}",
        reddit::USER_AGENT
    );
    assert!(
        vxtwitter::USER_AGENT.contains(&expected_token),
        "vxtwitter USER_AGENT mismatch: {}",
        vxtwitter::USER_AGENT
    );
}

// ── vxtwitter unit ──

#[test]
fn test_vxtwitter_post_to_markdown() {
    let post = VxTwitterPost {
        text: Some("Rust is awesome! #rustlang".to_string()),
        author: Some("rustacean".to_string()),
        created_at: Some("2024-01-01".to_string()),
        likes: Some(42),
        retweets: Some(7),
    };
    let parsed = social::from_vxtwitter(&post);
    let md = social::to_markdown(&parsed);

    assert!(md.contains("Rust is awesome"), "should include post text");
    assert!(md.contains("rustacean"), "should include author");
    assert!(md.contains("42"), "should include likes count");
}

#[test]
fn test_vxtwitter_empty_post() {
    let post = VxTwitterPost {
        text: None,
        author: None,
        created_at: None,
        likes: None,
        retweets: None,
    };
    let parsed = social::from_vxtwitter(&post);
    assert_eq!(parsed.content, "");
    assert_eq!(parsed.platform, "x");
}

// ── Reddit unit ──

#[test]
fn test_reddit_post_to_markdown() {
    let post = RedditPost {
        title: "Why Rust is the best language".to_string(),
        selftext: "Because of memory safety and performance.".to_string(),
        author: "rustfan".to_string(),
        subreddit: "rust".to_string(),
        score: 1234,
        url: "https://reddit.com/r/rust/comments/abc".to_string(),
    };
    let parsed = social::from_reddit(&post);
    let md = social::to_markdown(&parsed);

    assert!(md.contains("Why Rust"), "should include title");
    assert!(md.contains("memory safety"), "should include body");
    assert!(md.contains("1234"), "should include score");
}

#[test]
fn test_reddit_post_without_selftext() {
    let post = RedditPost {
        title: "Link post title".to_string(),
        selftext: String::new(),
        author: "author".to_string(),
        subreddit: "programming".to_string(),
        score: 100,
        url: "https://example.com".to_string(),
    };
    let parsed = social::from_reddit(&post);
    // When selftext is empty, content falls back to the title
    assert_eq!(parsed.content, "Link post title");
}

// ── Reddit JSON parsing ──

#[test]
fn test_reddit_json_parse_post() {
    let json_str = r#"[
        {"data":{"children":[{"data":{
            "title":"Test Post","selftext":"Hello world","author":"testuser",
            "subreddit":"rust","score":42,"url":"https://reddit.com/r/rust/post"
        }}]}},
        {"data":{"children":[]}}
    ]"#;
    let data: serde_json::Value = serde_json::from_str(json_str).unwrap();
    let post = reddit::parse_post_json(&data).unwrap();
    assert_eq!(post.title, "Test Post");
    assert_eq!(post.author, "testuser");
    assert_eq!(post.score, 42);
}

// ── YouTube VTT parsing ──

#[test]
fn test_vtt_parse_removes_timestamps() {
    let vtt = "WEBVTT\n\n00:00:01.000 --> 00:00:03.000\nHello world\n\n00:00:04.000 --> 00:00:06.000\nRust is great\n";
    let text = youtube::parse_vtt(vtt);
    assert!(text.contains("Hello world"), "should include subtitle text");
    assert!(
        text.contains("Rust is great"),
        "should include subtitle text"
    );
    assert!(!text.contains("00:00"), "should strip timestamps");
    assert!(!text.contains("WEBVTT"), "should strip WEBVTT header");
}

#[test]
fn test_vtt_parse_deduplicates_lines() {
    let vtt = "WEBVTT\n\n00:00:01.000 --> 00:00:02.000\nHello\n\n00:00:02.000 --> 00:00:03.000\nHello\n\n00:00:03.000 --> 00:00:04.000\nWorld\n";
    let text = youtube::parse_vtt(vtt);
    // Duplicate "Hello" should appear only once
    let hello_count = text.matches("Hello").count();
    assert_eq!(hello_count, 1, "should deduplicate repeated lines: {text}");
}
