use crate::types::CrawlError;
use dom_smoothie::{Article, Readability};

pub struct ArticleParser;

pub struct ParsedArticle {
    pub title: Option<String>,
    pub markdown: String,
    pub byline: Option<String>,
}

impl ArticleParser {
    pub fn parse(html: &str, url: &str) -> Result<ParsedArticle, CrawlError> {
        let mut readability = Readability::new(html.to_string(), Some(url), None)
            .map_err(|e| CrawlError::Parse(format!("readability init: {e}")))?;

        let article: Article = readability
            .parse()
            .map_err(|e| CrawlError::Parse(format!("readability parse: {e}")))?;

        let content_html = article.content.to_string();
        let markdown = htmd::convert(&content_html).unwrap_or_else(|_| content_html.clone());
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
