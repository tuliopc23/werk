//! Sports: the day's hub, a competition, a team and a match with the channels
//! showing it.

use std::time::Duration;

use serde_json::Value;
use werk_app::action::Action;
use werk_app::load::Loader;
use werk_app::route::Route;
use werk_app::screen::{Block, Button, Card, Line, Screen, Shape, Tail};
use werk_core::sports::{Fixture, Hub, MatchDetail, MatchStatus, StandingRow};

use super::block::{Cx, Page};
use crate::settings;

fn live(status: MatchStatus) -> bool {
    matches!(status, MatchStatus::Live | MatchStatus::Halftime)
}

fn kickoff(start: &str, format: &str) -> String {
    start
        .parse::<jiff::Timestamp>()
        .map(|t| {
            t.to_zoned(jiff::tz::TimeZone::system())
                .strftime(format)
                .to_string()
        })
        .unwrap_or_default()
}

/// The line over a match: its clock while live, its day and time before.
fn state(f: &Fixture) -> String {
    if live(f.status) {
        format!("● {}", f.clock.clone().unwrap_or(f.status_text.clone()))
    } else if f.status == MatchStatus::Scheduled {
        kickoff(&f.start, "%a %H:%M")
    } else {
        f.status_text.clone()
    }
}

fn side(name: Option<&str>, score: Option<&str>, hide: bool) -> String {
    match (name, score) {
        (Some(name), Some(score)) if !hide => format!("{score}   {name}"),
        (Some(name), _) => name.to_owned(),
        _ => String::new(),
    }
}

/// A match as a card; its id carries the way to its page.
fn card(f: &Fixture, hide: bool) -> Card {
    let (title, info) = match (&f.home, &f.away) {
        (Some(h), Some(a)) => (
            side(Some(&h.short_name), f.home_score.as_deref(), hide),
            side(Some(&a.short_name), f.away_score.as_deref(), hide),
        ),
        _ => (f.title.clone(), f.subtitle.clone().unwrap_or_default()),
    };
    Card {
        id: format!("match:{}/{}", f.competition, f.event_id),
        title,
        info,
        meta: state(f),
        ..Default::default()
    }
}

fn open(id: &str) -> Option<Action> {
    let (kind, rest) = id.split_once(':')?;
    let mut parts = rest.split('/');
    let (sport, league) = (parts.next()?.to_owned(), parts.next()?.to_owned());
    Some(Action::Open(match kind {
        "match" => Route::Match {
            sport,
            league,
            event_id: parts.next()?.into(),
        },
        "team" => Route::Team {
            sport,
            league,
            team_id: parts.next()?.into(),
        },
        "competition" => Route::Competition { sport, league },
        _ => return None,
    }))
}

fn hide_scores(loader: &Loader) -> bool {
    settings::on(loader.store(), &loader.client().user(), "sportsHideScores")
}

fn failed(title: &str, error: &str) -> Vec<Block> {
    vec![
        Block::Empty {
            title: title.into(),
            body: error.into(),
        },
        Block::Buttons(vec![Button::new("retry", "Try again").icon("retry")]),
    ]
}

#[derive(Default)]
pub struct HubPage {
    hub: Option<Hub>,
    /// Days from today.
    day: i32,
    reveal: bool,
    error: String,
}

impl HubPage {
    fn date(&self) -> String {
        jiff::Zoned::now()
            .date()
            .checked_add(jiff::Span::new().days(self.day))
            .map(|d| d.to_string())
            .unwrap_or_default()
    }

    fn fetch(&mut self, cx: &mut Cx<Self>) {
        let user = cx.client().user();
        let leagues = settings::get(cx.loader.store(), &user, "sportsLeagues");
        let date = self.date();
        let tz = jiff::Zoned::now().offset().seconds() / 60;
        let asked = date.clone();
        cx.get(
            "/Werk/Sports/Hub",
            vec![
                ("date", date),
                ("leagues", leagues),
                ("tz", (-tz).to_string()),
            ],
            move |p, _, answer| {
                if p.date() != asked {
                    return;
                }
                match answer {
                    Ok(value) => {
                        p.hub = serde_json::from_value(value).ok();
                        p.error.clear();
                    }
                    Err(error) => p.error = error,
                }
            },
        );
    }
}

impl Page for HubPage {
    fn open(&mut self, cx: &mut Cx<Self>) {
        self.fetch(cx);
    }

    fn screen(&self, loader: &Loader) -> Screen {
        let hide = hide_scores(loader) && !self.reveal;
        let label = match self.day {
            0 => "Today".to_owned(),
            -1 => "Yesterday".into(),
            1 => "Tomorrow".into(),
            _ => kickoff(&format!("{}T12:00:00Z", self.date()), "%a %-d %b"),
        };
        let mut blocks = vec![
            Block::Title("Sports".into()),
            Block::Buttons(vec![
                Button::new("earlier", "").icon("arrow-left"),
                Button::new("today", label),
                Button::new("later", "").icon("arrow-right"),
                Button::new("leagues", "Leagues"),
                Button::new(
                    "spoilers",
                    if hide {
                        "Scores hidden"
                    } else {
                        "Scores shown"
                    },
                )
                .icon("eye"),
            ]),
        ];
        match &self.hub {
            None if self.error.is_empty() => blocks.push(Block::Loading(Shape::Match)),
            None => blocks.extend(failed("Sports data is unavailable", &self.error)),
            Some(hub) => {
                let now: Vec<Card> = hub
                    .groups
                    .iter()
                    .flat_map(|g| &g.fixtures)
                    .filter(|f| live(f.status))
                    .map(|f| card(f, hide))
                    .collect();
                blocks.push(Block::Rail {
                    key: "live".into(),
                    title: "Live now".into(),
                    shape: Shape::Match,
                    cards: now,
                });
                for group in &hub.groups {
                    blocks.push(Block::Rail {
                        key: group.competition.key.clone(),
                        title: group.competition.name.clone(),
                        shape: Shape::Match,
                        cards: group.fixtures.iter().map(|f| card(f, hide)).collect(),
                    });
                }
                if hub.groups.iter().all(|g| g.fixtures.is_empty()) {
                    blocks.push(Block::Empty {
                        title: "No matches".into(),
                        body: "Your leagues have nothing on this day.".into(),
                    });
                }
                blocks.push(Block::Rail {
                    key: "latest".into(),
                    title: "Latest results".into(),
                    shape: Shape::Match,
                    cards: hub.latest.iter().map(|f| card(f, hide)).collect(),
                });
                blocks.push(Block::Heading("Competitions".into()));
                blocks.push(Block::Buttons(
                    hub.groups
                        .iter()
                        .map(|g| {
                            Button::new(
                                format!("competition:{}", g.competition.key),
                                &g.competition.name,
                            )
                        })
                        .collect(),
                ));
            }
        }
        Screen {
            blocks,
            bar: true,
            tab: Some(1),
            ..Default::default()
        }
    }

    fn activate(&mut self, cx: &mut Cx<Self>, id: &str) -> Option<Action> {
        match id {
            "earlier" | "later" | "today" => {
                self.day = match id {
                    "earlier" => self.day - 1,
                    "later" => self.day + 1,
                    _ => 0,
                };
                self.hub = None;
                self.fetch(cx);
            }
            "spoilers" => self.reveal = !self.reveal,
            "leagues" => {
                return Some(Action::Open(Route::Settings {
                    section: Some("sports".into()),
                }));
            }
            "retry" => self.fetch(cx),
            _ => return open(id),
        }
        None
    }

    fn every(&self) -> Option<Duration> {
        Some(Duration::from_secs(30))
    }

    fn tick(&mut self, cx: &mut Cx<Self>) {
        if self.hub.as_ref().is_some_and(|h| h.live > 0) {
            self.fetch(cx);
        }
    }
}

pub struct MatchPage {
    key: String,
    event: String,
    detail: Option<MatchDetail>,
    channels: Option<Vec<Value>>,
    reveal: bool,
    error: String,
}

impl MatchPage {
    pub fn new(sport: &str, league: &str, event: &str) -> Self {
        MatchPage {
            key: format!("{sport}/{league}"),
            event: event.into(),
            detail: None,
            channels: None,
            reveal: false,
            error: String::new(),
        }
    }

    fn fetch(&mut self, cx: &mut Cx<Self>) {
        cx.get(
            format!("/Werk/Sports/Matches/{}/{}", self.key, self.event),
            Vec::new(),
            |p, _, answer| match answer {
                Ok(value) => {
                    p.detail = serde_json::from_value(value).ok();
                    p.error.clear();
                }
                Err(error) => p.error = error,
            },
        );
    }

    fn watch(&mut self, cx: &mut Cx<Self>) {
        let user = cx.client().user();
        let store = cx.loader.store().clone();
        let pref = |key| settings::get(&store, &user, key);
        cx.get(
            format!("/Werk/Sports/Matches/{}/{}/Streams", self.key, self.event),
            vec![
                ("userId", user.clone()),
                ("lang", pref("sportsLanguages")),
                ("region", pref("sportsRegions")),
                ("useBroadcasters", pref("sportsBroadcasters")),
                ("minQuality", pref("sportsQuality")),
            ],
            |p, _, answer| {
                p.channels = Some(
                    answer
                        .ok()
                        .and_then(|v| v.as_array().cloned())
                        .unwrap_or_default(),
                );
            },
        );
    }
}

impl Page for MatchPage {
    fn open(&mut self, cx: &mut Cx<Self>) {
        self.fetch(cx);
        self.watch(cx);
    }

    fn screen(&self, loader: &Loader) -> Screen {
        let hide = hide_scores(loader) && !self.reveal;
        let Some(detail) = &self.detail else {
            let blocks = if self.error.is_empty() {
                vec![Block::Space(200.0), Block::Loading(Shape::Match)]
            } else {
                failed("This match couldn't be loaded", &self.error)
            };
            return Screen {
                blocks,
                ..Default::default()
            };
        };
        let f = &detail.fixture;
        let name = match (&f.home, &f.away) {
            (Some(h), Some(a)) => match (&f.home_score, &f.away_score) {
                (Some(x), Some(y)) if !hide => {
                    format!("{}  {x} – {y}  {}", h.short_name, a.short_name)
                }
                _ => format!("{}  v  {}", h.short_name, a.short_name),
            },
            _ => f.title.clone(),
        };
        let facts = [
            Some(state(f)),
            Some(kickoff(&f.start, "%a %-d %b, %H:%M")),
            f.venue.clone(),
            f.city.clone(),
        ]
        .into_iter()
        .flatten()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("  ·  ");
        let goals = if hide {
            String::new()
        } else {
            f.goals
                .iter()
                .map(|g| format!("{} {}", g.player, g.minute))
                .collect::<Vec<_>>()
                .join(", ")
        };
        let mut buttons = Vec::new();
        for (team, side) in [(&f.home, "home"), (&f.away, "away")] {
            if let Some(team) = team {
                buttons.push(Button::new(
                    format!("team:{}/{}", self.key, team.id),
                    format!("{} ({side})", team.short_name),
                ));
            }
        }
        if hide {
            buttons.push(Button::new("reveal", "Show the score").icon("eye"));
        }
        let mut blocks = vec![
            Block::Space(16.0),
            Block::Hero {
                logo: None,
                title: name,
                facts,
                overview: goals,
                buttons,
            },
            Block::Heading("Watch".into()),
        ];
        match &self.channels {
            None => blocks.push(Block::Text("Finding channels…".into())),
            Some(list) if list.is_empty() => {
                let listed = f.broadcasts.join(", ");
                blocks.push(Block::Text(if listed.is_empty() {
                    "Add a live TV catalog on your server to watch matches here.".into()
                } else {
                    format!("None of your channels matched. Broadcasters: {listed}.")
                }));
            }
            Some(list) => blocks.push(Block::Lines(
                list.iter()
                    .take(12)
                    .filter_map(|c| {
                        Some(
                            Line::new(
                                format!("channel:{}", c["channelId"].as_str()?),
                                c["channelName"].as_str()?,
                            )
                            .value(
                                [c["language"].as_str(), c["badge"].as_str()]
                                    .into_iter()
                                    .flatten()
                                    .collect::<Vec<_>>()
                                    .join("  ·  "),
                            )
                            .tail(Tail::Chevron),
                        )
                    })
                    .collect(),
            )),
        }
        if !hide {
            if !detail.events.is_empty() {
                blocks.push(Block::Heading("Events".into()));
                blocks.push(Block::Lines(
                    detail
                        .events
                        .iter()
                        .enumerate()
                        .map(|(i, e)| {
                            let who = if e.players.is_empty() {
                                e.text.clone().unwrap_or_default()
                            } else {
                                e.players.join(", ")
                            };
                            let kind = e.kind.replace('-', " ");
                            let title = format!("{}  {who}", e.minute).trim().to_owned();
                            if title.is_empty() {
                                Line::new(format!("event:{i}"), kind)
                            } else {
                                Line::new(format!("event:{i}"), title).value(kind)
                            }
                        })
                        .collect(),
                ));
            }
            if !detail.stats.is_empty() {
                blocks.push(Block::Heading("Statistics".into()));
                blocks.push(Block::Lines(
                    detail
                        .stats
                        .iter()
                        .enumerate()
                        .map(|(i, s)| {
                            Line::new(format!("stat:{i}"), &s.label)
                                .value(format!("{}  –  {}", s.home_display, s.away_display))
                        })
                        .collect(),
                ));
            }
        }
        for lineup in &detail.lineups {
            blocks.push(Block::Heading(format!(
                "{} line-up {}",
                if lineup.side == "home" {
                    "Home"
                } else {
                    "Away"
                },
                lineup.formation.clone().unwrap_or_default()
            )));
            blocks.push(Block::Lines(
                lineup
                    .players
                    .iter()
                    .filter(|p| p.starter)
                    .map(|p| {
                        Line::new(
                            format!("player:{}", p.id),
                            format!("{}  {}", p.jersey.clone().unwrap_or_default(), p.name),
                        )
                        .value(p.position.clone().unwrap_or_default())
                    })
                    .collect(),
            ));
        }
        for (i, bout) in detail.bouts.iter().enumerate() {
            blocks.push(Block::Lines(vec![
                Line::new(
                    format!("bout:{i}"),
                    bout.fighters
                        .iter()
                        .map(|f| f.name.clone())
                        .collect::<Vec<_>>()
                        .join("  v  "),
                )
                .detail(&bout.label),
            ]));
        }
        Screen {
            blocks,
            ..Default::default()
        }
    }

    fn activate(&mut self, cx: &mut Cx<Self>, id: &str) -> Option<Action> {
        if let Some(channel) = id.strip_prefix("channel:") {
            return Some(Action::Open(Route::Play {
                item_id: channel.into(),
                start_ms: None,
                version: None,
            }));
        }
        match id {
            "reveal" => {
                self.reveal = true;
                None
            }
            "retry" => {
                self.fetch(cx);
                None
            }
            _ => open(id),
        }
    }

    fn every(&self) -> Option<Duration> {
        Some(Duration::from_secs(30))
    }

    fn tick(&mut self, cx: &mut Cx<Self>) {
        if self.detail.as_ref().is_some_and(|d| live(d.fixture.status)) {
            self.fetch(cx);
        }
    }
}

fn table(key: &str, rows: &[StandingRow]) -> Block {
    Block::Lines(
        rows.iter()
            .map(|r| {
                let value = match (r.points, &r.percent) {
                    (Some(points), _) => format!("{points} pts"),
                    (None, Some(percent)) => percent.clone(),
                    _ => String::new(),
                };
                let n = |v: Option<u32>| v.map_or("–".into(), |v| v.to_string());
                Line::new(
                    format!("team:{key}/{}", r.team.id),
                    format!("{}.  {}", r.rank, r.team.name),
                )
                .detail(format!(
                    "P {}  W {}  D {}  L {}",
                    n(r.played),
                    n(r.wins),
                    n(r.draws),
                    n(r.losses)
                ))
                .value(value)
            })
            .collect(),
    )
}

pub struct CompetitionPage {
    key: String,
    name: String,
    tab: usize,
    fixtures: Vec<Fixture>,
    groups: Vec<werk_core::sports::StandingGroup>,
    loaded: bool,
}

impl CompetitionPage {
    pub fn new(sport: &str, league: &str) -> Self {
        CompetitionPage {
            key: format!("{sport}/{league}"),
            name: String::new(),
            tab: 0,
            fixtures: Vec::new(),
            groups: Vec::new(),
            loaded: false,
        }
    }
}

/// A list answer, bare or wrapped under `name`.
fn listed<T: serde::de::DeserializeOwned>(value: &Value, name: &str) -> Vec<T> {
    let list = value.get(name).unwrap_or(value);
    serde_json::from_value(list.clone()).unwrap_or_default()
}

impl Page for CompetitionPage {
    fn open(&mut self, cx: &mut Cx<Self>) {
        cx.get("/Werk/Sports/Catalog", Vec::new(), |p, _, answer| {
            if let Ok(value) = answer {
                p.name = value["competitions"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .find(|c| c["key"] == p.key.as_str())
                    .and_then(|c| c["name"].as_str())
                    .unwrap_or_default()
                    .to_owned();
            }
        });
        let month = jiff::Zoned::now().strftime("%Y-%m").to_string();
        cx.get(
            format!("/Werk/Sports/Competitions/{}/Matches", self.key),
            vec![("month", month)],
            |p, _, answer| {
                p.loaded = true;
                if let Ok(value) = answer {
                    p.fixtures = listed(&value, "fixtures");
                }
            },
        );
        cx.get(
            format!("/Werk/Sports/Competitions/{}/Standings", self.key),
            Vec::new(),
            |p, _, answer| {
                if let Ok(value) = answer {
                    p.groups = listed(&value, "groups");
                }
            },
        );
    }

    fn screen(&self, loader: &Loader) -> Screen {
        let hide = hide_scores(loader);
        let mut blocks = vec![
            Block::Title(self.name.clone()),
            Block::Buttons(
                ["Matches", "Standings"]
                    .iter()
                    .enumerate()
                    .map(|(i, name)| Button::new(format!("tab:{i}"), *name).selected(i == self.tab))
                    .collect(),
            ),
        ];
        if !self.loaded {
            blocks.push(Block::Loading(Shape::Match));
        } else if self.tab == 0 {
            blocks.push(Block::Grid {
                shape: Shape::Match,
                cards: self.fixtures.iter().map(|f| card(f, hide)).collect(),
            });
            if self.fixtures.is_empty() {
                blocks.push(Block::Text("No matches this month.".into()));
            }
        } else {
            for group in &self.groups {
                blocks.push(Block::Heading(group.name.clone()));
                blocks.push(table(&self.key, &group.rows));
            }
            if self.groups.is_empty() {
                blocks.push(Block::Text("This competition has no table.".into()));
            }
        }
        Screen {
            blocks,
            ..Default::default()
        }
    }

    fn activate(&mut self, _cx: &mut Cx<Self>, id: &str) -> Option<Action> {
        if let Some(tab) = id.strip_prefix("tab:") {
            self.tab = tab.parse().unwrap_or(0);
            return None;
        }
        open(id)
    }
}

pub struct TeamPage {
    key: String,
    id: String,
    value: Value,
}

impl TeamPage {
    pub fn new(sport: &str, league: &str, id: &str) -> Self {
        TeamPage {
            key: format!("{sport}/{league}"),
            id: id.into(),
            value: Value::Null,
        }
    }
}

impl Page for TeamPage {
    fn open(&mut self, cx: &mut Cx<Self>) {
        cx.get(
            format!("/Werk/Sports/Teams/{}/{}", self.key, self.id),
            Vec::new(),
            |p, _, answer| {
                if let Ok(value) = answer {
                    p.value = value;
                }
            },
        );
    }

    fn screen(&self, loader: &Loader) -> Screen {
        let hide = hide_scores(loader);
        let user = loader.client().user();
        let followed = settings::list(loader.store(), &user, "sportsTeams")
            .contains(&format!("{}/{}", self.key, self.id));
        let name = self.value["team"]["name"].as_str().unwrap_or_default();
        let mut blocks = vec![
            Block::Title(name.into()),
            Block::Buttons(vec![
                Button::new("follow", if followed { "Following" } else { "Follow" })
                    .icon(if followed { "heart-fill" } else { "heart" })
                    .selected(followed),
            ]),
        ];
        if self.value.is_null() {
            blocks.push(Block::Loading(Shape::Match));
        }
        for (field, title) in [("upcoming", "Coming up"), ("results", "Results")] {
            let fixtures: Vec<Fixture> = listed(&self.value[field], field);
            blocks.push(Block::Rail {
                key: field.into(),
                title: title.into(),
                shape: Shape::Match,
                cards: fixtures.iter().map(|f| card(f, hide)).collect(),
            });
        }
        let rows: Vec<StandingRow> = listed(&self.value["standings"], "standings");
        if !rows.is_empty() {
            blocks.push(Block::Heading("Standings".into()));
            blocks.push(table(&self.key, &rows));
        }
        Screen {
            blocks,
            ..Default::default()
        }
    }

    fn activate(&mut self, cx: &mut Cx<Self>, id: &str) -> Option<Action> {
        if id != "follow" {
            return open(id);
        }
        let user = cx.client().user();
        let mut teams = settings::list(cx.loader.store(), &user, "sportsTeams");
        let team = format!("{}/{}", self.key, self.id);
        if teams.contains(&team) {
            teams.retain(|t| *t != team);
        } else {
            teams.push(team);
        }
        let save = settings::save(
            cx.client().clone(),
            cx.loader.store().clone(),
            "sportsTeams".into(),
            teams.join(","),
        );
        cx.load(save, |_, _, _| {});
        None
    }
}
