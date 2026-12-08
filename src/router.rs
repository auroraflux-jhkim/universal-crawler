//! Source-aware URL router backed by compiled regular expressions.

use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock};

use regex::Regex;
use serde::Deserialize;
use thiserror::Error;

use crate::types::{AuthMethod, FetchStrategy, ParseStrategy, RouteMatch};

/// Embedded default routing table ([`config/routes.default.toml`](../config/routes.default.toml)).
const DEFAULT_ROUTES_TOML: &str = include_str!("../config/routes.default.toml");

/// Default fallback route returned when no configured pattern matches.
const FALLBACK_ROUTE: RouteMatch = RouteMatch {
    fetch: FetchStrategy::Static,
    parse: ParseStrategy::Article,
    auth: AuthMethod::None,
    fallback: None,
};

/// Errors returned when loading or compiling URL routing rules.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum RouterError {
    /// Failed to read a custom routes TOML file from disk.
    #[error("failed to read routes file {path}: {source}")]
    Io {
        /// Path that failed to open or read.
        path: PathBuf,
        /// Underlying OS I/O error.
        #[source]
        source: std::io::Error,
    },
    /// Failed to deserialize TOML routing rules.
    #[error("failed to parse routes TOML: {0}")]
    Toml(#[from] toml::de::Error),
    /// One or more route regular expressions failed to compile.
    #[error("invalid route regex: {0}")]
    InvalidRegex(#[from] regex::Error),
}

/// A single URL routing rule loaded from TOML.
#[derive(Debug, Deserialize, Clone, PartialEq, Eq)]
pub struct RouteConfig {
    /// Regular expression matched against target URLs.
    pub pattern: String,
    /// Primary fetch strategy (defaults to [`FetchStrategy::Static`]).
    #[serde(default)]
    pub strategy: FetchStrategy,
    /// Content parser strategy (defaults to [`ParseStrategy::Article`]).
    #[serde(default)]
    pub parse: ParseStrategy,
    /// Platform-specific API or session adapter (defaults to [`AuthMethod::None`]).
    #[serde(default)]
    pub auth: AuthMethod,
    /// Optional fallback fetch strategy.
    #[serde(default)]
    pub fallback: Option<FetchStrategy>,
}

impl RouteConfig {
    const fn to_match(&self) -> RouteMatch {
        RouteMatch {
            fetch: self.strategy,
            parse: self.parse,
            auth: self.auth,
            fallback: self.fallback,
        }
    }
}

/// Collection of routing rules loaded from a TOML file (`[[route]]`).
#[derive(Debug, Deserialize, Default, Clone, PartialEq, Eq)]
pub struct RoutesConfig {
    /// Ordered list of routing rules; the first matching pattern wins.
    #[serde(default)]
    pub route: Vec<RouteConfig>,
}

#[derive(Debug)]
struct RouterInner {
    routes: Vec<(Regex, RouteMatch)>,
}

static DEFAULT_ROUTER: LazyLock<Arc<RouterInner>> = LazyLock::new(|| {
    Router::from_toml_str(DEFAULT_ROUTES_TOML).map_or_else(
        |_| Arc::new(RouterInner { routes: Vec::new() }),
        |r| r.inner,
    )
});

/// Compiled URL router that maps URLs to [`RouteMatch`] strategies in a single pass.
///
/// Cloning a `Router` is cheap (`Arc` clone).
///
/// # Examples
///
/// ```
/// use ucrawl::router::Router;
/// use ucrawl::types::{FetchStrategy, ParseStrategy};
///
/// let router = Router::from_default();
/// let m = router.route("https://arxiv.org/abs/2401.00001");
/// assert_eq!(m.fetch, FetchStrategy::Static);
/// assert_eq!(m.parse, ParseStrategy::Academic);
/// ```
#[derive(Debug, Clone)]
pub struct Router {
    inner: Arc<RouterInner>,
}

impl Router {
    /// Compile a router from an in-memory [`RoutesConfig`].
    ///
    /// # Errors
    ///
    /// Returns [`RouterError::InvalidRegex`] if any rule contains an invalid regex pattern.
    pub fn from_config(config: &RoutesConfig) -> Result<Self, RouterError> {
        let routes = config
            .route
            .iter()
            .map(|r| Ok((Regex::new(&r.pattern)?, r.to_match())))
            .collect::<Result<Vec<_>, RouterError>>()?;
        Ok(Self {
            inner: Arc::new(RouterInner { routes }),
        })
    }

    /// Parse and compile routing rules from a TOML string.
    ///
    /// # Errors
    ///
    /// Returns [`RouterError::Toml`] or [`RouterError::InvalidRegex`] on invalid input.
    pub fn from_toml_str(content: &str) -> Result<Self, RouterError> {
        let config: RoutesConfig = toml::from_str(content)?;
        Self::from_config(&config)
    }

    /// Load and compile routing rules from a TOML file on disk.
    ///
    /// # Errors
    ///
    /// Returns [`RouterError::Io`], [`RouterError::Toml`], or [`RouterError::InvalidRegex`].
    pub fn from_toml<P: AsRef<Path>>(path: P) -> Result<Self, RouterError> {
        let path_ref = path.as_ref();
        let content = std::fs::read_to_string(path_ref).map_err(|source| RouterError::Io {
            path: path_ref.to_path_buf(),
            source,
        })?;
        Self::from_toml_str(&content)
    }

    /// Return a router loaded with the built-in default rules.
    ///
    /// The default rules are compiled once and shared across calls.
    #[must_use]
    pub fn from_default() -> Self {
        Self {
            inner: Arc::clone(&DEFAULT_ROUTER),
        }
    }

    /// Return the number of compiled routing rules.
    #[must_use]
    pub fn len(&self) -> usize {
        self.inner.routes.len()
    }

    /// Return `true` if no custom or default routes are configured.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.inner.routes.is_empty()
    }

    /// Match a URL against the compiled rules, returning the first matching [`RouteMatch`]
    /// or the default `static`/`article` fallback.
    #[must_use]
    pub fn route(&self, url: &str) -> RouteMatch {
        for (re, matched) in &self.inner.routes {
            if re.is_match(url) {
                return *matched;
            }
        }
        FALLBACK_ROUTE
    }
}

impl Default for Router {
    fn default() -> Self {
        Self::from_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_routes_toml_compiles_all_five_rules() {
        let router = Router::from_toml_str(DEFAULT_ROUTES_TOML).unwrap();
        assert_eq!(router.len(), 5);
        assert_eq!(Router::from_default().len(), 5);
    }

    #[test]
    fn invalid_regex_returns_typed_error() {
        let err = Router::from_toml_str("[[route]]\npattern = \"[unclosed\"\n").unwrap_err();
        assert!(matches!(err, RouterError::InvalidRegex(_)));
    }

    #[test]
    fn invalid_strategy_in_toml_returns_toml_error() {
        let err =
            Router::from_toml_str("[[route]]\npattern = \"example\"\nstrategy = \"invalid\"\n")
                .unwrap_err();
        assert!(matches!(err, RouterError::Toml(_)));
    }
}
