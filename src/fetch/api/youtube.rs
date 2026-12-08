//! YouTube transcript extraction via the `yt-dlp` subprocess.
use crate::types::CrawlError;
use regex::Regex;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use tokio::process::Command;

static VIDEO_ID_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?:v=|youtu\.be/)([A-Za-z0-9_\-]{11})").expect("YouTube video ID regex")
});

pub struct YoutubeClient;

pub struct YoutubeTranscript {
    pub video_id: String,
    pub title: Option<String>,
    pub content: String,
    pub language: String,
}

impl YoutubeClient {
    pub async fn fetch_transcript(url: &str) -> Result<YoutubeTranscript, CrawlError> {
        let video_id = extract_video_id(url).ok_or_else(|| {
            CrawlError::Fetch(format!("failed to extract YouTube video ID: {url}"))
        })?;

        let temp_dir = std::env::temp_dir();
        let output_template = subtitle_output_template(&temp_dir);

        // Extract subtitles via yt-dlp subprocess
        let output = Command::new("yt-dlp")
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
            .arg(url)
            .output()
            .await
            .map_err(|e| CrawlError::Fetch(format!("failed to run yt-dlp: {e}")))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            if stderr.contains("no subtitles") || stderr.contains("No automatic captions") {
                return Err(CrawlError::Fetch("no subtitles available".into()));
            }
            return Err(CrawlError::Fetch(format!("yt-dlp error: {stderr}")));
        }

        let title = String::from_utf8_lossy(&output.stdout).trim().to_string();
        let title = if title.is_empty() { None } else { Some(title) };

        // Read the generated subtitle file from the system temp directory
        let vtt_path = subtitle_file_path(&temp_dir, video_id, "en");
        let ko_path = subtitle_file_path(&temp_dir, video_id, "ko");
        let read_result = if tokio::fs::try_exists(&vtt_path).await.unwrap_or(false) {
            tokio::fs::read_to_string(&vtt_path)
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
        let _ = tokio::fs::remove_file(&vtt_path).await;
        let _ = tokio::fs::remove_file(&ko_path).await;

        let (content, language) = read_result?;

        // Clean up subtitles (VTT -> plain text)
        let text = parse_vtt(&content);

        Ok(YoutubeTranscript {
            video_id: video_id.to_string(),
            title,
            content: text,
            language,
        })
    }
}

fn subtitle_output_template(dir: &Path) -> PathBuf {
    dir.join("ucrawl_%(id)s.%(ext)s")
}

fn subtitle_file_path(dir: &Path, video_id: &str, lang: &str) -> PathBuf {
    dir.join(format!("ucrawl_{video_id}.{lang}.vtt"))
}

fn extract_video_id(url: &str) -> Option<&str> {
    let caps = VIDEO_ID_RE.captures(url)?;
    let m = caps.get(1)?;
    url.get(m.start()..m.end())
}

/// Extract plain text from WebVTT subtitle content, stripping headers, timestamps,
/// and consecutive duplicate lines.
pub fn parse_vtt(vtt: &str) -> String {
    // Extract text only from VTT format (strip timestamps and WEBVTT headers)
    let mut lines = Vec::new();
    let mut last_line = String::new();
    for line in vtt.lines() {
        let line = line.trim();
        if line.is_empty()
            || line.starts_with("WEBVTT")
            || line.starts_with("NOTE")
            || line.contains("-->")
            || line
                .chars()
                .next()
                .map(|c| c.is_ascii_digit())
                .unwrap_or(false)
        {
            continue;
        }
        // Deduplicate consecutive identical lines
        if line != last_line {
            lines.push(line.to_string());
            last_line = line.to_string();
        }
    }
    lines.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn temp_paths_live_under_temp_dir() {
        let dir = std::env::temp_dir();
        let tpl = subtitle_output_template(&dir);
        assert!(tpl.starts_with(&dir));
        assert_eq!(
            tpl.file_name().and_then(|s| s.to_str()),
            Some("ucrawl_%(id)s.%(ext)s")
        );

        let en = subtitle_file_path(&dir, "dQw4w9WgXcQ", "en");
        assert!(en.starts_with(&dir));
        assert_eq!(
            en.file_name().and_then(|s| s.to_str()),
            Some("ucrawl_dQw4w9WgXcQ.en.vtt")
        );

        let ko = subtitle_file_path(&dir, "dQw4w9WgXcQ", "ko");
        assert!(ko.starts_with(&dir));
        assert_eq!(
            ko.file_name().and_then(|s| s.to_str()),
            Some("ucrawl_dQw4w9WgXcQ.ko.vtt")
        );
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
    }
}
