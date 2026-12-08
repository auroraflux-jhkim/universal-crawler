use crate::types::CrawlError;
use reqwest::Client;
use std::time::Duration;

pub const USER_AGENT: &str = concat!(
    "Mozilla/5.0 (compatible; ucrawl/",
    env!("CARGO_PKG_VERSION"),
    ")"
);

pub struct StaticFetcher {
    client: Client,
}

pub struct FetchResponse {
    pub url: String,
    pub html: String,
    pub content_type: String,
    pub status: u16,
}

impl StaticFetcher {
    pub fn new() -> anyhow::Result<Self> {
        let client = Client::builder()
            .timeout(Duration::from_secs(30))
            .user_agent(USER_AGENT)
            .redirect(reqwest::redirect::Policy::limited(10))
            .gzip(true)
            .build()?;
        Ok(Self { client })
    }

    pub async fn fetch(&self, url: &str) -> Result<FetchResponse, CrawlError> {
        self.fetch_with_timeout(url, Duration::from_secs(30)).await
    }

    pub async fn fetch_with_timeout(
        &self,
        url: &str,
        timeout: Duration,
    ) -> Result<FetchResponse, CrawlError> {
        let resp = self
            .client
            .get(url)
            .timeout(timeout)
            .send()
            .await
            .map_err(CrawlError::Network)?;

        let status = resp.status().as_u16();
        let final_url = resp.url().to_string();
        let content_type = resp
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("text/html")
            .to_string();

        if status == 403 || status == 429 {
            return Err(CrawlError::Fetch(format!(
                "HTTP {status} — headless fallback required"
            )));
        }
        if status >= 400 {
            return Err(CrawlError::Fetch(format!("HTTP {status}")));
        }

        let html = resp.text().await.map_err(CrawlError::Network)?;

        Ok(FetchResponse {
            url: final_url,
            html,
            content_type,
            status,
        })
    }
}

impl Default for StaticFetcher {
    fn default() -> Self {
        Self::new().expect("failed to initialize StaticFetcher")
    }
}
