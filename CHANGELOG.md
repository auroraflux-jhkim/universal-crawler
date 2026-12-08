# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added
- `rust-toolchain.toml` pinning the `stable` channel with `rustfmt` and `clippy`, and `clippy.toml` allowing `unwrap`/`expect`/`panic` only in tests.
- Workspace lint policy in `Cargo.toml`: `unsafe_code = "forbid"`, `missing_docs = "warn"`, `clippy::pedantic = "warn"`, and `unwrap_used` / `expect_used` / `panic` denied in non-test code.
- Validated URL newtype `hardening::ValidatedUrl`, typed `types::ErrorCode`, `types::InvalidVariantError`, `router::RouterError`, and `CrawlRequest` builder methods (`new`, `with_format`, `with_no_cache`, `with_strategy`, `with_timeout`).
- Crate-level documentation, doc comments on all public items, and 13 runnable doc tests (`cargo test --doc`).
- Per-request timeout methods (`RedditClient::fetch_post_with_timeout`, `RedditClient::fetch_listing_with_timeout`, `VxTwitterClient::fetch_with_timeout`, `YoutubeClient::fetch_transcript_with_timeout`) and non-blocking cache wrappers (`Cache::get_async`, `Cache::put_async`).
- `DomainRateLimiter::retain_recent` for pruning stale domain buckets in long-running processes.

### Changed
- **Breaking (library API only; CLI & MCP interfaces unchanged)**:
  - Library constructors and functions now return typed `thiserror` errors (`CrawlError`, `RouterError`, `HardeningError`) instead of `anyhow::Result`; `anyhow` is confined to the `ucrawl` binary edge (`src/main.rs`).
  - Public enums (`OutputFormat`, `SourceType`, `FetchStrategy`, `ParseStrategy`, `AuthMethod`, `ErrorCode`, `CrawlError`, `HardeningError`, `RouterError`) are now marked `#[non_exhaustive]`; value enums derive `Copy`, `Eq`, `Hash`, `Display`, and `FromStr` where applicable.
  - Replaced raw numeric/string APIs with `Duration`, `Path`/`PathBuf`, and `NonZeroU32`: `CrawlRequest::timeout: Duration` (replacing `timeout_secs: u64`), `Cache::open` / `Cache::open_in_memory` taking `Duration`, `AppConfig::routes_path: Option<PathBuf>`, `CacheConfig::path: PathBuf`, `RateLimitConfig::requests_per_second: NonZeroU32`, `Router::from_toml<P: AsRef<Path>>`, and `Router::from_config(&RoutesConfig)`.
  - `HardeningError::error_code` and `CrawlError::error_code` now return typed `ErrorCode` (use `.as_str()` for `&'static str`).
  - `RouteConfig` fields deserialize directly into typed `FetchStrategy`, `ParseStrategy`, and `AuthMethod` enums.
  - Removed panicking `Default` implementations from fallible HTTP clients (`StaticFetcher`, `RedditClient`, `VxTwitterClient`).
- Upgraded direct dependencies to their latest stable releases: `toml` (`0.8` -> `1`, resolving `1.2.3+spec-1.1.0`), `reqwest` (`0.12` -> `0.13`, resolving `0.13.5`, which switches default TLS from `native-tls`/`openssl` to `rustls` with `aws-lc-rs` and `rustls-platform-verifier`), `dom_query` (`0.25` -> `0.30`, resolving `0.30.0`), `governor` (`0.7` -> `0.10`, resolving `0.10.4`), `dom_smoothie` (`0.15` -> `0.20`, resolving `0.20.0`), and `htmd` (`0.5` -> `0.7`, resolving `0.7.0`), plus lockfile updates via `cargo update`.
- Adapted `ArticleParser::parse` (`src/parse/article.rs`) to `htmd` `0.7`'s generic `htmd::convert<I: ConvertInput>` signature by coercing `article.content` (`StrTendril`) explicitly to `&str`.
- Updated `deny.toml` license allowlist to permit `ISC` (`ego-tree`, `aws-lc-rs`, `aws-lc-sys`, `rustls-webpki`, `untrusted`) and `CDLA-Permissive-2.0` (`webpki-root-certs`), and removed unused `BSL-1.0`.
- Updated GitHub Actions workflow `.github/workflows/ci.yml` from `actions/checkout@v4` (Node 20) to `actions/checkout@v7` (Node 24).
- Raised MSRV (`rust-version`) from `1.89` to `1.92` (verified locally and in CI).
- Replaced `scraper` with `dom_query` (already in the dependency tree via `dom_smoothie`), removed direct `chrono` and `nonzero_ext` dependencies, and trimmed `tokio` and `governor` features — reducing `Cargo.lock` from 347 to 309 crates and eliminating `fxhash` (`RUSTSEC-2025-0057`).
- Removed the unnecessary `tokio::sync::Mutex` around `Crawler` in `UcrawlServer`, reused `RedditClient` and `VxTwitterClient` inside `Crawler`, and offloaded blocking SQLite cache I/O and HTML parsing to `tokio::task::spawn_blocking`.
- Replaced `governor` 10ms polling loops in `DomainRateLimiter` with exact replenishment sleeps (`MonotonicClock`).
- Rewrote `sanitize::sanitize` without runtime regexes and optimized `AcademicParser::parse_arxiv` (precompiled `dom_query::Matcher`s), `Router` (cached `Arc` default rules + `Copy` `RouteMatch`), `youtube::parse_vtt` (single-buffer parsing), and `Cache::stats` (single SQL query + WAL mode).

### Security
- Added SSRF validation to HTTP redirect hops (`reqwest::redirect::Policy::custom`) across static and API HTTP clients.
- Blocked IPv6 unique local (`fc00::/7`) and link-local (`fe80::/10`) addresses in `hardening::validate_url`.
- Enforced a 10 MiB streaming response body cap (`CrawlError::ResponseTooLarge`) on all HTTP clients.
- Enforced subprocess timeouts with `kill_on_drop(true)` and collision-free unique temporary file prefixes for `yt-dlp` invocations.
- Removed the remaining `RUSTSEC-2026-0543` advisory ignore from `deny.toml` after dropping the direct `chrono` dependency.

## [0.2.0] - 2026-12-07

Initial public open-source release of `ucrawl`.

### Added
- CLI (`ucrawl fetch`, `ucrawl mcp`, `ucrawl cache`, `ucrawl schema`) and library crate (`ucrawl`).
- Source-aware URL routing with customizable TOML rules (`config/routes.default.toml`) for articles, arXiv papers, Reddit, X/Twitter via vxtwitter, and YouTube transcripts (via `yt-dlp`).
- Article extraction using `dom_smoothie` and HTML-to-Markdown conversion via `htmd`.
- SSRF URL validation blocking private/reserved IPv4/IPv6 ranges, IPv4-mapped IPv6 addresses, and `localhost`, with explicit operator allowlisting via `UCRAWL_ALLOWED_HOSTS`.
- Prompt-injection content sanitization (invisible Unicode removal, HTML comment removal, LLM delimiter escaping, and warnings for suspicious base64 blocks or percent-encoded exfiltration URLs).
- Local SQLite cache (bundled SQLite via `rusqlite`) with TTL expiration and per-domain clearing.
- Per-domain rate limiting via `governor`.
- MCP stdio server (`ucrawl mcp`) exposing the `crawl` tool and JSON Schema inspection (`ucrawl schema`).
- CI workflow with formatting, Clippy, test, MSRV (`1.89`), and `cargo-deny` checks.

### Changed
- Raised minimum supported Rust version (MSRV) to `1.89` (required by `rusqlite` `0.43`).
- Adapted MCP server (`src/mcp.rs`) to `rmcp` `3.12` (`ServerConfig`, `ServerCapabilities`, and `Implementation::new`), explicitly advertising tool capabilities.

### Security
- Upgraded `rusqlite` (`0.31` -> `0.43`, pulling `libsqlite3-sys` `0.40.0`) to resolve `RUSTSEC-2026-0459` (CVE-2026-119375).
- Upgraded `rmcp` (`1.x` -> `3.12`, resolving `3.12.1`) to resolve `RUSTSEC-2026-0462`.
- Removed all vulnerability ignores from `deny.toml` (only the unmaintained-only advisory `RUSTSEC-2026-0543` for `chrono` remains).
