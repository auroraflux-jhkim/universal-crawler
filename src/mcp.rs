//! MCP stdio server providing the `crawl` tool.
//! Run via `ucrawl mcp` to connect with MCP clients (e.g., Claude Desktop).

use std::sync::Arc;
use tokio::sync::Mutex;

use rmcp::{
    ServerHandler,
    handler::server::{router::tool::ToolRouter, wrapper::Parameters},
    model::ServerInfo,
    serve_server, tool, tool_handler, tool_router,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{
    config::AppConfig,
    crawl::Crawler,
    hardening::validate_url,
    types::{CrawlRequest, FetchStrategy, OutputFormat},
};

/// Input parameters for the `crawl` tool.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct CrawlParams {
    /// URL to crawl
    pub url: String,
    /// Output format: markdown (default) | json | raw
    #[serde(default)]
    pub format: Option<String>,
    /// Whether to bypass the cache
    #[serde(default)]
    pub no_cache: Option<bool>,
    /// Override fetch strategy: static | api | headless
    #[serde(default)]
    pub strategy: Option<String>,
}

/// ucrawl MCP server.
/// Uses `Arc<Mutex<Crawler>>` because `rusqlite::Connection` is `!Sync`, making `Arc<Crawler>` `!Send`.
#[derive(Clone)]
pub struct UcrawlServer {
    crawler: Arc<Mutex<Crawler>>,
    tool_router: ToolRouter<Self>,
}

impl std::fmt::Debug for UcrawlServer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UcrawlServer").finish()
    }
}

#[tool_router(router = tool_router)]
impl UcrawlServer {
    /// Crawl a URL and return Markdown or JSON content.
    #[tool(
        name = "crawl",
        description = "Crawl a URL and return extracted Markdown or JSON content"
    )]
    pub async fn crawl_tool(&self, params: Parameters<CrawlParams>) -> String {
        let p = params.0;
        if let Err(e) = validate_url(&p.url) {
            return format!("ERROR: {e}");
        }
        let format = match p.format.as_deref() {
            Some("json") => OutputFormat::Json,
            Some("raw") => OutputFormat::Raw,
            _ => OutputFormat::Markdown,
        };
        let strategy = p.strategy.as_deref().and_then(|s| match s {
            "headless" => Some(FetchStrategy::Headless),
            "api" => Some(FetchStrategy::Api),
            "static" => Some(FetchStrategy::Static),
            _ => None,
        });
        let req = CrawlRequest {
            url: p.url,
            format,
            no_cache: p.no_cache.unwrap_or(false),
            strategy,
            timeout_secs: 30,
        };
        let crawler = self.crawler.lock().await;
        match crawler.crawl(req).await {
            Ok(result) => match result.format {
                OutputFormat::Json => {
                    serde_json::to_string(&result).unwrap_or_else(|e| format!("ERROR: {e}"))
                }
                _ => result.content,
            },
            Err(e) => format!("ERROR: {e}"),
        }
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for UcrawlServer {
    fn get_info(&self) -> ServerInfo {
        let mut impl_info = rmcp::model::Implementation::default();
        impl_info.name = "ucrawl".into();
        impl_info.version = env!("CARGO_PKG_VERSION").into();
        let mut info = ServerInfo::default();
        info.server_info = impl_info;
        info
    }
}

impl UcrawlServer {
    pub fn new(config: &AppConfig) -> anyhow::Result<Self> {
        let crawler = Arc::new(Mutex::new(Crawler::new(config)?));
        Ok(Self {
            crawler,
            tool_router: Self::tool_router(),
        })
    }

    /// Run the MCP server over stdio transport (blocking until disconnected).
    pub async fn run_stdio(config: &AppConfig) -> anyhow::Result<()> {
        let server = Self::new(config)?;
        let transport = rmcp::transport::io::stdio();
        let service = serve_server(server, transport).await?;
        service.waiting().await?;
        Ok(())
    }
}
