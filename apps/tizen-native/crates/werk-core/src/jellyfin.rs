use std::collections::{HashMap, HashSet};
use std::num::NonZeroU32;
use std::sync::Arc;
use std::time::Duration;

use governor::{Quota, RateLimiter, clock::DefaultClock, state::InMemoryState, state::NotKeyed};
use reqwest::Method;
use reqwest_middleware::{ClientBuilder, ClientWithMiddleware};
use reqwest_retry::{RetryTransientMiddleware, policies::ExponentialBackoff};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use url::Url;

use crate::{CachedDnsResolver, CoreError, install_crypto_provider};

pub const DEFAULT_CLIENT_NAME: &str = "Werk Tizen";
pub const DEFAULT_CLIENT_VERSION: &str = "0.1.0";
pub const PREFS_ID: &str = "aiostreams-web";

pub const DETAIL_FIELDS: &str = "AirTime,Chapters,ExternalUrls,Genres,Overview,People,PrimaryImageAspectRatio,ProductionLocations,ProviderIds,RemoteTrailers,Studios,Taglines,Trickplay";

const GATEWAY_DOWN: &[u16] = &[502, 504, 520, 521, 522, 523, 524, 530];

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct PublicSystemInfo {
    pub id: Option<String>,
    pub server_name: Option<String>,
    pub version: Option<String>,
    pub product_name: Option<String>,
    #[serde(rename = "aiostreams", default)]
    pub aiostreams: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct UserDto {
    pub id: String,
    pub name: String,
    pub server_id: Option<String>,
    pub has_password: Option<bool>,
    pub primary_image_tag: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct AuthResponse {
    pub user: UserDto,
    pub access_token: String,
    pub server_id: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct UserItemDataDto {
    pub playback_position_ticks: Option<i64>,
    pub play_count: Option<i32>,
    pub is_favorite: Option<bool>,
    pub played: Option<bool>,
    pub last_played_date: Option<String>,
    pub unplayed_item_count: Option<i32>,
    pub played_percentage: Option<f64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct MediaStream {
    pub codec: Option<String>,
    pub language: Option<String>,
    pub display_title: Option<String>,
    pub title: Option<String>,
    #[serde(rename = "Type")]
    pub kind: Option<String>,
    pub index: Option<i32>,
    pub is_default: Option<bool>,
    pub is_forced: Option<bool>,
    pub is_external: Option<bool>,
    pub delivery_url: Option<String>,
    pub channels: Option<i32>,
    pub width: Option<i32>,
    pub height: Option<i32>,
    pub video_range: Option<String>,
    pub video_range_type: Option<String>,
    pub bit_rate: Option<i64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct MediaSourceInfo {
    pub id: Option<String>,
    pub name: Option<String>,
    pub path: Option<String>,
    pub container: Option<String>,
    pub size: Option<i64>,
    pub bitrate: Option<i64>,
    pub run_time_ticks: Option<i64>,
    pub supports_direct_play: Option<bool>,
    pub supports_direct_stream: Option<bool>,
    pub supports_transcoding: Option<bool>,
    pub direct_stream_url: Option<String>,
    pub transcoding_url: Option<String>,
    #[serde(default)]
    pub media_streams: Vec<MediaStream>,
    #[serde(default)]
    pub required_http_headers: HashMap<String, String>,
    #[serde(rename = "aiostreams", default)]
    pub aiostreams: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct PersonInfo {
    pub id: Option<String>,
    pub name: Option<String>,
    pub role: Option<String>,
    #[serde(rename = "Type")]
    pub kind: Option<String>,
    pub primary_image_tag: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct NameIdPair {
    pub id: Option<String>,
    pub name: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct ChapterInfo {
    pub start_position_ticks: Option<i64>,
    pub name: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct BaseItemDto {
    pub id: String,
    pub name: Option<String>,
    #[serde(rename = "Type")]
    pub item_type: Option<String>,
    pub collection_type: Option<String>,
    pub overview: Option<String>,
    pub production_year: Option<i32>,
    pub premiere_date: Option<String>,
    pub official_rating: Option<String>,
    pub community_rating: Option<f32>,
    pub critic_rating: Option<f32>,
    pub run_time_ticks: Option<i64>,
    pub series_id: Option<String>,
    pub series_name: Option<String>,
    pub season_id: Option<String>,
    pub parent_index_number: Option<i32>,
    pub index_number: Option<i32>,
    #[serde(default)]
    pub genres: Vec<String>,
    #[serde(default)]
    pub taglines: Vec<String>,
    #[serde(default)]
    pub people: Vec<PersonInfo>,
    #[serde(default)]
    pub studios: Vec<NameIdPair>,
    #[serde(default)]
    pub chapters: Vec<ChapterInfo>,
    #[serde(default)]
    pub image_tags: HashMap<String, String>,
    #[serde(default)]
    pub backdrop_image_tags: Vec<String>,
    pub user_data: Option<UserItemDataDto>,
    #[serde(default)]
    pub media_sources: Vec<MediaSourceInfo>,
    #[serde(rename = "aiostreams", default)]
    pub aiostreams: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct BaseItemDtoQueryResult {
    #[serde(default)]
    pub items: Vec<BaseItemDto>,
    pub total_record_count: Option<i64>,
    pub start_index: Option<i64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct SearchHint {
    pub id: Option<String>,
    pub item_id: Option<String>,
    pub name: Option<String>,
    #[serde(rename = "Type")]
    pub item_type: Option<String>,
    pub production_year: Option<i32>,
    pub primary_image_tag: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct SearchHintResult {
    #[serde(default)]
    pub search_hints: Vec<SearchHint>,
    pub total_record_count: Option<i64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct PlaybackInfoResponse {
    #[serde(default)]
    pub media_sources: Vec<MediaSourceInfo>,
    pub play_session_id: Option<String>,
    pub error_code: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct DisplayPreferencesDto {
    pub id: Option<String>,
    pub client: Option<String>,
    #[serde(default)]
    pub custom_prefs: HashMap<String, Option<String>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct LiveTvChannel {
    pub id: String,
    pub name: String,
    pub number: Option<String>,
    pub channel_type: Option<String>,
    pub group: Option<String>,
    pub user_data: Option<UserItemDataDto>,
    #[serde(default)]
    pub image_tags: HashMap<String, String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct LiveTvProgram {
    pub id: String,
    pub channel_id: String,
    pub name: String,
    pub overview: Option<String>,
    pub start_date: Option<String>,
    pub end_date: Option<String>,
    pub is_live: Option<bool>,
    pub is_sports: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "PascalCase")]
pub struct PlaybackStartInfo {
    pub item_id: String,
    pub media_source_id: Option<String>,
    pub play_session_id: Option<String>,
    pub position_ticks: i64,
    pub is_paused: bool,
    pub can_seek: bool,
    pub play_method: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "PascalCase")]
pub struct PlaybackProgressInfo {
    pub item_id: String,
    pub media_source_id: Option<String>,
    pub play_session_id: Option<String>,
    pub position_ticks: i64,
    pub is_paused: bool,
    pub is_muted: bool,
    pub play_method: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "PascalCase")]
pub struct PlaybackStopInfo {
    pub item_id: String,
    pub media_source_id: Option<String>,
    pub play_session_id: Option<String>,
    pub position_ticks: i64,
}

#[derive(Debug, Clone)]
pub struct ItemsQuery {
    pub parent_id: Option<String>,
    pub include_item_types: Option<String>,
    pub recursive: Option<bool>,
    pub start_index: Option<u32>,
    pub limit: Option<u32>,
    pub sort_by: Option<String>,
    pub sort_order: Option<String>,
    pub filters: Option<String>,
    pub genre_ids: Option<String>,
    pub genres: Option<String>,
    pub search_term: Option<String>,
    pub fields: Option<String>,
    pub ids: Option<String>,
}

impl Default for ItemsQuery {
    fn default() -> Self {
        Self {
            parent_id: None,
            include_item_types: None,
            recursive: None,
            start_index: None,
            limit: Some(20),
            sort_by: None,
            sort_order: None,
            filters: None,
            genre_ids: None,
            genres: None,
            search_term: None,
            fields: None,
            ids: None,
        }
    }
}

type DirectLimiter = RateLimiter<NotKeyed, InMemoryState, DefaultClock>;

/// Full Jellyfin + AIOStreams REST client for Samsung Tizen 5.5+.
#[derive(Clone)]
pub struct JellyfinClient {
    base: String,
    token: Option<String>,
    device_id: String,
    device_name: String,
    client_name: String,
    client_version: String,
    hints_allowed: bool,
    http: ClientWithMiddleware,
    limiter: Arc<DirectLimiter>,
}

impl JellyfinClient {
    pub fn new(
        base: impl Into<String>,
        device_id: impl Into<String>,
        device_name: impl Into<String>,
    ) -> Result<Self, CoreError> {
        install_crypto_provider();
        let resolver = Arc::new(CachedDnsResolver::new(Duration::from_secs(300)));
        let raw = reqwest::Client::builder()
            .user_agent(format!("{DEFAULT_CLIENT_NAME}/{DEFAULT_CLIENT_VERSION}"))
            .dns_resolver(resolver)
            .timeout(Duration::from_secs(25))
            .connect_timeout(Duration::from_secs(10))
            .build()?;

        let retry_policy = ExponentialBackoff::builder().build_with_max_retries(2);
        let http = ClientBuilder::new(raw)
            .with(RetryTransientMiddleware::new_with_policy(retry_policy))
            .build();

        let quota = Quota::per_second(NonZeroU32::new(30).unwrap())
            .allow_burst(NonZeroU32::new(60).unwrap());

        Ok(Self {
            base: base.into().trim_end_matches('/').to_owned(),
            token: None,
            device_id: device_id.into(),
            device_name: device_name.into(),
            client_name: DEFAULT_CLIENT_NAME.to_owned(),
            client_version: DEFAULT_CLIENT_VERSION.to_owned(),
            hints_allowed: true,
            http,
            limiter: Arc::new(RateLimiter::direct(quota)),
        })
    }

    pub fn base(&self) -> &str {
        &self.base
    }

    pub fn token(&self) -> Option<&str> {
        self.token.as_deref()
    }

    pub fn with_token(&self, token: impl Into<String>) -> Self {
        let mut cloned = self.clone();
        cloned.token = Some(token.into());
        cloned
    }

    pub fn with_hints_allowed(&self, allowed: bool) -> Self {
        let mut cloned = self.clone();
        cloned.hints_allowed = allowed;
        cloned
    }

    pub fn authorization_header(&self) -> String {
        let encoded_device = encode_header_component(&self.device_name);
        let mut parts = vec![
            format!("Client=\"{}\"", self.client_name),
            format!("Device=\"{encoded_device}\""),
            format!("DeviceId=\"{}\"", self.device_id),
            format!("Version=\"{}\"", self.client_version),
        ];
        if let Some(tok) = &self.token {
            parts.push(format!("Token=\"{tok}\""));
        }
        format!("MediaBrowser {}", parts.join(", "))
    }

    pub fn build_url(&self, path: &str, query: &[(&str, String)]) -> Result<Url, CoreError> {
        let joined = if path.starts_with('/') {
            format!("{}{}", self.base, path)
        } else {
            format!("{}/{}", self.base, path)
        };
        let mut url = Url::parse(&joined)?;
        if !query.is_empty() {
            let mut pairs = url.query_pairs_mut();
            for (k, v) in query {
                if !v.is_empty() {
                    pairs.append_pair(k, v);
                }
            }
        }
        Ok(url)
    }

    pub fn image_url(
        &self,
        item_id: &str,
        image_type: &str,
        tag: Option<&str>,
        max_width: u32,
        quality: u8,
    ) -> String {
        let mut q = vec![
            ("maxWidth", max_width.to_string()),
            ("quality", quality.to_string()),
        ];
        if let Some(t) = tag
            && !t.is_empty()
        {
            q.push(("tag", t.to_owned()));
        }
        self.build_url(&format!("/Items/{item_id}/Images/{image_type}"), &q)
            .map(|u| u.to_string())
            .unwrap_or_default()
    }

    /// Resolves the best playable HTTP(S) URL for a `MediaSourceInfo` (Direct Play > Direct Stream > Transcode).
    pub fn stream_url_for_source(&self, item_id: &str, source: &MediaSourceInfo) -> Option<String> {
        if let Some(direct) = source.direct_stream_url.as_deref()
            && !direct.is_empty()
        {
            if direct.starts_with("http://") || direct.starts_with("https://") {
                return Some(direct.to_owned());
            }
            return self.build_url(direct, &[]).ok().map(|u| u.to_string());
        }
        if let Some(path) = source.path.as_deref()
            && (path.starts_with("http://") || path.starts_with("https://"))
        {
            return Some(path.to_owned());
        }
        if let Some(transcode) = source.transcoding_url.as_deref()
            && !transcode.is_empty()
        {
            if transcode.starts_with("http://") || transcode.starts_with("https://") {
                return Some(transcode.to_owned());
            }
            return self.build_url(transcode, &[]).ok().map(|u| u.to_string());
        }
        let sid = source.id.as_deref().unwrap_or(item_id);
        let mut q = vec![
            ("Static", "true".to_owned()),
            ("mediaSourceId", sid.to_owned()),
        ];
        if let Some(tok) = &self.token {
            q.push(("api_key", tok.clone()));
        }
        self.build_url(&format!("/Videos/{item_id}/stream"), &q)
            .ok()
            .map(|u| u.to_string())
    }

    /// Resolves an external or server-extracted SRT/VTT subtitle URL for custom Slint rendering.
    pub fn subtitle_url(
        &self,
        item_id: &str,
        source_id: &str,
        stream_index: i32,
        delivery_url: Option<&str>,
    ) -> String {
        if let Some(rel) = delivery_url
            && !rel.is_empty()
        {
            if rel.starts_with("http://") || rel.starts_with("https://") {
                return rel.to_owned();
            }
            if let Ok(u) = self.build_url(rel, &[]) {
                return u.to_string();
            }
        }
        let mut q = Vec::new();
        if let Some(tok) = &self.token {
            q.push(("api_key", tok.clone()));
        }
        self.build_url(
            &format!("/Videos/{item_id}/{source_id}/Subtitles/{stream_index}/0/Stream.vtt"),
            &q,
        )
        .map(|u| u.to_string())
        .unwrap_or_default()
    }

    /// Fetches raw text (e.g. SRT/VTT subtitle file) from an absolute or server-relative URL.
    pub async fn fetch_text_url(&self, url: &str) -> Result<String, CoreError> {
        self.limiter.until_ready().await;
        let res = self
            .http
            .get(url)
            .header("Authorization", self.authorization_header())
            .send()
            .await
            .map_err(|e| match e {
                reqwest_middleware::Error::Reqwest(inner) => CoreError::Http(inner),
                reqwest_middleware::Error::Middleware(inner) => {
                    CoreError::Connection(inner.to_string())
                }
            })?;
        if !res.status().is_success() {
            return Err(CoreError::Api {
                status: res.status().as_u16(),
                message: "subtitle fetch failed".into(),
                retry_after_ms: None,
            });
        }
        Ok(res.text().await?)
    }

    async fn request_json<T: DeserializeOwned>(
        &self,
        method: Method,
        path: &str,
        query: &[(&str, String)],
        body: Option<&serde_json::Value>,
    ) -> Result<T, CoreError> {
        let text = self.request_text(method, path, query, body).await?;
        let parsed = serde_json::from_str(&text)?;
        Ok(parsed)
    }

    async fn request_empty(
        &self,
        method: Method,
        path: &str,
        query: &[(&str, String)],
        body: Option<&serde_json::Value>,
    ) -> Result<(), CoreError> {
        let _ = self.request_text(method, path, query, body).await?;
        Ok(())
    }

    async fn request_text(
        &self,
        method: Method,
        path: &str,
        query: &[(&str, String)],
        body: Option<&serde_json::Value>,
    ) -> Result<String, CoreError> {
        self.limiter.until_ready().await;
        let url = self.build_url(path, query)?;
        let mut req = self
            .http
            .request(method, url)
            .header("Authorization", self.authorization_header());

        if self.hints_allowed {
            req = req
                .header("X-AIOStreams-Client", &self.client_name)
                .header(
                    "X-AIOStreams-Device",
                    sanitize_latin1_header(&self.device_name),
                )
                .header("X-AIOStreams-Platform", "tizen");
        }
        if let Some(json_body) = body {
            let encoded = serde_json::to_vec(json_body)?;
            req = req.header("Content-Type", "application/json").body(encoded);
        }

        let res = req.send().await.map_err(|e| match e {
            reqwest_middleware::Error::Reqwest(inner) => CoreError::Http(inner),
            reqwest_middleware::Error::Middleware(inner) => {
                CoreError::Connection(inner.to_string())
            }
        })?;

        let status = res.status().as_u16();
        if GATEWAY_DOWN.contains(&status) {
            return Err(CoreError::Connection(format!("gateway down ({status})")));
        }

        let retry_after_ms = res
            .headers()
            .get("Retry-After")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.parse::<u64>().ok())
            .map(|secs| secs * 1000);

        let text = res.text().await?;
        if !(200..300).contains(&status) {
            let msg = serde_json::from_str::<serde_json::Value>(&text)
                .ok()
                .and_then(|v| v.get("Message").and_then(|m| m.as_str()).map(str::to_owned))
                .unwrap_or_else(|| format!("Request failed ({status})"));
            return Err(CoreError::Api {
                status,
                message: msg,
                retry_after_ms,
            });
        }
        Ok(text)
    }

    // -------------------------------------------------------------------------
    // System & Auth
    // -------------------------------------------------------------------------

    pub async fn public_system_info(&self) -> Result<PublicSystemInfo, CoreError> {
        self.request_json(Method::GET, "/System/Info/Public", &[], None)
            .await
    }

    pub async fn users_public(&self) -> Result<Vec<UserDto>, CoreError> {
        self.request_json(Method::GET, "/Users/Public", &[], None)
            .await
    }

    pub async fn authenticate_by_name(
        &self,
        username: &str,
        password: &str,
    ) -> Result<AuthResponse, CoreError> {
        let body = serde_json::json!({
            "Username": username,
            "Pw": password,
        });
        self.request_json(Method::POST, "/Users/AuthenticateByName", &[], Some(&body))
            .await
    }

    pub async fn get_me(&self) -> Result<UserDto, CoreError> {
        self.request_json(Method::GET, "/Users/Me", &[], None).await
    }

    pub async fn logout(&self) -> Result<(), CoreError> {
        self.request_empty(Method::POST, "/Sessions/Logout", &[], None)
            .await
    }

    // -------------------------------------------------------------------------
    // Library, Home, Browse, Search
    // -------------------------------------------------------------------------

    pub async fn user_views(&self, user_id: &str) -> Result<BaseItemDtoQueryResult, CoreError> {
        self.request_json(
            Method::GET,
            "/UserViews",
            &[("userId", user_id.to_owned())],
            None,
        )
        .await
    }

    pub async fn resume(
        &self,
        user_id: &str,
        limit: u32,
    ) -> Result<BaseItemDtoQueryResult, CoreError> {
        self.request_json(
            Method::GET,
            "/UserItems/Resume",
            &[
                ("userId", user_id.to_owned()),
                ("Limit", limit.to_string()),
                ("MediaTypes", "Video".to_owned()),
            ],
            None,
        )
        .await
    }

    pub async fn next_up(
        &self,
        user_id: &str,
        series_id: Option<&str>,
        limit: u32,
    ) -> Result<BaseItemDtoQueryResult, CoreError> {
        let mut q = vec![
            ("userId", user_id.to_owned()),
            ("Limit", limit.to_string()),
            ("EnableResumable", "false".to_owned()),
        ];
        if let Some(sid) = series_id {
            q.push(("SeriesId", sid.to_owned()));
        }
        self.request_json(Method::GET, "/Shows/NextUp", &q, None)
            .await
    }

    pub async fn upcoming(
        &self,
        user_id: &str,
        limit: u32,
    ) -> Result<BaseItemDtoQueryResult, CoreError> {
        self.request_json(
            Method::GET,
            "/Shows/Upcoming",
            &[("userId", user_id.to_owned()), ("Limit", limit.to_string())],
            None,
        )
        .await
    }

    pub async fn items(
        &self,
        user_id: &str,
        params: &ItemsQuery,
    ) -> Result<BaseItemDtoQueryResult, CoreError> {
        let mut q = vec![
            ("userId", user_id.to_owned()),
            ("EnableTotalRecordCount", "true".to_owned()),
        ];
        if let Some(v) = &params.parent_id {
            q.push(("ParentId", v.clone()));
        }
        if let Some(v) = &params.include_item_types {
            q.push(("IncludeItemTypes", v.clone()));
        }
        if let Some(v) = params.recursive {
            q.push(("Recursive", v.to_string()));
        }
        if let Some(v) = params.start_index {
            q.push(("StartIndex", v.to_string()));
        }
        if let Some(v) = params.limit {
            q.push(("Limit", v.to_string()));
        }
        if let Some(v) = &params.sort_by {
            q.push(("SortBy", v.clone()));
        }
        if let Some(v) = &params.sort_order {
            q.push(("SortOrder", v.clone()));
        }
        if let Some(v) = &params.filters {
            q.push(("Filters", v.clone()));
        }
        if let Some(v) = &params.genre_ids {
            q.push(("GenreIds", v.clone()));
        }
        if let Some(v) = &params.genres {
            q.push(("Genres", v.clone()));
        }
        if let Some(v) = &params.search_term {
            q.push(("SearchTerm", v.clone()));
        }
        if let Some(v) = &params.fields {
            q.push(("Fields", v.clone()));
        }
        if let Some(v) = &params.ids {
            q.push(("Ids", v.clone()));
        }
        self.request_json(Method::GET, "/Items", &q, None).await
    }

    /// Fetches item detail via `/Items?Ids=<id>&Fields=...` (never `/Items/{id}`,
    /// avoiding triggering AIOStreams stream-addon scraping on detail open).
    pub async fn item_detail(
        &self,
        user_id: &str,
        item_id: &str,
    ) -> Result<BaseItemDto, CoreError> {
        let res = self
            .items(
                user_id,
                &ItemsQuery {
                    ids: Some(item_id.to_owned()),
                    fields: Some(DETAIL_FIELDS.to_owned()),
                    limit: Some(1),
                    ..Default::default()
                },
            )
            .await?;
        res.items
            .into_iter()
            .next()
            .ok_or_else(|| CoreError::NotFound(format!("item {item_id} not found")))
    }

    pub async fn seasons(
        &self,
        user_id: &str,
        series_id: &str,
    ) -> Result<BaseItemDtoQueryResult, CoreError> {
        self.request_json(
            Method::GET,
            &format!("/Shows/{series_id}/Seasons"),
            &[("userId", user_id.to_owned())],
            None,
        )
        .await
    }

    pub async fn episodes(
        &self,
        user_id: &str,
        series_id: &str,
        season_id: Option<&str>,
    ) -> Result<BaseItemDtoQueryResult, CoreError> {
        let mut q = vec![("userId", user_id.to_owned())];
        if let Some(sid) = season_id {
            q.push(("SeasonId", sid.to_owned()));
        }
        self.request_json(
            Method::GET,
            &format!("/Shows/{series_id}/Episodes"),
            &q,
            None,
        )
        .await
    }

    pub async fn similar(
        &self,
        user_id: &str,
        item_id: &str,
        limit: u32,
    ) -> Result<BaseItemDtoQueryResult, CoreError> {
        self.request_json(
            Method::GET,
            &format!("/Items/{item_id}/Similar"),
            &[("userId", user_id.to_owned()), ("Limit", limit.to_string())],
            None,
        )
        .await
    }

    pub async fn genres(
        &self,
        user_id: &str,
        parent_id: &str,
    ) -> Result<BaseItemDtoQueryResult, CoreError> {
        self.request_json(
            Method::GET,
            "/Genres",
            &[
                ("userId", user_id.to_owned()),
                ("ParentId", parent_id.to_owned()),
            ],
            None,
        )
        .await
    }

    pub async fn search_hints(
        &self,
        user_id: &str,
        term: &str,
        limit: u32,
    ) -> Result<SearchHintResult, CoreError> {
        self.request_json(
            Method::GET,
            "/Search/Hints",
            &[
                ("userId", user_id.to_owned()),
                ("SearchTerm", term.to_owned()),
                ("IncludeItemTypes", "Movie,Series".to_owned()),
                ("Limit", limit.to_string()),
            ],
            None,
        )
        .await
    }

    // -------------------------------------------------------------------------
    // Playback & Watch State
    // -------------------------------------------------------------------------

    pub async fn playback_info(
        &self,
        user_id: &str,
        item_id: &str,
        max_streaming_bitrate: Option<u64>,
    ) -> Result<PlaybackInfoResponse, CoreError> {
        let mut body = serde_json::json!({
            "UserId": user_id,
            "AutoOpenLiveStream": true,
            "EnableDirectPlay": true,
            "EnableDirectStream": true,
            "EnableTranscoding": true,
        });
        if let Some(br) = max_streaming_bitrate {
            body["MaxStreamingBitrate"] = serde_json::json!(br);
        }
        self.request_json(
            Method::POST,
            &format!("/Items/{item_id}/PlaybackInfo"),
            &[("userId", user_id.to_owned())],
            Some(&body),
        )
        .await
    }

    pub async fn report_playback_start(&self, info: &PlaybackStartInfo) -> Result<(), CoreError> {
        let body = serde_json::to_value(info)?;
        self.request_empty(Method::POST, "/Sessions/Playing", &[], Some(&body))
            .await
    }

    pub async fn report_playback_progress(
        &self,
        info: &PlaybackProgressInfo,
    ) -> Result<(), CoreError> {
        let body = serde_json::to_value(info)?;
        self.request_empty(Method::POST, "/Sessions/Playing/Progress", &[], Some(&body))
            .await
    }

    pub async fn report_playback_stopped(&self, info: &PlaybackStopInfo) -> Result<(), CoreError> {
        let body = serde_json::to_value(info)?;
        self.request_empty(Method::POST, "/Sessions/Playing/Stopped", &[], Some(&body))
            .await
    }

    pub async fn set_played(
        &self,
        user_id: &str,
        item_id: &str,
        played: bool,
    ) -> Result<UserItemDataDto, CoreError> {
        let method = if played { Method::POST } else { Method::DELETE };
        self.request_json(
            method,
            &format!("/Users/{user_id}/PlayedItems/{item_id}"),
            &[],
            None,
        )
        .await
    }

    pub async fn set_favorite(
        &self,
        user_id: &str,
        item_id: &str,
        favorite: bool,
    ) -> Result<UserItemDataDto, CoreError> {
        let method = if favorite {
            Method::POST
        } else {
            Method::DELETE
        };
        self.request_json(
            method,
            &format!("/Users/{user_id}/FavoriteItems/{item_id}"),
            &[],
            None,
        )
        .await
    }

    // -------------------------------------------------------------------------
    // Display Preferences (3-tier settings sync)
    // -------------------------------------------------------------------------

    pub async fn get_display_preferences(
        &self,
        user_id: &str,
    ) -> Result<DisplayPreferencesDto, CoreError> {
        self.request_json(
            Method::GET,
            &format!("/DisplayPreferences/{PREFS_ID}"),
            &[
                ("client", PREFS_ID.to_owned()),
                ("userId", user_id.to_owned()),
            ],
            None,
        )
        .await
    }

    pub async fn update_display_preferences(
        &self,
        user_id: &str,
        prefs: &HashMap<String, String>,
    ) -> Result<(), CoreError> {
        let mut custom = prefs.clone();
        custom.insert("saved".to_owned(), "1".to_owned());
        let body = serde_json::json!({
            "Id": PREFS_ID,
            "Client": PREFS_ID,
            "CustomPrefs": custom,
        });
        self.request_empty(
            Method::POST,
            &format!("/DisplayPreferences/{PREFS_ID}"),
            &[
                ("client", PREFS_ID.to_owned()),
                ("userId", user_id.to_owned()),
            ],
            Some(&body),
        )
        .await
    }

    // -------------------------------------------------------------------------
    // Live TV & EPG
    // -------------------------------------------------------------------------

    pub async fn live_tv_channels(
        &self,
        user_id: &str,
        start_index: u32,
        limit: u32,
    ) -> Result<Vec<LiveTvChannel>, CoreError> {
        #[derive(Deserialize)]
        #[serde(rename_all = "PascalCase")]
        struct Resp {
            #[serde(default)]
            items: Vec<LiveTvChannel>,
        }
        let resp: Resp = self
            .request_json(
                Method::GET,
                "/LiveTv/Channels",
                &[
                    ("userId", user_id.to_owned()),
                    ("StartIndex", start_index.to_string()),
                    ("Limit", limit.to_string()),
                    ("AddCurrentProgram", "false".to_owned()),
                ],
                None,
            )
            .await?;
        Ok(resp.items)
    }

    pub async fn live_tv_programs(
        &self,
        user_id: &str,
        channel_ids: &[String],
        min_end_iso: &str,
        max_start_iso: &str,
    ) -> Result<Vec<LiveTvProgram>, CoreError> {
        #[derive(Deserialize)]
        #[serde(rename_all = "PascalCase")]
        struct Resp {
            #[serde(default)]
            items: Vec<LiveTvProgram>,
        }
        let body = serde_json::json!({
            "UserId": user_id,
            "ChannelIds": channel_ids,
            "MinEndDate": min_end_iso,
            "MaxStartDate": max_start_iso,
            "EnableTotalRecordCount": false,
        });
        let resp: Resp = self
            .request_json(Method::POST, "/LiveTv/Programs", &[], Some(&body))
            .await?;
        Ok(resp.items)
    }

    // -------------------------------------------------------------------------
    // Sports Hub (/Werk/Sports/*)
    // -------------------------------------------------------------------------

    pub async fn sports_hub(
        &self,
        date: Option<&str>,
        competitions: &[String],
    ) -> Result<crate::sports::Hub, CoreError> {
        let mut q = Vec::new();
        if let Some(d) = date
            && !d.is_empty()
        {
            q.push(("date", d.to_owned()));
        }
        if !competitions.is_empty() {
            q.push(("competitions", competitions.join(",")));
        }
        self.request_json(Method::GET, "/Werk/Sports/Hub", &q, None)
            .await
    }

    pub async fn sports_standings(
        &self,
        competition: &str,
    ) -> Result<Vec<crate::sports::StandingGroup>, CoreError> {
        self.request_json(
            Method::GET,
            "/Werk/Sports/Standings",
            &[("competition", competition.to_owned())],
            None,
        )
        .await
    }

    pub async fn sports_match_detail(
        &self,
        event_id: &str,
        competition: &str,
    ) -> Result<crate::sports::MatchDetail, CoreError> {
        self.request_json(
            Method::GET,
            &format!("/Werk/Sports/Match/{event_id}"),
            &[("competition", competition.to_owned())],
            None,
        )
        .await
    }
}

/// Canonical `mergeRows` from `packages/web/src/lib/jellyfin/queries.ts`:
/// deduplicates resume + next-up by `Id` and `SeriesId` and sorts most-recent first.
pub fn merge_continue_watching(
    resume: Vec<BaseItemDto>,
    next_up: Vec<BaseItemDto>,
    now_ms: i64,
) -> Vec<BaseItemDto> {
    let mut seen = HashSet::new();
    let mut merged: Vec<BaseItemDto> = resume
        .into_iter()
        .chain(next_up)
        .filter(|item| {
            let mut keys = Vec::with_capacity(2);
            if !item.id.is_empty() {
                keys.push(item.id.as_str());
            }
            if let Some(sid) = item.series_id.as_deref()
                && !sid.is_empty()
            {
                keys.push(sid);
            }
            if keys.iter().any(|k| seen.contains(*k)) {
                return false;
            }
            for k in keys {
                seen.insert(k.to_owned());
            }
            true
        })
        .collect();

    merged.sort_by_key(|a| std::cmp::Reverse(up_next_at_ms(a, now_ms)));
    merged
}

fn parse_iso_ms(raw: Option<&str>) -> i64 {
    raw.and_then(|s| s.parse::<jiff::Timestamp>().ok())
        .map(|ts| ts.as_millisecond())
        .unwrap_or(0)
}

fn watched_at_ms(item: &BaseItemDto) -> i64 {
    let show_at = item
        .aiostreams
        .as_ref()
        .and_then(|v| v.get("showWatchedAt"))
        .and_then(|v| v.as_str());
    let at = show_at.or_else(|| {
        item.user_data
            .as_ref()
            .and_then(|u| u.last_played_date.as_deref())
    });
    parse_iso_ms(at)
}

fn up_next_at_ms(item: &BaseItemDto, now_ms: i64) -> i64 {
    let watched = watched_at_ms(item);
    if watched == 0 {
        return 0;
    }
    let aired = parse_iso_ms(item.premiere_date.as_deref());
    watched.max(aired.min(now_ms))
}

fn encode_header_component(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for b in input.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn sanitize_latin1_header(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        if (' '..='~').contains(&ch) {
            out.push(ch);
        } else {
            let mut buf = [0u8; 4];
            for b in ch.encode_utf8(&mut buf).bytes() {
                out.push_str(&format!("%{b:02X}"));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use wiremock::matchers::{header_exists, method, path, query_param};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    #[test]
    fn jellyfin_auth_header_and_urls_match_canonical_format() {
        let scheme = "http";
        let base = format!("{scheme}://localhost:8096/jellyfin");
        let client = JellyfinClient::new(&base, "dev-q60t", "Samsung Q60T").unwrap();
        let authed = client.with_token("secret-tok");
        let hdr = authed.authorization_header();
        assert!(hdr.starts_with("MediaBrowser "));
        assert!(hdr.contains("Client=\"Werk Tizen\""));
        assert!(hdr.contains("Device=\"Samsung%20Q60T\""));
        assert!(hdr.contains("DeviceId=\"dev-q60t\""));
        assert!(hdr.contains("Token=\"secret-tok\""));

        let img = authed.image_url("item-1", "Primary", Some("tag9"), 260, 88);
        assert!(img.contains("/Items/item-1/Images/Primary?"));
        assert!(img.contains("maxWidth=260"));
        assert!(img.contains("tag=tag9"));
    }

    #[tokio::test]
    #[ignore = "requires loopback TCP bind (run with -- --ignored outside sandbox)"]
    async fn jellyfin_auth_and_item_detail_use_canonical_endpoints() {
        let server = MockServer::start().await;

        Mock::given(method("POST"))
            .and(path("/Users/AuthenticateByName"))
            .and(header_exists("Authorization"))
            .and(header_exists("X-AIOStreams-Client"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "User": { "Id": "user-42", "Name": "Tulio" },
                "AccessToken": "secret-tok",
                "ServerId": "srv-99"
            })))
            .mount(&server)
            .await;

        Mock::given(method("GET"))
            .and(path("/Items"))
            .and(query_param("Ids", "movie-1"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "Items": [{ "Id": "movie-1", "Name": "Dune: Part Two", "Type": "Movie" }],
                "TotalRecordCount": 1
            })))
            .mount(&server)
            .await;

        let client = JellyfinClient::new(server.uri(), "dev-q60t", "Samsung Q60T").unwrap();
        let auth = client.authenticate_by_name("tulio", "pw").await.unwrap();
        assert_eq!(auth.access_token, "secret-tok");

        let authed = client.with_token(auth.access_token);
        assert!(
            authed
                .authorization_header()
                .contains("Token=\"secret-tok\"")
        );

        let item = authed.item_detail(&auth.user.id, "movie-1").await.unwrap();
        assert_eq!(item.name.as_deref(), Some("Dune: Part Two"));
    }

    #[test]
    fn merge_continue_watching_dedupes_series_and_sorts_desc() {
        let ep1 = BaseItemDto {
            id: "ep-1".into(),
            series_id: Some("show-a".into()),
            user_data: Some(UserItemDataDto {
                last_played_date: Some("2026-12-20T10:00:00Z".into()),
                ..Default::default()
            }),
            ..Default::default()
        };
        let ep1_next = BaseItemDto {
            id: "ep-2".into(),
            series_id: Some("show-a".into()),
            ..Default::default()
        };
        let movie = BaseItemDto {
            id: "mov-1".into(),
            user_data: Some(UserItemDataDto {
                last_played_date: Some("2026-12-20T12:00:00Z".into()),
                ..Default::default()
            }),
            ..Default::default()
        };
        let now = "2026-12-20T13:00:00Z"
            .parse::<jiff::Timestamp>()
            .unwrap()
            .as_millisecond();
        let merged = merge_continue_watching(vec![ep1, movie], vec![ep1_next], now);
        assert_eq!(merged.len(), 2);
        assert_eq!(merged[0].id, "mov-1");
        assert_eq!(merged[1].id, "ep-1");
    }
}
