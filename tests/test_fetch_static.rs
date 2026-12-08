//! Static HTML article and arXiv academic paper parser tests.

use ucrawl::parse::academic::AcademicParser;
use ucrawl::parse::article::ArticleParser;

const SAMPLE_ARTICLE_HTML: &str = r"<!DOCTYPE html><html><head><title>Test Article</title></head>
<body><article><h1>Rust is Great for Systems Programming</h1>
<p>Rust is a systems programming language that runs blazingly fast,
prevents segfaults, and guarantees thread safety.</p>
<p>Its ownership system ensures memory safety without a garbage collector.</p>
<p>Many companies have adopted Rust for performance-critical software.</p>
</article></body></html>";

#[test]
fn test_article_parse_extracts_title() {
    let result =
        ArticleParser::parse(SAMPLE_ARTICLE_HTML, "https://blog.example.com/rust").unwrap();
    let title = result.title.unwrap_or_default();
    assert!(!title.is_empty(), "title should be extracted");
}

#[test]
fn test_article_parse_produces_markdown() {
    let result =
        ArticleParser::parse(SAMPLE_ARTICLE_HTML, "https://blog.example.com/rust").unwrap();
    assert!(!result.markdown.is_empty(), "markdown should not be empty");
}

#[test]
fn test_article_parse_minimum_length() {
    let result =
        ArticleParser::parse(SAMPLE_ARTICLE_HTML, "https://blog.example.com/rust").unwrap();
    assert!(
        result.markdown.len() > 30,
        "content too short: {} chars",
        result.markdown.len()
    );
}

const SAMPLE_ARXIV_HTML: &str = r#"<!DOCTYPE html><html>
<head><title>Attention Is All You Need - arXiv</title></head>
<body>
<h1 class="title mathjax">Title: Attention Is All You Need</h1>
<div class="authors"><a>Ashish Vaswani</a>, <a>Noam Shazeer</a></div>
<blockquote class="abstract mathjax">Abstract: The Transformer architecture based solely on attention mechanisms.</blockquote>
</body></html>"#;

#[test]
fn test_arxiv_parse_extracts_title() {
    let result =
        AcademicParser::parse_arxiv(SAMPLE_ARXIV_HTML, "https://arxiv.org/abs/2401.00001").unwrap();
    let title = result.title.unwrap_or_default();
    assert!(
        !title.is_empty(),
        "arXiv title should be extracted, got: {title:?}"
    );
}

#[test]
fn test_arxiv_parse_extracts_authors() {
    let result =
        AcademicParser::parse_arxiv(SAMPLE_ARXIV_HTML, "https://arxiv.org/abs/2401.00001").unwrap();
    assert!(
        !result.authors.is_empty(),
        "author list should not be empty"
    );
}

#[test]
fn test_arxiv_parse_extracts_abstract() {
    let result =
        AcademicParser::parse_arxiv(SAMPLE_ARXIV_HTML, "https://arxiv.org/abs/2401.00001").unwrap();
    let abs = result.abstract_text.unwrap_or_default();
    assert!(!abs.is_empty(), "abstract should not be empty");
}

#[test]
fn test_arxiv_parse_extracts_id() {
    let result =
        AcademicParser::parse_arxiv(SAMPLE_ARXIV_HTML, "https://arxiv.org/abs/2401.00001").unwrap();
    assert_eq!(result.arxiv_id, Some("2401.00001".to_string()));
}

#[test]
fn test_arxiv_markdown_not_empty() {
    let result =
        AcademicParser::parse_arxiv(SAMPLE_ARXIV_HTML, "https://arxiv.org/abs/2401.00001").unwrap();
    assert!(!result.markdown.is_empty(), "markdown should not be empty");
}
