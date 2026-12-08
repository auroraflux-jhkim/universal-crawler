//! CLI integration tests verifying subcommands, flags, and error codes offline.

use std::process::Command;

fn ucrawl_bin() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_BIN_EXE_ucrawl"))
}

#[test]
fn test_cli_help_exits_zero() {
    let output = Command::new(ucrawl_bin())
        .arg("--help")
        .output()
        .expect("failed to execute ucrawl binary");
    assert!(output.status.success(), "exit code: {}", output.status);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("ucrawl"),
        "help output should mention ucrawl"
    );
}

#[test]
fn test_cli_version_exits_zero() {
    let output = Command::new(ucrawl_bin())
        .arg("--version")
        .output()
        .expect("failed to execute ucrawl binary");
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("ucrawl"), "version output: {stdout}");
}

#[test]
fn test_cli_cache_stats_exits_zero() {
    let output = Command::new(ucrawl_bin())
        .args(["cache", "stats"])
        .output()
        .expect("failed to execute ucrawl cache stats");
    assert!(output.status.success(), "exit: {}", output.status);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("entries"), "stats output: {stdout}");
}

#[test]
fn test_cli_fetch_subcommand_exists() {
    // `fetch --help` exits 0 (handled by clap)
    let output = Command::new(ucrawl_bin())
        .args(["fetch", "--help"])
        .output()
        .expect("failed to execute ucrawl fetch --help");
    assert!(output.status.success());
}

#[test]
fn test_cli_mcp_subcommand_exists() {
    // `mcp --help` exits 0
    let output = Command::new(ucrawl_bin())
        .args(["mcp", "--help"])
        .output()
        .expect("failed to execute ucrawl mcp --help");
    assert!(output.status.success());
}

#[test]
fn test_cli_fetch_dry_run_outputs_json() {
    let output = Command::new(ucrawl_bin())
        .args(["fetch", "https://example.com", "--dry-run"])
        .output()
        .expect("failed to execute ucrawl fetch --dry-run");
    assert!(output.status.success(), "exit: {}", output.status);
    let parsed: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("stdout should be valid JSON");
    assert_eq!(parsed["url"], "https://example.com");
    assert_eq!(parsed["strategy"], "static");
    assert_eq!(parsed["would_cache"], true);
}

#[test]
fn test_cli_fetch_blocks_ipv6_loopback() {
    let output = Command::new(ucrawl_bin())
        .args(["fetch", "http://[::1]/", "--dry-run"])
        .output()
        .expect("failed to execute ucrawl fetch");
    assert!(!output.status.success());
    let parsed: serde_json::Value =
        serde_json::from_slice(&output.stderr).expect("stderr should be valid JSON");
    assert_eq!(parsed["code"], "SSRF_BLOCKED");
}

#[test]
fn test_cli_fetch_rejects_invalid_format() {
    let output = Command::new(ucrawl_bin())
        .args([
            "fetch",
            "https://example.com",
            "--format",
            "xml",
            "--dry-run",
        ])
        .output()
        .expect("failed to execute ucrawl fetch");
    assert!(!output.status.success());
    let parsed: serde_json::Value =
        serde_json::from_slice(&output.stderr).expect("stderr should be valid JSON");
    assert_eq!(parsed["code"], "INVALID_INPUT");
}

#[test]
fn test_cli_schema_list_and_crawl() {
    let list_out = Command::new(ucrawl_bin())
        .args(["schema", "--list"])
        .output()
        .expect("failed to execute ucrawl schema --list");
    assert!(list_out.status.success());
    let list_json: serde_json::Value =
        serde_json::from_slice(&list_out.stdout).expect("schema --list should return JSON");
    assert_eq!(list_json["schemas"], serde_json::json!(["crawl"]));

    let crawl_out = Command::new(ucrawl_bin())
        .args(["schema", "crawl"])
        .output()
        .expect("failed to execute ucrawl schema crawl");
    assert!(crawl_out.status.success());
    let crawl_json: serde_json::Value =
        serde_json::from_slice(&crawl_out.stdout).expect("schema crawl should return JSON");
    assert_eq!(crawl_json["title"], "CrawlParams");
}

#[test]
fn test_cli_fetch_rejects_invalid_strategy() {
    let output = Command::new(ucrawl_bin())
        .args([
            "fetch",
            "https://example.com",
            "--strategy",
            "unknown",
            "--dry-run",
        ])
        .output()
        .expect("failed to execute ucrawl fetch");
    assert!(!output.status.success());
    let parsed: serde_json::Value =
        serde_json::from_slice(&output.stderr).expect("stderr should be valid JSON");
    assert_eq!(parsed["code"], "INVALID_INPUT");
}

#[test]
fn test_cli_schema_rejects_unknown_name() {
    let output = Command::new(ucrawl_bin())
        .args(["schema", "does-not-exist"])
        .output()
        .expect("failed to execute ucrawl schema");
    assert!(!output.status.success());
    let parsed: serde_json::Value =
        serde_json::from_slice(&output.stderr).expect("stderr should be valid JSON");
    assert_eq!(parsed["code"], "INVALID_INPUT");
}

#[test]
fn test_cli_fetch_dry_run_caps_timeout() {
    let output = Command::new(ucrawl_bin())
        .args([
            "fetch",
            "https://arxiv.org/abs/2401.00001",
            "--timeout",
            "999",
            "--dry-run",
        ])
        .output()
        .expect("failed to execute ucrawl fetch --dry-run");
    assert!(output.status.success());
    let parsed: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("stdout should be valid JSON");
    assert_eq!(parsed["timeout_secs"], 300);
    assert_eq!(parsed["strategy"], "static");
}
