use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::de::DeserializeOwned;
use serde_json::Value;

use super::types::{Item, ItemList};
use crate::{CoreError, ResponseCache};

/// Timeout for slow addon scrapes (`POST /Items/{id}/PlaybackInfo`), matching web's `ANSWER_MS`.
const PLAYBACK_INFO_TIMEOUT: Duration = Duration::from_secs(90);
/// Preloaded `PlaybackInfo` freshness window (3 minutes), matching web's `PRELOADED_MS`.
const PLAYBACK_CACHE_TTL: Duration = Duration::from_secs(180);
const PLAYBACK_CACHE_MAX: usize = 16;

/// The most one answer or picture may weigh.
const MOST_BYTES: usize = 16 * 1024 * 1024;

/// How the server lists this device.
#[derive(Debug, Clone)]
pub struct Device {
    pub name: String,
    pub id: String,
    pub version: String,
}

pub const CLIENT_NAME: &str = "Werk Tizen";

/// Answers from a proxy in front of a server that is down.
const GATEWAY_DOWN: [u16; 8] = [502, 504, 520, 521, 522, 523, 524, 530];

/// What a title's page shows beyond a row's fields.
const DETAIL_FIELDS: &str = "AirTime,Chapters,ExternalUrls,Genres,Overview,People,\
    PrimaryImageAspectRatio,ProductionLocations,ProviderIds,RemoteTrailers,Studios,Taglines,Trickplay";

#[derive(Clone)]
pub struct Client {
    http: reqwest::Client,
    /// The API's base, such as `https://host/jellyfin`.
    pub base: String,
    pub token: Option<String>,
    pub user_id: Option<String>,
    device: Device,
    auth_header: Arc<str>,
    device_header: Arc<str>,
    cache: Option<Arc<dyn ResponseCache>>,
    /// Short-lived in-memory cache of `PlaybackInfo` responses shared between
    /// `ItemPage` preload/version picker and `PlayPage` so indexers aren't scraped twice.
    playback_cache: Arc<Mutex<HashMap<String, (Instant, Value)>>>,
    /// Where ESPN is asked, for a server without sports routes.
    sports: String,
    /// Whether this server has sports routes, once asked.
    served: Arc<std::sync::OnceLock<bool>>,
}

fn build_auth_header(device: &Device, token: Option<&str>) -> Arc<str> {
    let mut value = format!(
        "MediaBrowser Client=\"{CLIENT_NAME}\", Device=\"{}\", DeviceId=\"{}\", Version=\"{}\"",
        url::form_urlencoded::byte_serialize(device.name.as_bytes())
            .collect::<String>()
            .replace('+', "%20"),
        device.id,
        device.version,
    );
    if let Some(token) = token {
        value.push_str(&format!(", Token=\"{token}\""));
    }
    Arc::from(value)
}

fn build_device_header(device: &Device) -> Arc<str> {
    let sanitized: String = device
        .name
        .chars()
        .filter(|c| (' '..='~').contains(c))
        .collect();
    if sanitized.is_empty() {
        Arc::from("Samsung TV")
    } else {
        Arc::from(sanitized)
    }
}

impl Client {
    pub fn new(http: reqwest::Client, base: impl Into<String>, device: Device) -> Self {
        let auth_header = build_auth_header(&device, None);
        let device_header = build_device_header(&device);
        Client {
            http,
            base: base.into().trim_end_matches('/').to_owned(),
            token: None,
            user_id: None,
            device,
            auth_header,
            device_header,
            cache: None,
            playback_cache: Arc::default(),
            sports: crate::sports::direct::ESPN.to_owned(),
            served: Arc::default(),
        }
    }

    pub fn with_cache(mut self, cache: Arc<dyn ResponseCache>) -> Self {
        self.cache = Some(cache);
        self
    }

    /// Asks ESPN's answers of another address. For tests.
    pub fn with_sports_source(mut self, base: impl Into<String>) -> Self {
        self.sports = base.into();
        self
    }

    pub(crate) fn sports_source(&self) -> &str {
        &self.sports
    }

    pub fn signed_in(mut self, token: impl Into<String>, user_id: impl Into<String>) -> Self {
        let token = token.into();
        self.auth_header = build_auth_header(&self.device, Some(&token));
        self.token = Some(token);
        self.user_id = Some(user_id.into());
        self
    }

    /// How the server knows this device.
    pub fn device_id(&self) -> &str {
        &self.device.id
    }

    /// The same device talking to another server, signed out.
    pub fn at(&self, base: impl Into<String>) -> Client {
        let auth_header = build_auth_header(&self.device, None);
        Client {
            base: base.into().trim_end_matches('/').to_owned(),
            token: None,
            user_id: None,
            auth_header,
            playback_cache: Arc::default(),
            served: Arc::default(),
            ..self.clone()
        }
    }

    /// The connection pool, for requests that aren't the server's.
    pub fn http(&self) -> &reqwest::Client {
        &self.http
    }

    pub fn user(&self) -> String {
        self.user_id.clone().unwrap_or_default()
    }

    pub async fn delete(&self, path: &str, query: &[(&str, String)]) -> Result<(), CoreError> {
        self.send(self.http.delete(self.url(path, query))).await?;
        Ok(())
    }

    pub fn authorization(&self) -> String {
        self.auth_header.to_string()
    }

    /// The address of `path` with its query; empty values are left out.
    pub fn url(&self, path: &str, query: &[(&str, String)]) -> String {
        let mut url = format!("{}{path}", self.base);
        let pairs = query.iter().filter(|(_, v)| !v.is_empty());
        let qs = url::form_urlencoded::Serializer::new(String::new())
            .extend_pairs(pairs)
            .finish();
        if !qs.is_empty() {
            url.push('?');
            url.push_str(&qs);
        }
        url
    }

    /// The last answer to this request, if one is kept.
    pub fn cached<T: DeserializeOwned>(&self, path: &str, query: &[(&str, String)]) -> Option<T> {
        let bytes = self.cache.as_ref()?.get(&self.cache_key(path, query))?;
        serde_json::from_slice(&bytes).ok()
    }

    fn cache_key(&self, path: &str, query: &[(&str, String)]) -> String {
        format!(
            "{}|{}",
            self.user_id.as_deref().unwrap_or_default(),
            self.url(path, query)
        )
    }

    /// Reads from the server. Sports come from ESPN where the server has none
    /// of its own, as the web app has it.
    pub async fn get<T: DeserializeOwned>(
        &self,
        path: &str,
        query: &[(&str, String)],
    ) -> Result<T, CoreError> {
        // The server answers 100 channels unless told otherwise, so a list asked
        // for without a limit is read page by page.
        if path == "/LiveTv/Channels" && !query.iter().any(|(k, _)| *k == "limit") {
            let all = self.every_channel(query).await?;
            return self.keep(path, query, all);
        }
        if !path.starts_with("/Werk/Sports/") {
            return self.fetch(path, query).await;
        }
        if self.serves_sports().await {
            return self.fetch(path, query).await;
        }
        let answer = Box::pin(crate::sports::direct::answer(self, path, query)).await?;
        self.keep(path, query, answer)
    }

    /// Whether the server answers the sports calls. One that could not be
    /// reached is asked again the next time.
    async fn serves_sports(&self) -> bool {
        if let Some(known) = self.served.get() {
            return *known;
        }
        let catalog = self.fetch::<Value>("/Werk/Sports/Catalog", &[]).await;
        let served = matches!(&catalog, Ok(c) if c["competitions"].is_array());
        // Only latch on a definitive answer (200 or 404); transient 5xx/401/network
        // errors must retry later instead of disabling server sports for the session.
        if served || matches!(catalog, Err(CoreError::Api { status: 404, .. })) {
            let _ = self.served.set(served);
        }
        served
    }

    /// Keeps an answer put together here, and reads it.
    /// Serialization & L2 compression happen off Tokio async worker threads.
    fn keep<T: DeserializeOwned>(
        &self,
        path: &str,
        query: &[(&str, String)],
        answer: Value,
    ) -> Result<T, CoreError> {
        if self.cache.is_some()
            && let Ok(bytes) = serde_json::to_vec(&answer)
        {
            self.cache_put_bg(self.cache_key(path, query), bytes);
        }
        Ok(serde_json::from_value(answer)?)
    }

    /// Every channel of a list, up to the 5,000 the web app reads.
    /// Fetches pages without per-page L2 caching (caller caches the merged list).
    async fn every_channel(&self, query: &[(&str, String)]) -> Result<Value, CoreError> {
        let mut items: Vec<Value> = Vec::new();
        while items.len() < 5000 {
            let mut page = query.to_vec();
            page.push(("startIndex", items.len().to_string()));
            page.push(("limit", "500".into()));
            page.push(("enableTotalRecordCount", "true".into()));
            let request = self.http.get(self.url("/LiveTv/Channels", &page));
            let body = self.send(request).await?;
            let mut answer: Value = serde_json::from_slice(&body)?;
            let total = answer["TotalRecordCount"].as_u64().unwrap_or(0) as usize;
            let Value::Array(more) = answer["Items"].take() else {
                break;
            };
            let empty = more.is_empty();
            items.extend(more);
            if empty || items.len() >= total {
                break;
            }
        }
        Ok(serde_json::json!({ "TotalRecordCount": items.len(), "Items": items }))
    }

    /// Writes to the L2 cache off the Tokio async worker threads so SQLite + Zstd
    /// never starve concurrent network I/O on Tizen's 3-worker runtime.
    fn cache_put_bg(&self, key: String, body: Vec<u8>) {
        self.cache_put_bg_with_etag(key, body, None);
    }

    fn cache_put_bg_with_etag(&self, key: String, body: Vec<u8>, etag: Option<String>) {
        let Some(cache) = self.cache.clone() else {
            return;
        };
        if let Ok(handle) = tokio::runtime::Handle::try_current() {
            handle.spawn_blocking(move || cache.put_with_etag(&key, &body, etag.as_deref()));
        } else {
            cache.put_with_etag(&key, &body, etag.as_deref());
        }
    }

    /// Reads from the server, sending `If-None-Match` when a cached ETag exists.
    pub(crate) async fn fetch<T: DeserializeOwned>(
        &self,
        path: &str,
        query: &[(&str, String)],
    ) -> Result<T, CoreError> {
        let key = self.cache_key(path, query);
        let cached_entry = if let Some(cache) = self.cache.clone() {
            let k = key.clone();
            tokio::task::spawn_blocking(move || cache.get_with_etag(&k))
                .await
                .ok()
                .flatten()
        } else {
            None
        };
        let mut request = self.http.get(self.url(path, query));
        if let Some((_, Some(etag))) = &cached_entry {
            request = request.header(reqwest::header::IF_NONE_MATCH, etag.as_str());
        }
        let response = self.send_raw(request).await?;
        if response.status() == reqwest::StatusCode::NOT_MODIFIED
            && let Some((body, _)) = cached_entry
        {
            return Ok(serde_json::from_slice(&body)?);
        }
        let etag = response
            .headers()
            .get(reqwest::header::ETAG)
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned);
        let body = self.finish_response(response).await?;
        let value = serde_json::from_slice(&body)?;
        self.cache_put_bg_with_etag(key, body, etag);
        Ok(value)
    }

    pub async fn post<T: DeserializeOwned>(
        &self,
        path: &str,
        body: &Value,
    ) -> Result<T, CoreError> {
        self.post_query(path, &[], body).await
    }

    pub async fn post_query<T: DeserializeOwned>(
        &self,
        path: &str,
        query: &[(&str, String)],
        body: &Value,
    ) -> Result<T, CoreError> {
        let request = self.http.post(self.url(path, query)).json(body);
        let body = self.send(request).await?;
        if body.is_empty() {
            return Ok(serde_json::from_value(Value::Null)?);
        }
        Ok(serde_json::from_slice(&body)?)
    }

    /// `POST /Items/{id}/PlaybackInfo` with web-matching 90s timeout, 2 connection-error
    /// retries, and a 3-minute in-memory cache so `ItemPage` -> `PlayPage` never scrapes
    /// indexers twice.
    pub async fn playback_info(
        &self,
        id: &str,
        query: &[(&str, String)],
        body: &Value,
        fresh: bool,
    ) -> Result<Value, CoreError> {
        let cache_key = format!(
            "{}|{id}|{}",
            self.user(),
            body.get("MediaSourceId")
                .and_then(Value::as_str)
                .unwrap_or("")
        );
        if !fresh
            && let Ok(guard) = self.playback_cache.lock()
            && let Some((at, cached)) = guard.get(&cache_key)
            && at.elapsed() < PLAYBACK_CACHE_TTL
        {
            return Ok(cached.clone());
        }
        let path = format!("/Items/{id}/PlaybackInfo");
        let mut last_err = None;
        for attempt in 0..3 {
            let request = self
                .http
                .post(self.url(&path, query))
                .timeout(PLAYBACK_INFO_TIMEOUT)
                .json(body);
            match self.send(request).await {
                Ok(bytes) => {
                    let value: Value = if bytes.is_empty() {
                        Value::Null
                    } else {
                        serde_json::from_slice(&bytes)?
                    };
                    if let Ok(mut guard) = self.playback_cache.lock() {
                        if guard.len() >= PLAYBACK_CACHE_MAX
                            && let Some(oldest) = guard
                                .iter()
                                .min_by_key(|(_, (at, _))| *at)
                                .map(|(k, _)| k.clone())
                        {
                            guard.remove(&oldest);
                        }
                        guard.insert(cache_key, (Instant::now(), value.clone()));
                    }
                    return Ok(value);
                }
                Err(err @ CoreError::Connection(_)) if attempt < 2 => {
                    last_err = Some(err);
                    tokio::time::sleep(Duration::from_millis(1500)).await;
                }
                Err(err) => return Err(err),
            }
        }
        Err(last_err.unwrap_or_else(|| CoreError::Connection("PlaybackInfo failed".into())))
    }

    /// Reads a cached `PlaybackInfo` entry if still fresh (within 3 minutes).
    pub fn cached_playback_info(&self, id: &str) -> Option<Value> {
        let cache_key = format!("{}|{id}|", self.user());
        let guard = self.playback_cache.lock().ok()?;
        let (at, value) = guard.get(&cache_key)?;
        (at.elapsed() < PLAYBACK_CACHE_TTL).then(|| value.clone())
    }

    /// What looks a title up in full. By id in a list: `/Items/{id}` always
    /// carries the versions, which makes the server run its add-ons.
    pub fn title_query(&self, id: &str) -> Vec<(&'static str, String)> {
        vec![
            ("userId", self.user_id.clone().unwrap_or_default()),
            ("Ids", id.to_owned()),
            ("Fields", DETAIL_FIELDS.to_owned()),
        ]
    }

    /// A title in full, without its versions.
    pub async fn title(&self, id: &str) -> Result<Item, CoreError> {
        let found: ItemList = self.get("/Items", &self.title_query(id)).await?;
        let first = found.items.into_iter().next();
        first.ok_or_else(|| CoreError::NotFound(id.to_owned()))
    }

    /// The last answer [`Client::title`] had for this one.
    pub fn kept_title(&self, id: &str) -> Option<Item> {
        let found: ItemList = self.cached("/Items", &self.title_query(id))?;
        found.items.into_iter().next()
    }

    /// Makes one of the web app's calls. A read is kept as [`Client::get`]
    /// keeps it, and found again with [`Client::kept`].
    pub async fn call<T: DeserializeOwned>(
        &self,
        request: &werk_api::Request<T>,
    ) -> Result<T, CoreError> {
        let url = self.url(&request.path, &request.query);
        let builder = match request.method {
            werk_api::Method::Get => self.http.get(url),
            werk_api::Method::Post => self.http.post(url),
            werk_api::Method::Delete => self.http.delete(url),
        };
        let builder = match &request.body {
            Some(body) => builder.json(body),
            None => builder,
        };
        let body = self.send(builder).await?;
        if body.is_empty() {
            return Ok(serde_json::from_value(Value::Null)?);
        }
        let value = serde_json::from_slice(&body)?;
        if matches!(request.method, werk_api::Method::Get)
            && let Some(cache) = self.cache.clone()
        {
            let key = self.cache_key(&request.path, &request.query);
            let _ = tokio::task::spawn_blocking(move || cache.put(&key, &body)).await;
        }
        Ok(value)
    }

    /// The last answer to this call, if one is kept.
    pub fn kept<T: DeserializeOwned>(&self, request: &werk_api::Request<T>) -> Option<T> {
        self.cached(&request.path, &request.query)
    }

    /// A file's bytes, such as a picture's.
    pub async fn bytes(&self, url: &str) -> Result<Vec<u8>, CoreError> {
        if self.ours(url) {
            return self.send(self.http.get(url)).await;
        }
        // Another host learns nothing about the session.
        let response = self
            .http
            .get(url)
            .send()
            .await
            .and_then(reqwest::Response::error_for_status)
            .map_err(|e| CoreError::Connection(e.without_url().to_string()))?;
        read_body(response).await
    }

    /// Whether `url` is on this server.
    fn ours(&self, url: &str) -> bool {
        let origin = |u: &str| url::Url::parse(u).ok().map(|u| u.origin());
        origin(url).is_some() && origin(url) == origin(&self.base)
    }

    async fn send_raw(
        &self,
        request: reqwest::RequestBuilder,
    ) -> Result<reqwest::Response, CoreError> {
        let response = request
            .header(reqwest::header::AUTHORIZATION, self.auth_header.as_ref())
            .header("X-AIOStreams-Client", CLIENT_NAME)
            .header("X-AIOStreams-Platform", "tizen")
            .header("X-AIOStreams-Device", self.device_header.as_ref())
            .send()
            .await
            .map_err(|e| CoreError::Connection(e.without_url().to_string()))?;
        let status = response.status();
        if GATEWAY_DOWN.contains(&status.as_u16()) {
            return Err(CoreError::Connection(format!(
                "the server answered {status}"
            )));
        }
        Ok(response)
    }

    async fn finish_response(&self, response: reqwest::Response) -> Result<Vec<u8>, CoreError> {
        let status = response.status();
        let retry_after_ms = response
            .headers()
            .get(reqwest::header::RETRY_AFTER)
            .and_then(|v| v.to_str().ok()?.parse::<u64>().ok())
            .map(|seconds| seconds * 1000);
        let body = read_body(response).await?;
        if status.is_success() {
            return Ok(body);
        }
        let message = serde_json::from_slice::<Value>(&body)
            .ok()
            .and_then(|v| v.get("Message")?.as_str().map(str::to_owned))
            .unwrap_or_else(|| format!("Request failed ({})", status.as_u16()));
        Err(CoreError::Api {
            status: status.as_u16(),
            message,
            retry_after_ms,
        })
    }

    async fn send(&self, request: reqwest::RequestBuilder) -> Result<Vec<u8>, CoreError> {
        let response = self.send_raw(request).await?;
        self.finish_response(response).await
    }

    /// Signs in with a name and password, returning the client that carries the session.
    pub async fn sign_in(&self, username: &str, password: &str) -> Result<Client, CoreError> {
        let answer: Value = self
            .post(
                "/Users/AuthenticateByName",
                &serde_json::json!({ "Username": username, "Pw": password }),
            )
            .await?;
        let token = answer["AccessToken"].as_str();
        let user = answer["User"]["Id"].as_str();
        match (token, user) {
            (Some(token), Some(user)) => Ok(self.clone().signed_in(token, user)),
            _ => Err(CoreError::Connection(
                "the sign-in answer has no session".into(),
            )),
        }
    }
}

/// An answer's bytes, refused past what one may weigh.
async fn read_body(mut response: reqwest::Response) -> Result<Vec<u8>, CoreError> {
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        if body.len() + chunk.len() > MOST_BYTES {
            return Err(CoreError::Connection("the answer is too large".into()));
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn client() -> Client {
        Client::new(
            crate::build_http_client("test").expect("client"),
            "http://host/jellyfin/",
            Device {
                name: "Samsung TV".into(),
                id: "abc".into(),
                version: "0.1.0".into(),
            },
        )
    }

    #[test]
    fn leaves_empty_values_out_of_the_query() {
        assert_eq!(
            client().url("/Items", &[("A", "1".into()), ("B", String::new())]),
            "http://host/jellyfin/Items?A=1"
        );
    }

    #[test]
    fn names_the_device_and_carries_the_token() {
        assert_eq!(
            client().signed_in("t", "u").authorization(),
            "MediaBrowser Client=\"Werk Tizen\", Device=\"Samsung%20TV\", DeviceId=\"abc\", Version=\"0.1.0\", Token=\"t\""
        );
    }

    #[tokio::test]
    async fn a_generated_call_is_made_as_the_web_makes_it_and_kept() {
        use wiremock::matchers::{method, path, query_param};

        #[derive(Default)]
        struct Kept(std::sync::Mutex<std::collections::HashMap<String, Vec<u8>>>);
        impl ResponseCache for Kept {
            fn get(&self, key: &str) -> Option<Vec<u8>> {
                self.0.lock().ok()?.get(key).cloned()
            }
            fn put(&self, key: &str, body: &[u8]) {
                if let Ok(mut map) = self.0.lock() {
                    map.insert(key.into(), body.into());
                }
            }
        }

        let server = wiremock::MockServer::start().await;
        wiremock::Mock::given(method("GET"))
            .and(path("/Shows/s1/Seasons"))
            .and(query_param("userId", "u"))
            .respond_with(
                wiremock::ResponseTemplate::new(200)
                    .set_body_json(serde_json::json!({ "Items": [{ "Name": "Season 1" }] })),
            )
            .mount(&server)
            .await;
        let client = client()
            .at(server.uri())
            .with_cache(std::sync::Arc::new(Kept::default()));
        let request = werk_api::get_shows_by_series_id_seasons(
            "s1",
            &werk_api::GetShowsBySeriesIdSeasonsQuery {
                user_id: Some("u".into()),
            },
        );
        assert!(client.kept(&request).is_none());
        let answer = client.call(&request).await.unwrap_or_default();
        assert_eq!(client.kept(&request), Some(answer.clone()));
        let name = answer.items.into_iter().next();
        assert_eq!(name.and_then(|i| i.name).as_deref(), Some("Season 1"));
    }
}
