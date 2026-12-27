pub mod images;
mod wash;

use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use r2d2::Pool;
use r2d2_sqlite::SqliteConnectionManager;
use rusqlite::{OptionalExtension, params};
use rusqlite_migration::{M, Migrations};
use serde::{Deserialize, Serialize};
use thiserror::Error;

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
    "#,
)];

/// Kept settings by scope and key, `None` for one known not to be there.
type Settings = HashMap<(String, String), Option<String>>;

/// The app's database. Clones share it.
#[derive(Clone)]
pub struct WerkStorage {
    pool: Pool<SqliteConnectionManager>,
    /// Settings are read while the screen is drawn: from memory once read.
    settings: Arc<Mutex<Settings>>,
    /// About what the cache holds, to know when to prune it.
    stored: Arc<AtomicU64>,
    budget: u64,
}

impl WerkStorage {
    pub fn open(db_path: impl AsRef<Path>) -> Result<Self, StorageError> {
        let manager = SqliteConnectionManager::file(db_path).with_init(|conn| {
            conn.execute_batch(
                "PRAGMA journal_mode = WAL;
                 PRAGMA busy_timeout = 5000;
                 PRAGMA synchronous = NORMAL;
                 PRAGMA temp_store = MEMORY;
                 PRAGMA cache_size = -2000;",
            )?;
            Ok(())
        });
        Self::with(Pool::builder().max_size(4).build(manager)?)
    }

    pub fn open_in_memory() -> Result<Self, StorageError> {
        let manager = SqliteConnectionManager::memory();
        Self::with(Pool::builder().max_size(1).build(manager)?)
    }

    fn with(pool: Pool<SqliteConnectionManager>) -> Result<Self, StorageError> {
        Migrations::new(MIGRATIONS.to_vec()).to_latest(&mut *pool.get()?)?;
        let storage = Self {
            pool,
            settings: Arc::default(),
            stored: Arc::default(),
            budget: TIZEN_L2_BUDGET_BYTES,
        };
        storage.prune_stale(jiff::Timestamp::now().as_second())?;
        let held = storage.cache_usage()?.total_stored_bytes;
        storage.stored.store(held, Ordering::Relaxed);
        Ok(storage)
    }

    /// The same database holding at most `bytes` of cache.
    pub fn with_budget(mut self, bytes: u64) -> Self {
        self.budget = bytes;
        self
    }

    fn settings(&self) -> std::sync::MutexGuard<'_, Settings> {
        // A map is whole whatever happened to the thread that held it.
        self.settings.lock().unwrap_or_else(PoisonError::into_inner)
    }

    // -------------------------------------------------------------------------
    // KV Settings Repository (device, local, synced-cache, everyone-cache)
    // -------------------------------------------------------------------------

    fn caches_setting_in_memory(key: &str) -> bool {
        !key.starts_with("last-version:") && !key.starts_with("werk-subtitle-delay:")
    }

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
        if Self::caches_setting_in_memory(key) {
            self.settings()
                .insert((scope.into(), key.into()), Some(value.into()));
        }
        Ok(())
    }

    pub fn get_setting(&self, scope: &str, key: &str) -> Result<Option<String>, StorageError> {
        let cacheable = Self::caches_setting_in_memory(key);
        let at = (scope.to_owned(), key.to_owned());
        if cacheable && let Some(known) = self.settings().get(&at) {
            return Ok(known.clone());
        }
        let conn = self.pool.get()?;
        let val: Option<String> = conn
            .query_row(
                "SELECT value FROM kv_settings WHERE scope = ?1 AND key = ?2",
                params![scope, key],
                |r| r.get(0),
            )
            .optional()?;
        if cacheable {
            // Don't overwrite a newer concurrent `set_setting` with a stale DB read.
            self.settings().entry(at).or_insert_with(|| val.clone());
        }
        Ok(val)
    }

    pub fn delete_setting(&self, scope: &str, key: &str) -> Result<(), StorageError> {
        let conn = self.pool.get()?;
        conn.execute(
            "DELETE FROM kv_settings WHERE scope = ?1 AND key = ?2",
            params![scope, key],
        )?;
        if Self::caches_setting_in_memory(key) {
            self.settings().insert((scope.into(), key.into()), None);
        }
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
        self.settings().retain(|at, _| at.0 != scope);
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
        if !self.saves(category.as_str()) {
            return Ok(0);
        }
        let payload = if category == CacheCategory::Artwork {
            raw.to_vec()
        } else {
            zstd::bulk::compress(raw, 3)?
        };
        let stored_len = payload.len();
        let conn = self.pool.get()?;
        let old_size: u64 = conn
            .query_row(
                "SELECT stored_size FROM cache_entries WHERE id = ?1",
                params![id],
                |r| r.get::<_, i64>(0),
            )
            .optional()?
            .unwrap_or(0)
            .max(0) as u64;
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
                payload
            ],
        )?;
        drop(conn);
        let added = stored_len as u64;
        let next = self.adjust_stored(old_size, added);
        let budget = self
            .chosen("aiostreams-web-cache-size")
            .map_or(self.budget, |mb| mb * 1_000_000);
        if next > budget {
            let report = self.prune_l2(budget)?;
            self.stored.store(report.remaining_bytes, Ordering::Relaxed);
        }
        Ok(stored_len)
    }

    fn chosen(&self, key: &str) -> Option<u64> {
        self.get_setting("device", key).ok()??.parse().ok()
    }

    /// Whether the settings keep this category.
    fn saves(&self, category: &str) -> bool {
        let off = |key: &str| {
            self.get_setting("device", key)
                .ok()
                .flatten()
                .is_some_and(|v| v == "false")
        };
        if off("aiostreams-web-cache") {
            return false;
        }
        let cat_key = match category {
            "artwork" => Some("aiostreams-web-cache-artwork"),
            "catalogs" => Some("aiostreams-web-cache-catalogs"),
            "items" => Some("aiostreams-web-cache-items"),
            "subtitles" => Some("aiostreams-web-cache-subtitles"),
            "live" => Some("aiostreams-web-cache-live"),
            _ => None,
        };
        match cat_key {
            Some(key) => !off(key),
            None => !off(&format!("aiostreams-web-cache-{category}")),
        }
    }

    pub fn get_l2_entry(
        &self,
        id: &str,
        now_secs: i64,
    ) -> Result<Option<CachedEntry>, StorageError> {
        let conn = self.pool.get()?;
        let row = conn
            .query_row(
                "SELECT raw_size, saved_at, used_at, content_type, etag, payload_zstd, category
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
                        r.get::<_, String>(6)?,
                    ))
                },
            )
            .optional()?;

        let Some((raw_size, saved_at, used_at, content_type, etag, blob, category)) = row else {
            return Ok(None);
        };
        // The settings are read over a connection of their own.
        drop(conn);
        // What isn't to be kept, or has aged past what may be shown.
        let days = self.chosen("aiostreams-web-cache-max-stale").unwrap_or(0);
        if !self.saves(&category) || (days > 0 && now_secs - saved_at > days as i64 * 86_400) {
            return Ok(None);
        }

        // 6-hour touch throttle matching `TOUCH_MS`.
        if now_secs - used_at >= TOUCH_THROTTLE_SECS {
            let _ = self.pool.get()?.execute(
                "UPDATE cache_entries SET used_at = ?1 WHERE id = ?2",
                params![now_secs, id],
            );
        }

        // Legacy Artwork entries may still be zstd-compressed; new ones are raw.
        const ZSTD_MAGIC: [u8; 4] = [0x28, 0xB5, 0x2F, 0xFD];
        let payload =
            if category == CacheCategory::Artwork.as_str() && !blob.starts_with(&ZSTD_MAGIC) {
                blob
            } else {
                zstd::bulk::decompress(&blob, (raw_size.max(0) as usize) + 64)?
            };
        Ok(Some(CachedEntry {
            saved_at,
            content_type,
            etag,
            payload,
        }))
    }

    pub fn remove_category(&self, category: CacheCategory) -> Result<usize, StorageError> {
        let mut conn = self.pool.get()?;
        let tx = conn.transaction()?;
        let removed_bytes: u64 = tx
            .query_row(
                "SELECT COALESCE(SUM(stored_size), 0) FROM cache_entries WHERE category = ?1",
                params![category.as_str()],
                |r| r.get::<_, i64>(0),
            )?
            .max(0) as u64;
        let n = tx.execute(
            "DELETE FROM cache_entries WHERE category = ?1",
            params![category.as_str()],
        )?;
        tx.commit()?;
        self.sub_stored(removed_bytes);
        Ok(n)
    }

    pub fn remove_scope(&self, scope: &str) -> Result<usize, StorageError> {
        let mut conn = self.pool.get()?;
        let tx = conn.transaction()?;
        let removed_bytes: u64 = tx
            .query_row(
                "SELECT COALESCE(SUM(stored_size), 0) FROM cache_entries WHERE scope = ?1",
                params![scope],
                |r| r.get::<_, i64>(0),
            )?
            .max(0) as u64;
        let n = tx.execute("DELETE FROM cache_entries WHERE scope = ?1", params![scope])?;
        tx.commit()?;
        self.sub_stored(removed_bytes);
        Ok(n)
    }

    fn adjust_stored(&self, removed: u64, added: u64) -> u64 {
        let mut cur = self.stored.load(Ordering::Relaxed);
        loop {
            let next = cur.saturating_sub(removed).saturating_add(added);
            match self
                .stored
                .compare_exchange_weak(cur, next, Ordering::Relaxed, Ordering::Relaxed)
            {
                Ok(_) => return next,
                Err(actual) => cur = actual,
            }
        }
    }

    fn sub_stored(&self, amount: u64) {
        self.adjust_stored(amount, 0);
    }

    pub fn remove_all_cache(&self) -> Result<(), StorageError> {
        let conn = self.pool.get()?;
        conn.execute("DELETE FROM cache_entries", [])?;
        self.stored.store(0, Ordering::Relaxed);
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
            let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?;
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
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_cache_settings_decide_what_is_kept_and_shown() {
        let store = super::WerkStorage::open_in_memory().expect("store");
        let put = || {
            store
                .put_l2_zstd_with_etag("k", super::CacheCategory::Home, "u", "t", None, b"x", 0)
                .expect("put")
        };
        let set = |key, value| store.set_setting("device", key, value, 0).expect("set");
        assert!(put() > 0);
        let week = 7 * 86_400;
        set("aiostreams-web-cache-max-stale", "1");
        assert!(store.get_l2_entry("k", week).expect("get").is_none());
        set("aiostreams-web-cache-max-stale", "0");
        assert!(store.get_l2_entry("k", week).expect("get").is_some());
        set("aiostreams-web-cache-home", "false");
        assert!(store.get_l2_entry("k", 0).expect("get").is_none());
        assert_eq!(put(), 0);
    }

    use super::*;

    /// Bytes that don't compress, so what is stored is predictable.
    fn noise(seed: u32, len: usize) -> Vec<u8> {
        let mut x = seed.wrapping_mul(2_654_435_761) ^ 0x9e37_79b9;
        (0..len)
            .map(|_| {
                x ^= x << 13;
                x ^= x >> 17;
                x ^= x << 5;
                (x & 0xff) as u8
            })
            .collect()
    }

    #[test]
    fn settings_read_back_what_was_written_and_removed() {
        let s = WerkStorage::open_in_memory().expect("db");
        assert_eq!(s.get_setting("device", "theme").expect("get"), None);
        s.set_setting("device", "theme", "dark", 1).expect("set");
        let dark = Some("dark".to_owned());
        assert_eq!(s.get_setting("device", "theme").expect("get"), dark);
        assert_eq!(s.list_settings_by_scope("device").expect("list").len(), 1);
        s.delete_setting("device", "theme").expect("delete");
        assert_eq!(s.get_setting("device", "theme").expect("get"), None);
        s.set_setting("prefs:u", "a", "1", 1).expect("set");
        s.delete_scope_settings("prefs:u").expect("delete");
        assert_eq!(s.get_setting("prefs:u", "a").expect("get"), None);
    }

    #[test]
    fn settings_outlive_the_app_and_a_cleared_cache() {
        let dir = std::env::temp_dir().join(format!("werk-settings-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("dir");
        let path = dir.join("werk.db");
        {
            let s = WerkStorage::open(&path).expect("first launch");
            s.set_setting("device", "theme", "dark", 1).expect("set");
            s.set_setting("prefs:u", "language", "pt", 1).expect("set");
            s.remove_all_cache().expect("clear");
            s.remove_scope("u").expect("sign out");
        }
        let again = WerkStorage::open(&path).expect("next launch");
        let read = |scope, key| again.get_setting(scope, key).expect("get");
        assert_eq!(read("device", "theme"), Some("dark".to_owned()));
        assert_eq!(read("prefs:u", "language"), Some("pt".to_owned()));
        drop(again);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_cache_stays_within_its_budget_as_it_is_written() {
        let s = WerkStorage::open_in_memory()
            .expect("db")
            .with_budget(64 * 1024);
        for i in 0..1000 {
            let id = format!("k{i}");
            let blob = noise(i, 2048);
            s.put_l2_zstd_with_etag(
                &id,
                CacheCategory::Home,
                "u",
                "x",
                None,
                &blob,
                i64::from(i),
            )
            .expect("put");
            assert!(s.cache_usage().expect("usage").total_stored_bytes <= 64 * 1024);
        }
        assert!(s.get_l2_entry("k999", 0).expect("get").is_some());
        assert!(s.remove_scope("u").expect("remove") > 0);
        assert_eq!(s.cache_usage().expect("usage").total_stored_bytes, 0);
    }

    #[test]
    fn l2_lru_prunes_to_ninety_percent_and_respects_touch_throttle() {
        let s = WerkStorage::open_in_memory().expect("db");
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
