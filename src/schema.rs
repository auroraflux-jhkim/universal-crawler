//! JSON Schema generation for the `ucrawl schema` subcommand.

use schemars::schema_for;

use crate::mcp::CrawlParams;

/// List supported schema names.
///
/// # Examples
///
/// ```
/// assert_eq!(ucrawl::schema::list_schemas(), vec!["crawl"]);
/// ```
#[must_use]
pub fn list_schemas() -> Vec<&'static str> {
    vec!["crawl"]
}

/// Return the JSON Schema (draft 2020-12) for the given name, or `None` if unknown.
///
/// # Examples
///
/// ```
/// let schema = ucrawl::schema::get_schema("crawl").expect("crawl schema exists");
/// assert_eq!(schema["title"], "CrawlParams");
/// assert!(ucrawl::schema::get_schema("nonexistent").is_none());
/// ```
#[must_use]
pub fn get_schema(name: &str) -> Option<serde_json::Value> {
    match name {
        "crawl" => {
            let schema = schema_for!(CrawlParams);
            serde_json::to_value(schema).ok()
        }
        _ => None,
    }
}
