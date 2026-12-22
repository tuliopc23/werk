//! What holding Select on a title offers, and what each row does.

use serde_json::{Value, json};
use werk_app::action::Action;
use werk_app::route::Route;
use werk_app::screen::Line;
use werk_core::jellyfin::ItemExt as _;
use werk_core::jellyfin::{Client, Item};

/// What a chosen row asks for.
#[derive(Debug, PartialEq)]
pub enum Held {
    Go(Action),
    Send(Request),
}

#[derive(Debug, PartialEq)]
pub enum Request {
    Played(String, bool),
    PlayedUpTo(String),
    ClearResume(String),
    Drop(String),
    Favourite(String, bool),
}

/// The rows for `item`. `resting` is a title on a row of the home page, which
/// can drop its show.
pub fn lines(item: &Item, resting: bool) -> Vec<Line> {
    let data = item.user_data.clone().unwrap_or_default();
    let id = &item.id;
    let playable = item.is("Movie") || item.is("Episode") || item.is("TvChannel");
    let channel = item.is("TvChannel");
    let resume = data.playback_position_ticks.unwrap_or(0) / 10_000;
    let line =
        |verb: &str, arg: &str, title: &str| Line::new(format!("held:{verb}:{arg}:{id}"), title);
    let mut lines = Vec::new();
    if playable {
        let title = if resume > 0 { "Resume" } else { "Play" };
        lines.push(line("play", &resume.to_string(), title));
    }
    if playable && !channel {
        lines.push(line("pick", "version", "Choose a version"));
        lines.push(line("cast", &resume.to_string(), "Play on another device"));
        lines.push(line("pick", "playlist", "Add to playlist"));
    }
    if item.is("Series") {
        lines.push(line("pick", "random", "Random episode"));
    }
    if !channel {
        let open = if item.is("Episode") {
            "Details"
        } else {
            "Open"
        };
        lines.push(line("open", "", open));
    }
    if !channel && !item.is("BoxSet") {
        let played = if data.played {
            "Mark unwatched"
        } else {
            "Mark watched"
        };
        lines.push(line("watched", &(!data.played).to_string(), played));
        if item.is("Episode") && item.series_id.is_some() {
            lines.push(line("upto", "", "Mark watched up to here"));
        }
        if resume > 0 {
            lines.push(line("resume", "", "Remove from continue watching"));
        }
        if let Some(series) = item.series_id.as_deref().filter(|_| resting) {
            lines.push(line("drop", series, "Drop show"));
        }
    }
    if data.is_favorite || item.is("Movie") || item.is("Series") || channel {
        let title = if data.is_favorite {
            "Remove favourite"
        } else {
            "Add favourite"
        };
        lines.push(line("favourite", &(!data.is_favorite).to_string(), title));
    }
    lines
}

/// The row chosen, or nothing for an id that is not one of these.
pub fn choose(id: &str) -> Option<Held> {
    let mut parts = id.strip_prefix("held:")?.splitn(3, ':');
    let (verb, arg, item) = (parts.next()?, parts.next()?, parts.next()?.to_owned());
    let go = |route| Some(Held::Go(Action::Open(route)));
    match verb {
        "play" => go(Route::Play {
            item_id: item,
            start_ms: Some(arg.parse().ok()?),
            version: None,
        }),
        "pick" => go(Route::Pick {
            what: arg.to_owned(),
            item_id: item,
        }),
        "open" => go(Route::Item { id: item }),
        "cast" => go(Route::Cast {
            item_id: Some(item),
            start_ms: arg.parse().ok()?,
        }),
        "watched" => Some(Held::Send(Request::Played(item, arg == "true"))),
        "upto" => Some(Held::Send(Request::PlayedUpTo(item))),
        "resume" => Some(Held::Send(Request::ClearResume(item))),
        "drop" => Some(Held::Send(Request::Drop(arg.to_owned()))),
        "favourite" => Some(Held::Send(Request::Favourite(item, arg == "true"))),
        _ => None,
    }
}

async fn mark(client: &Client, path: String, on: bool) -> bool {
    if on {
        client.post::<Value>(&path, &Value::Null).await.is_ok()
    } else {
        client.delete(&path, &[]).await.is_ok()
    }
}

/// Marks an episode and the aired ones before it. Without the server's own
/// endpoint they are marked one at a time.
async fn up_to(client: &Client, id: &str) -> bool {
    let native = format!("/AIOStreams/PlayedUpTo/{id}");
    if client.post::<Value>(&native, &Value::Null).await.is_ok() {
        return true;
    }
    let user = client.user();
    let asked = [("userId", user.clone())];
    let Ok(episode) = client.get::<Value>(&format!("/Items/{id}"), &asked).await else {
        return false;
    };
    let series = episode["SeriesId"].as_str().unwrap_or_default();
    let Ok(all) = client
        .get::<Value>(&format!("/Shows/{series}/Episodes"), &asked)
        .await
    else {
        return false;
    };
    let number = |e: &Value| Some((e["ParentIndexNumber"].as_i64()?, e["IndexNumber"].as_i64()?));
    let Some(last) = number(&episode) else {
        return false;
    };
    let now = jiff::Timestamp::now();
    let mut ok = true;
    for e in all["Items"].as_array().into_iter().flatten() {
        let aired = e["PremiereDate"]
            .as_str()
            .and_then(|d| d.parse::<jiff::Timestamp>().ok())
            .is_none_or(|d| d <= now);
        // The specials are only marked from among themselves.
        let before = number(e).is_some_and(|n| n <= last && (n.0 > 0 || last.0 == 0));
        if before && aired && e["UserData"]["Played"] != json!(true) {
            let id = e["Id"].as_str().unwrap_or_default();
            ok &= mark(client, format!("/UserPlayedItems/{id}"), true).await;
        }
    }
    ok
}

pub async fn send(client: Client, request: Request) -> bool {
    match request {
        Request::Played(id, on) => mark(&client, format!("/UserPlayedItems/{id}"), on).await,
        Request::Favourite(id, on) => mark(&client, format!("/UserFavoriteItems/{id}"), on).await,
        Request::PlayedUpTo(id) => up_to(&client, &id).await,
        Request::ClearResume(id) => {
            let body = json!({ "PlaybackPositionTicks": 0 });
            let path = format!("/UserItems/{id}/UserData");
            client.post::<Value>(&path, &body).await.is_ok()
        }
        Request::Drop(series) => {
            let path = format!(
                "/UserItems/{series}/Rating?userId={}&likes=false",
                client.user()
            );
            client.post::<Value>(&path, &Value::Null).await.is_ok()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_episode_offers_what_the_web_menu_does() {
        let item: Item = serde_json::from_value(json!({
            "Id": "e", "Type": "Episode", "SeriesId": "s",
            "UserData": {"PlaybackPositionTicks": 50_000_000},
        }))
        .expect("item");
        let titles: Vec<_> = lines(&item, true).into_iter().map(|l| l.title).collect();
        assert_eq!(
            titles,
            [
                "Resume",
                "Choose a version",
                "Play on another device",
                "Add to playlist",
                "Details",
                "Mark watched",
                "Mark watched up to here",
                "Remove from continue watching",
                "Drop show",
            ]
        );
        assert_eq!(
            choose("held:drop:s:e"),
            Some(Held::Send(Request::Drop("s".into())))
        );
        assert!(matches!(choose("held:play:5000:e"), Some(Held::Go(_))));
        assert_eq!(choose("play"), None);
    }
}
