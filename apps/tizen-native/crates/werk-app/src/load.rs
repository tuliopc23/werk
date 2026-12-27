//! Fetches what a screen shows, off the UI thread: first what the last run
//! kept, then what the server says now.

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use serde_json::Value;
use tokio::sync::Semaphore;
use tokio::task::{AbortHandle, JoinSet};
use werk_core::home::{
    Prefs, RowSource, RowSpec, ServerInfo, cached_views, fetch_views, hero_items, hero_sources,
    merge_rows, rows,
};
use werk_core::jellyfin::{Client, Item};
use werk_core::{CoreError, ResponseCache};
use werk_storage::images::{DecodedRgba, Fit, decode};
use werk_storage::{CacheCategory, WerkStorage};

/// Pictures downloaded and decoded at once: a TV has four slow cores, one of
/// which draws, and tight RAM during concurrent decodes.
#[cfg(target_os = "linux")]
const PICTURES_AT_ONCE: usize = 2;
#[cfg(not(target_os = "linux"))]
const PICTURES_AT_ONCE: usize = 3;
/// The hero's art is fetched apart from the cards', so it never waits behind a row.
#[cfg(target_os = "linux")]
const HERO_PICTURES_AT_ONCE: usize = 1;
#[cfg(not(target_os = "linux"))]
const HERO_PICTURES_AT_ONCE: usize = 2;
/// Pictures waiting their turn; past this the oldest have scrolled far away.
const PICTURES_WAITING: usize = 64;

/// Pictures waiting to be fetched, the last asked for first.
struct Lane {
    turns: Semaphore,
    waiting: Mutex<VecDeque<(String, Fit)>>,
}

impl Lane {
    fn new(at_once: usize) -> Arc<Lane> {
        Arc::new(Lane {
            turns: Semaphore::new(at_once),
            waiting: Mutex::default(),
        })
    }

    fn waiting(&self) -> std::sync::MutexGuard<'_, VecDeque<(String, Fit)>> {
        self.waiting.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Adds one, giving back the one that no longer fits.
    fn push(&self, url: String, fit: Fit) -> Option<String> {
        let mut waiting = self.waiting();
        waiting.push_front((url, fit));
        (waiting.len() > PICTURES_WAITING)
            .then(|| waiting.pop_back())
            .flatten()
            .map(|(url, _)| url)
    }

    fn next(&self) -> Option<(String, Fit)> {
        self.waiting().pop_front()
    }
}

#[derive(Debug)]
pub enum Msg {
    Server(ServerInfo),
    /// The signed-in user's name.
    Account(String),
    Rows(Vec<RowSpec>),
    Items {
        row: String,
        items: Vec<Item>,
    },
    Hero(Vec<Item>),
    Detail(Box<Item>),
    /// `None` when it couldn't be had.
    Picture {
        url: String,
        picture: Option<DecodedRgba>,
    },
    /// Never fetched: it may be asked for again.
    Dropped(String),
    /// Another device asks for something.
    Remote(werk_core::remote::Remote),
    /// What a watch party's relay socket did.
    Party(crate::party::Wire),
    /// What to start for everyone in the party.
    PartyPlay {
        items: Vec<werk_core::party::session::PartyItem>,
        start_ms: i64,
    },
    /// The title a party plays, as this server has it: the item and version
    /// to open, or why it can't be.
    PartyFound {
        playlist_item_id: String,
        found: Result<(String, String), String>,
    },
    /// The account's settings are down, and whether the server has Live TV.
    Synced(Option<bool>),
    /// The server no longer takes the session's token.
    Expired,
    /// From one session's loads, so that a later one can tell it apart.
    Of(u64, Box<Msg>),
    /// The server has more than one person to pick from.
    AskWho,
    /// The server didn't answer; what is shown is from before.
    Offline(String),
    /// What a page asked `Loader::spawn` for, for the page with `token`.
    Page {
        token: u64,
        data: Box<dyn std::any::Any + Send>,
    },
}

/// Takes messages to the UI thread.
pub type Post = Arc<dyn Fn(Msg) + Send + Sync>;

fn now_secs() -> i64 {
    jiff::Timestamp::now().as_second()
}

/// Whether today's first start has already been had, noting this one: the full
/// start motion and its chime play once a day.
pub fn intro_seen(store: &WerkStorage) -> bool {
    let today = jiff::Zoned::now().date().to_string();
    let seen = store
        .get_setting("app", "intro-day")
        .ok()
        .flatten()
        .as_deref()
        == Some(&today);
    let _ = store.set_setting("app", "intro-day", &today, now_secs());
    seen
}

/// Which part of the cache an answer counts to, by its address.
fn category(url: &str) -> CacheCategory {
    let has = |part: &str| url.contains(part);
    if has("searchTerm=") {
        CacheCategory::Search
    } else if has("IsPlayed") {
        CacheCategory::History
    } else if has("/Items/Latest") || has("/Resume") || has("/NextUp") {
        CacheCategory::Home
    } else if has("/Items") || has("/Shows/") || has("/Persons") {
        CacheCategory::Titles
    } else if has("/Users") || has("/DisplayPreferences") || has("/System/") {
        CacheCategory::Account
    } else {
        CacheCategory::Home
    }
}

/// Keeps server answers on disk.
pub struct Answers(pub Arc<WerkStorage>);

impl ResponseCache for Answers {
    fn get(&self, key: &str) -> Option<Vec<u8>> {
        Some(self.0.get_l2_entry(key, now_secs()).ok()??.payload)
    }

    fn put(&self, key: &str, body: &[u8]) {
        self.put_with_etag(key, body, None);
    }

    fn get_with_etag(&self, key: &str) -> Option<(Vec<u8>, Option<String>)> {
        let entry = self.0.get_l2_entry(key, now_secs()).ok()??;
        Some((entry.payload, entry.etag))
    }

    fn put_with_etag(&self, key: &str, body: &[u8], etag: Option<&str>) {
        // A full or failing disk only costs the next start its head start.
        // Keys are "user|address".
        let (user, url) = key.split_once('|').unwrap_or(("", key));
        let _ = self.0.put_l2_zstd_with_etag(
            key,
            category(url),
            user,
            "application/json",
            etag,
            body,
            now_secs(),
        );
    }
}

/// Coalesces concurrent image downloads for the same `base_url` (e.g. poster + `#wash`).
type InFlightImage = tokio::sync::watch::Receiver<Option<Option<Arc<[u8]>>>>;
type InFlightMap = Mutex<HashMap<String, InFlightImage>>;

/// Ensures a singleflight entry is always removed even if the leader task is aborted.
struct InFlightGuard {
    map: Arc<InFlightMap>,
    key: String,
}

impl Drop for InFlightGuard {
    fn drop(&mut self) {
        self.map
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&self.key);
    }
}

#[derive(Clone)]
pub struct Loader {
    runtime: tokio::runtime::Handle,
    client: Client,
    store: Arc<WerkStorage>,
    post: Post,
    pictures: Arc<Lane>,
    hero_pictures: Arc<Lane>,
    inflight_pictures: Arc<InFlightMap>,
    /// Tasks still running.
    busy: Arc<AtomicUsize>,
    /// Channels showing what is being watched, the chosen one first.
    backups: Arc<Mutex<Vec<String>>>,
    /// The channel last tuned and the one before it.
    tuned: Arc<Mutex<[String; 2]>>,
    /// Which session this loader is for, and what it has running.
    session: u64,
    running: Arc<Mutex<Vec<AbortHandle>>>,
}

impl Loader {
    pub fn new(
        runtime: tokio::runtime::Handle,
        client: Client,
        store: Arc<WerkStorage>,
        post: Post,
    ) -> Self {
        let client = client.with_cache(Arc::new(Answers(store.clone())));
        Loader {
            runtime,
            client,
            store,
            post,
            pictures: Lane::new(PICTURES_AT_ONCE),
            hero_pictures: Lane::new(HERO_PICTURES_AT_ONCE),
            inflight_pictures: Arc::default(),
            busy: Arc::default(),
            backups: Arc::default(),
            tuned: Arc::default(),
            session: 0,
            running: Arc::default(),
        }
    }

    pub fn client(&self) -> &Client {
        &self.client
    }

    /// Listens for what other devices send, until the handle is aborted.
    pub fn remote(&self) -> tokio::task::AbortHandle {
        let task = crate::remote::listen(self.client.clone(), self.post.clone());
        self.runtime.spawn(task).abort_handle()
    }

    /// A socket to a watch party's relay, which posts what it hears.
    pub fn party(&self, base: &str) -> crate::party::Link {
        let this = self.clone();
        crate::party::connect(&self.runtime, base, move |wire| this.send(Msg::Party(wire)))
    }

    /// Runs `work` off the UI thread and posts what it comes to.
    pub fn message(&self, work: impl Future<Output = Msg> + Send + 'static) {
        let this = self.clone();
        self.task(async move {
            let msg = work.await;
            this.send(msg);
        });
    }

    /// The same loader for another session. What the old one had running is
    /// stopped, and anything it already sent is dropped by `ours`.
    pub fn with_client(&self, client: Client) -> Loader {
        for task in self.running().drain(..) {
            task.abort();
        }
        Loader {
            client: client.with_cache(Arc::new(Answers(self.store.clone()))),
            session: self.session + 1,
            busy: Arc::default(),
            running: Arc::default(),
            backups: Arc::default(),
            tuned: Arc::default(),
            pictures: Lane::new(PICTURES_AT_ONCE),
            hero_pictures: Lane::new(HERO_PICTURES_AT_ONCE),
            inflight_pictures: Arc::default(),
            ..self.clone()
        }
    }

    /// Holds the channels to fall back on, `chosen` first, then the rest as
    /// listed. An empty list forgets them.
    pub fn set_backups(&self, chosen: &str, all: &[String]) {
        let others = all.iter().filter(|id| *id != chosen);
        *self.backups() = if all.is_empty() {
            Vec::new()
        } else {
            std::iter::once(&chosen.to_owned())
                .chain(others)
                .cloned()
                .collect()
        };
    }

    /// The channel to try after `id`, if it is one of those held.
    pub fn backup_after(&self, id: &str) -> Option<String> {
        let held = self.backups();
        let at = held.iter().position(|held| held == id)?;
        held.get(at + 1).cloned()
    }

    fn backups(&self) -> std::sync::MutexGuard<'_, Vec<String>> {
        self.backups.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Remembers the channel now on. A backup feed counts as the channel it
    /// stands in for.
    pub fn tune(&self, id: &str) {
        let backups = self.backups.lock().unwrap_or_else(PoisonError::into_inner);
        let listed = |id: &str| backups.iter().any(|b| b == id);
        let mut tuned = self.tuned.lock().unwrap_or_else(PoisonError::into_inner);
        if listed(id) && listed(&tuned[0]) {
            tuned[0] = id.to_owned();
        } else if tuned[0] != id {
            tuned[1] = std::mem::replace(&mut tuned[0], id.to_owned());
        }
    }

    /// The channel that was on before this one.
    pub fn tuned_before(&self) -> Option<String> {
        let tuned = self.tuned.lock().unwrap_or_else(PoisonError::into_inner);
        Some(tuned[1].clone()).filter(|id| !id.is_empty())
    }

    fn running(&self) -> std::sync::MutexGuard<'_, Vec<AbortHandle>> {
        // A list is whole whatever happened to the thread that held it.
        self.running.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Sends a message to the UI thread as this session's.
    fn send(&self, msg: Msg) {
        (self.post)(Msg::Of(self.session, Box::new(msg)));
    }

    /// What `msg` says, unless it is from a session that is over.
    pub fn ours(&self, msg: Msg) -> Option<Msg> {
        match msg {
            Msg::Of(session, inner) => (session == self.session).then_some(*inner),
            other => Some(other),
        }
    }

    pub fn store(&self) -> &Arc<WerkStorage> {
        &self.store
    }

    pub fn runtime(&self) -> &tokio::runtime::Handle {
        &self.runtime
    }

    /// Whether anything asked for is still on its way. What a task posts is
    /// posted before it stops counting.
    pub fn busy(&self) -> bool {
        self.busy.load(Ordering::SeqCst) > 0
    }

    fn task(&self, work: impl Future<Output = ()> + Send + 'static) {
        struct Running(Arc<AtomicUsize>);
        impl Drop for Running {
            fn drop(&mut self) {
                self.0.fetch_sub(1, Ordering::SeqCst);
            }
        }
        self.busy.fetch_add(1, Ordering::SeqCst);
        let running = Running(self.busy.clone());
        let task = self.runtime.spawn(async move {
            let _running = running;
            work.await;
        });
        let mut held = self.running();
        held.retain(|t| !t.is_finished());
        held.push(task.abort_handle());
    }

    /// Runs `work` off the UI thread and hands what it returns to the page
    /// that has `token`, as `Msg::Page`. The page takes it with `page_data`.
    pub fn spawn<T, F>(&self, token: u64, work: F)
    where
        T: Send + 'static,
        F: Future<Output = T> + Send + 'static,
    {
        let this = self.clone();
        self.task(async move {
            let data = work.await;
            this.send(Msg::Page {
                token,
                data: Box::new(data),
            });
        });
    }

    /// As `spawn`, but first with what `kept` reads from disk, if anything.
    /// One task, so the kept answer can never arrive after the fresh one.
    pub fn spawn_kept<T, F>(
        &self,
        token: u64,
        kept: impl FnOnce() -> Option<T> + Send + 'static,
        fresh: F,
    ) where
        T: Send + 'static,
        F: Future<Output = T> + Send + 'static,
    {
        let this = self.clone();
        self.task(async move {
            let post = |data: T| {
                this.send(Msg::Page {
                    token,
                    data: Box::new(data),
                });
            };
            if let Ok(Some(data)) = tokio::task::spawn_blocking(kept).await {
                post(data);
            }
            post(fresh.await);
        });
    }

    /// Hands a message to the UI thread from work of a page's own.
    pub fn poster(&self) -> Post {
        self.post.clone()
    }

    pub fn home(&self, prefs: Prefs) {
        let this = self.clone();
        self.task(async move {
            let kept_this = this.clone();
            let kept_prefs = prefs.clone();
            let _ = tokio::task::spawn_blocking(move || kept_this.kept_home(&kept_prefs)).await;
            if let Err(error) = this.fresh_home(&prefs).await {
                this.send(Msg::Offline(error.to_string()));
            }
        });
    }

    /// Asks, as the app opens, whether there is anyone to choose between.
    pub fn ask_who(&self) {
        let this = self.clone();
        self.task(async move {
            let users = this
                .client
                .get::<Vec<Value>>("/AIOStreams/Users", &[])
                .await;
            if users.is_ok_and(|u| u.len() > 1) {
                this.send(Msg::AskWho);
            }
        });
    }

    /// The home screen as the last run left it.
    fn kept_home(&self, prefs: &Prefs) {
        let server = self
            .client
            .cached::<Value>("/System/Info/Public", &[])
            .map(|info| ServerInfo::from_public(&info))
            .unwrap_or_default();
        if let Some(name) = self
            .client
            .cached::<Value>("/Users/Me", &[])
            .and_then(|me| me["Name"].as_str().map(str::to_owned))
        {
            self.send(Msg::Account(name));
        }
        let Some(views) = cached_views(&self.client) else {
            return;
        };
        let specs = rows(&views, &server, prefs);
        self.send(Msg::Server(server.clone()));
        self.send(Msg::Rows(specs.clone()));
        let mut lists = HashMap::new();
        for spec in &specs {
            let Some(mut items) = spec.cached(&self.client) else {
                continue;
            };
            if spec.source == RowSource::Resume && prefs.merge_next_up {
                let next = RowSpec::next_up().cached(&self.client).unwrap_or_default();
                items = merge_rows(&items, &next, jiff::Timestamp::now().as_millisecond());
            }
            lists.insert(spec.id.clone(), items.clone());
            self.send(Msg::Items {
                row: spec.id.clone(),
                items,
            });
        }
        let sources = hero_sources(&views, &server, prefs);
        self.post_hero(&sources, &lists);
    }

    async fn fresh_home(&self, prefs: &Prefs) -> Result<(), CoreError> {
        // Run all three startup calls concurrently instead of a 3-hop sequential waterfall.
        let (info, me, views) = tokio::try_join!(
            self.client.get::<Value>("/System/Info/Public", &[]),
            self.client.get::<Value>("/Users/Me", &[]),
            fetch_views(&self.client),
        )?;
        let server = ServerInfo::from_public(&info);
        self.send(Msg::Server(server.clone()));
        if let Some(name) = me["Name"].as_str() {
            self.send(Msg::Account(name.to_owned()));
        }
        let specs = rows(&views, &server, prefs);
        self.send(Msg::Rows(specs.clone()));

        let mut fetches = JoinSet::new();
        for spec in specs {
            let this = self.clone();
            let merge = prefs.merge_next_up;
            fetches.spawn(async move {
                let items = this.row_items(&spec, merge).await;
                (spec.id, items)
            });
        }
        let sources = hero_sources(&views, &server, prefs);
        let mut lists = HashMap::new();
        while let Some(joined) = fetches.join_next().await {
            let Ok((row, items)) = joined else {
                continue;
            };
            // A row that fails leaves the screen; the others stand.
            let items = items.unwrap_or_default();
            lists.insert(row.clone(), items.clone());
            self.send(Msg::Items { row, items });
        }
        self.post_hero(&sources, &lists);
        Ok(())
    }

    async fn row_items(&self, spec: &RowSpec, merge_next_up: bool) -> Result<Vec<Item>, CoreError> {
        if spec.source != RowSource::Resume || !merge_next_up {
            return spec.fetch(&self.client).await;
        }
        let next_up = RowSpec::next_up();
        let (items, next) = tokio::join!(spec.fetch(&self.client), next_up.fetch(&self.client),);
        let items = items?;
        let next = next.unwrap_or_default();
        Ok(merge_rows(
            &items,
            &next,
            jiff::Timestamp::now().as_millisecond(),
        ))
    }

    fn post_hero(&self, sources: &[String], lists: &HashMap<String, Vec<Item>>) {
        let picked: Vec<&[Item]> = sources
            .iter()
            .filter_map(|s| lists.get(s).map(Vec::as_slice))
            .collect();
        let items = hero_items(&picked);
        if !items.is_empty() {
            self.send(Msg::Hero(items));
        }
    }

    /// A title in full, for the hero.
    pub fn detail(&self, id: String) {
        let this = self.clone();
        self.task(async move {
            let client = this.client.clone();
            let kept_id = id.clone();
            if let Ok(Some(item)) =
                tokio::task::spawn_blocking(move || client.kept_title(&kept_id)).await
            {
                this.send(Msg::Detail(Box::new(item)));
            }
            if let Ok(item) = this.client.title(&id).await {
                this.send(Msg::Detail(Box::new(item)));
            }
        });
    }

    pub fn picture(&self, url: String, fit: Fit) {
        self.fetch_picture(url, fit, self.pictures.clone());
    }

    pub fn hero_picture(&self, url: String, fit: Fit) {
        self.fetch_picture(url, fit, self.hero_pictures.clone());
    }

    fn fetch_picture(&self, url: String, fit: Fit, lane: Arc<Lane>) {
        if let Some(dropped) = lane.push(url, fit) {
            self.send(Msg::Dropped(dropped));
        }
        let this = self.clone();
        self.task(async move {
            let Ok(_turn) = lane.turns.acquire().await else {
                return;
            };
            // Whichever was asked for last, not the one that made this task.
            let Some((url, fit)) = lane.next() else {
                return;
            };
            // Strip `#wash` or similar local fragments so the same artwork shares
            // one L2 SQLite entry and is never downloaded twice.
            let base_url = url.split('#').next().unwrap_or(&url).to_owned();
            let key = format!("picture|{base_url}");
            // Single `spawn_blocking` hop for L2 cache hit + decode (cuts threadpool hops in half).
            let store = this.store.clone();
            let read_key = key.clone();
            let cached_decode = tokio::task::spawn_blocking(move || {
                let entry = store.get_l2_entry(&read_key, now_secs()).ok().flatten()?;
                Some(decode(&entry.payload, fit).ok())
            })
            .await
            .ok()
            .flatten();
            let picture = match cached_decode {
                Some(decoded) => decoded,
                None => {
                    // Singleflight: if another task is already downloading `base_url`,
                    // await its result instead of issuing a duplicate HTTP download.
                    let existing = {
                        let mut map = this
                            .inflight_pictures
                            .lock()
                            .unwrap_or_else(PoisonError::into_inner);
                        if let Some(rx) = map.get(&base_url) {
                            Err(rx.clone())
                        } else {
                            let (tx, rx) = tokio::sync::watch::channel(None);
                            map.insert(base_url.clone(), rx);
                            Ok(tx)
                        }
                    };
                    let bytes: Option<Arc<[u8]>> = match existing {
                        Err(mut rx) => {
                            let _ = rx.wait_for(|v| v.is_some()).await;
                            rx.borrow().clone().flatten()
                        }
                        Ok(tx) => {
                            let _guard = InFlightGuard {
                                map: Arc::clone(&this.inflight_pictures),
                                key: base_url.clone(),
                            };
                            let fetched: Option<Arc<[u8]>> =
                                this.client.bytes(&base_url).await.ok().map(Arc::from);
                            if let Some(bytes) = &fetched {
                                let store = this.store.clone();
                                let write_bytes = Arc::clone(bytes);
                                tokio::task::spawn_blocking(move || {
                                    let _ = store.put_l2_zstd_with_etag(
                                        &key,
                                        CacheCategory::Artwork,
                                        "",
                                        "image",
                                        None,
                                        &write_bytes,
                                        now_secs(),
                                    );
                                });
                            }
                            let _ = tx.send(Some(fetched.clone()));
                            fetched
                        }
                    };
                    match bytes {
                        Some(bytes) => {
                            tokio::task::spawn_blocking(move || decode(&bytes, fit).ok())
                                .await
                                .ok()
                                .flatten()
                        }
                        None => None,
                    }
                }
            };
            this.send(Msg::Picture { url, picture });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_are_filed_by_what_they_are() {
        for (url, want) in [
            ("http://s/Items?searchTerm=a", CacheCategory::Search),
            ("http://s/Items?filters=IsPlayed", CacheCategory::History),
            ("http://s/UserItems/Resume", CacheCategory::Home),
            ("http://s/Items/abc", CacheCategory::Titles),
            ("http://s/Users/Me", CacheCategory::Account),
            ("http://s/LiveTv/Channels", CacheCategory::Home),
        ] {
            assert_eq!(category(url), want, "{url}");
        }
    }

    #[tokio::test]
    async fn a_session_that_is_over_says_nothing_more() {
        let device = werk_core::jellyfin::Device {
            name: "t".into(),
            id: "d".into(),
            version: "0".into(),
        };
        let http = werk_core::build_http_client("test").expect("client");
        let client = Client::new(http, "http://127.0.0.1:9", device);
        let store = Arc::new(WerkStorage::open_in_memory().expect("store"));
        let (send, mut got) = tokio::sync::mpsc::unbounded_channel();
        let post: Post = Arc::new(move |msg| {
            let _ = send.send(msg);
        });
        let first = Loader::new(
            tokio::runtime::Handle::current(),
            client.clone(),
            store,
            post,
        );
        first.spawn(1, async {});
        let early = got.recv().await.expect("posted");
        first.spawn(2, std::future::pending::<()>());
        let second = first.with_client(client);
        assert!(second.ours(early).is_none(), "the old session's answer");
        second.spawn(3, async {});
        let late = got.recv().await.expect("posted");
        assert!(matches!(
            second.ours(late),
            Some(Msg::Page { token: 3, .. })
        ));
        tokio::task::yield_now().await;
        assert!(!second.busy(), "the old session's work was stopped");
    }

    #[test]
    fn the_newest_picture_goes_first_and_the_oldest_gives_way() {
        let lane = Lane::new(1);
        let fit = Fit::Cover {
            width: 1,
            height: 1,
            radius: 0,
            top: false,
        };
        for i in 0..PICTURES_WAITING {
            assert_eq!(lane.push(i.to_string(), fit), None);
        }
        assert_eq!(lane.push("new".into(), fit), Some("0".into()));
        assert_eq!(lane.next().map(|(url, _)| url), Some("new".into()));
    }
}
