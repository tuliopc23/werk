//! What the pages share: reading lists from the server and drawing titles as
//! cards, with their menu.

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
pub fn items(value: &Value) -> Vec<Item> {
    let list = value.get("Items").unwrap_or(value);
    serde_json::from_value(list.clone()).unwrap_or_default()
}

pub fn item_card(client: &Client, item: &Item, shape: Shape) -> Card {
    let art = art(client);
    let data = item.user_data.as_ref();
    let image = match shape {
        Shape::Wide => art.landscape(item, 304.0),
        Shape::Channel => art.poster(item, 286.0),
        _ => art.poster(item, 165.7),
    };
    Card {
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
    }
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
    cx.menu(
        format::title(item),
        vec![
            Line::new(format!("watched:{}:{}", !data.played, item.id), "Watched")
                .tail(tick(data.played)),
            Line::new(
                format!("favourite:{}:{}", !data.is_favorite, item.id),
                "Favourite",
            )
            .tail(tick(data.is_favorite)),
        ],
    );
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
