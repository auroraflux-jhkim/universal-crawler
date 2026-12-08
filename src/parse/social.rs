//! Structured parser for social posts.
use crate::fetch::api::reddit::RedditPost;
use crate::fetch::api::vxtwitter::VxTwitterPost;

pub struct ParsedSocial {
    pub author: Option<String>,
    pub content: String,
    pub platform: String,
    pub metadata: std::collections::HashMap<String, String>,
}

pub fn from_vxtwitter(post: &VxTwitterPost) -> ParsedSocial {
    let content = post.text.clone().unwrap_or_default();
    let mut metadata = std::collections::HashMap::new();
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

pub fn from_reddit(post: &RedditPost) -> ParsedSocial {
    let content = if post.selftext.is_empty() {
        post.title.clone()
    } else {
        format!("# {}\n\n{}", post.title, post.selftext)
    };
    let mut metadata = std::collections::HashMap::new();
    metadata.insert("score".into(), post.score.to_string());
    metadata.insert("subreddit".into(), post.subreddit.clone());

    ParsedSocial {
        author: Some(post.author.clone()),
        content,
        platform: "reddit".to_string(),
        metadata,
    }
}

pub fn to_markdown(post: &ParsedSocial) -> String {
    let mut md = String::new();
    if let Some(author) = &post.author {
        md.push_str(&format!("**@{}** ({})\n\n", author, post.platform));
    }
    md.push_str(&post.content);
    if !post.metadata.is_empty() {
        md.push_str("\n\n---\n");
        let mut entries: Vec<_> = post.metadata.iter().collect();
        entries.sort_by_key(|(k, _)| *k);
        for (k, v) in entries {
            md.push_str(&format!("- {k}: {v}\n"));
        }
    }
    md
}
