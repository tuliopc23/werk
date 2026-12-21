//! Programmes to be asked about as they start, while the app is open: what the
//! web app's `live-reminders.tsx` keeps.

use serde::{Deserialize, Serialize};
use werk_storage::WerkStorage;

/// A reminder shows this long before its programme starts, and until this long
/// after.
const EARLY_MS: i64 = 60_000;
const LATE_MS: i64 = 10 * 60_000;
const MOST: usize = 20;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Reminder {
    pub channel_id: String,
    pub channel: String,
    pub title: String,
    pub start_ms: i64,
}

impl Reminder {
    fn same(&self, other: &Reminder) -> bool {
        self.channel_id == other.channel_id && self.start_ms == other.start_ms
    }
}

fn key(user: &str) -> String {
    format!("prefs:{user}")
}

pub fn list(store: &WerkStorage, user: &str) -> Vec<Reminder> {
    let text = store.get_setting(&key(user), "reminders").ok().flatten();
    text.and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

fn keep(store: &WerkStorage, user: &str, list: &[Reminder]) {
    let text = serde_json::to_string(list).unwrap_or_default();
    let now = jiff::Timestamp::now().as_second();
    let _ = store.set_setting(&key(user), "reminders", &text, now);
}

/// Sets the reminder, or takes it off; says whether it is now set.
pub fn toggle(store: &WerkStorage, user: &str, reminder: Reminder) -> bool {
    let mut all = list(store, user);
    let before = all.len();
    all.retain(|r| !r.same(&reminder));
    let set = all.len() == before;
    if set {
        all.push(reminder);
        all.sort_by_key(|r| r.start_ms);
        all.truncate(MOST);
    }
    keep(store, user, &all);
    set
}

/// The reminder that is due, taken off the list along with those long past.
pub fn due(store: &WerkStorage, user: &str, now_ms: i64) -> Option<Reminder> {
    let mut all = list(store, user);
    let before = all.len();
    all.retain(|r| r.start_ms + LATE_MS >= now_ms);
    let ready = all.iter().position(|r| r.start_ms - EARLY_MS <= now_ms);
    let ready = ready.map(|i| all.remove(i));
    if all.len() != before {
        keep(store, user, &all);
    }
    ready
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reminder_comes_once_and_an_old_one_is_dropped() {
        let store = WerkStorage::open_in_memory(1 << 20).expect("store");
        let at = |start_ms| Reminder {
            channel_id: "c".into(),
            channel: "One".into(),
            title: "News".into(),
            start_ms,
        };
        assert!(toggle(&store, "u", at(1_000_000)));
        assert!(!toggle(&store, "u", at(1_000_000)));
        assert!(toggle(&store, "u", at(1_000_000)));
        assert!(toggle(&store, "u", at(10)));
        assert_eq!(due(&store, "u", 700_000), None);
        assert_eq!(list(&store, "u"), [at(1_000_000)]);
        assert_eq!(due(&store, "u", 990_000), Some(at(1_000_000)));
        assert!(list(&store, "u").is_empty());
    }
}
