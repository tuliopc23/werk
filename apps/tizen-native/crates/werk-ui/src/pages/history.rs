//! What has been watched, day by day, and taking it out of the history. The
//! web app's `app/history`.

use std::collections::BTreeSet;

use serde::Deserialize;
use serde_json::{Value, json};
use werk_app::action::Action;
use werk_app::load::Loader;
use werk_app::route::Route;
use werk_app::screen::{Block, Button, Line, Screen, Shape, Tail};
use werk_core::i18n::current::{tr, tr1, trn, trp};
use werk_core::jellyfin::Item;

use crate::pages::block::{Cx, Page};
use crate::pages::common::art;

/// One title's place in the history.
#[derive(Debug, Clone, Default)]
struct Entry {
    user: String,
    key: String,
    id: String,
    series: Option<String>,
    title: String,
    code: String,
    played: bool,
    count: i64,
    position_ms: i64,
    duration_ms: i64,
    /// Milliseconds since 1970, or 0 where the server gave none.
    at: i64,
    tracker: String,
    /// What its picture is made from.
    item: Item,
}

fn entry(item: &Value, user: &str) -> Entry {
    let data = &item["UserData"];
    let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    let number = item["ParentIndexNumber"]
        .as_i64()
        .zip(item["IndexNumber"].as_i64());
    let series = item["SeriesId"].as_str().map(str::to_owned);
    Entry {
        user: user.to_owned(),
        key: text(&item["Id"]),
        id: text(&item["Id"]),
        title: series
            .as_ref()
            .map_or_else(|| text(&item["Name"]), |_| text(&item["SeriesName"])),
        code: number.map_or_else(String::new, |(s, e)| format!("S{s} E{e}")),
        series,
        played: data["Played"] == true,
        count: data["PlayCount"].as_i64().unwrap_or(1),
        position_ms: data["PlaybackPositionTicks"].as_i64().unwrap_or(0) / 10_000,
        duration_ms: item["RunTimeTicks"].as_i64().unwrap_or(0) / 10_000,
        at: data["LastPlayedDate"]
            .as_str()
            .and_then(|d| d.parse::<jiff::Timestamp>().ok())
            .map_or(0, jiff::Timestamp::as_millisecond),
        item: Item::deserialize(item).unwrap_or_default(),
        tracker: String::new(),
    }
}

/// One of the server's own history entries, which carry more.
fn kept(value: &Value) -> Entry {
    let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    let mut e = entry(&value["item"], value["userId"].as_str().unwrap_or_default());
    e.key = text(&value["itemKey"]);
    e.played = value["played"] == true;
    e.count = value["playCount"].as_i64().unwrap_or(1);
    e.position_ms = value["positionMs"].as_i64().unwrap_or(0);
    e.duration_ms = value["durationMs"].as_i64().unwrap_or(0);
    e.at = value["lastPlayedAt"]
        .as_i64()
        .or_else(|| value["sortAt"].as_i64())
        .unwrap_or(0);
    e.tracker = text(&value["tracker"]);
    if e.tracker.is_empty() && value["origin"] == "local" {
        e.tracker = tr("Here");
    }
    e
}

fn date(at: i64) -> Option<jiff::Zoned> {
    let at = jiff::Timestamp::from_millisecond(at)
        .ok()
        .filter(|_| at > 0)?;
    Some(at.to_zoned(jiff::tz::TimeZone::system()))
}

fn clock(ms: i64) -> String {
    let s = ms / 1000;
    let (h, m, s) = (s / 3600, s / 60 % 60, s % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

#[derive(Debug, Clone)]
struct Owner {
    id: String,
    name: String,
    played: i64,
    locked: bool,
}

/// A day's heading, how long was watched, and its titles: each a key and the
/// entries under it.
type Day = (String, i64, Vec<(String, Vec<usize>)>);

/// What the server answered with, a page at a time.
#[derive(Default)]
pub struct HistoryPage {
    entries: Vec<Entry>,
    cursor: Option<String>,
    owners: Vec<Owner>,
    sessions: Vec<String>,
    totals: [i64; 4],
    /// Without the server's history, only the signed-in user's own plays.
    own: bool,
    /// Whether the answer's titles aren't the watched ones.
    unlisted: bool,
    loaded: bool,
    failed: bool,
    user: Option<String>,
    here: bool,
    /// The table: a list to pick from and remove at once.
    picking: bool,
    picked: BTreeSet<usize>,
    /// Shows whose episodes are folded open, by day and show.
    open: BTreeSet<String>,
    said: Option<Action>,
}

const PAGE: usize = 50;

impl HistoryPage {
    fn fetch(&mut self, cx: &mut Cx<Self>) {
        let client = cx.client().clone();
        let (user, here) = (self.user.clone(), self.here);
        cx.load(
            async move {
                let activity = client.get::<Value>("/AIOStreams/Activity", &[]).await.ok();
                let history = if activity.is_some() {
                    let mut query = Vec::new();
                    if let Some(user) = user {
                        query.push(("userId", user));
                    }
                    if here {
                        query.push(("source", "local".into()));
                    }
                    client
                        .get::<Value>("/AIOStreams/History", &query)
                        .await
                        .ok()
                } else {
                    None
                };
                (activity, history)
            },
            |p, cx, (activity, history)| {
                let (Some(activity), Some(history)) = (activity, history) else {
                    p.own = true;
                    p.more(cx, true);
                    p.count(cx);
                    return;
                };
                p.own = false;
                p.owners = activity["users"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|u| {
                        Some(Owner {
                            id: u["user"]["Id"].as_str()?.to_owned(),
                            name: u["user"]["Name"].as_str().unwrap_or_default().to_owned(),
                            played: u["counts"]["played"].as_i64()?,
                            locked: u["locked"] == true,
                        })
                    })
                    .collect();
                p.sessions = playing(&activity["sessions"]);
                p.loaded = true;
                p.entries = history["items"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(kept)
                    .collect();
                p.cursor = history["cursor"].as_str().map(str::to_owned);
                p.picked.clear();
            },
        );
    }

    /// The signed-in user's own counts, where the server keeps no history.
    fn count(&mut self, cx: &mut Cx<Self>) {
        let client = cx.client().clone();
        cx.load(
            async move {
                let user = client.user();
                let ask = [
                    ("/Items", "IsPlayed", "Movie"),
                    ("/Items", "IsPlayed", "Episode"),
                    ("/UserItems/Resume", "", ""),
                    ("/Items", "IsFavorite", "Movie,Series"),
                ];
                let mut totals = [0; 4];
                for (i, (path, filter, kinds)) in ask.into_iter().enumerate() {
                    let mut query = vec![
                        ("userId", user.clone()),
                        ("limit", "0".into()),
                        ("enableTotalRecordCount", "true".into()),
                    ];
                    if !filter.is_empty() {
                        query.push(("filters", filter.into()));
                        query.push(("includeItemTypes", kinds.into()));
                        query.push(("recursive", "true".into()));
                    }
                    if let Ok(answer) = client.get::<Value>(path, &query).await {
                        totals[i] = answer["TotalRecordCount"].as_i64().unwrap_or(0);
                    }
                }
                let asked = [("activeWithinSeconds", "960".to_owned())];
                let sessions = client.get::<Value>("/Sessions", &asked).await;
                (totals, playing(&sessions.unwrap_or_default()))
            },
            |p, _, (totals, sessions)| {
                p.totals = totals;
                p.sessions = sessions;
            },
        );
    }

    /// Reads the next page, or the first one over.
    fn more(&mut self, cx: &mut Cx<Self>, fresh: bool) {
        let client = cx.client().clone();
        let own = self.own;
        let cursor = if fresh { None } else { self.cursor.clone() };
        let (user, here) = (self.user.clone(), self.here);
        cx.load(
            async move {
                let me = client.user();
                if own {
                    let start: usize = cursor.and_then(|c| c.parse().ok()).unwrap_or(0);
                    let query = [
                        ("userId", me.clone()),
                        ("filters", "IsPlayed".into()),
                        ("sortBy", "DatePlayed".into()),
                        ("sortOrder", "Descending".into()),
                        ("includeItemTypes", "Movie,Episode".into()),
                        ("recursive", "true".into()),
                        ("startIndex", start.to_string()),
                        ("limit", PAGE.to_string()),
                        ("enableTotalRecordCount", "true".into()),
                    ];
                    let answer = client.get::<Value>("/Items", &query).await.ok()?;
                    let all: Vec<Entry> = answer["Items"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .map(|i| entry(i, &me))
                        .collect();
                    let end = start + all.len();
                    let total = answer["TotalRecordCount"].as_u64().unwrap_or(0);
                    let next = (!all.is_empty() && (end as u64) < total).then(|| end.to_string());
                    return Some((all, next));
                }
                let mut query = Vec::new();
                if let Some(user) = user {
                    query.push(("userId", user));
                }
                if here {
                    query.push(("source", "local".into()));
                }
                if let Some(cursor) = cursor {
                    query.push(("cursor", cursor));
                }
                let answer = client
                    .get::<Value>("/AIOStreams/History", &query)
                    .await
                    .ok()?;
                let all = answer["items"].as_array().into_iter().flatten();
                let next = answer["cursor"].as_str().map(str::to_owned);
                Some((all.map(kept).collect(), next))
            },
            move |p, _, answer| {
                p.loaded = true;
                let Some((all, next)) = answer else {
                    p.failed = true;
                    return;
                };
                p.failed = false;
                if fresh {
                    p.entries.clear();
                    p.picked.clear();
                }
                p.unlisted |= p.own && all.iter().any(|e| !e.played);
                p.entries.extend(all);
                p.cursor = next;
            },
        );
    }

    fn name_of(&self, user: &str) -> &str {
        self.owners
            .iter()
            .find(|o| o.id == user)
            .map_or("", |o| o.name.as_str())
    }

    fn status(e: &Entry) -> String {
        if e.played && e.count > 1 {
            tr1("Watched ×{playCount}", "playCount", &e.count.to_string())
        } else if e.played {
            tr("Watched")
        } else if e.duration_ms > 0 {
            format!("{} / {}", clock(e.position_ms), clock(e.duration_ms))
        } else {
            clock(e.position_ms)
        }
    }

    fn line(&self, loader: &Loader, i: usize, named: bool) -> Line {
        let e = &self.entries[i];
        let mut detail = vec![e.code.clone()];
        if named && self.user.is_none() && self.owners.len() > 1 {
            detail.push(self.name_of(&e.user).to_owned());
        }
        if self.picking {
            detail.extend(date(e.at).map(|d| d.strftime("%-d %b %Y %H:%M").to_string()));
        }
        detail.push(e.tracker.clone());
        detail.retain(|d| !d.is_empty());
        let image = art(loader.client()).landscape(&e.item, 120.0);
        let line = Line::new(format!("entry:{i}"), e.title.clone())
            .detail(detail.join(" · "))
            .value(Self::status(e))
            .image(image);
        if self.picking && self.picked.contains(&i) {
            line.tail(Tail::Check)
        } else {
            line
        }
    }

    /// The entries of each day, a show's episodes together, newest first.
    fn days(&self) -> Vec<Day> {
        let mut days: Vec<Day> = Vec::new();
        for (i, e) in self.entries.iter().enumerate() {
            let heading = date(e.at).map_or_else(
                || tr("Date not known"),
                |d| d.strftime("%A %-d %B %Y").to_string(),
            );
            let at = match days.iter().position(|d| d.0 == heading) {
                Some(at) => at,
                None => {
                    days.push((heading, 0, Vec::new()));
                    days.len() - 1
                }
            };
            let day = &mut days[at];
            if e.played && e.at > 0 {
                day.1 += e.duration_ms;
            }
            let tile = format!("{}|{}", e.user, e.series.as_ref().unwrap_or(&e.key));
            match day.2.iter_mut().find(|t| t.0 == tile) {
                Some(found) => found.1.push(i),
                None => day.2.push((tile, vec![i])),
            }
        }
        days
    }

    fn totals_line(&self) -> String {
        let [movies, episodes, resume, favourites] = self.totals;
        let mut parts = Vec::new();
        if movies > 0 && episodes > 0 {
            let movies = trp(
                "{movieCount, plural, one {# movie} other {# movies}}",
                "movieCount",
                movies,
            );
            let episodes = trp(
                "{episodeCount, plural, one {# episode} other {# episodes}}",
                "episodeCount",
                episodes,
            );
            parts.push(trn(
                "{movies} and {episodes} watched",
                &[("movies", &movies), ("episodes", &episodes)],
            ));
        } else if movies > 0 {
            parts.push(trp(
                "{movieCount, plural, one {# movie watched} other {# movies watched}}",
                "movieCount",
                movies,
            ));
        } else if episodes > 0 {
            parts.push(trp(
                "{episodeCount, plural, one {# episode watched} other {# episodes watched}}",
                "episodeCount",
                episodes,
            ));
        }
        if resume > 0 {
            parts.push(trp(
                "{inProgress, plural, one {# in progress} other {# in progress}}",
                "inProgress",
                resume,
            ));
        }
        if favourites > 0 {
            parts.push(trp(
                "{favorites, plural, one {# favourite} other {# favourites}}",
                "favorites",
                favourites,
            ));
        }
        parts.join(" · ")
    }

    /// The menu of one title, or of a show's episodes of a day.
    fn menu(&self, cx: &mut Cx<Self>, picked: &[usize]) {
        let Some(first) = picked.first().map(|i| &self.entries[*i]) else {
            return;
        };
        let list = picked
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(",");
        let locked = first.user != cx.client().user()
            && self.owners.iter().any(|o| o.id == first.user && o.locked);
        let mut lines = Vec::new();
        if picked.len() == 1 {
            lines.push(Line::new(format!("open:{list}"), "Open"));
        }
        if !locked && picked.iter().any(|i| self.entries[*i].played) {
            lines.push(Line::new(format!("unmark:{list}"), "Mark unwatched"));
        }
        if !self.own {
            lines.push(Line::new(format!("remove:{list}"), "Remove from history"));
        }
        cx.menu(first.title.clone(), lines);
    }

    /// Takes these out of the server's history, then reads it again.
    fn remove(&mut self, cx: &mut Cx<Self>, picked: &[usize]) {
        let mut users: Vec<(String, Vec<String>)> = Vec::new();
        for e in picked.iter().filter_map(|i| self.entries.get(*i)) {
            match users.iter_mut().find(|u| u.0 == e.user) {
                Some(found) => found.1.push(e.key.clone()),
                None => users.push((e.user.clone(), vec![e.key.clone()])),
            }
        }
        let client = cx.client().clone();
        cx.load(
            async move {
                let mut removed = 0;
                for (user, keys) in users {
                    let body = json!({ "userId": user, "itemKeys": keys });
                    if let Ok(answer) = client
                        .post::<Value>("/AIOStreams/History/Clear", &body)
                        .await
                    {
                        removed += answer["cleared"].as_i64().unwrap_or(0);
                    }
                }
                removed
            },
            |p, cx, removed| {
                p.said = Some(Action::Toast(trp(
                    "{removed, plural, one {Removed # from the history} other {Removed # from the history}}",
                    "removed",
                    removed,
                )));
                p.fetch(cx);
            },
        );
    }
}

/// What someone is watching now, one line each.
fn playing(sessions: &Value) -> Vec<String> {
    sessions
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|s| {
            let title = s["NowPlayingItem"]["Name"].as_str()?;
            let who = s["UserName"].as_str().unwrap_or_default();
            let device = s["DeviceName"].as_str().unwrap_or_default();
            Some(format!("{who} · {title} · {device}"))
        })
        .collect()
}

fn numbers(list: &str) -> Vec<usize> {
    list.split(',').filter_map(|n| n.parse().ok()).collect()
}

impl Page for HistoryPage {
    fn open(&mut self, cx: &mut Cx<Self>) {
        self.fetch(cx);
    }

    fn screen(&self, loader: &Loader) -> Screen {
        let mut blocks = vec![Block::Title("Activity".into())];
        let done = |blocks| Screen {
            blocks,
            ..Default::default()
        };
        if !self.loaded {
            blocks.push(Block::Loading(Shape::Wide));
            return done(blocks);
        }
        if self.failed {
            blocks.push(Block::Empty {
                title: "Your activity could not be read".into(),
                body: "The server did not answer. Check the connection and try again.".into(),
            });
            blocks.push(Block::Buttons(vec![Button::new("retry", "Try again")]));
            return done(blocks);
        }
        if self.unlisted {
            blocks.push(Block::Empty {
                title: "No activity on this server".into(),
                body: "This server can't list what you've watched.".into(),
            });
            return done(blocks);
        }
        if self.own {
            let totals = self.totals_line();
            if !totals.is_empty() {
                blocks.push(Block::Text(totals));
            }
        }
        if !self.sessions.is_empty() {
            blocks.push(Block::Lines(
                self.sessions
                    .iter()
                    .map(|s| Line::new("cast", s.clone()).tail(Tail::Chevron))
                    .collect(),
            ));
        }
        let tick = |id: String, label: String, on: bool| {
            let button = Button::new(id, label);
            if on { button.icon("check") } else { button }
        };
        if self.owners.len() > 1 {
            let mut people = vec![tick("who:".into(), tr("Everyone"), self.user.is_none())];
            people.extend(self.owners.iter().map(|o| {
                let on = self.user.as_deref() == Some(&o.id);
                tick(
                    format!("who:{}", o.id),
                    format!("{} {}", o.name, o.played),
                    on,
                )
            }));
            blocks.push(Block::Buttons(people));
        }
        let mut bar = vec![
            tick("days".into(), tr("Group by day"), !self.picking),
            tick("table".into(), tr("Table"), self.picking),
        ];
        if !self.own {
            bar.push(tick("all".into(), tr("Everything"), !self.here));
            bar.push(tick("here".into(), tr("Played here"), self.here));
            if self.user.is_some() {
                bar.push(Button::new("reset", "Reset"));
            }
        }
        blocks.push(Block::Buttons(bar));
        if self.entries.is_empty() {
            blocks.push(Block::Empty {
                title: "Nothing watched yet".into(),
                body: if self.here {
                    "Nothing has been played on this device yet.".into()
                } else {
                    "What you watch shows here, day by day.".into()
                },
            });
            blocks.push(Block::Buttons(vec![if self.here {
                Button::new("all", "Show everything")
            } else {
                Button::new("discover", "Browse Discover")
            }]));
            return done(blocks);
        }
        if self.picking {
            if !self.own && !self.picked.is_empty() {
                blocks.push(Block::Text(trp(
                    "{selected, plural, one {# selected} other {# selected}}",
                    "selected",
                    self.picked.len() as i64,
                )));
                blocks.push(Block::Buttons(vec![
                    Button::new("clear", "Clear selection"),
                    Button::new("remove-picked", "Remove from history"),
                ]));
            }
            if !self.own && self.picked.len() < self.entries.len() {
                blocks.push(Block::Buttons(vec![Button::new("pick-all", "Select all")]));
            }
            blocks.push(Block::Lines(
                (0..self.entries.len())
                    .map(|i| self.line(loader, i, true))
                    .collect(),
            ));
        } else {
            for (heading, watched, tiles) in self.days() {
                blocks.push(Block::Heading(heading.clone()));
                if watched > 0 {
                    let minutes = watched / 60_000;
                    let time = match (minutes / 60, minutes % 60) {
                        (0, m) => format!("{m} min"),
                        (h, m) => format!("{h} h {m} min"),
                    };
                    blocks.push(Block::Text(tr1("{time} watched", "time", &time)));
                }
                let mut lines = Vec::new();
                for (tile, mut all) in tiles {
                    if let [one] = all[..] {
                        lines.push(self.line(loader, one, true));
                        continue;
                    }
                    all.sort_by_key(|i| {
                        let code = &self.entries[*i].code;
                        let mut parts = code
                            .split(['S', ' ', 'E'])
                            .filter_map(|n| n.parse::<u32>().ok());
                        (parts.next(), parts.next())
                    });
                    let key = format!("{heading}|{tile}");
                    let open = self.open.contains(&key);
                    let (first, last) = (&self.entries[all[0]], &self.entries[all[all.len() - 1]]);
                    let count = trp(
                        "{episodeCount, plural, one {# episode} other {# episodes}}",
                        "episodeCount",
                        all.len() as i64,
                    );
                    let list = all.iter().map(ToString::to_string).collect::<Vec<_>>();
                    let mut line = self.line(loader, all[0], true);
                    line.id = format!("tile:{key}|{}", list.join(","));
                    line.detail = format!("{count} · {} – {}", first.code, last.code);
                    line.value = tr(if open {
                        "Hide episodes"
                    } else {
                        "Show episodes"
                    });
                    lines.push(line);
                    if open {
                        lines.extend(all.iter().map(|i| self.line(loader, *i, false)));
                    }
                }
                blocks.push(Block::Lines(lines));
            }
        }
        if self.cursor.is_some() {
            blocks.push(Block::Buttons(vec![Button::new("more", "Show more")]));
        }
        done(blocks)
    }

    fn activate(&mut self, cx: &mut Cx<Self>, id: &str) -> Option<Action> {
        match id {
            "days" | "table" => {
                self.picking = id == "table";
                self.picked.clear();
            }
            "all" | "here" => {
                self.here = id == "here";
                self.fetch(cx);
            }
            "retry" => self.fetch(cx),
            "more" => self.more(cx, false),
            "clear" => self.picked.clear(),
            "pick-all" => self.picked = (0..self.entries.len()).collect(),
            "remove-picked" => {
                let picked: Vec<usize> = self.picked.iter().copied().collect();
                self.remove(cx, &picked);
            }
            "discover" => return Some(Action::Switch(Route::Discover { view_id: None })),
            "cast" => {
                return Some(Action::Open(Route::Cast {
                    item_id: None,
                    start_ms: 0,
                }));
            }
            "reset" => {
                let name = self.name_of(self.user.as_deref().unwrap_or_default());
                let title = tr1("Reset {name}'s history", "name", name);
                cx.menu(
                    title,
                    vec![
                        Line::new("reset-yes", "Reset history").detail(
                            "Watched marks and resume points are removed from this server. Favourites stay. Titles a tracker still lists come back when it next syncs.",
                        ),
                        Line::new("reset-no", "Cancel"),
                    ],
                );
            }
            "reset-no" => {}
            "reset-yes" => {
                let client = cx.client().clone();
                let body = json!({ "userId": self.user });
                cx.load(
                    async move {
                        client
                            .post::<Value>("/AIOStreams/History/Clear", &body)
                            .await
                            .map_or(0, |a| a["cleared"].as_i64().unwrap_or(0))
                    },
                    |p, cx, cleared| {
                        p.said = Some(Action::Toast(trp(
                            "{cleared, plural, one {Removed # title from the history} other {Removed # titles from the history}}",
                            "cleared",
                            cleared,
                        )));
                        p.fetch(cx);
                    },
                );
            }
            _ => {
                let (what, rest) = id.split_once(':')?;
                match what {
                    "who" => {
                        self.user = Some(rest.to_owned()).filter(|u| !u.is_empty());
                        self.fetch(cx);
                    }
                    "entry" => {
                        let i: usize = rest.parse().ok()?;
                        if self.picking && !self.own {
                            if !self.picked.remove(&i) {
                                self.picked.insert(i);
                            }
                        } else {
                            let id = self.entries.get(i)?.id.clone();
                            return Some(Action::Open(Route::Item { id }));
                        }
                    }
                    "tile" => {
                        let (key, _) = rest.rsplit_once('|')?;
                        if !self.open.remove(key) {
                            self.open.insert(key.to_owned());
                        }
                    }
                    "open" => {
                        let id = self.entries.get(*numbers(rest).first()?)?.id.clone();
                        return Some(Action::Open(Route::Item { id }));
                    }
                    "remove" => self.remove(cx, &numbers(rest)),
                    "unmark" => {
                        let marked: Vec<(String, String)> = numbers(rest)
                            .into_iter()
                            .filter_map(|i| self.entries.get(i))
                            .filter(|e| e.played)
                            .map(|e| (e.id.clone(), e.user.clone()))
                            .collect();
                        let client = cx.client().clone();
                        cx.load(
                            async move {
                                for (item, user) in marked {
                                    let path = format!("/UserPlayedItems/{item}");
                                    let _ = client.delete(&path, &[("userId", user)]).await;
                                }
                            },
                            |p, cx, ()| {
                                p.said = Some(Action::Toast(tr("Marked unwatched")));
                                p.fetch(cx);
                            },
                        );
                    }
                    _ => {}
                }
            }
        }
        None
    }

    fn hold(&mut self, cx: &mut Cx<Self>, id: &str) {
        let picked = match id.split_once(':') {
            Some(("entry", i)) => numbers(i),
            Some(("tile", rest)) => rest
                .rsplit_once('|')
                .map_or_else(Vec::new, |t| numbers(t.1)),
            _ => return,
        };
        self.menu(cx, &picked);
    }

    fn action(&mut self) -> Option<Action> {
        self.said.take()
    }
}
