//! Structured parser and Markdown renderer for social media posts.

use std::collections::HashMap;
use std::fmt::Write as _;

use crate::fetch::api::reddit::RedditPost;
use crate::fetch::api::vxtwitter::VxTwitterPost;

/// Normalized representation of a social media post across platforms.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedSocial {
    /// Author handle or username, if available.
    pub author: Option<String>,
    /// Post text content.
    pub content: String,
    /// Platform identifier (e.g., `"x"`, `"reddit"`).
    pub platform: String,
    /// Arbitrary key-value engagement or source metadata.
    pub metadata: HashMap<String, String>,
}

/// Convert a [`VxTwitterPost`] into a normalized [`ParsedSocial`].
#[must_use]
pub fn from_vxtwitter(post: &VxTwitterPost) -> ParsedSocial {
    let content = post.text.clone().unwrap_or_default();
    let mut metadata = HashMap::new();
    if let Some(likes) = post.likes {
        metadata.insert("likes".into(), likes.to_string());
    }
    if let Some(rt) = post.retweets {
        metadata.insert("retweets".into(), rt.to_string());
    }
    if let Some(created) = &post.created_at {
        metadata.insert("created_at".into(), created.clone());
    }

    ParsedSocial {
        author: post.author.clone(),
        content,
        platform: "x".to_string(),
        metadata,
    }
}

/// Convert a [`RedditPost`] into a normalized [`ParsedSocial`].
#[must_use]
pub fn from_reddit(post: &RedditPost) -> ParsedSocial {
    let content = if post.selftext.is_empty() {
        post.title.clone()
    } else {
        format!("# {}\n\n{}", post.title, post.selftext)
    };
    let mut metadata = HashMap::new();
    metadata.insert("score".into(), post.score.to_string());
    metadata.insert("subreddit".into(), post.subreddit.clone());

    ParsedSocial {
        author: Some(post.author.clone()),
        content,
        platform: "reddit".to_string(),
        metadata,
    }
}

/// Render a [`ParsedSocial`] post to deterministic Markdown with sorted metadata keys.
#[must_use]
pub fn to_markdown(post: &ParsedSocial) -> String {
    let mut md = String::with_capacity(post.content.len() + 64);
    if let Some(author) = &post.author {
        let _ = write!(md, "**@{author}** ({})\n\n", post.platform);
    }
    md.push_str(&post.content);
    if !post.metadata.is_empty() {
        md.push_str("\n\n---\n");
        let mut entries: Vec<_> = post.metadata.iter().collect();
        entries.sort_by_key(|(k, _)| *k);
        for (k, v) in entries {
            let _ = writeln!(md, "- {k}: {v}");
        }
    }
    md
}
