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

/// The value in force: what was chosen, or the web app's default.
pub fn get(store: &WerkStorage, user: &str, key: &str) -> String {
    store
        .get_setting(&scope(key, user), key)
        .ok()
        .flatten()
        .filter(|v| !v.is_empty() && v != "~")
        .unwrap_or_else(|| {
            keys().get(key).map_or_else(
                // The TV app's own, which the web keeps elsewhere.
                || match key {
                    "werk-theme" => "system".into(),
                    "werk-preset" => "Werk".into(),
                    "werk-start-sound" => "true".into(),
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
    // One at a time, each sending what is kept by then: a slow save can't put
    // an older value over a newer one.
    static ORDER: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    if !synced(&key) {
        return;
    }
    let _turn = ORDER.lock().await;
    let user = client.user();
    let Some(value) = store.get_setting(&scope(&key, &user), &key).ok().flatten() else {
        return;
    };
    let path = format!("/DisplayPreferences/{DOC}");
    let query = [("client", DOC.to_owned()), ("userId", user)];
    let kept: Value = client.get(&path, &query).await.unwrap_or_default();
    let mut prefs = kept["CustomPrefs"].as_object().cloned().unwrap_or_default();
    prefs.insert(key, Value::String(value));
    prefs.insert("saved".into(), "1".into());
    let url = client.url(&path, &query);
    let request = client
        .http()
        .post(url)
        .header("Authorization", client.authorization())
        .json(&json!({ "Id": DOC, "Client": DOC, "CustomPrefs": prefs }));
    let _ = request.send().await;
}

/// Brings the account's settings down from the server.
pub async fn pull(client: Client, store: std::sync::Arc<WerkStorage>) {
    let user = client.user();
    let path = format!("/DisplayPreferences/{DOC}");
    let query = [("client", DOC.to_owned()), ("userId", user.clone())];
    let Ok(doc) = client.get::<Value>(&path, &query).await else {
        return;
    };
    for (key, value) in doc["CustomPrefs"].as_object().into_iter().flatten() {
        if synced(key)
            && let Some(value) = value.as_str()
        {
            set(&store, &user, key, value);
        }
    }
}
