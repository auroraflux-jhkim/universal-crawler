//! YouTube transcript extraction via the `yt-dlp` subprocess.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use tokio::process::Command;

use crate::types::{CrawlError, DEFAULT_TIMEOUT};

static TEMP_FILE_SEQ: AtomicU64 = AtomicU64::new(0);

/// Subprocess-based YouTube transcript extractor powered by `yt-dlp`.
#[derive(Debug, Clone, Copy, Default)]
pub struct YoutubeClient;

/// Extracted YouTube video transcript and metadata.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct YoutubeTranscript {
    /// 11-character YouTube video identifier.
    pub video_id: String,
    /// Video title reported by `yt-dlp`, if available.
    pub title: Option<String>,
    /// Plain-text subtitle transcript.
    pub content: String,
    /// Subtitle language code (`"en"` or `"ko"`).
    pub language: String,
}

impl YoutubeClient {
    /// Fetch a YouTube transcript using the default 30-second timeout.
    ///
    /// # Errors
    ///
    /// Returns [`CrawlError`] if the video ID is invalid, `yt-dlp` fails or times out,
    /// or no subtitles are available.
    pub async fn fetch_transcript(url: &str) -> Result<YoutubeTranscript, CrawlError> {
        Self::fetch_transcript_with_timeout(url, DEFAULT_TIMEOUT).await
    }

    /// Fetch a YouTube transcript with an explicit `timeout` on the `yt-dlp` subprocess.
    ///
    /// # Errors
    ///
    /// Returns [`CrawlError::Timeout`] if `yt-dlp` exceeds `timeout`, [`CrawlError::Fetch`]
    /// if the video ID is missing or subtitles are unavailable, or [`CrawlError::Io`] on
    /// filesystem failure.
    pub async fn fetch_transcript_with_timeout(
        url: &str,
        timeout: Duration,
    ) -> Result<YoutubeTranscript, CrawlError> {
        let video_id = extract_video_id(url).ok_or_else(|| {
            CrawlError::Fetch(format!("failed to extract YouTube video ID: {url}"))
        })?;

        let temp_dir = std::env::temp_dir();
        let prefix = next_temp_prefix();
        let output_template = subtitle_output_template(&temp_dir, &prefix);

        let mut cmd = Command::new("yt-dlp");
        cmd.kill_on_drop(true)
            .args([
                "--write-auto-subs",
                "--write-subs",
                "--sub-langs",
                "en,ko",
                "--sub-format",
                "vtt",
                "--skip-download",
                "--print",
                "%(title)s",
                "-o",
            ])
            .arg(&output_template)
            .arg(url);

        let output = tokio::time::timeout(timeout, cmd.output())
            .await
            .map_err(|_| CrawlError::Timeout(timeout))?
            .map_err(|e| CrawlError::Fetch(format!("failed to run yt-dlp: {e}")))?;

        let en_path = subtitle_file_path(&temp_dir, &prefix, video_id, "en");
        let ko_path = subtitle_file_path(&temp_dir, &prefix, video_id, "ko");

        if !output.status.success() {
            let _ = tokio::fs::remove_file(&en_path).await;
            let _ = tokio::fs::remove_file(&ko_path).await;
            let stderr = String::from_utf8_lossy(&output.stderr);
            if stderr.contains("no subtitles") || stderr.contains("No automatic captions") {
                return Err(CrawlError::Fetch("no subtitles available".into()));
            }
            return Err(CrawlError::Fetch(format!("yt-dlp error: {stderr}")));
        }

        let title = String::from_utf8_lossy(&output.stdout).trim().to_string();
        let title = if title.is_empty() { None } else { Some(title) };

        let read_result = if tokio::fs::try_exists(&en_path).await.unwrap_or(false) {
            tokio::fs::read_to_string(&en_path)
                .await
                .map(|c| (c, "en".to_string()))
                .map_err(CrawlError::Io)
        } else if tokio::fs::try_exists(&ko_path).await.unwrap_or(false) {
            tokio::fs::read_to_string(&ko_path)
                .await
                .map(|c| (c, "ko".to_string()))
                .map_err(CrawlError::Io)
        } else {
            Err(CrawlError::Fetch("subtitle file not found".into()))
        };

        // Always clean up temporary files
        let _ = tokio::fs::remove_file(&en_path).await;
        let _ = tokio::fs::remove_file(&ko_path).await;

        let (content, language) = read_result?;
        let text = parse_vtt(&content);

        Ok(YoutubeTranscript {
            video_id: video_id.to_string(),
            title,
            content: text,
            language,
        })
    }
}

fn next_temp_prefix() -> String {
    let seq = TEMP_FILE_SEQ.fetch_add(1, Ordering::Relaxed);
    format!("ucrawl_{}_{seq}", std::process::id())
}

fn subtitle_output_template(dir: &Path, prefix: &str) -> PathBuf {
    dir.join(format!("{prefix}_%(id)s.%(ext)s"))
}

fn subtitle_file_path(dir: &Path, prefix: &str, video_id: &str, lang: &str) -> PathBuf {
    dir.join(format!("{prefix}_{video_id}.{lang}.vtt"))
}

fn is_video_id_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'-'
}

fn extract_video_id(url: &str) -> Option<&str> {
    for marker in ["v=", "youtu.be/"] {
        let mut search = url;
        while let Some(idx) = search.find(marker) {
            let after = &search[idx + marker.len()..];
            if after.len() >= 11 && after.as_bytes()[..11].iter().copied().all(is_video_id_byte) {
                return Some(&after[..11]);
            }
            search = after;
        }
    }
    None
}

/// Extract plain text from WebVTT subtitle content, stripping headers, timestamps,
/// cue numbers, and consecutive duplicate lines.
///
/// # Examples
///
/// ```
/// use ucrawl::fetch::api::youtube::parse_vtt;
///
/// let vtt = "WEBVTT\n\n00:00:01.000 --> 00:00:02.000\nHello\n\n00:00:02.000 --> 00:00:03.000\nHello\nWorld\n";
/// assert_eq!(parse_vtt(vtt), "Hello World");
/// ```
#[must_use]
pub fn parse_vtt(vtt: &str) -> String {
    let mut out = String::with_capacity(vtt.len() / 2);
    let mut last_line = "";

    for raw_line in vtt.lines() {
        let line = raw_line.trim();
        if line.is_empty()
            || line.starts_with("WEBVTT")
            || line.starts_with("NOTE")
            || line.contains("-->")
            || line.as_bytes().first().is_some_and(u8::is_ascii_digit)
        {
            continue;
        }
        if line != last_line {
            if !out.is_empty() {
                out.push(' ');
            }
            out.push_str(line);
            last_line = line;
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn temp_paths_live_under_temp_dir() {
        let dir = std::env::temp_dir();
        let prefix = "ucrawl_test_0";
        let tpl = subtitle_output_template(&dir, prefix);
        assert!(tpl.starts_with(&dir));
        assert_eq!(
            tpl.file_name().and_then(|s| s.to_str()),
            Some("ucrawl_test_0_%(id)s.%(ext)s")
        );

        let en = subtitle_file_path(&dir, prefix, "dQw4w9WgXcQ", "en");
        assert!(en.starts_with(&dir));
        assert_eq!(
            en.file_name().and_then(|s| s.to_str()),
            Some("ucrawl_test_0_dQw4w9WgXcQ.en.vtt")
        );

        let ko = subtitle_file_path(&dir, prefix, "dQw4w9WgXcQ", "ko");
        assert!(ko.starts_with(&dir));
        assert_eq!(
            ko.file_name().and_then(|s| s.to_str()),
            Some("ucrawl_test_0_dQw4w9WgXcQ.ko.vtt")
        );
    }

    #[test]
    fn unique_temp_prefixes_do_not_collide() {
        let a = next_temp_prefix();
        let b = next_temp_prefix();
        assert_ne!(a, b);
    }

    #[test]
    fn extract_video_id_standard_and_short_urls() {
        assert_eq!(
            extract_video_id("https://www.youtube.com/watch?v=dQw4w9WgXcQ"),
            Some("dQw4w9WgXcQ")
        );
        assert_eq!(
            extract_video_id("https://youtu.be/dQw4w9WgXcQ?t=42"),
            Some("dQw4w9WgXcQ")
        );
        assert_eq!(extract_video_id("https://example.com/video"), None);
        assert_eq!(
            extract_video_id("https://www.youtube.com/watch?v=short"),
            None
        );
    }
}
