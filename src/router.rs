use crate::types::{AuthMethod, FetchStrategy, ParseStrategy, RouteMatch};
use regex::Regex;
use serde::Deserialize;

#[derive(Debug, Deserialize, Clone)]
pub struct RouteConfig {
    pub pattern: String,
    #[serde(default = "default_strategy")]
    pub strategy: String,
    #[serde(default)]
    pub parse: Option<String>,
    #[serde(default)]
    pub auth: Option<String>,
    #[serde(default)]
    pub fallback: Option<String>,
}

fn default_strategy() -> String {
    "static".to_string()
}

#[derive(Debug, Deserialize, Default)]
pub struct RoutesConfig {
    #[serde(default)]
    pub route: Vec<RouteConfig>,
}

pub struct Router {
    routes: Vec<(Regex, RouteConfig)>,
}

impl Router {
    pub fn from_config(config: RoutesConfig) -> anyhow::Result<Self> {
        let routes = config
            .route
            .into_iter()
            .map(|r| {
                let re = Regex::new(&r.pattern)?;
                Ok((re, r))
            })
            .collect::<anyhow::Result<Vec<_>>>()?;
        Ok(Self { routes })
    }

    pub fn from_toml(path: &str) -> anyhow::Result<Self> {
        let content = std::fs::read_to_string(path)?;
        let config: RoutesConfig = toml::from_str(&content)?;
        Self::from_config(config)
    }

    pub fn from_default() -> Self {
        let config = default_routes_config();
        Self::from_config(config).expect("default routes should be valid")
    }

    pub fn route(&self, url: &str) -> RouteMatch {
        for (re, cfg) in &self.routes {
            if re.is_match(url) {
                return route_config_to_match(cfg);
            }
        }
        RouteMatch {
            fetch: FetchStrategy::Static,
            parse: ParseStrategy::Article,
            auth: AuthMethod::None,
            fallback: None,
        }
    }
}

fn route_config_to_match(cfg: &RouteConfig) -> RouteMatch {
    let fetch = match cfg.strategy.as_str() {
        "headless" => FetchStrategy::Headless,
        "api" => FetchStrategy::Api,
        _ => FetchStrategy::Static,
    };
    let parse = match cfg.parse.as_deref() {
        Some("academic") => ParseStrategy::Academic,
        Some("social") => ParseStrategy::Social,
        Some("transcript") => ParseStrategy::Transcript,
        Some("raw") => ParseStrategy::Raw,
        _ => ParseStrategy::Article,
    };
    let auth = match cfg.auth.as_deref() {
        Some("x_vxtwitter") => AuthMethod::XVxtwitter,
        Some("threads_session") => AuthMethod::ThreadsSession,
        Some("reddit") => AuthMethod::Reddit,
        _ => AuthMethod::None,
    };
    let fallback = cfg.fallback.as_deref().and_then(|f| match f {
        "headless" => Some(FetchStrategy::Headless),
        "static" => Some(FetchStrategy::Static),
        "api" => Some(FetchStrategy::Api),
        _ => None,
    });
    RouteMatch {
        fetch,
        parse,
        auth,
        fallback,
    }
}

fn default_routes_config() -> RoutesConfig {
    RoutesConfig {
        route: vec![
            RouteConfig {
                pattern: r"arxiv\.org/(abs|pdf)/".to_string(),
                strategy: "static".to_string(),
                parse: Some("academic".to_string()),
                auth: None,
                fallback: None,
            },
            RouteConfig {
                pattern: r"x\.com/|twitter\.com/".to_string(),
                strategy: "api".to_string(),
                parse: Some("social".to_string()),
                auth: Some("x_vxtwitter".to_string()),
                fallback: Some("headless".to_string()),
            },
            RouteConfig {
                pattern: r"threads\.net/@".to_string(),
                strategy: "headless".to_string(),
                parse: Some("social".to_string()),
                auth: Some("threads_session".to_string()),
                fallback: None,
            },
            RouteConfig {
                pattern: r"reddit\.com/r/".to_string(),
                strategy: "api".to_string(),
                parse: Some("social".to_string()),
                auth: Some("reddit".to_string()),
                fallback: None,
            },
            RouteConfig {
                pattern: r"youtube\.com/watch|youtu\.be/".to_string(),
                strategy: "api".to_string(),
                parse: Some("transcript".to_string()),
                auth: None,
                fallback: None,
            },
        ],
    }
}
