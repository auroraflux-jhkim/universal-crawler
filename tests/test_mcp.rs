//! MCP server integration tests.

use std::path::PathBuf;

use rmcp::ServerHandler;
use rmcp::handler::server::wrapper::Parameters;
use ucrawl::config::AppConfig;
use ucrawl::mcp::{CrawlParams, UcrawlServer};

fn test_config() -> AppConfig {
    let mut cfg = AppConfig::default();
    cfg.cache.path = PathBuf::from(":memory:");
    cfg
}

#[test]
fn test_mcp_server_creates_successfully() {
    let server = UcrawlServer::new(&test_config());
    assert!(
        server.is_ok(),
        "failed to create server: {:?}",
        server.err()
    );
}

#[test]
fn test_mcp_server_has_server_info() {
    let server = UcrawlServer::new(&test_config()).expect("failed to create server");
    let info = server.get_info();
    assert_eq!(info.server_info.name, "ucrawl");
    assert_ne!(info.server_info.version, "");
}

#[tokio::test]
async fn test_mcp_server_lists_crawl_tool() {
    let server = UcrawlServer::new(&test_config()).expect("failed to create server");
    let info = server.get_info();
    assert_eq!(info.server_info.name, "ucrawl", "server name mismatch");
    assert!(
        info.capabilities.tools.is_some(),
        "tools capability should be advertised"
    );
    let tool = server
        .get_tool("crawl")
        .expect("crawl tool should be registered");
    assert_eq!(tool.name, "crawl");
}

#[tokio::test]
async fn test_mcp_crawl_tool_blocks_ssrf() {
    let server = UcrawlServer::new(&test_config()).expect("failed to create server");
    let res = server
        .crawl_tool(Parameters(CrawlParams {
            url: "http://127.0.0.1/secret".to_string(),
            format: None,
            no_cache: Some(true),
            strategy: None,
        }))
        .await;
    assert!(res.starts_with("ERROR: SSRF_BLOCKED"), "got: {res}");
}
