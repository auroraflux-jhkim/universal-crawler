//! Converts YouTube transcripts to structured text.
use crate::fetch::api::youtube::YoutubeTranscript;

pub struct ParsedTranscript {
    pub title: Option<String>,
    pub content: String,
    pub language: String,
}

pub fn from_youtube(transcript: &YoutubeTranscript) -> ParsedTranscript {
    ParsedTranscript {
        title: transcript.title.clone(),
        content: transcript.content.clone(),
        language: transcript.language.clone(),
    }
}

pub fn to_markdown(transcript: &ParsedTranscript) -> String {
    let mut md = String::new();
    if let Some(title) = &transcript.title {
        md.push_str(&format!("# {title}\n\n"));
    }
    md.push_str(&format!("*Language: {}*\n\n", transcript.language));
    md.push_str("## Transcript\n\n");
    md.push_str(&transcript.content);
    md
}
