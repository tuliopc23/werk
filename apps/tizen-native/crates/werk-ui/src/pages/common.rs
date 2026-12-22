//! What the pages share: reading lists from the server and drawing titles as
//! cards, with their menu.

use std::sync::RwLock;

use crate::pages::held;
use serde_json::Value;
use werk_app::action::Action;
use werk_app::route::Route;
use werk_app::screen::{Card, Shape};
use werk_core::format;
use werk_core::jellyfin::ItemExt as _;
use werk_core::jellyfin::{Artwork, Client, Item};

use super::block::{Cx, Page};

/// A TV draws the 720p page at 1080p.
pub const RATIO: f32 = 1.5;
/// What list answers need to carry for cards.
pub const FIELDS: &str = "PrimaryImageAspectRatio,Overview,Genres";

pub fn art(client: &Client) -> Artwork<'_> {
    Artwork {
        client,
        ratio: RATIO,
    }
}

/// The titles in a list answer, whether it is wrapped in `Items` or bare.
pub fn items(mut value: Value) -> Vec<Item> {
    let list = match value.get_mut("Items") {
        Some(list) => list.take(),
        None => value,
    };
    let Value::Array(list) = list else {
        return Vec::new();
    };
    // One that can't be read is left out, not the list with it.
    list.into_iter()
        .filter_map(|v| serde_json::from_value(v).ok())
        .collect()
}

/// What the settings ask of every card.
#[derive(Clone, Copy)]
pub struct CardLook {
    pub title: bool,
    pub year: bool,
    pub blur: bool,
    pub unaired: bool,
}

static LOOK: RwLock<CardLook> = RwLock::new(CardLook {
    title: true,
    year: true,
    blur: false,
    unaired: true,
});

pub fn set_card_look(look: CardLook) {
    if let Ok(mut kept) = LOOK.write() {
        *kept = look;
    }
}

/// Why the server can't play it: not out yet, or simply not there.
pub fn unavailable(item: &Item) -> Option<&'static str> {
    (item.location_type.as_deref() == Some("Virtual")).then(|| {
        if dated_ahead(item) != Some(false) {
            "Unaired"
        } else {
            "Missing"
        }
    })
}

fn dated_ahead(item: &Item) -> Option<bool> {
    let date = item.premiere_date.as_deref()?;
    let at = date.parse::<jiff::Timestamp>().ok()?;
    Some(at > jiff::Timestamp::now())
}

/// What the app may start by itself, such as the next episode.
pub fn pickable(item: &Item) -> bool {
    let marked = LOOK.read().is_ok_and(|look| look.unaired);
    unavailable(item).is_none() && !(marked && airs_later(item))
}

/// A recorded or on-demand sports event, whose length gives away how it went.
fn is_replay(item: &Item) -> bool {
    let sport = |g: &String| {
        let g = g.trim();
        g.eq_ignore_ascii_case("sport") || g.eq_ignore_ascii_case("sports")
    };
    !item.is("TvChannel")
        && item.is_live != Some(true)
        && (item.is_sports == Some(true) || item.genres.iter().any(sport))
}

/// Whether spoilers are hidden and this one's length would be one.
pub fn hides_length(item: &Item) -> bool {
    LOOK.read().is_ok_and(|look| look.blur) && is_replay(item)
}

fn airs_later(item: &Item) -> bool {
    item.is("Episode") && dated_ahead(item) == Some(true)
}

/// Takes from a card what the settings keep back.
fn redact(item: &Item, look: CardLook, card: &mut Card) {
    // An episode not yet started keeps its picture and name to itself.
    let started = item
        .user_data
        .as_ref()
        .is_some_and(|d| d.played || d.playback_position_ticks.is_some_and(|t| t > 0));
    if look.blur && item.is("Episode") && !started {
        card.image = None;
        if let Some(number) = item.index_number {
            card.title = format!("Episode {number}");
        }
    }
    if let Some(why) = unavailable(item) {
        card.badge = why.into();
    } else if look.unaired && airs_later(item) {
        card.badge = "Unaired".into();
    }
    if card.badge.is_empty() {
        let marks = item.extras();
        if marks.filler == Some(true) {
            card.badge = "Filler".into();
        } else if marks.recap == Some(true) {
            card.badge = "Recap".into();
        }
    }
    if look.blur && is_replay(item) {
        card.progress = 0.0;
    }
    // Only posters that stand on their own go without words.
    if item.is("Movie") || item.is("Series") {
        if !look.title && card.image.is_some() {
            card.title.clear();
        }
        if !look.year {
            card.info.clear();
        }
    }
}

pub fn item_card(client: &Client, item: &Item, shape: Shape) -> Card {
    let art = art(client);
    let data = item.user_data.as_ref();
    let image = match shape {
        Shape::Wide => art.landscape(item, 304.0),
        Shape::Channel => art.poster(item, 286.0),
        _ => art.poster(item, 165.7),
    };
    let mut card = Card {
        image2: None,
        id: format!("item:{}", item.id),
        title: format::title(item),
        info: format::subtitle(item),
        meta: String::new(),
        image,
        progress: format::progress(item).unwrap_or(0.0) as f32,
        watched: data.is_some_and(|d| d.played),
        unwatched: data
            .and_then(|d| d.unplayed_item_count)
            .map_or(0, |n| n.max(0) as u32),
        badge: String::new(),
        badges: Default::default(),
        motion: matches!(shape, Shape::Poster)
            .then(|| crate::preview::animated(&client.base, item))
            .flatten(),
    };
    let look = LOOK.read().map(|l| *l);
    if let Ok(look) = look {
        redact(item, look, &mut card);
    }
    card
}

pub fn cards(client: &Client, list: &[Item], shape: Shape) -> Vec<Card> {
    list.iter().map(|i| item_card(client, i, shape)).collect()
}

/// Where Select on a card goes.
pub fn open_card(list: &[Item], id: &str) -> Option<Action> {
    let id = id.strip_prefix("item:")?;
    let item = list.iter().find(|i| i.id == id);
    let route = match item.and_then(|i| i.kind.as_deref()) {
        Some("Person") => Route::Person { id: id.into() },
        Some("CollectionFolder" | "UserView") => Route::Library { view_id: id.into() },
        Some("TvChannel") => Route::Play {
            item_id: id.into(),
            start_ms: None,
            version: None,
        },
        _ => Route::Item { id: id.into() },
    };
    Some(Action::Open(route))
}

/// The menu Select held on a title opens. Its rows are handled by `toggled`.
pub fn title_menu<P: Page>(cx: &mut Cx<P>, list: &[Item], id: &str) {
    let Some(item) = id
        .strip_prefix("item:")
        .and_then(|id| list.iter().find(|i| i.id == id))
    else {
        return;
    };
    cx.menu(format::title(item), held::lines(item, false));
}

/// Carries out a `watched:` or `favourite:` id, then runs `after`.
pub fn toggled<P: Page>(cx: &mut Cx<P>, id: &str, after: fn(&mut P, &mut Cx<P>)) -> bool {
    let mut parts = id.splitn(3, ':');
    let (Some(what), Some(on), Some(item)) = (parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    let path = match what {
        "watched" => format!("/UserPlayedItems/{item}"),
        "favourite" => format!("/UserFavoriteItems/{item}"),
        _ => return false,
    };
    let on = on == "true";
    let client = cx.client().clone();
    cx.load(
        async move {
            if on {
                client.post::<Value>(&path, &Value::Null).await.map(|_| ())
            } else {
                client.delete(&path, &[]).await
            }
        },
        move |page, cx, _| after(page, cx),
    );
    true
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn item(value: Value) -> Item {
        serde_json::from_value(value).expect("item")
    }

    fn card() -> Card {
        Card {
            title: "Name".into(),
            info: "2026".into(),
            image: Some("p".into()),
            ..Default::default()
        }
    }

    const ALL: CardLook = CardLook {
        title: true,
        year: true,
        blur: true,
        unaired: true,
    };

    #[test]
    fn spoilers_hide_only_what_has_not_been_started() {
        let fresh = item(json!({"Id": "e", "Type": "Episode", "IndexNumber": 3}));
        let mut shown = card();
        redact(&fresh, ALL, &mut shown);
        assert_eq!((shown.title.as_str(), shown.image), ("Episode 3", None));
        let seen = item(json!({"Id": "e", "Type": "Episode", "UserData": {"Played": true}}));
        let mut shown = card();
        redact(&seen, ALL, &mut shown);
        assert_eq!(shown.title, "Name");
    }

    #[test]
    fn posters_can_stand_alone_and_unaired_episodes_say_so() {
        let film = item(json!({"Id": "m", "Type": "Movie"}));
        let mut shown = card();
        let bare = CardLook {
            title: false,
            year: false,
            ..ALL
        };
        redact(&film, bare, &mut shown);
        assert_eq!((shown.title.as_str(), shown.info.as_str()), ("", ""));
        let later =
            item(json!({"Id": "e", "Type": "Episode", "PremiereDate": "2999-01-01T00:00:00Z"}));
        let mut shown = card();
        redact(&later, ALL, &mut shown);
        assert_eq!(shown.badge, "Unaired");
    }
}

#[cfg(test)]
mod kept_back_tests {
    use super::*;

    fn item(json: serde_json::Value) -> Item {
        serde_json::from_value(json).unwrap_or_default()
    }

    #[test]
    fn what_cannot_play_says_why_and_is_never_picked() {
        let ahead = item(serde_json::json!({ "Id": "a", "Type": "Episode",
            "LocationType": "Virtual", "PremiereDate": "2099-01-01T00:00:00Z" }));
        let gone = item(serde_json::json!({ "Id": "b", "Type": "Episode",
            "LocationType": "Virtual", "PremiereDate": "2001-01-01T00:00:00Z" }));
        assert_eq!(unavailable(&ahead), Some("Unaired"));
        assert_eq!(unavailable(&gone), Some("Missing"));
        assert!(!pickable(&ahead) && !pickable(&gone));
        assert!(pickable(&item(serde_json::json!({ "Id": "c" }))));
    }

    #[test]
    fn a_recorded_match_is_a_replay_and_the_channel_is_not() {
        let kind = |kind: &str, live: bool| {
            item(serde_json::json!({ "Id": "m", "Type": kind, "IsLive": live,
                "Genres": [" Sports "] }))
        };
        assert!(is_replay(&kind("Movie", false)));
        assert!(!is_replay(&kind("Program", true)));
        assert!(!is_replay(&kind("TvChannel", false)));
        assert!(!is_replay(&item(
            serde_json::json!({ "Id": "x", "Genres": ["Sports drama"] })
        )));
    }
}
