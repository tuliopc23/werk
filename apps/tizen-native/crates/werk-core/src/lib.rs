pub mod badges;
pub mod format;
pub mod home;
pub mod i18n;
pub mod jellyfin;
pub mod links;
pub mod live;
pub mod pairing;
pub mod party;
pub mod remote;
pub mod sports;
pub mod subtitles;

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use thiserror::Error;

/// Ensures rustls uses the `ring` crypto provider (ARMv7 / Linux 4.1.10 safe — never aws-lc-rs).
#[allow(deprecated)]
pub fn install_crypto_provider() {
    let _ = rustls::crypto::ring::default_provider().install_default();
}

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("http error: {0}")]
    Http(#[from] reqwest::Error),
    #[error("url parse error: {0}")]
    Url(#[from] url::ParseError),
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("connection error: {0}")]
    Connection(String),
    #[error("api error ({status}): {message}")]
    Api {
        status: u16,
        message: String,
        retry_after_ms: Option<u64>,
    },
    #[error("not found: {0}")]
    NotFound(String),
    #[error("crypto error: {0}")]
    Crypto(String),
    #[error("subtitle error: {0}")]
    Subtitle(String),
}

/// Where answers are kept between runs, so a screen can show at once.
pub trait ResponseCache: Send + Sync {
    fn get(&self, key: &str) -> Option<Vec<u8>>;
    fn put(&self, key: &str, body: &[u8]);

    /// Reads both the cached payload and any stored HTTP `ETag`.
    fn get_with_etag(&self, key: &str) -> Option<(Vec<u8>, Option<String>)> {
        self.get(key).map(|body| (body, None))
    }

    /// Stores a payload along with an optional HTTP `ETag`.
    fn put_with_etag(&self, key: &str, body: &[u8], _etag: Option<&str>) {
        self.put(key, body);
    }
}

type DnsCacheMap = HashMap<String, (Instant, Vec<SocketAddr>)>;

const DEFAULT_DNS_TTL: Duration = Duration::from_secs(300);
const MAX_DNS_ENTRIES: usize = 256;

/// In-memory DNS cache with stale-on-error fallback to survive Samsung Tizen's ~5s cold-wake DNS stalls.
#[derive(Clone)]
pub struct CachedDnsResolver {
    ttl: Duration,
    entries: Arc<RwLock<DnsCacheMap>>,
}

impl Default for CachedDnsResolver {
    fn default() -> Self {
        Self::new(DEFAULT_DNS_TTL)
    }
}

impl CachedDnsResolver {
    pub fn new(ttl: Duration) -> Self {
        Self {
            ttl,
            entries: Arc::new(RwLock::new(HashMap::new())),
        }
    }
}

/// Process-wide shared DNS resolver so multiple HTTP clients share one cache.
pub fn shared_dns_resolver() -> Arc<CachedDnsResolver> {
    static SHARED: std::sync::OnceLock<Arc<CachedDnsResolver>> = std::sync::OnceLock::new();
    Arc::clone(SHARED.get_or_init(|| Arc::new(CachedDnsResolver::default())))
}

impl Resolve for CachedDnsResolver {
    fn resolve(&self, name: Name) -> Resolving {
        let host = name.as_str().to_owned();
        let ttl = self.ttl;
        let entries = Arc::clone(&self.entries);

        Box::pin(async move {
            let cached = entries.read().ok().and_then(|map| map.get(&host).cloned());

            if let Some((saved_at, addrs)) = &cached
                && saved_at.elapsed() < ttl
            {
                let iter: Addrs = Box::new(addrs.clone().into_iter());
                return Ok(iter);
            }

            let lookup_host = format!("{host}:0");
            match tokio::net::lookup_host(lookup_host).await {
                Ok(iter) => {
                    let addrs: Vec<SocketAddr> = iter.collect();
                    if !addrs.is_empty()
                        && let Ok(mut map) = entries.write()
                    {
                        if map.len() >= MAX_DNS_ENTRIES && !map.contains_key(&host) {
                            map.retain(|_, (saved_at, _)| saved_at.elapsed() < ttl);
                            if map.len() >= MAX_DNS_ENTRIES
                                && let Some(oldest) = map
                                    .iter()
                                    .min_by_key(|(_, (saved_at, _))| *saved_at)
                                    .map(|(k, _)| k.clone())
                            {
                                map.remove(&oldest);
                            }
                        }
                        map.insert(host, (Instant::now(), addrs.clone()));
                    }
                    let out: Addrs = Box::new(addrs.into_iter());
                    Ok(out)
                }
                Err(err) => {
                    if let Some((_, addrs)) = cached {
                        let out: Addrs = Box::new(addrs.into_iter());
                        return Ok(out);
                    }
                    Err(Box::new(err) as Box<dyn std::error::Error + Send + Sync>)
                }
            }
        })
    }
}

/// Builds the Werk HTTP client using rustls + ring + webpki-roots + shared DNS caching.
pub fn build_http_client(user_agent: &str) -> Result<reqwest::Client, CoreError> {
    install_crypto_provider();
    let client = reqwest::Client::builder()
        .user_agent(user_agent)
        .dns_resolver(shared_dns_resolver())
        .timeout(Duration::from_secs(25))
        .connect_timeout(Duration::from_secs(10))
        .build()?;
    Ok(client)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::str::FromStr;
    use std::sync::Mutex;

    struct MemCache(Mutex<HashMap<String, Vec<u8>>>);

    impl ResponseCache for MemCache {
        fn get(&self, key: &str) -> Option<Vec<u8>> {
            self.0.lock().ok()?.get(key).cloned()
        }
        fn put(&self, key: &str, body: &[u8]) {
            if let Ok(mut map) = self.0.lock() {
                map.insert(key.to_owned(), body.to_vec());
            }
        }
    }

    #[test]
    fn builds_ring_http_client() {
        let client = build_http_client("Werk-Test/0.1.0");
        assert!(client.is_ok());
    }

    #[test]
    fn response_cache_default_etag_methods_delegate() {
        let cache = MemCache(Mutex::new(HashMap::new()));
        assert!(cache.get_with_etag("k").is_none());
        cache.put_with_etag("k", b"hello", Some("\"v1\""));
        assert_eq!(cache.get_with_etag("k"), Some((b"hello".to_vec(), None)));
    }

    #[test]
    fn shared_dns_resolver_reuses_instance_and_defaults_ttl() {
        let a = shared_dns_resolver();
        let b = shared_dns_resolver();
        assert!(Arc::ptr_eq(&a, &b));
        assert_eq!(CachedDnsResolver::default().ttl, DEFAULT_DNS_TTL);
    }

    #[test]
    fn cached_dns_resolver_caches_and_evicts_bounded_entries() {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("runtime");
        let resolver = CachedDnsResolver::new(Duration::from_secs(60));
        let name = || Name::from_str("localhost").expect("name");
        rt.block_on(async {
            let first: Vec<_> = resolver
                .resolve(name())
                .await
                .expect("first lookup")
                .collect();
            assert!(!first.is_empty());
            // Second call hits the fresh cache.
            let second: Vec<_> = resolver
                .resolve(name())
                .await
                .expect("cached lookup")
                .collect();
            assert_eq!(first, second);

            // Stale-on-error fallback returns the cached address for a bogus host.
            let bogus = Name::from_str("nonexistent.invalid").expect("bogus name");
            let fake_addr: SocketAddr = "127.0.0.1:0".parse().expect("addr");
            if let Ok(mut map) = resolver.entries.write() {
                map.insert(
                    "nonexistent.invalid".to_owned(),
                    (Instant::now() - Duration::from_secs(120), vec![fake_addr]),
                );
            }
            let fallback: Vec<_> = resolver
                .resolve(bogus)
                .await
                .expect("stale fallback")
                .collect();
            assert_eq!(fallback, vec![fake_addr]);

            // Eviction keeps the map bounded at MAX_DNS_ENTRIES.
            let resolver = CachedDnsResolver::new(Duration::from_secs(60));
            if let Ok(mut map) = resolver.entries.write() {
                for i in 0..MAX_DNS_ENTRIES {
                    map.insert(format!("h{i}.example"), (Instant::now(), vec![fake_addr]));
                }
            }
            let _ = resolver.resolve(name()).await.expect("evicting lookup");
            let len = resolver.entries.read().expect("read").len();
            assert!(len <= MAX_DNS_ENTRIES);
        });
    }
}
