//! `ucrawl` CLI entrypoint.

use std::time::Duration;

use clap::{Parser, Subcommand};
use ucrawl::{
    cache::Cache,
    config::AppConfig,
    crawl::Crawler,
    hardening::{HardeningError, validate_url},
    mcp::UcrawlServer,
    router::{Router, RouterError},
    schema,
    types::{
        CrawlError, CrawlRequest, ErrorCode, FetchStrategy, InvalidVariantError, MAX_TIMEOUT,
        OutputFormat,
    },
};

#[derive(Parser)]
#[command(
    name = "ucrawl",
    version,
    about = "Universal web crawler CLI and MCP server"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(clap::Args)]
struct FetchArgs {
    /// Target HTTP/HTTPS URL to fetch
    url: String,
    /// Output format: markdown, json, or raw
    #[arg(long, default_value = "markdown")]
    format: String,
    /// Bypass the local cache
    #[arg(long)]
    no_cache: bool,
    /// Override fetch strategy: static, api, or headless
    #[arg(long)]
    strategy: Option<String>,
    /// Request timeout in seconds (max 300)
    #[arg(long, default_value = "30")]
    timeout: u64,
    /// Pretty-print JSON output
    #[arg(long)]
    pretty: bool,
    /// Parse and route without making a network call
    #[arg(long)]
    dry_run: bool,
}

#[derive(Subcommand)]
enum Command {
    /// Crawl a URL and print the result to stdout
    Fetch(FetchArgs),
    /// Start the MCP stdio server
    Mcp,
    /// Manage the local SQLite cache
    Cache {
        #[command(subcommand)]
        action: CacheAction,
    },
    /// Print JSON Schema definitions
    Schema {
        /// Schema name (e.g. crawl). Omit to list available schemas.
        name: Option<String>,
        /// List available schema names
        #[arg(long)]
        list: bool,
    },
}

#[derive(Subcommand)]
enum CacheAction {
    /// Show cache entry count and total size
    Stats,
    /// Clear expired cache entries, or all entries for a domain
    Clear {
        /// Clear all cached entries for this domain
        #[arg(long)]
        domain: Option<String>,
    },
}

fn classify_error(err: &anyhow::Error) -> ErrorCode {
    if let Some(h) = err.downcast_ref::<HardeningError>() {
        h.error_code()
    } else if let Some(c) = err.downcast_ref::<CrawlError>() {
        c.error_code()
    } else if err.downcast_ref::<RouterError>().is_some()
        || err.downcast_ref::<InvalidVariantError>().is_some()
    {
        ErrorCode::InvalidInput
    } else {
        ErrorCode::UpstreamError
    }
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .init();
    let cli = Cli::parse();
    let config = AppConfig::load();

    if let Err(err) = run(cli, config).await {
        let code = classify_error(&err);
        let json = serde_json::json!({
            "error": err.to_string(),
            "code": code.as_str(),
        });
        eprintln!("{json}");
        std::process::exit(1);
    }
}

async fn run(cli: Cli, config: AppConfig) -> anyhow::Result<()> {
    match cli.command {
        Command::Fetch(args) => handle_fetch(&config, args).await,
        Command::Mcp => {
            UcrawlServer::run_stdio(&config).await?;
            Ok(())
        }
        Command::Cache { action } => handle_cache(&config, action),
        Command::Schema { name, list } => handle_schema(name, list),
    }
}

async fn handle_fetch(config: &AppConfig, args: FetchArgs) -> anyhow::Result<()> {
    validate_url(&args.url)?;

    let timeout_secs = args.timeout.min(MAX_TIMEOUT.as_secs());
    let fmt: OutputFormat = args.format.parse()?;
    let strat: Option<FetchStrategy> = args.strategy.as_deref().map(str::parse).transpose()?;

    if args.dry_run {
        let router = match &config.routes_path {
            Some(path) => Router::from_toml(path)?,
            None => Router::from_default(),
        };
        let route = router.route(&args.url);
        let effective_strategy = strat.unwrap_or(route.fetch);
        let dry = serde_json::json!({
            "url": args.url,
            "strategy": effective_strategy.as_str(),
            "route_matched": true,
            "would_cache": !args.no_cache,
            "timeout_secs": timeout_secs,
        });
        print_json(&dry, args.pretty)?;
        return Ok(());
    }

    let crawler = Crawler::new(config)?;
    let req = CrawlRequest::new(args.url)
        .with_format(fmt)
        .with_no_cache(args.no_cache)
        .with_strategy(strat)
        .with_timeout(Duration::from_secs(timeout_secs));
    let result = crawler.crawl(req).await?;

    match fmt {
        OutputFormat::Json => print_json(&result, args.pretty)?,
        _ => println!("{}", result.content),
    }
    Ok(())
}

fn handle_cache(config: &AppConfig, action: CacheAction) -> anyhow::Result<()> {
    let cache = Cache::open(&config.cache.path, config.cache.ttl())?;
    match action {
        CacheAction::Stats => {
            let stats = cache.stats()?;
            println!("entries: {}, size: {} bytes", stats.total, stats.size_bytes);
        }
        CacheAction::Clear { domain } => {
            let count = if let Some(d) = domain {
                cache.clear_by_domain(&d)?
            } else {
                cache.clear_expired()?
            };
            println!("cleared: {count} entries");
        }
    }
    Ok(())
}

fn handle_schema(name: Option<String>, list: bool) -> anyhow::Result<()> {
    if list {
        let out = serde_json::json!({ "schemas": schema::list_schemas() });
        println!("{out}");
        return Ok(());
    }
    let Some(name) = name else {
        let out = serde_json::json!({ "schemas": schema::list_schemas() });
        println!("{out}");
        return Ok(());
    };

    match schema::get_schema(&name) {
        Some(s) => {
            println!("{}", serde_json::to_string_pretty(&s)?);
            Ok(())
        }
        None => Err(CrawlError::InvalidInput(format!("unknown schema '{name}'")).into()),
    }
}

fn print_json<T: serde::Serialize>(value: &T, pretty: bool) -> anyhow::Result<()> {
    if pretty {
        println!("{}", serde_json::to_string_pretty(value)?);
    } else {
        println!("{}", serde_json::to_string(value)?);
    }
    Ok(())
}
