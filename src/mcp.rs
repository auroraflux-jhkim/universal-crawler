//! MCP stdio server providing the `crawl` tool.
//!
//! Run via `ucrawl mcp` to connect with MCP clients (e.g., Claude Desktop).

use std::sync::Arc;

use rmcp::{
    ServerHandler,
    handler::server::{router::tool::ToolRouter, wrapper::Parameters},
    model::{Implementation, ServerCapabilities, ServerConfig},
    serve_server, tool, tool_handler, tool_router,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{
    config::AppConfig,
    crawl::Crawler,
    hardening::validate_url,
    types::{CrawlError, CrawlRequest, OutputFormat},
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

/// `ucrawl` MCP server exposing the `crawl` tool over stdio.
///
/// Shares an `Arc<Crawler>` directly so concurrent MCP tool invocations can run in parallel.
#[derive(Clone)]
pub struct UcrawlServer {
    crawler: Arc<Crawler>,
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
        let format = p
            .format
            .as_deref()
            .and_then(|s| s.parse().ok())
            .unwrap_or(OutputFormat::Markdown);
        let strategy = p.strategy.as_deref().and_then(|s| s.parse().ok());
        let req = CrawlRequest::new(p.url)
            .with_format(format)
            .with_no_cache(p.no_cache.unwrap_or(false))
            .with_strategy(strategy);

        match self.crawler.crawl(req).await {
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

// `rmcp::tool_handler` expands into async trait methods without `.await`.
#[allow(clippy::unused_async_trait_impl)]
#[tool_handler(router = self.tool_router)]
impl ServerHandler for UcrawlServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("ucrawl", env!("CARGO_PKG_VERSION")))
    }
}

impl UcrawlServer {
    /// Create a new [`UcrawlServer`] backed by a [`Crawler`] configured with `config`.
    ///
    /// # Errors
    ///
    /// Returns [`CrawlError`] if the underlying [`Crawler`] fails to initialize.
    pub fn new(config: &AppConfig) -> Result<Self, CrawlError> {
        let crawler = Arc::new(Crawler::new(config)?);
        Ok(Self {
            crawler,
            tool_router: Self::tool_router(),
        })
    }

    /// Run the MCP server over stdio transport until the client disconnects.
    ///
    /// # Errors
    ///
    /// Returns [`CrawlError`] if server initialization or the stdio transport fails.
    pub async fn run_stdio(config: &AppConfig) -> Result<(), CrawlError> {
        let server = Self::new(config)?;
        let transport = rmcp::transport::io::stdio();
        let service = serve_server(server, transport)
            .await
            .map_err(|e| CrawlError::Mcp(e.to_string()))?;
        service
            .waiting()
            .await
            .map_err(|e| CrawlError::Mcp(e.to_string()))?;
        Ok(())
    }
}
