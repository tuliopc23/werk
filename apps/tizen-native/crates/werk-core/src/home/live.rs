//! Home's "Live now" row (`web/src/features/home/live-now.tsx`): matches being
//! played, then the user's channels with what they are showing, then today's
//! matches still to come. Each becomes an item, so the row is like any other.

use std::collections::HashSet;

use serde_json::{Value, json};

use crate::CoreError;
use crate::jellyfin::{Client, Item};
use crate::sports::{Fixture, Hub, MatchStatus, Team};
use werk_api::BaseItemDtoAiostreams;

const SHOWN: usize = 24;

/// What the row is made of.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LiveRow {
    pub channels: bool,
    pub sports: bool,
    /// The leagues picked, as the setting keeps them.
    pub leagues: String,
    /// Followed teams, as `sport/league/id`.
    pub teams: Vec<String>,
    /// The channels last watched, newest first.
    pub recent: Vec<String>,
}

/// A channel as a card: its name over what it is showing.
fn channel(raw: &Value) -> Option<Item> {
    let line = raw["CurrentProgram"]["Name"].as_str().unwrap_or_default();
    let mut item: Item = serde_json::from_value(raw.clone()).ok()?;
    item.kind = Some("TvChannel".into());
    item.aiostreams = Some(BaseItemDtoAiostreams {
        live: Some(json!({ "line": line })),
        ..Default::default()
    });
    Some(item)
}

/// Gives each channel the programme on now. One without keeps its name alone.
pub async fn on_now(client: &Client, channels: &mut [Value]) {
    if channels.is_empty() {
        return;
    }
    let now = jiff::Timestamp::now().to_string();
    let ids: Vec<&Value> = channels.iter().map(|c| &c["Id"]).collect();
    let body = json!({ "UserId": client.user_id, "ChannelIds": ids,
        "MinEndDate": now, "MaxStartDate": now });
    let Ok(answer) = client.post::<Value>("/LiveTv/Programs", &body).await else {
        return;
    };
    for programme in answer["Items"].as_array().into_iter().flatten() {
        let of = &programme["ChannelId"];
        for channel in channels.iter_mut().filter(|c| &c["Id"] == of) {
            channel["CurrentProgram"] = programme.clone();
        }
    }
}

/// A match as a card: the crests either side of the score, under its state.
fn fixture(f: &Fixture, league: &str, hide: bool) -> Item {
    let score = match (&f.home_score, &f.away_score) {
        (Some(x), Some(y)) if !hide => format!("{x} – {y}"),
        (Some(_), Some(_)) => "– –".into(),
        _ => "v".into(),
    };
    let crest = |t: &Option<Team>| t.as_ref().and_then(|t| t.logo.clone());
    Item {
        id: format!("match:{}/{}", f.competition, f.event_id),
        name: Some(f.title.clone()),
        kind: Some("Match".into()),
        aiostreams: Some(BaseItemDtoAiostreams {
            live: Some(json!({
                "line": league,
                "state": state(f),
                "score": score,
                "crests": [crest(&f.home), crest(&f.away)],
            })),
            ..Default::default()
        }),
        ..Default::default()
    }
}

fn state(f: &Fixture) -> String {
    match f.status {
        MatchStatus::Halftime => crate::i18n::current::tr("Half-time"),
        MatchStatus::Live => f
            .clock
            .clone()
            .filter(|c| !c.is_empty() && c != "0.0")
            .unwrap_or_else(|| "Live".into()),
        _ => f.start.parse::<jiff::Timestamp>().map_or_else(
            |_| String::new(),
            |t| {
                t.to_zoned(jiff::tz::TimeZone::system())
                    .strftime(crate::i18n::current::clock_format())
                    .to_string()
            },
        ),
    }
}

type Listed<'a> = Vec<(&'a Fixture, &'a str)>;

/// Matches on now and those to come, each with followed teams first, then by
/// kickoff.
fn split<'a>(hub: &'a Hub, teams: &[String]) -> (Listed<'a>, Listed<'a>) {
    let followed = |f: &Fixture| {
        [&f.home, &f.away]
            .into_iter()
            .flatten()
            .any(|t| teams.contains(&format!("{}/{}", f.competition, t.id)))
    };
    let (mut now, mut later) = (Vec::new(), Vec::new());
    for group in &hub.groups {
        for f in &group.fixtures {
            let entry = (f, group.competition.name.as_str());
            match f.status {
                MatchStatus::Live | MatchStatus::Halftime => now.push(entry),
                MatchStatus::Scheduled => later.push(entry),
                _ => {}
            }
        }
    }
    for list in [&mut now, &mut later] {
        list.sort_by(|a, b| (!followed(a.0), &a.0.start).cmp(&(!followed(b.0), &b.0.start)));
    }
    (now, later)
}

/// Puts the row in order.
fn arrange(hub: Option<&Hub>, channels: &[Value], teams: &[String], hide: bool) -> Vec<Item> {
    let (now, later) = hub.map_or_else(Default::default, |h| split(h, teams));
    let card = |(f, league): &(&Fixture, &str)| fixture(f, league, hide);
    let mut seen = HashSet::new();
    let shown = channels
        .iter()
        .filter_map(channel)
        .filter(|c| seen.insert(c.id.clone()));
    now.iter()
        .map(card)
        .chain(shown)
        .chain(later.iter().map(card))
        .take(SHOWN)
        .collect()
}

impl LiveRow {
    /// The favourites and the recently played, with what each is showing. A
    /// server with no Live TV view has none, as the web app has it.
    async fn channels(&self, client: &Client) -> Result<Vec<Value>, CoreError> {
        let user = ("userId", client.user_id.clone().unwrap_or_default());
        let views: Value = client
            .get("/UserViews", std::slice::from_ref(&user))
            .await?;
        let mut found = views["Items"].as_array().into_iter().flatten();
        if !found.any(|v| v["CollectionType"] == "livetv") {
            return Ok(Vec::new());
        }
        // The server reads every channel's guide before answering with what is
        // on, so the list comes first and the programmes are asked for after.
        let now = ("addCurrentProgram", "false".to_owned());
        let favourites: Value = client
            .get(
                "/LiveTv/Channels",
                &[
                    user.clone(),
                    now.clone(),
                    ("isFavorite", "true".into()),
                    ("limit", SHOWN.to_string()),
                ],
            )
            .await?;
        let mut all = favourites["Items"].as_array().cloned().unwrap_or_default();
        if !self.recent.is_empty() {
            let ids = ("ids", self.recent.join(","));
            let recent: Value = client.get("/Items", &[user, now, ids]).await?;
            all.extend(recent["Items"].as_array().cloned().unwrap_or_default());
        }
        on_now(client, &mut all).await;
        Ok(all)
    }

    async fn hub(&self, client: &Client) -> Result<Hub, CoreError> {
        let now = jiff::Zoned::now();
        let tz = -now.offset().seconds() / 60;
        client
            .get(
                "/Werk/Sports/Hub",
                &[
                    ("date", now.date().to_string()),
                    ("leagues", self.leagues.clone()),
                    ("tz", tz.to_string()),
                ],
            )
            .await
    }

    /// The row's cards. A source that fails leaves the other's standing; `hide`
    /// keeps scores back.
    pub async fn fetch(&self, client: &Client, hide: bool) -> Result<Vec<Item>, CoreError> {
        let channels = async {
            if self.channels {
                self.channels(client).await
            } else {
                Ok(Vec::new())
            }
        };
        let hub = async {
            if self.sports && !self.leagues.is_empty() {
                self.hub(client).await.ok()
            } else {
                None
            }
        };
        let (channels, hub) = tokio::join!(channels, hub);
        let channels = match channels {
            Err(error) if hub.is_none() => return Err(error),
            other => other.unwrap_or_default(),
        };
        Ok(arrange(hub.as_ref(), &channels, &self.teams, hide))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::jellyfin::ItemExt;

    #[test]
    fn live_matches_come_first_then_channels_then_later_with_followed_teams_ahead() {
        let fixture = |id: &str, status: &str, start: &str, home: &str| {
            json!({
                "id": id, "eventId": id, "competition": "soccer/eng.1", "sport": "soccer",
                "title": id, "start": start, "status": status, "statusText": "",
                "home": {"id": home, "name": home, "shortName": home, "abbr": home},
                "homeScore": "1", "awayScore": "0",
            })
        };
        let hub: Hub = serde_json::from_value(json!({
            "date": "2026-12-22", "live": 1, "latest": [], "partial": false,
            "groups": [{
                "competition": {"key": "soccer/eng.1", "sport": "soccer",
                                "league": "eng.1", "name": "Premier League"},
                "fixtures": [
                    fixture("late", "scheduled", "2026-12-22T20:00:00Z", "a"),
                    fixture("ours", "scheduled", "2026-12-22T21:00:00Z", "mine"),
                    fixture("on", "live", "2026-12-22T12:00:00Z", "b"),
                    fixture("over", "finished", "2026-12-22T10:00:00Z", "c"),
                ],
            }],
        }))
        .expect("hub");
        let channels = [
            json!({"Id": "c1", "Name": "One", "CurrentProgram": {"Name": "News"}}),
            json!({"Id": "c1", "Name": "One"}),
        ];
        let teams = ["soccer/eng.1/mine".to_owned()];
        let cards = arrange(Some(&hub), &channels, &teams, true);
        let ids: Vec<&str> = cards.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(
            ids,
            [
                "match:soccer/eng.1/on",
                "c1",
                "match:soccer/eng.1/ours",
                "match:soccer/eng.1/late"
            ]
        );
        let live = |i: usize, key: &str| cards[i].extras().live.as_ref().map(|v| v[key].clone());
        assert_eq!(live(0, "score"), Some(json!("– –")));
        assert_eq!(live(1, "line"), Some(json!("News")));
    }

    #[tokio::test]
    async fn channels_show_only_where_the_server_has_a_live_tv_view() {
        use wiremock::matchers::path;
        use wiremock::{Mock, MockServer, ResponseTemplate};

        for (view, expected) in [("movies", 0), ("livetv", 1)] {
            let server = MockServer::start().await;
            let answers = [
                ("/UserViews", json!({"Items": [{"CollectionType": view}]})),
                (
                    "/LiveTv/Channels",
                    json!({"Items": [{"Id": "c1", "Name": "One"}]}),
                ),
                ("/Items", json!({"Items": []})),
                (
                    "/LiveTv/Programs",
                    json!({"Items": [{"ChannelId": "c1", "Name": "News"}]}),
                ),
            ];
            for (at, body) in answers {
                Mock::given(path(at))
                    .respond_with(ResponseTemplate::new(200).set_body_json(body))
                    .mount(&server)
                    .await;
            }
            let client = Client::new(
                crate::build_http_client("test").expect("client"),
                server.uri(),
                crate::jellyfin::client::Device {
                    name: "tv".into(),
                    id: "d".into(),
                    version: "1".into(),
                },
            );
            let row = LiveRow {
                channels: true,
                recent: vec!["c2".into()],
                ..Default::default()
            };
            let cards = row.fetch(&client, false).await.expect("row");
            assert_eq!(cards.len(), expected);
            let line = cards.first().and_then(|c| c.extras().live.as_ref());
            assert!(line.is_none_or(|l| l["line"] == "News"));
        }
    }
}
