# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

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
