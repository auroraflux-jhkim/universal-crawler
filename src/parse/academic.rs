use crate::types::CrawlError;
use scraper::{Html, Selector};

pub struct AcademicParser;

pub struct ParsedAcademic {
    pub title: Option<String>,
    pub authors: Vec<String>,
    pub abstract_text: Option<String>,
    pub arxiv_id: Option<String>,
    pub markdown: String,
}

impl AcademicParser {
    pub fn parse_arxiv(html: &str, url: &str) -> Result<ParsedAcademic, CrawlError> {
        let doc = Html::parse_document(html);

        let title = select_text(&doc, "h1.title.mathjax")
            .or_else(|| select_text(&doc, "h1.title"))
            .map(|t| t.trim_start_matches("Title:").trim().to_string());

        let authors: Vec<String> = doc
            .select(&Selector::parse(".authors a").unwrap())
            .map(|el| el.text().collect::<String>().trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();

        let abstract_text = select_text(&doc, "blockquote.abstract")
            .map(|t| t.trim_start_matches("Abstract:").trim().to_string());

        let arxiv_id = extract_arxiv_id(url);

        let markdown = build_arxiv_markdown(&title, &authors, &abstract_text, &arxiv_id);

        Ok(ParsedAcademic {
            title,
            authors,
            abstract_text,
            arxiv_id,
            markdown,
        })
    }
}

fn select_text(doc: &Html, selector: &str) -> Option<String> {
    let sel = Selector::parse(selector).ok()?;
    doc.select(&sel)
        .next()
        .map(|el| el.text().collect::<String>())
        .filter(|s| !s.trim().is_empty())
}

fn extract_arxiv_id(url: &str) -> Option<String> {
    let re = regex::Regex::new(r"arxiv\.org/(?:abs|pdf)/(\d{4}\.\d{4,5}(?:v\d+)?)").ok()?;
    re.captures(url)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str().to_string())
}

fn build_arxiv_markdown(
    title: &Option<String>,
    authors: &[String],
    abstract_text: &Option<String>,
    arxiv_id: &Option<String>,
) -> String {
    let mut md = String::new();
    if let Some(t) = title {
        md.push_str(&format!("# {t}\n\n"));
    }
    if !authors.is_empty() {
        md.push_str(&format!("**Authors**: {}\n\n", authors.join(", ")));
    }
    if let Some(id) = arxiv_id {
        md.push_str(&format!("**arXiv**: {id}\n\n"));
    }
    if let Some(abs) = abstract_text {
        md.push_str(&format!("## Abstract\n\n{abs}\n"));
    }
    md
}
