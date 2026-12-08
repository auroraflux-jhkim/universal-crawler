use governor::{DefaultDirectRateLimiter, Quota, RateLimiter};
use nonzero_ext::nonzero;
use std::collections::HashMap;
use std::num::NonZeroU32;
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub struct DomainRateLimiter {
    limiters: Mutex<HashMap<String, Arc<DefaultDirectRateLimiter>>>,
    requests_per_second: NonZeroU32,
}

impl Default for DomainRateLimiter {
    fn default() -> Self {
        Self::new(nonzero!(2u32))
    }
}

impl DomainRateLimiter {
    pub fn new(requests_per_second: NonZeroU32) -> Self {
        Self {
            limiters: Mutex::new(HashMap::new()),
            requests_per_second,
        }
    }

    fn get_or_create(&self, domain: &str) -> Arc<DefaultDirectRateLimiter> {
        let mut map = self.limiters.lock().unwrap();
        map.entry(domain.to_string())
            .or_insert_with(|| {
                let quota = Quota::per_second(self.requests_per_second);
                Arc::new(RateLimiter::direct(quota))
            })
            .clone()
    }

    /// Returns true if the request is allowed immediately (no waiting).
    pub fn check(&self, domain: &str) -> bool {
        let limiter = self.get_or_create(domain);
        limiter.check().is_ok()
    }

    /// Blocks (spin-waits) until the request is allowed.
    pub fn wait_blocking(&self, domain: &str) {
        let limiter = self.get_or_create(domain);
        loop {
            if limiter.check().is_ok() {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    pub async fn wait(&self, domain: &str) {
        let limiter = self.get_or_create(domain);
        loop {
            if limiter.check().is_ok() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }
}
