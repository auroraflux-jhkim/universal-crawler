//! Academic paper parser for arXiv HTML pages.

use std::fmt::Write as _;
use std::sync::LazyLock;

use dom_query::{Document, Matcher};

use crate::types::CrawlError;

static TITLE_MATHJAX_SEL: LazyLock<Option<Matcher>> =
    LazyLock::new(|| Matcher::new("h1.title.mathjax").ok());
static TITLE_SEL: LazyLock<Option<Matcher>> = LazyLock::new(|| Matcher::new("h1.title").ok());
static AUTHORS_SEL: LazyLock<Option<Matcher>> = LazyLock::new(|| Matcher::new(".authors a").ok());
static ABSTRACT_SEL: LazyLock<Option<Matcher>> =
    LazyLock::new(|| Matcher::new("blockquote.abstract").ok());

/// Parser for academic paper landing pages (arXiv).
#[derive(Debug, Clone, Copy, Default)]
pub struct AcademicParser;

/// Extracted metadata and formatted Markdown for an academic paper.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedAcademic {
    /// Paper title with any leading `"Title:"` prefix removed.
    pub title: Option<String>,
    /// Extracted list of author names.
    pub authors: Vec<String>,
    /// Paper abstract with any leading `"Abstract:"` prefix removed.
    pub abstract_text: Option<String>,
    /// Extracted arXiv identifier (e.g., `"2401.00001"` or `"2401.00001v2"`).
    pub arxiv_id: Option<String>,
    /// Rendered Markdown summary.
    pub markdown: String,
}

impl AcademicParser {
    /// Parse an arXiv HTML page and source URL into structured metadata and Markdown.
    ///
    /// # Errors
    ///
    /// Currently infallible for valid UTF-8 HTML, returning `Result` for consistency
    /// with other parsers.
    ///
    /// # Examples
    ///
    /// ```
    /// use ucrawl::parse::academic::AcademicParser;
    ///
    /// let html = r#"<h1 class="title">Title: Demo</h1><div class="authors"><a>Ada</a></div><blockquote class="abstract">Abstract: Summary.</blockquote>"#;
    /// let parsed = AcademicParser::parse_arxiv(html, "https://arxiv.org/abs/2401.00001")?;
    /// assert_eq!(parsed.title.as_deref(), Some("Demo"));
    /// assert_eq!(parsed.arxiv_id.as_deref(), Some("2401.00001"));
    /// # Ok::<(), ucrawl::types::CrawlError>(())
    /// ```
    pub fn parse_arxiv(html: &str, url: &str) -> Result<ParsedAcademic, CrawlError> {
        let doc = Document::from(html);

        let title = select_first_text(&doc, TITLE_MATHJAX_SEL.as_ref())
            .or_else(|| select_first_text(&doc, TITLE_SEL.as_ref()))
            .map(|t| t.trim_start_matches("Title:").trim().to_string());

        let authors: Vec<String> = AUTHORS_SEL
            .as_ref()
            .map(|matcher| {
                doc.select_matcher(matcher)
                    .nodes()
                    .iter()
                    .map(|node| node.text().trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect()
            })
            .unwrap_or_default();

        let abstract_text = select_first_text(&doc, ABSTRACT_SEL.as_ref())
            .map(|t| t.trim_start_matches("Abstract:").trim().to_string());

        let arxiv_id = extract_arxiv_id(url).map(str::to_owned);

        let markdown = build_arxiv_markdown(
            title.as_deref(),
            &authors,
            abstract_text.as_deref(),
            arxiv_id.as_deref(),
        );

        Ok(ParsedAcademic {
            title,
            authors,
            abstract_text,
            arxiv_id,
            markdown,
        })
    }
}

fn select_first_text(doc: &Document, matcher: Option<&Matcher>) -> Option<String> {
    let matcher = matcher?;
    let sel = doc.select_single_matcher(matcher);
    let node = sel.nodes().first()?;
    let text = node.text();
    if text.trim().is_empty() {
        None
    } else {
        Some(text.to_string())
    }
}

/// Extract an arXiv identifier (`YYMM.NNNN[N][vN]`) from an `arxiv.org/abs/` or `arxiv.org/pdf/` URL.
fn extract_arxiv_id(url: &str) -> Option<&str> {
    let rest = url
        .find("arxiv.org/abs/")
        .map(|i| &url[i + "arxiv.org/abs/".len()..])
        .or_else(|| {
            url.find("arxiv.org/pdf/")
                .map(|i| &url[i + "arxiv.org/pdf/".len()..])
        })?;

    let bytes = rest.as_bytes();
    if bytes.len() < 9 || !bytes[..4].iter().all(u8::is_ascii_digit) || bytes[4] != b'.' {
        return None;
    }

    let suffix_digits = bytes[5..]
        .iter()
        .take(5)
        .take_while(|b| b.is_ascii_digit())
        .count();
    if !(4..=5).contains(&suffix_digits) {
        return None;
    }

    let mut end = 5 + suffix_digits;
    if bytes.get(end) == Some(&b'v') {
        let ver_digits = bytes[end + 1..]
            .iter()
            .take_while(|b| b.is_ascii_digit())
            .count();
        if ver_digits > 0 {
            end += 1 + ver_digits;
        }
    }

    Some(&rest[..end])
}

fn build_arxiv_markdown(
    title: Option<&str>,
    authors: &[String],
    abstract_text: Option<&str>,
    arxiv_id: Option<&str>,
) -> String {
    let mut md = String::with_capacity(256);
    if let Some(t) = title {
        let _ = write!(md, "# {t}\n\n");
    }
    if !authors.is_empty() {
        let _ = write!(md, "**Authors**: {}\n\n", authors.join(", "));
    }
    if let Some(id) = arxiv_id {
        let _ = write!(md, "**arXiv**: {id}\n\n");
    }
    if let Some(abs) = abstract_text {
        let _ = writeln!(md, "## Abstract\n\n{abs}");
    }
    md
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selectors_compile() {
        assert!(TITLE_MATHJAX_SEL.is_some());
        assert!(TITLE_SEL.is_some());
        assert!(AUTHORS_SEL.is_some());
        assert!(ABSTRACT_SEL.is_some());
    }

    #[test]
    fn extract_arxiv_id_variants() {
        assert_eq!(
            extract_arxiv_id("https://arxiv.org/abs/2401.00001"),
            Some("2401.00001")
        );
        assert_eq!(
            extract_arxiv_id("https://arxiv.org/pdf/1706.03762v7.pdf"),
            Some("1706.03762v7")
        );
        assert_eq!(
            extract_arxiv_id("https://arxiv.org/abs/1203.1234"),
            Some("1203.1234")
        );
        assert_eq!(extract_arxiv_id("https://example.com/abs/2401.00001"), None);
    }
}
