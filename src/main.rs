use clap::{Parser, Subcommand};
use ucrawl::{
    config::AppConfig,
    crawl::Crawler,
    hardening::{HardeningError, validate_url},
    mcp::UcrawlServer,
    schema,
    types::{CrawlRequest, FetchStrategy, OutputFormat},
};

const MAX_TIMEOUT_SECS: u64 = 300;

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

#[derive(Subcommand)]
enum Command {
    /// Crawl a URL and print the result to stdout
    Fetch {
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
    },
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

fn cli_error(msg: &str, code: &str) -> ! {
    let json = serde_json::json!({ "error": msg, "code": code });
    eprintln!("{json}");
    std::process::exit(1);
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .init();
    let cli = Cli::parse();
    let config = AppConfig::load();

    if let Err(e) = run(cli, config).await {
        // Convert top-level anyhow::Error to structured JSON on stderr
        let msg = e.to_string();
        let code = if let Some(h) = e.downcast_ref::<HardeningError>() {
            h.error_code()
        } else if msg.contains("cache") || msg.contains("sqlite") || msg.contains("rusqlite") {
            "DB_ERROR"
        } else {
            "UPSTREAM_ERROR"
        };
        let json = serde_json::json!({ "error": msg, "code": code });
        eprintln!("{json}");
        std::process::exit(1);
    }
}

async fn run(cli: Cli, config: AppConfig) -> anyhow::Result<()> {
    match cli.command {
        Command::Fetch {
            url,
            format,
            no_cache,
            strategy,
            timeout,
            pretty,
            dry_run,
        } => {
            // Validate URL security constraints
            if let Err(e) = validate_url(&url) {
                let code = match &e {
                    HardeningError::SsrfBlocked(_) => "SSRF_BLOCKED",
                    HardeningError::InvalidInput(_) => "INVALID_INPUT",
                };
                cli_error(&e.to_string(), code);
            }

            // Enforce upper bound on timeout
            let timeout_secs = timeout.min(MAX_TIMEOUT_SECS);

            let fmt = match format.as_str() {
                "markdown" => OutputFormat::Markdown,
                "json" => OutputFormat::Json,
                "raw" => OutputFormat::Raw,
                other => cli_error(
                    &format!("invalid format '{other}': expected markdown, json, or raw"),
                    "INVALID_INPUT",
                ),
            };
            let strat = match strategy.as_deref() {
                None => None,
                Some("headless") => Some(FetchStrategy::Headless),
                Some("api") => Some(FetchStrategy::Api),
                Some("static") => Some(FetchStrategy::Static),
                Some(other) => cli_error(
                    &format!("invalid strategy '{other}': expected static, api, or headless"),
                    "INVALID_INPUT",
                ),
            };

            if dry_run {
                let router = match &config.routes_path {
                    Some(p) => ucrawl::router::Router::from_toml(p)?,
                    None => ucrawl::router::Router::from_default(),
                };
                let route = router.route(&url);
                let effective_strategy = strat.clone().unwrap_or_else(|| route.fetch.clone());
                let dry = serde_json::json!({
                    "url": url,
                    "strategy": format!("{:?}", effective_strategy).to_lowercase(),
                    "route_matched": true,
                    "would_cache": !no_cache,
                    "timeout_secs": timeout_secs,
                });
                if pretty {
                    println!("{}", serde_json::to_string_pretty(&dry)?);
                } else {
                    println!("{dry}");
                }
                return Ok(());
            }

            let crawler = Crawler::new(&config)?;
            let result = crawler
                .crawl(CrawlRequest {
                    url,
                    format: fmt.clone(),
                    no_cache,
                    strategy: strat,
                    timeout_secs,
                })
                .await?;

            match fmt {
                OutputFormat::Json => {
                    if pretty {
                        println!("{}", serde_json::to_string_pretty(&result)?);
                    } else {
                        println!("{}", serde_json::to_string(&result)?);
                    }
                }
                _ => {
                    println!("{}", result.content);
                }
            }
        }
        Command::Mcp => {
            UcrawlServer::run_stdio(&config).await?;
        }
        Command::Cache { action } => {
            let cache_path = &config.cache.path;
            if let Some(parent) = std::path::Path::new(cache_path).parent()
                && !parent.as_os_str().is_empty()
            {
                std::fs::create_dir_all(parent)?;
            }
            let cache = ucrawl::cache::Cache::open(cache_path, config.cache.ttl_secs)?;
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
        }
        Command::Schema { name, list } => {
            if list || name.is_none() {
                let schemas = schema::list_schemas();
                let out = serde_json::json!({ "schemas": schemas });
                println!("{out}");
                return Ok(());
            }
            let name = name.unwrap();
            match schema::get_schema(&name) {
                Some(s) => println!("{}", serde_json::to_string_pretty(&s)?),
                None => cli_error(&format!("unknown schema '{name}'"), "INVALID_INPUT"),
            }
        }
    }

    Ok(())
}
