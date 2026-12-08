//! Structured parser and Markdown renderer for video transcripts.

use std::fmt::Write as _;

use crate::fetch::api::youtube::YoutubeTranscript;

/// Normalized representation of a video or audio transcript.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedTranscript {
    /// Media title, if available.
    pub title: Option<String>,
    /// Plain-text transcript body.
    pub content: String,
    /// Language code (e.g., `"en"`, `"ko"`).
    pub language: String,
}

/// Convert a [`YoutubeTranscript`] into a [`ParsedTranscript`].
#[must_use]
pub fn from_youtube(transcript: &YoutubeTranscript) -> ParsedTranscript {
    ParsedTranscript {
        title: transcript.title.clone(),
        content: transcript.content.clone(),
        language: transcript.language.clone(),
    }
}

/// Render a [`ParsedTranscript`] to Markdown.
#[must_use]
pub fn to_markdown(transcript: &ParsedTranscript) -> String {
    let mut md = String::with_capacity(transcript.content.len() + 64);
    if let Some(title) = &transcript.title {
        let _ = write!(md, "# {title}\n\n");
    }
    let _ = write!(
        md,
        "*Language: {}*\n\n## Transcript\n\n{}",
        transcript.language, transcript.content
    );
    md
}
