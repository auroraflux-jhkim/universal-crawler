//! Per-domain GCRA rate limiter backed by `governor`.

use std::num::NonZeroU32;

use governor::{
    Quota, RateLimiter,
    clock::{Clock, MonotonicClock},
    middleware::NoOpMiddleware,
    state::keyed::HashMapStateStore,
};

use crate::config::DEFAULT_RPS;

type KeyedLimiter = RateLimiter<
    String,
    HashMapStateStore<String>,
    MonotonicClock,
    NoOpMiddleware<std::time::Instant>,
>;

/// Thread-safe per-domain rate limiter.
///
/// Each domain maintains an independent GCRA token bucket. Waiting methods sleep
/// for the exact remaining replenishment interval instead of busy-polling.
///
/// # Examples
///
/// ```
/// use std::num::NonZeroU32;
/// use ucrawl::rate_limit::DomainRateLimiter;
///
/// let limiter = DomainRateLimiter::new(NonZeroU32::MIN);
/// assert!(limiter.check("example.com"));
/// assert!(!limiter.check("example.com"));
/// assert!(limiter.check("other.example.com"));
/// ```
pub struct DomainRateLimiter {
    limiter: KeyedLimiter,
    clock: MonotonicClock,
}

impl std::fmt::Debug for DomainRateLimiter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DomainRateLimiter")
            .field("tracked_domains", &self.limiter.len())
            .finish_non_exhaustive()
    }
}

impl Default for DomainRateLimiter {
    fn default() -> Self {
        Self::new(DEFAULT_RPS)
    }
}

impl DomainRateLimiter {
    /// Create a per-domain rate limiter allowing `requests_per_second` requests per domain.
    #[must_use]
    pub fn new(requests_per_second: NonZeroU32) -> Self {
        let quota = Quota::per_second(requests_per_second);
        Self {
            limiter: RateLimiter::hashmap_with_clock(quota, MonotonicClock),
            clock: MonotonicClock,
        }
    }

    /// Return `true` if a request for `domain` is permitted immediately.
    #[must_use]
    pub fn check(&self, domain: &str) -> bool {
        self.limiter.check_key(&domain.to_owned()).is_ok()
    }

    /// Block the current OS thread until a request for `domain` is allowed.
    pub fn wait_blocking(&self, domain: &str) {
        let key = domain.to_owned();
        loop {
            match self.limiter.check_key(&key) {
                Ok(()) => return,
                Err(not_until) => {
                    let wait = not_until.wait_time_from(self.clock.now());
                    std::thread::sleep(wait);
                }
            }
        }
    }

    /// Asynchronously wait until a request for `domain` is allowed.
    pub async fn wait(&self, domain: &str) {
        let key = domain.to_owned();
        loop {
            match self.limiter.check_key(&key) {
                Ok(()) => return,
                Err(not_until) => {
                    let wait = not_until.wait_time_from(self.clock.now());
                    tokio::time::sleep(wait).await;
                }
            }
        }
    }

    /// Drop stale domain entries to bound memory usage in long-running processes.
    pub fn retain_recent(&self) {
        self.limiter.retain_recent();
    }
}
