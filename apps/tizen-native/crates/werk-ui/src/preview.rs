//! A card rested on opens to 16:9 with its title's details: the web app's
//! `components/media/card-preview.tsx` as a TV shows it.

use std::time::{Duration, Instant};

use werk_core::format;
use werk_core::jellyfin::{Artwork, Item, ItemExt as _};
use werk_storage::WerkStorage;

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
