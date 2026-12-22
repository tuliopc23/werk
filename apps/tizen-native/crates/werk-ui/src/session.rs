//! What the app keeps about who is signed in and which servers were used.

use serde::{Deserialize, Serialize};
use werk_storage::WerkStorage;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Session {
    pub base: String,
    pub token: String,
    pub user_id: String,
    pub name: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Server {
    pub base: String,
    pub name: String,
}

fn read<T: for<'a> Deserialize<'a>>(store: &WerkStorage, key: &str) -> Option<T> {
    let text = store.get_setting("session", key).ok().flatten()?;
    serde_json::from_str(&text).ok()
}

fn write<T: Serialize>(store: &WerkStorage, key: &str, value: &T) {
    let text = serde_json::to_string(value).unwrap_or_default();
    let now = jiff::Timestamp::now().as_second();
    let _ = store.set_setting("session", key, &text, now);
}

pub fn current(store: &WerkStorage) -> Option<Session> {
    read::<Session>(store, "current").filter(|s| !s.token.is_empty())
}

pub fn keep(store: &WerkStorage, session: Option<&Session>) {
    write(store, "current", &session.cloned().unwrap_or_default());
}

pub fn servers(store: &WerkStorage) -> Vec<Server> {
    read(store, "servers").unwrap_or_default()
}

/// Puts a server first in the saved list.
pub fn remember(store: &WerkStorage, server: Server) {
    let mut list = servers(store);
    list.retain(|s| s.base != server.base);
    list.insert(0, server);
    list.truncate(8);
    write(store, "servers", &list);
}

pub fn forget(store: &WerkStorage, base: &str) {
    let mut list = servers(store);
    list.retain(|s| s.base != base);
    write(store, "servers", &list);
}

/// The server the sign-in page is for.
pub fn pending(store: &WerkStorage) -> Option<Server> {
    read::<Server>(store, "pending").filter(|s| !s.base.is_empty())
}

pub fn set_pending(store: &WerkStorage, server: &Server) {
    write(store, "pending", server);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_session_and_the_servers_are_kept() {
        let store = WerkStorage::open_in_memory().unwrap();
        assert_eq!(current(&store), None);
        let session = Session {
            base: "http://one".into(),
            token: "t".into(),
            ..Session::default()
        };
        keep(&store, Some(&session));
        assert_eq!(current(&store), Some(session));
        keep(&store, None);
        assert_eq!(current(&store), None);

        let server = |base: &str| Server {
            base: base.into(),
            name: base.into(),
        };
        for n in 0..10 {
            remember(&store, server(&n.to_string()));
        }
        remember(&store, server("5"));
        let list = servers(&store);
        assert_eq!((list.len(), list[0].base.as_str()), (8, "5"));
        forget(&store, "5");
        assert!(servers(&store).iter().all(|s| s.base != "5"));

        assert_eq!(pending(&store), None);
        set_pending(&store, &server("http://two"));
        assert_eq!(pending(&store), Some(server("http://two")));
    }
}
