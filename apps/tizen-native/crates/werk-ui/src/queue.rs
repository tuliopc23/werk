//! The playlist playing, if one is: its titles give the player what comes
//! before and after. Kept while the player and the playlist's page are up.

use std::sync::Mutex;

struct Queue {
    playlist: String,
    playlist_name: String,
    repeat: bool,
    titles: Vec<(String, String)>,
}

static QUEUE: Mutex<Option<Queue>> = Mutex::new(None);

pub fn set(playlist: &str, name: &str, repeat: bool, titles: Vec<(String, String)>) {
    if let Ok(mut queue) = QUEUE.lock() {
        *queue = Some(Queue {
            playlist: playlist.to_owned(),
            playlist_name: name.to_owned(),
            repeat,
            titles,
        });
    }
}

/// The name of the playlist playing, if one is.
pub fn playlist_name() -> Option<String> {
    let queue = QUEUE.lock().ok()?;
    queue.as_ref().map(|q| q.playlist_name.clone())
}

/// The playlist playing, and whether it goes round.
pub fn playlist() -> Option<(String, bool)> {
    let queue = QUEUE.lock().ok()?;
    queue.as_ref().map(|q| (q.playlist.clone(), q.repeat))
}

/// Drops the queue on reaching a page that is neither the player nor its own.
pub fn keep_for(page: Option<&str>) {
    if let Ok(mut queue) = QUEUE.lock()
        && queue
            .as_ref()
            .is_some_and(|q| page != Some(q.playlist.as_str()))
    {
        *queue = None;
    }
}

pub struct Around {
    pub previous: Option<String>,
    /// The next title's id and name.
    pub next: Option<(String, String)>,
    pub playlist_name: String,
}

/// What sits either side of `item` in the playlist, when it is in it.
pub fn around(item: &str) -> Option<Around> {
    let queue = QUEUE.lock().ok()?;
    let queue = queue.as_ref()?;
    let all = &queue.titles;
    let at = all.iter().position(|(id, _)| id == item)?;
    // Never round onto the title playing: its page would not start it again.
    let round = queue.repeat && all.len() > 1;
    let previous = match at {
        0 if round => all.last(),
        0 => None,
        _ => all.get(at - 1),
    };
    let next = all.get(at + 1).or(if round { all.first() } else { None });
    Some(Around {
        previous: previous.map(|t| t.0.clone()),
        next: next.cloned(),
        playlist_name: queue.playlist_name.clone(),
    })
}

/// The order a shuffle plays in: hashed, so it holds as entries come and go.
pub fn rank(seed: u64, id: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325 ^ seed;
    for byte in id.bytes() {
        h = (h ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
    }
    h ^ (h >> 29)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_queue_gives_what_is_either_side_until_it_is_left() {
        let titles = ["a", "b", "c"].map(|t| (t.to_owned(), t.to_uppercase()));
        set("list", "Weekend Watch", false, titles.to_vec());
        let at = around("c").expect("queued");
        assert_eq!((at.previous.as_deref(), at.next), (Some("b"), None));
        assert_eq!(at.playlist_name, "Weekend Watch");
        assert_eq!(playlist_name().as_deref(), Some("Weekend Watch"));
        set("list", "Weekend Watch", true, titles.to_vec());
        let at = around("c").expect("queued");
        assert_eq!(at.next.map(|t| t.0).as_deref(), Some("a"));
        assert!(around("z").is_none());
        keep_for(Some("list"));
        assert!(around("a").is_some());
        keep_for(None);
        assert!(around("a").is_none());
        assert_ne!(rank(1, "a"), rank(2, "a"));
    }
}
