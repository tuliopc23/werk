pub mod jellyfin;
pub mod live_tv;
pub mod pairing;
pub mod party;
pub mod playback;
pub mod settings;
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

type DnsCacheMap = HashMap<String, (Instant, Vec<SocketAddr>)>;

/// In-memory DNS cache with stale-on-error fallback to survive Samsung Tizen's ~5s cold-wake DNS stalls.
#[derive(Clone, Default)]
pub struct CachedDnsResolver {
    ttl: Duration,
    entries: Arc<RwLock<DnsCacheMap>>,
}

impl CachedDnsResolver {
    pub fn new(ttl: Duration) -> Self {
        Self {
            ttl,
            entries: Arc::new(RwLock::new(HashMap::new())),
        }
    }
}

impl Resolve for CachedDnsResolver {
    fn resolve(&self, name: Name) -> Resolving {
        let host = name.as_str().to_owned();
        let ttl = self.ttl;
        let entries = Arc::clone(&self.entries);

        Box::pin(async move {
            let cached = entries
                .read()
                .ok()
                .and_then(|map| map.get(&host).cloned());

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

/// Builds the Werk HTTP client using rustls + ring + webpki-roots + DNS caching.
pub fn build_http_client(user_agent: &str) -> Result<reqwest::Client, CoreError> {
    install_crypto_provider();
    let resolver = Arc::new(CachedDnsResolver::new(Duration::from_secs(300)));
    let client = reqwest::Client::builder()
        .user_agent(user_agent)
        .dns_resolver(resolver)
        .timeout(Duration::from_secs(25))
        .connect_timeout(Duration::from_secs(10))
        .build()?;
    Ok(client)
}

/// Gate 1 HTTPS + TLS + DNS smoke probe.
pub async fn probe_https(url: &str) -> Result<u16, CoreError> {
    let client = build_http_client("Werk-Tizen-Native/0.1.0")?;
    let resp = client.get(url).send().await?;
    Ok(resp.status().as_u16())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_ring_http_client() {
        let client = build_http_client("Werk-Test/0.1.0");
        assert!(client.is_ok());
    }
}
