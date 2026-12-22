//! A card rested on opens to 16:9 with its title's details: the web app's
//! `components/media/card-preview.tsx` as a TV shows it.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};
use tokio::sync::Semaphore;

use werk_core::format;
use werk_core::jellyfin::{Artwork, Item, ItemExt as _};
use werk_storage::WerkStorage;
use werk_storage::images::{DecodedRgba, frames};

const REST: Duration = Duration::from_millis(1200);

#[derive(Default)]
pub struct Preview {
    id: Option<String>,
    due: Option<Instant>,
    open: bool,
}

impl Preview {
    pub fn enabled(store: &WerkStorage, user: &str) -> bool {
        crate::settings::get(store, user, "aiostreams-web-interface-card-previews") != "false"
    }

    /// Where focus is now; moving shuts the preview and starts the wait again.
    pub fn focus(&mut self, id: Option<&str>) {
        if self.id.as_deref() == id {
            return;
        }
        self.id = id.map(str::to_owned);
        self.due = id.map(|_| werk_app::clock::now() + REST);
        self.open = false;
    }

    pub fn deadline(&self) -> Option<Instant> {
        self.due
    }

    /// The title to open on, once it has been rested on.
    pub fn due(&mut self, now: Instant) -> Option<String> {
        self.due.filter(|at| *at <= now)?;
        self.due = None;
        self.open = true;
        self.id.clone()
    }

    pub fn open(&self) -> Option<&str> {
        self.id.as_deref().filter(|_| self.open)
    }
}

/// The most a moving poster may weigh.
const MOST_BYTES: usize = 8 << 20;

/// The animated poster of the card focus is on, played over its still one.
#[derive(Default)]
pub struct Motion {
    url: Option<String>,
    frames: Vec<(slint::Image, u32)>,
    at: usize,
    due: Option<Instant>,
}

/// Frames as they are decoded, for the card that asked.
pub struct Frames(pub String, pub Vec<(DecodedRgba, u32)>);

impl Motion {
    /// Where focus is now; returns an address newly worth fetching.
    pub fn focus(&mut self, url: Option<String>) -> Option<String> {
        if self.url == url {
            return None;
        }
        *self = Motion {
            url: url.clone(),
            ..Motion::default()
        };
        url
    }

    pub fn take(&mut self, found: Frames) {
        if self.url.as_ref() != Some(&found.0) {
            return;
        }
        self.frames = found
            .1
            .iter()
            .map(|(picture, ms)| {
                let buffer = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(
                    &picture.pixels,
                    picture.width,
                    picture.height,
                );
                (slint::Image::from_rgba8(buffer), *ms)
            })
            .collect();
        self.at = 0;
        self.due = self.wait(werk_app::clock::now());
    }

    fn wait(&self, from: Instant) -> Option<Instant> {
        let (_, ms) = self.frames.get(self.at)?;
        Some(from + Duration::from_millis(u64::from(*ms)))
    }

    pub fn deadline(&self) -> Option<Instant> {
        self.due
    }

    pub fn step(&mut self, now: Instant) {
        if self.due.is_none_or(|at| at > now) {
            return;
        }
        self.at = (self.at + 1) % self.frames.len().max(1);
        self.due = self.wait(now);
    }

    /// The frame to show in place of the card's own picture.
    pub fn frame(&self) -> Option<slint::Image> {
        self.frames.get(self.at).map(|f| f.0.clone())
    }
}

/// Which fetch is the latest: passing along a row starts one per card.
static LATEST: AtomicU64 = AtomicU64::new(0);
/// Decoding takes a core for a while, so one at a time.
static DECODING: Semaphore = Semaphore::const_new(1);
/// How long focus stays before a poster is fetched.
const SETTLE: Duration = Duration::from_millis(300);

pub async fn moving(http: reqwest::Client, url: String, size: (u32, u32, u32)) -> Frames {
    let number = LATEST.fetch_add(1, Ordering::SeqCst) + 1;
    let passed = || LATEST.load(Ordering::SeqCst) != number;
    let read = async {
        tokio::time::sleep(SETTLE).await;
        if passed() {
            return None;
        }
        let response = http.get(&url).send().await.ok()?.error_for_status().ok()?;
        if response
            .content_length()
            .is_some_and(|n| n > MOST_BYTES as u64)
        {
            return None;
        }
        let bytes = response.bytes().await.ok()?;
        if bytes.len() > MOST_BYTES {
            return None;
        }
        let _turn = DECODING.acquire().await.ok()?;
        if passed() {
            return None;
        }
        tokio::task::spawn_blocking(move || frames(&bytes, size.0, size.1, size.2))
            .await
            .ok()
    };
    let found = read.await.unwrap_or_default();
    Frames(url, found)
}

/// Where a title's animated poster is, if it has one.
pub fn animated(base: &str, item: &Item) -> Option<String> {
    let url = item.extras().animated_poster.as_ref()?.as_str()?;
    Some(if url.starts_with("http") {
        url.to_owned()
    } else {
        format!("{base}{url}")
    })
}

/// What an open card says: its name, then the facts under it.
pub struct Words {
    pub title: String,
    pub meta: String,
}

pub fn words(item: &Item, hides_length: bool) -> Words {
    let episode = item.is("Episode");
    let mut facts = Vec::new();
    if episode {
        facts.push(format::subtitle(item));
    } else if let Some(year) = item.production_year {
        facts.push(year.to_string());
    }
    if let Some(score) = format::scores(item).first() {
        facts.push(score.text());
    }
    // A show's running time isn't one video's.
    if !item.is("Series") && !hides_length {
        let left = match format::progress(item) {
            Some(_) => format::duration(format::remaining_ms(item)),
            None => String::new(),
        };
        if left.is_empty() {
            let ticks = item.run_time_ticks.unwrap_or(0);
            facts.push(format::duration(ticks / 10_000));
        } else {
            facts.push(werk_core::i18n::current::tr1("{left} left", "left", &left));
        }
    }
    facts.extend(item.official_rating.clone());
    if !episode {
        facts.extend(item.genres.iter().take(3).cloned());
    }
    facts.retain(|f| !f.is_empty());
    Words {
        title: format::title(item),
        meta: facts.join(" · "),
    }
}

/// The wide picture behind the words. An episode's own frame, else the art.
pub fn art(artwork: &Artwork<'_>, item: &Item, width: f32) -> Option<String> {
    if item.is("Episode") {
        artwork.landscape(item, width)
    } else {
        artwork.backdrop(item, width)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opens_after_a_rest_and_shuts_on_moving() {
        let mut preview = Preview::default();
        preview.focus(Some("a"));
        let now = werk_app::clock::now();
        assert_eq!(preview.due(now), None);
        assert_eq!(preview.due(now + REST * 2), Some("a".into()));
        assert_eq!(preview.open(), Some("a"));
        preview.focus(Some("a"));
        assert_eq!(preview.open(), Some("a"));
        preview.focus(Some("b"));
        assert_eq!(preview.open(), None);
        preview.focus(None);
        assert_eq!(preview.deadline(), None);
    }

    #[test]
    fn a_show_says_no_running_time() {
        let item: Item = serde_json::from_value(serde_json::json!({
            "Id": "s", "Name": "Show", "Type": "Series", "ProductionYear": 2020,
            "RunTimeTicks": 36_000_000_000_i64, "OfficialRating": "TV-14",
            "Genres": ["Drama"],
        }))
        .unwrap_or_default();
        assert_eq!(words(&item, false).meta, "2020 · TV-14 · Drama");
    }
}
