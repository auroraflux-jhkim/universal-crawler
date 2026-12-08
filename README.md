# ucrawl

A safe, source-aware web crawler CLI and MCP server for AI agents. `ucrawl` fetches a URL, picks the right extractor for the source (article, arXiv academic paper, Reddit, X/Twitter via vxtwitter, or YouTube transcript), sanitizes the output against prompt injection, and returns clean Markdown or structured JSON.

## Why

Agents fetch the web constantly, and default tools either return noisy HTML or let prompt injection steer them toward internal network addresses. `ucrawl` is built around three rules: extract only the useful text, block private networks by default, and fail with structured JSON errors.

## Features

- **Source-aware routing** with customizable TOML rules ([config/routes.default.toml](config/routes.default.toml)):
  - Articles (Mozilla Readability via `dom_smoothie` + HTML-to-Markdown via `htmd`)
  - Academic papers (arXiv `abs` / `pdf` metadata and abstract extraction)
  - Social posts (Reddit JSON API and X/Twitter via vxtwitter API)
  - Video transcripts (YouTube subtitles via `yt-dlp`)
- **SSRF protection**: only `http://` and `https://` URLs up to 2048 characters are accepted; `localhost`, `127.0.0.0/8`, `10.0.0.0/8`, `172.16.0.0/12`, `192.168.0.0/16`, `169.254.0.0/16`, `0.0.0.0`, `255.255.255.255`, and IPv6 loopback (`::1`), unspecified (`::`), IPv4-mapped private addresses, unique local (`fc00::/7`), and link-local (`fe80::/10`) are blocked by default, including across HTTP redirects, with bounded response buffering (10 MiB cap)
- **Prompt-injection sanitization**: strips invisible Unicode characters and HTML comments, escapes common LLM delimiters, and logs warnings for suspicious base64 blocks or percent-encoded exfiltration URLs
- **Local SQLite cache & per-domain rate limiting**: bundled SQLite cache with TTL expiration (default 3600s) and per-domain rate limiting (default 2 req/s)
- **MCP stdio server** (`ucrawl mcp`) exposing the `crawl` tool for MCP-compatible clients
- **JSON Schema output** (`ucrawl schema`) for the `crawl` tool input parameters

## Status

`ucrawl` is in early release (`0.2.0`). Core static article crawling, arXiv parsing, Reddit/vxtwitter API fetching, caching, rate limiting, SSRF validation, sanitization, and the MCP server are working. The following features are experimental or planned:

- **Headless browser fetching (`--features headless` / `--strategy headless`)**: currently a placeholder stub and returns an error at runtime. Routes that default to `headless` (such as `threads.net`) are not yet functional.
- **YouTube transcripts**: requires the external [`yt-dlp`](https://github.com/yt-dlp/yt-dlp) binary on `PATH` and currently looks for `en` or `ko` subtitles.
- **Raw parser (`--format raw`)**: dedicated raw passthrough parsing is planned; currently falls back to standard article parsing.

## Prerequisites

- Rust toolchain: minimum supported Rust version (MSRV) **1.92** (edition 2024; see `rust-version` in [Cargo.toml](Cargo.toml) and [rust-toolchain.toml](rust-toolchain.toml))
- Optional: `yt-dlp` on `PATH` if you want to fetch YouTube transcripts
- SQLite is bundled via `rusqlite` (`bundled` feature), so no system SQLite library is required.

## Install

```bash
cargo install --path .
```

To enable the optional (experimental) `headless` feature flag at compile time:

```bash
cargo install --path . --features headless
```

## Usage

### Fetch a URL

```bash
ucrawl fetch "https://example.com"                         # Markdown output (default)
ucrawl fetch "https://example.com" --format json           # Structured JSON output
ucrawl fetch "https://example.com" --format json --pretty  # Pretty-printed JSON
ucrawl fetch "https://example.com" --dry-run               # Show routing without network call
ucrawl fetch "https://example.com" --dry-run --pretty      # Pretty-printed dry-run output
ucrawl fetch "https://example.com" --no-cache              # Bypass the local cache
ucrawl fetch "https://example.com" --timeout 60            # Timeout in seconds (default: 30, max: 300)
ucrawl fetch "https://example.com" --strategy static       # Override fetch strategy (static|api|headless)
```

All `ucrawl fetch` options:

| Option | Default | Description |
|--------|---------|-------------|
| `--format <FORMAT>` | `markdown` | Output format: `markdown`, `json`, or `raw` |
| `--no-cache` | `false` | Bypass the local SQLite cache |
| `--strategy <STRATEGY>` | *(routed)* | Override fetch strategy: `static`, `api`, or `headless` |
| `--timeout <TIMEOUT>` | `30` | Request timeout in seconds (capped at `300`) |
| `--pretty` | `false` | Pretty-print JSON output |
| `--dry-run` | `false` | Parse and route without making a network call |

### Manage the cache

```bash
ucrawl cache stats                         # Show entry count and total size in bytes
ucrawl cache clear                         # Remove expired cache entries
ucrawl cache clear --domain example.com    # Remove all entries for a domain
```

### Inspect JSON schemas

```bash
ucrawl schema --list       # List available schemas (currently: ["crawl"])
ucrawl schema crawl        # Print JSON Schema for the `crawl` tool parameters
```

### Run as an MCP server

```bash
ucrawl mcp                 # Start the MCP server over stdio
```

The MCP server exposes a single `crawl` tool accepting `url` (required), `format`, `no_cache`, and `strategy`.

### Allowlisting internal hosts

To crawl internal services on a private network, set `UCRAWL_ALLOWED_HOSTS` to a comma-separated list of hostnames:

```bash
UCRAWL_ALLOWED_HOSTS="internal.example.com,api.corp.local" ucrawl fetch "http://internal.example.com/docs"
```

When `UCRAWL_ALLOWED_HOSTS` is set, **only** the listed hosts are allowed (all other hosts are rejected), and listed hosts bypass SSRF IP checks.

### Configuration

`ucrawl` optionally reads `<config_dir>/ucrawl/config.toml` (for example `~/.config/ucrawl/config.toml` on Linux or `~/Library/Application Support/ucrawl/config.toml` on macOS):

```toml
routes_path = "/path/to/routes.toml"

[cache]
path = "/path/to/cache.db"   # default: <cache_dir>/ucrawl/cache.db
ttl_secs = 3600              # default: 3600

[rate_limit]
requests_per_second = 2      # default: 2
```

### Error format

Errors are written to stderr as JSON with exit code `1`, for example:

```json
{"code":"SSRF_BLOCKED","error":"SSRF_BLOCKED: access to private/reserved IP 127.0.0.1 is blocked"}
```

Error codes: `INVALID_INPUT`, `SSRF_BLOCKED`, `DB_ERROR`, `UPSTREAM_ERROR`.

## Development

```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
```

## Trademarks & Affiliation

`ucrawl` is an independent open-source project and is not affiliated with, endorsed by, or sponsored by X Corp. (X/Twitter), Reddit, Google/YouTube, Meta (Threads), Cornell University (arXiv), Mozilla, or any other third-party service or project mentioned in this documentation. All product names and trademarks are the property of their respective owners.

## License

MIT — see [LICENSE](LICENSE).
