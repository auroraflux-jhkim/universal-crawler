//! SQLite-backed URL response cache with TTL expiration and per-domain eviction.

use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, params};

use crate::types::CrawlError;

/// SQLite-backed URL cache wrapped in `Arc<Mutex<Connection>>` for `Send + Sync`
/// (`rusqlite::Connection` is `!Sync`).
///
/// Cloning a `Cache` shares the underlying connection handle.
///
/// # Examples
///
/// ```
/// use std::time::Duration;
/// use ucrawl::cache::Cache;
///
/// let cache = Cache::open_in_memory(Duration::from_secs(60))?;
/// cache.put("https://example.com", "# Hello", "text/markdown")?;
/// let hit = cache.get("https://example.com", false)?;
/// assert_eq!(hit.map(|e| e.content), Some("# Hello".to_string()));
/// # Ok::<(), ucrawl::types::CrawlError>(())
/// ```
#[derive(Clone)]
pub struct Cache {
    conn: Arc<Mutex<Connection>>,
    ttl: Duration,
}

impl std::fmt::Debug for Cache {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Cache")
            .field("ttl", &self.ttl)
            .finish_non_exhaustive()
    }
}

/// Summary statistics for the local cache database.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CacheStats {
    /// Total number of cached URL entries.
    pub total: u64,
    /// Aggregate content length in bytes across all cached entries.
    pub size_bytes: u64,
}

/// A single cached URL payload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CacheEntry {
    /// Cached content body.
    pub content: String,
    /// MIME content type stored alongside the entry.
    pub content_type: String,
}

impl Cache {
    /// Open or initialize a SQLite cache at `path` with the given default `ttl`.
    ///
    /// Parent directories are created automatically for file-backed paths.
    ///
    /// # Errors
    ///
    /// Returns [`CrawlError::CacheIo`] if parent directory creation fails or
    /// [`CrawlError::Cache`] if SQLite initialization fails.
    pub fn open<P: AsRef<Path>>(path: P, ttl: Duration) -> Result<Self, CrawlError> {
        let path_ref = path.as_ref();
        let is_memory = path_ref == Path::new(":memory:");

        if !is_memory
            && let Some(parent) = path_ref.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent).map_err(|source| CrawlError::CacheIo {
                path: path_ref.to_path_buf(),
                source,
            })?;
        }

        let conn = Connection::open(path_ref)?;
        conn.busy_timeout(Duration::from_secs(5))?;
        if !is_memory {
            let _ = conn.pragma_update(None, "journal_mode", "WAL");
        }
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS url_cache (
                url          TEXT PRIMARY KEY,
                domain       TEXT NOT NULL,
                content      TEXT NOT NULL,
                content_type TEXT NOT NULL DEFAULT 'text/html',
                fetched_at   INTEGER NOT NULL,
                ttl_secs     INTEGER NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_cache_domain ON url_cache(domain);
            CREATE INDEX IF NOT EXISTS idx_cache_fetched_at ON url_cache(fetched_at);",
        )?;
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
            ttl,
        })
    }

    /// Open an ephemeral in-memory SQLite cache (useful for tests).
    ///
    /// # Errors
    ///
    /// Returns [`CrawlError::Cache`] if SQLite fails to initialize.
    pub fn open_in_memory(ttl: Duration) -> Result<Self, CrawlError> {
        Self::open(":memory:", ttl)
    }

    fn lock_conn(&self) -> Result<MutexGuard<'_, Connection>, CrawlError> {
        self.conn.lock().map_err(|_| CrawlError::CacheLock)
    }

    /// Look up `url` in the cache, returning `None` if missing, expired, or `no_cache` is `true`.
    ///
    /// Expired rows are deleted on read.
    ///
    /// # Errors
    ///
    /// Returns [`CrawlError::Cache`] or [`CrawlError::CacheLock`] on database/lock failure.
    pub fn get(&self, url: &str, no_cache: bool) -> Result<Option<CacheEntry>, CrawlError> {
        if no_cache {
            return Ok(None);
        }
        let now = now_secs();
        let conn = self.lock_conn()?;
        let result: Result<(String, String, i64, i64), _> = conn.query_row(
            "SELECT content, content_type, fetched_at, ttl_secs FROM url_cache WHERE url = ?1",
            params![url],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        );
        match result {
            Ok((content, content_type, fetched_at, ttl)) => {
                let fetched_u64 = u64::try_from(fetched_at).unwrap_or(0);
                let ttl_u64 = u64::try_from(ttl).unwrap_or(0);
                if now.saturating_sub(fetched_u64) >= ttl_u64 {
                    conn.execute("DELETE FROM url_cache WHERE url = ?1", params![url])?;
                    Ok(None)
                } else {
                    Ok(Some(CacheEntry {
                        content,
                        content_type,
                    }))
                }
            }
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(CrawlError::Cache(e)),
        }
    }

    /// Non-blocking async wrapper around [`Cache::get`] that runs SQLite I/O on a blocking thread.
    ///
    /// # Errors
    ///
    /// Returns [`CrawlError::Cache`] or [`CrawlError::CacheLock`] on failure.
    pub async fn get_async(
        &self,
        url: String,
        no_cache: bool,
    ) -> Result<Option<CacheEntry>, CrawlError> {
        if no_cache {
            return Ok(None);
        }
        let cache = self.clone();
        tokio::task::spawn_blocking(move || cache.get(&url, false))
            .await
            .map_err(|_| CrawlError::CacheLock)?
    }

    /// Insert or replace a cached response for `url`.
    ///
    /// # Errors
    ///
    /// Returns [`CrawlError::Cache`] or [`CrawlError::CacheLock`] on database/lock failure.
    pub fn put(&self, url: &str, content: &str, content_type: &str) -> Result<(), CrawlError> {
        let domain = extract_domain(url);
        let now = i64::try_from(now_secs()).unwrap_or(i64::MAX);
        let ttl_secs = i64::try_from(self.ttl.as_secs()).unwrap_or(i64::MAX);
        let conn = self.lock_conn()?;
        conn.execute(
            "INSERT OR REPLACE INTO url_cache (url, domain, content, content_type, fetched_at, ttl_secs)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![url, domain, content, content_type, now, ttl_secs],
        )?;
        Ok(())
    }

    /// Non-blocking async wrapper around [`Cache::put`] that runs SQLite I/O on a blocking thread.
    ///
    /// # Errors
    ///
    /// Returns [`CrawlError::Cache`] or [`CrawlError::CacheLock`] on failure.
    pub async fn put_async(
        &self,
        url: String,
        content: String,
        content_type: &'static str,
    ) -> Result<(), CrawlError> {
        let cache = self.clone();
        tokio::task::spawn_blocking(move || cache.put(&url, &content, content_type))
            .await
            .map_err(|_| CrawlError::CacheLock)?
    }

    /// Delete all cached entries belonging to `domain`, returning the number removed.
    ///
    /// # Errors
    ///
    /// Returns [`CrawlError::Cache`] or [`CrawlError::CacheLock`] on database/lock failure.
    pub fn clear_by_domain(&self, domain: &str) -> Result<usize, CrawlError> {
        let conn = self.lock_conn()?;
        let count = conn.execute("DELETE FROM url_cache WHERE domain = ?1", params![domain])?;
        Ok(count)
    }

    /// Delete all expired entries, returning the number removed.
    ///
    /// # Errors
    ///
    /// Returns [`CrawlError::Cache`] or [`CrawlError::CacheLock`] on database/lock failure.
    pub fn clear_expired(&self) -> Result<usize, CrawlError> {
        let now = i64::try_from(now_secs()).unwrap_or(i64::MAX);
        let conn = self.lock_conn()?;
        let count = conn.execute(
            "DELETE FROM url_cache WHERE fetched_at + ttl_secs <= ?1",
            params![now],
        )?;
        Ok(count)
    }

    /// Return aggregate cache entry count and content size in a single SQL query.
    ///
    /// # Errors
    ///
    /// Returns [`CrawlError::Cache`] or [`CrawlError::CacheLock`] on database/lock failure.
    pub fn stats(&self) -> Result<CacheStats, CrawlError> {
        let conn = self.lock_conn()?;
        let (total, size_bytes) = conn.query_row(
            "SELECT COUNT(*), COALESCE(SUM(LENGTH(content)), 0) FROM url_cache",
            [],
            |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)),
        )?;
        Ok(CacheStats {
            total: u64::try_from(total).unwrap_or(0),
            size_bytes: u64::try_from(size_bytes).unwrap_or(0),
        })
    }
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn extract_domain(url: &str) -> String {
    url::Url::parse(url)
        .ok()
        .and_then(|u| u.host_str().map(str::to_owned))
        .unwrap_or_else(|| url.to_owned())
}
