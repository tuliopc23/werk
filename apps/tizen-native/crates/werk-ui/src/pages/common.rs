//! What the pages share: reading lists from the server and drawing titles as
//! cards, with their menu.

use std::sync::RwLock;

use serde_json::Value;
use werk_app::action::Action;
use werk_app::route::Route;
use werk_app::screen::{Card, Line, Shape, Tail};
use werk_core::format;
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
    serde_json::from_value(list).unwrap_or_default()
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

fn airs_later(item: &Item) -> bool {
    item.is("Episode")
        && item
            .premiere_date
            .as_deref()
            .and_then(|d| d.parse::<jiff::Timestamp>().ok())
            .is_some_and(|at| at > jiff::Timestamp::now())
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
    if look.unaired && airs_later(item) {
        card.badge = "Unaired".into();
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
        unwatched: data.and_then(|d| d.unplayed_item_count).unwrap_or(0),
        badge: String::new(),
        badges: Default::default(),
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
    let data = item.user_data.clone().unwrap_or_default();
    let tick = |on| if on { Tail::Check } else { Tail::None };
    let mut lines = vec![
        Line::new(format!("watched:{}:{}", !data.played, item.id), "Watched")
            .tail(tick(data.played)),
        Line::new(
            format!("favourite:{}:{}", !data.is_favorite, item.id),
            "Favourite",
        )
        .tail(tick(data.is_favorite)),
    ];
    if data.playback_position_ticks.unwrap_or(0) > 0 {
        lines.push(Line::new(
            format!("resume:true:{}", item.id),
            "Remove from continue watching",
        ));
    }
    cx.menu(format::title(item), lines);
}

/// Carries out a `watched:` or `favourite:` id, then runs `after`.
pub fn toggled<P: Page>(cx: &mut Cx<P>, id: &str, after: fn(&mut P, &mut Cx<P>)) -> bool {
    let mut parts = id.splitn(3, ':');
    let (Some(what), Some(on), Some(item)) = (parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    if what == "resume" {
        let path = format!("/UserItems/{item}/UserData");
        let client = cx.client().clone();
        cx.load(
            async move {
                let body = serde_json::json!({ "PlaybackPositionTicks": 0 });
                client.post::<Value>(&path, &body).await.map(|_| ())
            },
            move |page, cx, _| after(page, cx),
        );
        return true;
    }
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
