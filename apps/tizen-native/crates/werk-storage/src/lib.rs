pub mod images;

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use moka::sync::Cache;
use r2d2::Pool;
use r2d2_sqlite::SqliteConnectionManager;
use rusqlite::{OptionalExtension, params};
use rusqlite_migration::{M, Migrations};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use thiserror::Error;

/// Default L1 RAM texture budget on Samsung Q60T (48 MiB).
pub const TIZEN_L1_BUDGET_BYTES: u64 = 48 * 1024 * 1024;
/// Default L2 SQLite cache budget on TV (50 MiB, matching `packages/web/src/lib/cache`).
pub const TIZEN_L2_BUDGET_BYTES: u64 = 50 * 1024 * 1024;
/// Reads only update `used_at` once every 6 hours (matching `TOUCH_MS`).
pub const TOUCH_THROTTLE_SECS: i64 = 6 * 60 * 60;
/// Stale L2 entries older than 7 days are pruned.
pub const STALE_CAP_SECS: i64 = 7 * 24 * 60 * 60;
/// Prune target ratio (90% of budget, matching `PRUNE_TO = 0.9`).
pub const PRUNE_TARGET_RATIO: f64 = 0.9;

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("sqlite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("pool error: {0}")]
    Pool(#[from] r2d2::Error),
    #[error("migration error: {0}")]
    Migration(#[from] rusqlite_migration::Error),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("image error: {0}")]
    Image(String),
}

/// The 6 canonical Werk cache categories (`packages/web/src/lib/cache/store.ts`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CacheCategory {
    Home,
    Titles,
    History,
    Search,
    Artwork,
    Account,
}

impl CacheCategory {
    pub const ALL: [Self; 6] = [
        Self::Home,
        Self::Titles,
        Self::History,
        Self::Search,
        Self::Artwork,
        Self::Account,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Home => "home",
            Self::Titles => "titles",
            Self::History => "history",
            Self::Search => "search",
            Self::Artwork => "artwork",
            Self::Account => "account",
        }
    }

    pub fn from_str_name(s: &str) -> Option<Self> {
        match s {
            "home" => Some(Self::Home),
            "titles" => Some(Self::Titles),
            "history" => Some(Self::History),
            "search" => Some(Self::Search),
            "artwork" => Some(Self::Artwork),
            "account" => Some(Self::Account),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerRecord {
    pub base: String,
    pub server_id: String,
    pub name: String,
    pub token: Option<String>,
    pub user_id: Option<String>,
    pub last_user_id: Option<String>,
    pub left_user_id: Option<String>,
    pub updated_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FtsDocument {
    pub entity_id: String,
    pub entity_type: String,
    pub scope: String,
    pub title: String,
    pub subtitle: String,
    pub tags: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FtsHit {
    pub entity_id: String,
    pub entity_type: String,
    pub title: String,
    pub subtitle: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CachedEntry {
    pub saved_at: i64,
    pub content_type: String,
    pub etag: Option<String>,
    pub payload: Vec<u8>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CacheUsage {
    pub by_category: BTreeMap<CacheCategory, u64>,
    pub total_stored_bytes: u64,
    pub total_raw_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PruneReport {
    pub remaining_bytes: u64,
    pub removed_ids: Vec<String>,
}

const MIGRATIONS: &[M<'static>] = &[M::up(
    r#"
    CREATE TABLE IF NOT EXISTS servers (
      base TEXT PRIMARY KEY,
      server_id TEXT NOT NULL DEFAULT '',
      name TEXT NOT NULL DEFAULT '',
      token TEXT,
      user_id TEXT,
      last_user_id TEXT,
      left_user_id TEXT,
      updated_at INTEGER NOT NULL
    );

    CREATE TABLE IF NOT EXISTS kv_settings (
      scope TEXT NOT NULL,
      key TEXT NOT NULL,
      value TEXT NOT NULL,
      updated_at INTEGER NOT NULL,
      PRIMARY KEY (scope, key)
    );

    CREATE TABLE IF NOT EXISTS cache_entries (
      id TEXT PRIMARY KEY,
      category TEXT NOT NULL CHECK (category IN ('home','titles','history','search','artwork','account')),
      scope TEXT NOT NULL,
      etag TEXT,
      content_type TEXT NOT NULL,
      raw_size INTEGER NOT NULL,
      stored_size INTEGER NOT NULL,
      saved_at INTEGER NOT NULL,
      used_at INTEGER NOT NULL,
      payload_zstd BLOB NOT NULL
    );
    CREATE INDEX IF NOT EXISTS idx_cache_cat_used ON cache_entries(category, used_at);
    CREATE INDEX IF NOT EXISTS idx_cache_scope ON cache_entries(scope);

    CREATE VIRTUAL TABLE IF NOT EXISTS search_fts USING fts5(
      entity_id UNINDEXED,
      entity_type UNINDEXED,
      scope UNINDEXED,
      title,
      subtitle,
      tags,
      tokenize = 'unicode61 remove_diacritics 2'
    );

    CREATE TABLE IF NOT EXISTS search_history (
      scope TEXT NOT NULL,
      term TEXT NOT NULL,
      used_at INTEGER NOT NULL,
      PRIMARY KEY (scope, term)
    );
    "#,
)];

#[derive(Clone)]
pub struct WerkStorage {
    pool: Pool<SqliteConnectionManager>,
    l1_bytes: Cache<String, Arc<Vec<u8>>>,
}

impl WerkStorage {
    pub fn open(db_path: impl AsRef<Path>, l1_budget_bytes: u64) -> Result<Self, StorageError> {
        let manager = SqliteConnectionManager::file(db_path).with_init(|conn| {
            conn.execute_batch(
                "PRAGMA journal_mode = WAL;
                 PRAGMA synchronous = NORMAL;
                 PRAGMA temp_store = MEMORY;
                 PRAGMA cache_size = -8000;",
            )?;
            Ok(())
        });
        let pool = Pool::builder().max_size(4).build(manager)?;
        {
            let mut conn = pool.get()?;
            Migrations::new(MIGRATIONS.to_vec()).to_latest(&mut conn)?;
        }

        Ok(Self {
            pool,
            l1_bytes: Self::build_l1(l1_budget_bytes),
        })
    }

    pub fn open_in_memory(l1_budget_bytes: u64) -> Result<Self, StorageError> {
        let manager = SqliteConnectionManager::memory();
        let pool = Pool::builder().max_size(1).build(manager)?;
        {
            let mut conn = pool.get()?;
            Migrations::new(MIGRATIONS.to_vec()).to_latest(&mut conn)?;
        }
        Ok(Self {
            pool,
            l1_bytes: Self::build_l1(l1_budget_bytes),
        })
    }

    fn build_l1(l1_budget_bytes: u64) -> Cache<String, Arc<Vec<u8>>> {
        Cache::builder()
            .weigher(|_k: &String, v: &Arc<Vec<u8>>| -> u32 {
                v.len().try_into().unwrap_or(u32::MAX)
            })
            .max_capacity(l1_budget_bytes)
            .build()
    }

    // -------------------------------------------------------------------------
    // L1 RAM Cache (moka byte-weighted)
    // -------------------------------------------------------------------------

    pub fn put_l1(&self, key: impl Into<String>, bytes: Vec<u8>) {
        self.l1_bytes.insert(key.into(), Arc::new(bytes));
    }

    pub fn get_l1(&self, key: &str) -> Option<Arc<Vec<u8>>> {
        self.l1_bytes.get(key)
    }

    pub fn evict_l1(&self) {
        self.l1_bytes.invalidate_all();
        self.l1_bytes.run_pending_tasks();
    }

    // -------------------------------------------------------------------------
    // Servers Repository
    // -------------------------------------------------------------------------

    pub fn upsert_server(&self, server: &ServerRecord) -> Result<(), StorageError> {
        let conn = self.pool.get()?;
        conn.execute(
            "INSERT OR REPLACE INTO servers
             (base, server_id, name, token, user_id, last_user_id, left_user_id, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                server.base,
                server.server_id,
                server.name,
                server.token,
                server.user_id,
                server.last_user_id,
                server.left_user_id,
                server.updated_at,
            ],
        )?;
        Ok(())
    }

    pub fn get_server(&self, base: &str) -> Result<Option<ServerRecord>, StorageError> {
        let conn = self.pool.get()?;
        let row = conn
            .query_row(
                "SELECT base, server_id, name, token, user_id, last_user_id, left_user_id, updated_at
                 FROM servers WHERE base = ?1",
                params![base],
                |r| {
                    Ok(ServerRecord {
                        base: r.get(0)?,
                        server_id: r.get(1)?,
                        name: r.get(2)?,
                        token: r.get(3)?,
                        user_id: r.get(4)?,
                        last_user_id: r.get(5)?,
                        left_user_id: r.get(6)?,
                        updated_at: r.get(7)?,
                    })
                },
            )
            .optional()?;
        Ok(row)
    }

    pub fn list_servers(&self) -> Result<Vec<ServerRecord>, StorageError> {
        let conn = self.pool.get()?;
        let mut stmt = conn.prepare(
            "SELECT base, server_id, name, token, user_id, last_user_id, left_user_id, updated_at
             FROM servers ORDER BY updated_at DESC",
        )?;
        let rows = stmt
            .query_map([], |r| {
                Ok(ServerRecord {
                    base: r.get(0)?,
                    server_id: r.get(1)?,
                    name: r.get(2)?,
                    token: r.get(3)?,
                    user_id: r.get(4)?,
                    last_user_id: r.get(5)?,
                    left_user_id: r.get(6)?,
                    updated_at: r.get(7)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn remove_server(&self, base: &str) -> Result<bool, StorageError> {
        let conn = self.pool.get()?;
        let changed = conn.execute("DELETE FROM servers WHERE base = ?1", params![base])?;
        Ok(changed > 0)
    }

    // -------------------------------------------------------------------------
    // KV Settings Repository (device, local, synced-cache, everyone-cache)
    // -------------------------------------------------------------------------

    pub fn set_setting(
        &self,
        scope: &str,
        key: &str,
        value: &str,
        now_secs: i64,
    ) -> Result<(), StorageError> {
        let conn = self.pool.get()?;
        conn.execute(
            "INSERT OR REPLACE INTO kv_settings (scope, key, value, updated_at)
             VALUES (?1, ?2, ?3, ?4)",
            params![scope, key, value, now_secs],
        )?;
        Ok(())
    }

    pub fn get_setting(&self, scope: &str, key: &str) -> Result<Option<String>, StorageError> {
        let conn = self.pool.get()?;
        let val = conn
            .query_row(
                "SELECT value FROM kv_settings WHERE scope = ?1 AND key = ?2",
                params![scope, key],
                |r| r.get(0),
            )
            .optional()?;
        Ok(val)
    }

    pub fn delete_setting(&self, scope: &str, key: &str) -> Result<(), StorageError> {
        let conn = self.pool.get()?;
        conn.execute(
            "DELETE FROM kv_settings WHERE scope = ?1 AND key = ?2",
            params![scope, key],
        )?;
        Ok(())
    }

    pub fn list_settings_by_scope(
        &self,
        scope: &str,
    ) -> Result<BTreeMap<String, String>, StorageError> {
        let conn = self.pool.get()?;
        let mut stmt = conn.prepare("SELECT key, value FROM kv_settings WHERE scope = ?1")?;
        let mut map = BTreeMap::new();
        let rows = stmt.query_map(params![scope], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })?;
        for row in rows {
            let (k, v) = row?;
            map.insert(k, v);
        }
        Ok(map)
    }

    pub fn delete_scope_settings(&self, scope: &str) -> Result<(), StorageError> {
        let conn = self.pool.get()?;
        conn.execute("DELETE FROM kv_settings WHERE scope = ?1", params![scope])?;
        Ok(())
    }

    // -------------------------------------------------------------------------
    // L2 Compressed SQLite Cache (6 categories, 50 MiB LRU, 6h touch throttle)
    // -------------------------------------------------------------------------

    #[allow(clippy::too_many_arguments)]
    pub fn put_l2_zstd_with_etag(
        &self,
        id: &str,
        category: CacheCategory,
        scope: &str,
        content_type: &str,
        etag: Option<&str>,
        raw: &[u8],
        now_secs: i64,
    ) -> Result<usize, StorageError> {
        let compressed = zstd::bulk::compress(raw, 3)?;
        let stored_len = compressed.len();
        let conn = self.pool.get()?;
        conn.execute(
            "INSERT OR REPLACE INTO cache_entries
             (id, category, scope, etag, content_type, raw_size, stored_size, saved_at, used_at, payload_zstd)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8, ?9)",
            params![
                id,
                category.as_str(),
                scope,
                etag,
                content_type,
                raw.len() as i64,
                stored_len as i64,
                now_secs,
                compressed
            ],
        )?;
        Ok(stored_len)
    }

    pub fn put_l2_zstd(
        &self,
        id: &str,
        category: &str,
        scope: &str,
        content_type: &str,
        raw: &[u8],
        now_secs: i64,
    ) -> Result<usize, StorageError> {
        let cat = CacheCategory::from_str_name(category).unwrap_or(CacheCategory::Home);
        self.put_l2_zstd_with_etag(id, cat, scope, content_type, None, raw, now_secs)
    }

    pub fn get_l2_entry(
        &self,
        id: &str,
        now_secs: i64,
    ) -> Result<Option<CachedEntry>, StorageError> {
        let conn = self.pool.get()?;
        let row = conn
            .query_row(
                "SELECT raw_size, saved_at, used_at, content_type, etag, payload_zstd
                 FROM cache_entries WHERE id = ?1",
                params![id],
                |r| {
                    Ok((
                        r.get::<_, i64>(0)?,
                        r.get::<_, i64>(1)?,
                        r.get::<_, i64>(2)?,
                        r.get::<_, String>(3)?,
                        r.get::<_, Option<String>>(4)?,
                        r.get::<_, Vec<u8>>(5)?,
                    ))
                },
            )
            .optional()?;

        let Some((raw_size, saved_at, used_at, content_type, etag, blob)) = row else {
            return Ok(None);
        };

        // 6-hour touch throttle matching `TOUCH_MS`.
        if now_secs - used_at >= TOUCH_THROTTLE_SECS {
            let _ = conn.execute(
                "UPDATE cache_entries SET used_at = ?1 WHERE id = ?2",
                params![now_secs, id],
            );
        }

        let payload = zstd::bulk::decompress(&blob, (raw_size.max(0) as usize) + 64)?;
        Ok(Some(CachedEntry {
            saved_at,
            content_type,
            etag,
            payload,
        }))
    }

    pub fn get_l2_zstd(&self, id: &str) -> Result<Option<Vec<u8>>, StorageError> {
        Ok(self.get_l2_entry(id, 0)?.map(|e| e.payload))
    }

    pub fn put_json<T: Serialize>(
        &self,
        id: &str,
        category: CacheCategory,
        scope: &str,
        value: &T,
        now_secs: i64,
    ) -> Result<usize, StorageError> {
        let bytes = serde_json::to_vec(value)?;
        self.put_l2_zstd_with_etag(
            id,
            category,
            scope,
            "application/json",
            None,
            &bytes,
            now_secs,
        )
    }

    pub fn get_json<T: DeserializeOwned>(
        &self,
        id: &str,
        now_secs: i64,
    ) -> Result<Option<(i64, T)>, StorageError> {
        let Some(entry) = self.get_l2_entry(id, now_secs)? else {
            return Ok(None);
        };
        let parsed: T = serde_json::from_slice(&entry.payload)?;
        Ok(Some((entry.saved_at, parsed)))
    }

    pub fn remove_category(&self, category: CacheCategory) -> Result<usize, StorageError> {
        let conn = self.pool.get()?;
        let n = conn.execute(
            "DELETE FROM cache_entries WHERE category = ?1",
            params![category.as_str()],
        )?;
        Ok(n)
    }

    pub fn remove_scope(&self, scope: &str) -> Result<usize, StorageError> {
        let conn = self.pool.get()?;
        let n = conn.execute("DELETE FROM cache_entries WHERE scope = ?1", params![scope])?;
        Ok(n)
    }

    pub fn remove_all_cache(&self) -> Result<(), StorageError> {
        let conn = self.pool.get()?;
        conn.execute("DELETE FROM cache_entries", [])?;
        self.evict_l1();
        Ok(())
    }

    pub fn cache_usage(&self) -> Result<CacheUsage, StorageError> {
        let conn = self.pool.get()?;
        let mut usage = CacheUsage::default();
        for cat in CacheCategory::ALL {
            usage.by_category.insert(cat, 0);
        }
        let mut stmt = conn.prepare(
            "SELECT category, SUM(stored_size), SUM(raw_size) FROM cache_entries GROUP BY category",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, i64>(2)?,
            ))
        })?;
        for row in rows {
            let (cat_str, stored, raw) = row?;
            let stored_u64 = stored.max(0) as u64;
            let raw_u64 = raw.max(0) as u64;
            if let Some(cat) = CacheCategory::from_str_name(&cat_str) {
                usage.by_category.insert(cat, stored_u64);
            }
            usage.total_stored_bytes += stored_u64;
            usage.total_raw_bytes += raw_u64;
        }
        Ok(usage)
    }

    /// Prunes entries older than `STALE_CAP_SECS` (7 days).
    pub fn prune_stale(&self, now_secs: i64) -> Result<usize, StorageError> {
        let cutoff = now_secs - STALE_CAP_SECS;
        let conn = self.pool.get()?;
        let removed = conn.execute(
            "DELETE FROM cache_entries WHERE saved_at < ?1",
            params![cutoff],
        )?;
        Ok(removed)
    }

    /// LRU-prunes `cache_entries` down to 90% of `max_bytes` when total stored bytes exceed `max_bytes`.
    pub fn prune_l2(&self, max_bytes: u64) -> Result<PruneReport, StorageError> {
        let mut conn = self.pool.get()?;
        let mut entries: Vec<(String, u64)> = Vec::new();
        let mut total: u64 = 0;
        {
            let mut stmt = conn.prepare(
                "SELECT id, stored_size FROM cache_entries ORDER BY used_at ASC, saved_at ASC",
            )?;
            let rows =
                stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?;
            for row in rows {
                let (id, size) = row?;
                let sz = size.max(0) as u64;
                total += sz;
                entries.push((id, sz));
            }
        }

        if total <= max_bytes {
            return Ok(PruneReport {
                remaining_bytes: total,
                removed_ids: Vec::new(),
            });
        }

        let target = (max_bytes as f64 * PRUNE_TARGET_RATIO).floor() as u64;
        let mut remaining = total;
        let mut removed_ids = Vec::new();
        for (id, sz) in entries {
            if remaining <= target {
                break;
            }
            remaining = remaining.saturating_sub(sz);
            removed_ids.push(id);
        }

        let tx = conn.transaction()?;
        for id in &removed_ids {
            tx.execute("DELETE FROM cache_entries WHERE id = ?1", params![id])?;
        }
        tx.commit()?;

        Ok(PruneReport {
            remaining_bytes: remaining,
            removed_ids,
        })
    }

    // -------------------------------------------------------------------------
    // Search FTS5 + Search History
    // -------------------------------------------------------------------------

    pub fn index_fts_batch(&self, docs: &[FtsDocument]) -> Result<(), StorageError> {
        let mut conn = self.pool.get()?;
        let tx = conn.transaction()?;
        for doc in docs {
            tx.execute(
                "DELETE FROM search_fts WHERE entity_id = ?1 AND scope = ?2",
                params![doc.entity_id, doc.scope],
            )?;
            tx.execute(
                "INSERT INTO search_fts (entity_id, entity_type, scope, title, subtitle, tags)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    doc.entity_id,
                    doc.entity_type,
                    doc.scope,
                    doc.title,
                    doc.subtitle,
                    doc.tags
                ],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn clear_fts_scope(&self, scope: &str) -> Result<(), StorageError> {
        let conn = self.pool.get()?;
        conn.execute("DELETE FROM search_fts WHERE scope = ?1", params![scope])?;
        Ok(())
    }

    /// Prefix-matches FTS5 tokens within `scope`, ranked by BM25.
    pub fn query_fts(
        &self,
        scope: &str,
        raw_query: &str,
        limit: usize,
    ) -> Result<Vec<FtsHit>, StorageError> {
        let tokens: Vec<String> = raw_query
            .split(|c: char| !c.is_alphanumeric())
            .filter(|t| !t.is_empty())
            .map(|t| format!("\"{}\"*", t.replace('"', "")))
            .collect();
        if tokens.is_empty() {
            return Ok(Vec::new());
        }
        let match_expr = tokens.join(" AND ");
        let conn = self.pool.get()?;
        let mut stmt = conn.prepare(
            "SELECT entity_id, entity_type, title, subtitle
             FROM search_fts
             WHERE scope = ?1 AND search_fts MATCH ?2
             ORDER BY bm25(search_fts, 10.0, 4.0, 2.0)
             LIMIT ?3",
        )?;
        let hits = stmt
            .query_map(params![scope, match_expr, limit as i64], |r| {
                Ok(FtsHit {
                    entity_id: r.get(0)?,
                    entity_type: r.get(1)?,
                    title: r.get(2)?,
                    subtitle: r.get(3)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(hits)
    }

    pub fn record_search(
        &self,
        scope: &str,
        term: &str,
        now_secs: i64,
    ) -> Result<(), StorageError> {
        let trimmed = term.trim();
        if trimmed.is_empty() {
            return Ok(());
        }
        let conn = self.pool.get()?;
        conn.execute(
            "INSERT OR REPLACE INTO search_history (scope, term, used_at) VALUES (?1, ?2, ?3)",
            params![scope, trimmed, now_secs],
        )?;
        Ok(())
    }

    pub fn recent_searches(&self, scope: &str, limit: usize) -> Result<Vec<String>, StorageError> {
        let conn = self.pool.get()?;
        let mut stmt = conn.prepare(
            "SELECT term FROM search_history WHERE scope = ?1 ORDER BY used_at DESC LIMIT ?2",
        )?;
        let rows = stmt
            .query_map(params![scope, limit as i64], |r| r.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn clear_search_history(&self, scope: &str) -> Result<(), StorageError> {
        let conn = self.pool.get()?;
        conn.execute("DELETE FROM search_history WHERE scope = ?1", params![scope])?;
        Ok(())
    }

    /// Gate 1 end-to-end verification of bundled SQLite + WAL + FTS5 + zstd L2.
    pub fn smoke_test(&self) -> Result<String, StorageError> {
        let payload = b"werk-tizen-5.5-sqlite-fts5-zstd-ok";
        let stored = self.put_l2_zstd("smoke:1", "home", "smoke|", "text/plain", payload, 1)?;
        let restored = self.get_l2_zstd("smoke:1")?.unwrap_or_default();
        assert_eq!(restored, payload);

        self.index_fts_batch(&[FtsDocument {
            entity_id: "smoke:item".into(),
            entity_type: "item".into(),
            scope: "smoke|".into(),
            title: "Braun Atelier T3".into(),
            subtitle: "Dieter Rams".into(),
            tags: "industrial design".into(),
        }])?;
        let hits = self.query_fts("smoke|", "Atel", 5)?;
        let matched = hits
            .first()
            .map(|h| h.title.as_str())
            .unwrap_or("none");
        Ok(format!("SQLite+FTS5+zstd OK ({stored}B, match={matched})"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sqlite_fts5_and_zstd_roundtrip() {
        let storage = WerkStorage::open_in_memory(TIZEN_L1_BUDGET_BYTES).expect("open memory db");
        let summary = storage.smoke_test().expect("smoke test");
        assert!(summary.contains("Braun Atelier T3"));
    }

    #[test]
    fn servers_kv_and_search_history_roundtrip() {
        let s = WerkStorage::open_in_memory(TIZEN_L1_BUDGET_BYTES).expect("db");
        let rec = ServerRecord {
            base: "https://media.example.com/jellyfin".into(),
            server_id: "srv-1".into(),
            name: "Home Werk".into(),
            token: Some("tok-123".into()),
            user_id: Some("u-1".into()),
            last_user_id: Some("u-1".into()),
            left_user_id: None,
            updated_at: 1_700_000_000,
        };
        s.upsert_server(&rec).expect("upsert");
        assert_eq!(s.get_server(&rec.base).expect("get"), Some(rec.clone()));
        assert_eq!(s.list_servers().expect("list").len(), 1);

        s.set_setting("device", "theme", "dark", 100).expect("set");
        assert_eq!(
            s.get_setting("device", "theme").expect("get"),
            Some("dark".into())
        );

        s.record_search("srv|u1", "Severance", 10).expect("rec 1");
        s.record_search("srv|u1", "Andor", 20).expect("rec 2");
        assert_eq!(
            s.recent_searches("srv|u1", 5).expect("recent"),
            vec!["Andor".to_string(), "Severance".to_string()]
        );
    }

    #[test]
    fn l2_lru_prunes_to_ninety_percent_and_respects_touch_throttle() {
        let s = WerkStorage::open_in_memory(TIZEN_L1_BUDGET_BYTES).expect("db");
        // Incompressible pseudo-random payloads so stored_size is predictable.
        let make_blob = |seed: u8| -> Vec<u8> {
            let mut x: u32 = u32::from(seed).wrapping_mul(2654435761) ^ 0x9e3779b9;
            (0..2048)
                .map(|_| {
                    x ^= x << 13;
                    x ^= x >> 17;
                    x ^= x << 5;
                    (x & 0xff) as u8
                })
                .collect()
        };

        let sz1 = s
            .put_l2_zstd_with_etag(
                "k1",
                CacheCategory::Home,
                "s|u",
                "application/octet-stream",
                None,
                &make_blob(1),
                1_000,
            )
            .expect("put k1");
        let sz2 = s
            .put_l2_zstd_with_etag(
                "k2",
                CacheCategory::Home,
                "s|u",
                "application/octet-stream",
                None,
                &make_blob(2),
                2_000,
            )
            .expect("put k2");
        let sz3 = s
            .put_l2_zstd_with_etag(
                "k3",
                CacheCategory::Titles,
                "s|u",
                "application/octet-stream",
                None,
                &make_blob(3),
                3_000,
            )
            .expect("put k3");

        // Touch k1 after >= 6h so k2 becomes the oldest used entry.
        let _ = s
            .get_l2_entry("k1", 1_000 + TOUCH_THROTTLE_SECS + 10)
            .expect("touch k1");

        let total = (sz1 + sz2 + sz3) as u64;
        let max_bytes = total - 100;
        let report = s.prune_l2(max_bytes).expect("prune");
        assert!(report.removed_ids.contains(&"k2".to_string()));
        assert!(!report.removed_ids.contains(&"k1".to_string()));
        assert!(report.remaining_bytes <= (max_bytes as f64 * PRUNE_TARGET_RATIO).floor() as u64);
    }
}
