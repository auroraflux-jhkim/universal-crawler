use crate::types::CrawlError;
use rusqlite::{Connection, params};
use std::path::Path;
use std::sync::{Arc, Mutex};

/// SQLite-backed URL cache wrapped in `Arc<Mutex<Connection>>` for `Send + Sync`
/// (`rusqlite::Connection` is `!Sync`).
pub struct Cache {
    conn: Arc<Mutex<Connection>>,
    ttl_secs: u64,
}

pub struct CacheStats {
    pub total: u64,
    pub size_bytes: u64,
}

pub struct CacheEntry {
    pub content: String,
    pub content_type: String,
}

impl Cache {
    pub fn open<P: AsRef<Path>>(path: P, ttl_secs: u64) -> Result<Self, CrawlError> {
        let conn = Connection::open(path)?;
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
            ttl_secs,
        })
    }

    pub fn open_in_memory(ttl_secs: u64) -> Result<Self, CrawlError> {
        Self::open(":memory:", ttl_secs)
    }

    pub fn get(&self, url: &str, no_cache: bool) -> Result<Option<CacheEntry>, CrawlError> {
        if no_cache {
            return Ok(None);
        }
        let now = now_secs();
        let conn = self.conn.lock().unwrap();
        let result: Result<(String, String, i64, i64), _> = conn.query_row(
            "SELECT content, content_type, fetched_at, ttl_secs FROM url_cache WHERE url = ?1",
            params![url],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        );
        match result {
            Ok((content, content_type, fetched_at, ttl)) => {
                if now.saturating_sub(fetched_at as u64) >= ttl as u64 {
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

    pub fn put(&self, url: &str, content: &str, content_type: &str) -> Result<(), CrawlError> {
        let domain = extract_domain(url);
        let now = now_secs() as i64;
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT OR REPLACE INTO url_cache (url, domain, content, content_type, fetched_at, ttl_secs)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![url, domain, content, content_type, now, self.ttl_secs as i64],
        )?;
        Ok(())
    }

    pub fn clear_by_domain(&self, domain: &str) -> Result<usize, CrawlError> {
        let conn = self.conn.lock().unwrap();
        let count = conn.execute("DELETE FROM url_cache WHERE domain = ?1", params![domain])?;
        Ok(count)
    }

    pub fn clear_expired(&self) -> Result<usize, CrawlError> {
        let now = now_secs() as i64;
        let conn = self.conn.lock().unwrap();
        let count = conn.execute(
            "DELETE FROM url_cache WHERE fetched_at + ttl_secs <= ?1",
            params![now],
        )?;
        Ok(count)
    }

    pub fn stats(&self) -> Result<CacheStats, CrawlError> {
        let conn = self.conn.lock().unwrap();
        let total: u64 = conn.query_row("SELECT COUNT(*) FROM url_cache", [], |row| {
            row.get::<_, i64>(0)
        })? as u64;
        let size_bytes: u64 = conn.query_row(
            "SELECT COALESCE(SUM(LENGTH(content)), 0) FROM url_cache",
            [],
            |row| row.get::<_, i64>(0),
        )? as u64;
        Ok(CacheStats { total, size_bytes })
    }
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn extract_domain(url: &str) -> String {
    url::Url::parse(url)
        .ok()
        .and_then(|u| u.host_str().map(|h| h.to_string()))
        .unwrap_or_else(|| url.to_string())
}
