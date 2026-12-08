//! JSON Schema generation for the `ucrawl schema` subcommand.

use schemars::schema_for;

use crate::mcp::CrawlParams;

/// List supported schema names.
pub fn list_schemas() -> Vec<&'static str> {
    vec!["crawl"]
}

/// Return the JSON Schema (draft 2020-12) for the given name.
pub fn get_schema(name: &str) -> Option<serde_json::Value> {
    match name {
        "crawl" => {
            let schema = schema_for!(CrawlParams);
            serde_json::to_value(schema).ok()
        }
        _ => None,
    }
}
