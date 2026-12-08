//! Content fetchers: static HTTP, platform APIs, and optional headless browser support.

pub mod api;
#[cfg(feature = "headless")]
pub mod headless;
pub(crate) mod http;
pub mod static_fetch;
