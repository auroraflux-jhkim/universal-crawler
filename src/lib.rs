//! A safe, source-aware web crawler library, CLI, and MCP server for AI agents.
//!
//! `ucrawl` fetches HTTP/HTTPS URLs, selects an appropriate fetcher and parser for
//! the source (general articles via Readability, arXiv papers, Reddit, X/Twitter via
//! vxtwitter, and YouTube transcripts via `yt-dlp`), sanitizes the output against
//! LLM prompt-injection patterns, and caches responses in a local SQLite database.
//!
//! # Architecture
//!
//! - [`hardening`]: URL scheme, length, control-character, allowlist, and SSRF validation.
//! - [`router`]: Compiled regex-backed URL routing rules (`config/routes.default.toml`).
//! - [`fetch`]: Static HTTP and platform API fetchers with SSRF-safe redirects and bounded buffers.
//! - [`parse`]: HTML/API-to-Markdown extractors for articles, academic papers, social posts, and transcripts.
//! - [`sanitize`]: Single-pass prompt-injection sanitizer for extracted content.
//! - [`cache`]: SQLite-backed URL cache with TTL expiration and per-domain eviction.
//! - [`rate_limit`]: Per-domain GCRA rate limiter backed by `governor`.
//! - [`crawl`]: End-to-end [`crawl::Crawler`] pipeline orchestrating the components above.
//! - [`mcp`]: Model Context Protocol stdio server exposing the `crawl` tool.
//! - [`schema`]: JSON Schema (draft 2020-12) definitions for CLI inspection.
//!
//! # Quick Example
//!
//! ```
//! use ucrawl::hardening::ValidatedUrl;
//! use ucrawl::router::Router;
//! use ucrawl::sanitize::sanitize;
//! use ucrawl::types::{FetchStrategy, ParseStrategy};
//!
//! let url = ValidatedUrl::parse("https://arxiv.org/abs/2401.00001")?;
//! let route = Router::from_default().route(url.as_str());
//! assert_eq!(route.fetch, FetchStrategy::Static);
//! assert_eq!(route.parse, ParseStrategy::Academic);
//!
//! let (clean, warnings) = sanitize("Hello\u{200B} world");
//! assert_eq!(clean, "Hello world");
//! assert_eq!(warnings.len(), 1);
//! # Ok::<(), ucrawl::hardening::HardeningError>(())
//! ```

pub mod cache;
pub mod config;
pub mod crawl;
pub mod fetch;
pub mod hardening;
pub mod mcp;
pub mod parse;
pub mod rate_limit;
pub mod router;
pub mod sanitize;
pub mod schema;
pub mod types;
