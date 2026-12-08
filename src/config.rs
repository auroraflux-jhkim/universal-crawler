//! Application configuration loaded from `<config_dir>/ucrawl/config.toml`.

use std::num::NonZeroU32;
use std::path::PathBuf;
use std::time::Duration;

use serde::Deserialize;

/// Default cache time-to-live (1 hour).
pub const DEFAULT_TTL_SECS: u64 = 3600;

/// Default per-domain rate limit (2 requests per second).
pub const DEFAULT_RPS: NonZeroU32 = NonZeroU32::MIN.saturating_add(1);

/// Top-level `ucrawl` runtime configuration.
#[derive(Debug, Deserialize, Clone, Default, PartialEq, Eq)]
pub struct AppConfig {
    /// Local SQLite cache settings.
    #[serde(default)]
    pub cache: CacheConfig,
    /// Per-domain rate limiting settings.
    #[serde(default)]
    pub rate_limit: RateLimitConfig,
    /// Optional path to a custom TOML routing rules file.
    #[serde(default)]
    pub routes_path: Option<PathBuf>,
}

/// Configuration for the local SQLite URL cache.
#[derive(Debug, Deserialize, Clone, PartialEq, Eq)]
pub struct CacheConfig {
    /// Filesystem path to the SQLite database (or `:memory:`).
    #[serde(default = "default_cache_path")]
    pub path: PathBuf,
    /// Time-to-live for cached entries in seconds.
    #[serde(default = "default_ttl_secs")]
    pub ttl_secs: u64,
}

impl CacheConfig {
    /// Return the configured cache TTL as a [`Duration`].
    #[must_use]
    pub const fn ttl(&self) -> Duration {
        Duration::from_secs(self.ttl_secs)
    }
}

impl Default for CacheConfig {
    fn default() -> Self {
        Self {
            path: default_cache_path(),
            ttl_secs: default_ttl_secs(),
        }
    }
}

fn default_cache_path() -> PathBuf {
    dirs_next::cache_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("ucrawl")
        .join("cache.db")
}

const fn default_ttl_secs() -> u64 {
    DEFAULT_TTL_SECS
}

/// Configuration for per-domain request rate limiting.
#[derive(Debug, Deserialize, Clone, PartialEq, Eq)]
pub struct RateLimitConfig {
    /// Maximum sustained requests per second allowed per domain.
    #[serde(default = "default_rps")]
    pub requests_per_second: NonZeroU32,
}

impl Default for RateLimitConfig {
    fn default() -> Self {
        Self {
            requests_per_second: DEFAULT_RPS,
        }
    }
}

const fn default_rps() -> NonZeroU32 {
    DEFAULT_RPS
}

impl AppConfig {
    /// Parse configuration from a TOML string.
    ///
    /// # Errors
    ///
    /// Returns an error if the TOML is malformed or contains invalid field values
    /// (such as `requests_per_second = 0`).
    pub fn from_toml_str(content: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(content)
    }

    /// Load configuration from `<config_dir>/ucrawl/config.toml`, falling back to
    /// [`AppConfig::default`] when the file does not exist or cannot be parsed.
    #[must_use]
    pub fn load() -> Self {
        let config_path = dirs_next::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("ucrawl")
            .join("config.toml");

        if !config_path.exists() {
            return Self::default();
        }

        match std::fs::read_to_string(&config_path) {
            Ok(content) => match Self::from_toml_str(&content) {
                Ok(cfg) => cfg,
                Err(err) => {
                    tracing::warn!(
                        path = %config_path.display(),
                        error = %err,
                        "failed to parse config.toml; falling back to defaults"
                    );
                    Self::default()
                }
            },
            Err(err) => {
                tracing::warn!(
                    path = %config_path.display(),
                    error = %err,
                    "failed to read config.toml; falling back to defaults"
                );
                Self::default()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_valid_toml_config() {
        let cfg = AppConfig::from_toml_str(
            r#"
            routes_path = "/tmp/routes.toml"
            [cache]
            path = "/tmp/cache.db"
            ttl_secs = 120
            [rate_limit]
            requests_per_second = 5
            "#,
        )
        .unwrap();

        assert_eq!(cfg.routes_path, Some(PathBuf::from("/tmp/routes.toml")));
        assert_eq!(cfg.cache.path, PathBuf::from("/tmp/cache.db"));
        assert_eq!(cfg.cache.ttl(), Duration::from_secs(120));
        assert_eq!(cfg.rate_limit.requests_per_second.get(), 5);
    }

    #[test]
    fn reject_zero_rate_limit() {
        let err = AppConfig::from_toml_str("[rate_limit]\nrequests_per_second = 0\n");
        assert!(err.is_err());
    }
}
