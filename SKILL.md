# ucrawl

Universal web crawler CLI. Crawls HTTP/HTTPS URLs and extracts clean content.

## Core Rules
- Only `http://` and `https://` URLs are allowed
- SSRF protection: automatically blocks private and reserved IP ranges (`127.0.0.0/8`, `10.0.0.0/8`, `172.16.0.0/12`, `192.168.0.0/16`, `169.254.0.0/16`, `0.0.0.0`, `255.255.255.255`, IPv6 loopback/unspecified/ULA/link-local/IPv4-mapped private, and `localhost`), including across HTTP redirects
- Maximum URL length: 2048 characters
- Output: use `--format json` to return the full structured `CrawlResult`
- Use `--dry-run` to inspect routing without making a network request
- Maximum timeout: 300 seconds (`--timeout` is automatically capped at 300)
- All errors are printed to stderr as JSON: `{"error":"msg","code":"CODE"}` with exit code 1

## Usage

```bash
# Default crawl (markdown)
ucrawl fetch "https://example.com"

# Full JSON result
ucrawl fetch "https://example.com" --format json

# Pretty-printed JSON
ucrawl fetch "https://example.com" --format json --pretty

# Dry run (no network call)
ucrawl fetch "https://example.com" --dry-run

# Custom timeout in seconds (default: 30, max: 300)
ucrawl fetch "https://example.com" --timeout 60

# Bypass cache
ucrawl fetch "https://example.com" --no-cache

# Inspect JSON schemas
ucrawl schema crawl
ucrawl schema --list

# Start MCP stdio server
ucrawl mcp

# Cache management
ucrawl cache stats
ucrawl cache clear
ucrawl cache clear --domain example.com
```

## Output Structure (`--format json`)

```json
{
  "url": "https://example.com",
  "title": "Example Domain",
  "content": "...",
  "format": "json",
  "source_type": "article",
  "cached": false,
  "fetched_at": "2026-01-01T00:00:00Z"
}
```

## Error Codes

| Code | Condition |
|------|-----------|
| `INVALID_INPUT` | Malformed URL, length exceeded, control characters, unsupported scheme, or unknown schema |
| `SSRF_BLOCKED` | Attempted access to a private/reserved IP or `localhost` |
| `DB_ERROR` | SQLite cache error |
| `UPSTREAM_ERROR` | Remote server error or network failure |

## `UCRAWL_ALLOWED_HOSTS`

To crawl internal services on a private network, set an explicit comma-separated host allowlist via environment variable:

```bash
UCRAWL_ALLOWED_HOSTS="internal.example.com,api.corp.local" ucrawl fetch "http://internal.example.com/docs"
```

Note that when the allowlist is set, only the listed hosts are permitted (all other public hosts are rejected).

> **Security notice**: Hosts listed in `UCRAWL_ALLOWED_HOSTS` are exempt from SSRF IP checks.
> Even a literal private IP such as `169.254.169.254` will be allowed if explicitly listed.
> Because this environment variable is set explicitly by the operator, it is trusted, and permitting access to internal hosts is the operator's responsibility.
