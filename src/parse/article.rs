//! General web article extractor using Mozilla Readability (`dom_smoothie`) and `htmd`.

use dom_smoothie::{Article, Readability};

use crate::types::CrawlError;

/// Readability-based HTML-to-Markdown article parser.
#[derive(Debug, Clone, Copy, Default)]
pub struct ArticleParser;

/// Extracted article content and metadata.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedArticle {
    /// Article title, if non-empty.
    pub title: Option<String>,
    /// Extracted main content converted to Markdown.
    pub markdown: String,
    /// Author byline, if detected by Readability.
    pub byline: Option<String>,
}

impl ArticleParser {
    /// Extract the main readable article from `html` (fetched from `url`) and convert it
    /// to Markdown.
    ///
    /// # Errors
    ///
    /// Returns [`CrawlError::Parse`] if `url` is not absolute or Readability extraction fails.
    ///
    /// # Examples
    ///
    /// ```
    /// use ucrawl::parse::article::ArticleParser;
    ///
    /// let html = "<!DOCTYPE html><html><head><title>Hi</title></head><body><article><p>Hello world from a readable test article with enough text.</p></article></body></html>";
    /// let parsed = ArticleParser::parse(html, "https://example.com/post")?;
    /// assert!(parsed.markdown.contains("Hello world"));
    /// # Ok::<(), ucrawl::types::CrawlError>(())
    /// ```
    pub fn parse(html: &str, url: &str) -> Result<ParsedArticle, CrawlError> {
        let mut readability = Readability::new(html, Some(url), None)
            .map_err(|e| CrawlError::Parse(format!("readability init: {e}")))?;

        let article: Article = readability
            .parse()
            .map_err(|e| CrawlError::Parse(format!("readability parse: {e}")))?;

        let content: &str = &article.content;
        let markdown = htmd::convert(content).unwrap_or_else(|_| content.to_owned());
        let title = if article.title.is_empty() {
            None
        } else {
            Some(article.title)
        };

        Ok(ParsedArticle {
            title,
            markdown,
            byline: article.byline,
        })
    }
}
