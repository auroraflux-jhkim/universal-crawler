//! Parser and sanitizer integration tests.

use std::collections::HashMap;

use ucrawl::fetch::api::youtube::YoutubeTranscript;
use ucrawl::parse::{social, transcript};
use ucrawl::sanitize::sanitize;

#[test]
fn test_social_markdown_metadata_is_sorted_deterministically() {
    let mut metadata = HashMap::new();
    metadata.insert("zeta".to_string(), "3".to_string());
    metadata.insert("alpha".to_string(), "1".to_string());
    metadata.insert("middle".to_string(), "2".to_string());

    let post = social::ParsedSocial {
        author: Some("tester".to_string()),
        content: "Body text".to_string(),
        platform: "x".to_string(),
        metadata,
    };

    let md = social::to_markdown(&post);
    let expected = "**@tester** (x)\n\nBody text\n\n---\n- alpha: 1\n- middle: 2\n- zeta: 3\n";
    assert_eq!(md, expected);
}

#[test]
fn test_transcript_markdown_with_and_without_title() {
    let yt = YoutubeTranscript {
        video_id: "dQw4w9WgXcQ".to_string(),
        title: Some("Sample Talk".to_string()),
        content: "Hello everyone.".to_string(),
        language: "en".to_string(),
    };
    let parsed = transcript::from_youtube(&yt);
    let md = transcript::to_markdown(&parsed);
    assert_eq!(
        md,
        "# Sample Talk\n\n*Language: en*\n\n## Transcript\n\nHello everyone."
    );

    let untitled = transcript::ParsedTranscript {
        title: None,
        content: "Audio only.".to_string(),
        language: "ko".to_string(),
    };
    assert_eq!(
        transcript::to_markdown(&untitled),
        "*Language: ko*\n\n## Transcript\n\nAudio only."
    );
}

#[test]
fn test_sanitize_combined_threats() {
    let input = "Hi\u{200B} <!-- drop --> [INST]evil[/INST] ```system\n\
        QUFBQUFBQUFBQUFBQUFBQUFBQUFBQUFBQUFBQUFBQUFB\n\
        https://evil.example/a/%31%32%33%34%35%36%37%38%39%30";

    let (clean, warnings) = sanitize(input);
    assert!(!clean.contains('\u{200B}'));
    assert!(!clean.contains("<!--"));
    assert!(clean.contains("\\[INST\\]"));
    assert!(clean.contains("\\[/INST\\]"));
    assert!(clean.contains("```system (escaped)"));
    assert_eq!(
        warnings.len(),
        5,
        "all five threat categories should warn: {warnings:?}"
    );
}
