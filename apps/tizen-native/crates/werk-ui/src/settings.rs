//! The web app's settings: its keys and defaults (`web-keys.json`, generated
//! from `lib/settings`), kept here as the web keeps them: the account's on the
//! server's preferences document, the device's on the TV.

use std::collections::HashMap;
use std::sync::OnceLock;

use serde::Deserialize;
use serde_json::{Value, json};
use werk_core::jellyfin::Client;
use werk_storage::WerkStorage;

const KEYS: &str = include_str!("../../werk-core/tests/web-keys.json");
/// The web app's preferences document.
const DOC: &str = "aiostreams-web";

#[derive(Deserialize)]
pub struct Key {
    pub key: String,
    pub kind: String,
    pub default: String,
}

#[derive(Deserialize)]
struct File {
    keys: Vec<Key>,
}

fn keys() -> &'static HashMap<String, Key> {
    static ALL: OnceLock<HashMap<String, Key>> = OnceLock::new();
    ALL.get_or_init(|| {
        serde_json::from_str::<File>(KEYS)
            .map(|f| f.keys.into_iter().map(|k| (k.key.clone(), k)).collect())
            .unwrap_or_default()
    })
}

fn synced(key: &str) -> bool {
    keys().get(key).is_some_and(|k| k.kind == "synced")
}

fn scope(key: &str, user: &str) -> String {
    if synced(key) {
        format!("prefs:{user}")
    } else {
        "device".into()
    }
}

/// Everyone's document, as it was last brought down.
const EVERYONE: &str = "everyone";

/// The key everyone's document keeps a setting under: a device's is a default.
fn shared_key(key: &str) -> String {
    if synced(key) {
        key.to_owned()
    } else {
        format!("d:{key}")
    }
}

/// The value in force: what was chosen, everyone's default, or the web app's.
pub fn get(store: &WerkStorage, user: &str, key: &str) -> String {
    let kept = |scope: &str, key: &str| {
        let value = store.get_setting(scope, key).ok().flatten();
        value.filter(|v| !v.is_empty())
    };
    kept(&scope(key, user), key)
        .or_else(|| kept(EVERYONE, &shared_key(key)))
        .filter(|v| v != "~")
        .unwrap_or_else(|| {
            keys().get(key).map_or_else(
                // The TV app's own, which the web keeps elsewhere.
                || match key {
                    "werk-theme" => "system".into(),
                    "werk-preset" => "Werk".into(),
                    "werk-sound" => "on".into(),
                    _ => String::new(),
                },
                |k| k.default.clone(),
            )
        })
}

pub fn on(store: &WerkStorage, user: &str, key: &str) -> bool {
    get(store, user, key) == "true"
}

/// A setting that holds several values. Kept empty, it holds none, not the
/// default.
pub fn list(store: &WerkStorage, user: &str, key: &str) -> Vec<String> {
    let kept = store.get_setting(&scope(key, user), key).ok().flatten();
    match kept {
        Some(value) if value.is_empty() => return Vec::new(),
        _ => get(store, user, key),
    }
    .split(',')
    .filter(|s| !s.is_empty())
    .map(str::to_owned)
    .collect()
}

pub fn set(store: &WerkStorage, user: &str, key: &str, value: &str) {
    let now = jiff::Timestamp::now().as_second();
    let _ = store.set_setting(&scope(key, user), key, value, now);
}

/// Sends one of the account's settings, already `set` here, to the server.
pub async fn save(client: Client, store: std::sync::Arc<WerkStorage>, key: String) {
    if !synced(&key) {
        return;
    }
    // Each sends what is kept by its turn: a slow save can't put an older
    // value over a newer one.
    let _turn = ORDER.lock().await;
    let user = client.user();
    let Some(value) = store.get_setting(&scope(&key, &user), &key).ok().flatten() else {
        return;
    };
    send(&client, user, key, value).await;
}

/// One write of a preferences document at a time.
static ORDER: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// Writes one key into a user's preferences document, keeping the rest.
async fn send(client: &Client, user: String, key: String, value: String) {
    // The write replaces the document, so without it nothing is written.
    let Some(mut prefs) = document(client, &user).await else {
        return;
    };
    prefs.insert(key, Value::String(value));
    write(client, user, prefs).await;
}

async fn write(client: &Client, user: String, mut prefs: Document) {
    prefs.insert("saved".into(), "1".into());
    let path = format!("/DisplayPreferences/{DOC}");
    let query = [("client", DOC.to_owned()), ("userId", user)];
    let url = client.url(&path, &query);
    let request = client
        .http()
        .post(url)
        .header("Authorization", client.authorization())
        .json(&json!({ "Id": DOC, "Client": DOC, "CustomPrefs": prefs }));
    let _ = request.send().await;
}

/// Brings the account's settings down from the server. One reset elsewhere is
/// reset here; an account with nothing saved takes this TV's.
pub async fn pull(client: Client, store: std::sync::Arc<WerkStorage>) {
    let user = client.user();
    let turn = ORDER.lock().await;
    let Some(theirs) = document(&client, &user).await else {
        return;
    };
    let mine = format!("prefs:{user}");
    if theirs.contains_key("saved") {
        for key in keys().keys().filter(|k| synced(k)) {
            match theirs.get(key).and_then(Value::as_str) {
                Some(value) if !value.is_empty() => set(&store, &user, key, value),
                _ => {
                    // Kept empty on purpose is a list emptied on this TV.
                    let kept = store.get_setting(&mine, key).ok().flatten();
                    if kept.is_some_and(|v| !v.is_empty()) {
                        let _ = store.delete_setting(&mine, key);
                    }
                }
            }
        }
    } else {
        let here: Document = keys()
            .keys()
            .filter(|k| synced(k))
            .filter_map(|k| {
                Some((
                    k.clone(),
                    store.get_setting(&mine, k).ok().flatten()?.into(),
                ))
            })
            .collect();
        if !here.is_empty() {
            write(&client, user.clone(), here).await;
        }
    }
    drop(turn);
    let me: Value = client.get("/Users/Me", &[]).await.unwrap_or_default();
    if let Some(everyone) = me["aiostreams"]["everyone"].as_str() {
        let now = jiff::Timestamp::now().as_second();
        for (key, value) in document(&client, everyone).await.unwrap_or_default() {
            if let Some(value) = value.as_str() {
                let _ = store.set_setting(EVERYONE, &key, value, now);
            }
        }
    }
}

/// Whether `key` is one a profile can be given, or everyone as a default.
pub fn layered(key: &str, everyone: bool) -> bool {
    synced(key) || (everyone && keys().get(key).is_some_and(|k| k.kind == "device"))
}

/// What another profile's settings (or everyone's) hold for `key`.
pub fn get_for(store: &WerkStorage, target: &str, everyone: bool, key: &str) -> String {
    let stored = if everyone {
        shared_key(key)
    } else {
        key.to_owned()
    };
    let kept = |scope: &str, key: &str| {
        let value = store.get_setting(scope, key).ok().flatten();
        value.filter(|v| !v.is_empty())
    };
    kept(&format!("prefs:{target}"), &stored)
        .or_else(|| {
            (!everyone)
                .then(|| kept(EVERYONE, &shared_key(key)))
                .flatten()
        })
        .filter(|v| v != "~")
        .unwrap_or_else(|| {
            keys()
                .get(key)
                .map_or_else(String::new, |k| k.default.clone())
        })
}

/// Keeps a setting of another profile's, or everyone's, and sends it.
pub async fn save_for(
    client: Client,
    store: std::sync::Arc<WerkStorage>,
    target: String,
    everyone: bool,
    key: String,
    value: String,
) {
    let stored = if everyone { shared_key(&key) } else { key };
    let now = jiff::Timestamp::now().as_second();
    let _ = store.set_setting(&format!("prefs:{target}"), &stored, &value, now);
    if everyone {
        let _ = store.set_setting(EVERYONE, &stored, &value, now);
    }
    let _turn = ORDER.lock().await;
    send(&client, target, stored, value).await;
}

/// Brings another profile's settings, or everyone's, down.
pub async fn pull_for(client: Client, store: std::sync::Arc<WerkStorage>, target: String) {
    let now = jiff::Timestamp::now().as_second();
    for (key, value) in document(&client, &target).await.unwrap_or_default() {
        let Some(value) = value.as_str() else {
            continue;
        };
        let _ = store.set_setting(&format!("prefs:{target}"), &key, value, now);
    }
}

type Document = serde_json::Map<String, Value>;

/// A user's preferences, or `None` when they couldn't be read.
async fn document(client: &Client, user: &str) -> Option<Document> {
    let path = format!("/DisplayPreferences/{DOC}");
    let query = [("client", DOC.to_owned()), ("userId", user.to_owned())];
    let doc: Value = client.get(&path, &query).await.ok()?;
    Some(doc["CustomPrefs"].as_object().cloned().unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pick(kind: &str) -> &'static str {
        keys()
            .values()
            .find(|k| k.kind == kind && !k.default.is_empty())
            .map(|k| k.key.as_str())
            .expect("a key of the kind")
    }

    #[test]
    fn a_setting_is_the_accounts_or_the_devices_and_falls_back_to_the_default() {
        let store = WerkStorage::open_in_memory().unwrap();
        let (mine, device) = (pick("synced"), pick("device"));
        assert_eq!(get(&store, "a", mine), keys()[mine].default);
        set(&store, "a", mine, "chosen");
        assert_eq!(get(&store, "a", mine), "chosen");
        assert_eq!(get(&store, "b", mine), keys()[mine].default);
        set(&store, "a", device, "here");
        assert_eq!(get(&store, "b", device), "here");

        assert_eq!(get(&store, "a", "werk-theme"), "system");
        assert_eq!(get(&store, "a", "werk-preset"), "Werk");
        assert_eq!(get(&store, "a", "werk-sound"), "on");
        assert_eq!(get(&store, "a", "no-such-key"), "");
        set(&store, "a", "werk-sound", "true");
        assert!(on(&store, "a", "werk-sound"));
    }

    #[test]
    fn a_list_kept_empty_holds_nothing() {
        let store = WerkStorage::open_in_memory().unwrap();
        set(&store, "a", "picked", "x,,y");
        assert_eq!(list(&store, "a", "picked"), ["x", "y"]);
        set(&store, "a", "picked", "");
        assert!(list(&store, "a", "picked").is_empty());
    }

    #[test]
    fn another_profile_reads_its_own_then_everyones_then_the_default() {
        let store = WerkStorage::open_in_memory().unwrap();
        let (mine, device) = (pick("synced"), pick("device"));
        assert!(layered(mine, false) && layered(mine, true));
        assert!(layered(device, true) && !layered(device, false));

        assert_eq!(get_for(&store, "kid", false, mine), keys()[mine].default);
        store.set_setting(EVERYONE, mine, "all", 1).unwrap();
        assert_eq!(get_for(&store, "kid", false, mine), "all");
        set(&store, "kid", mine, "theirs");
        assert_eq!(get_for(&store, "kid", false, mine), "theirs");
        // Put back to the default by hand.
        set(&store, "kid", mine, "~");
        assert_eq!(get_for(&store, "kid", false, mine), keys()[mine].default);

        store
            .set_setting("prefs:root", &shared_key(device), "house", 1)
            .unwrap();
        assert_eq!(get_for(&store, "root", true, device), "house");
        assert_eq!(get_for(&store, "root", true, "no-such-key"), "");
    }

    #[test]
    fn a_document_that_cannot_be_read_is_not_written_over() {
        let runtime = tokio::runtime::Runtime::new().expect("runtime");
        runtime.block_on(async {
            use wiremock::matchers::method;
            use wiremock::{Mock, MockServer, ResponseTemplate};

            let server = MockServer::start().await;
            Mock::given(method("GET"))
                .respond_with(ResponseTemplate::new(500))
                .mount(&server)
                .await;
            let client = Client::new(
                werk_core::build_http_client("test").expect("client"),
                server.uri(),
                werk_core::jellyfin::client::Device {
                    name: "tv".into(),
                    id: "d".into(),
                    version: "1".into(),
                },
            )
            .signed_in("t", "a");
            let store = std::sync::Arc::new(WerkStorage::open_in_memory().unwrap());
            let mine = pick("synced").to_owned();
            set(&store, "a", &mine, "chosen");
            save(client.clone(), store.clone(), mine.clone()).await;
            pull(client, store.clone()).await;
            let asked = server.received_requests().await.expect("requests");
            assert!(asked.iter().all(|r| r.method.as_str() == "GET"));
            assert_eq!(get(&store, "a", &mine), "chosen");
        });
    }
}
