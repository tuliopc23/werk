//! Sports: the day's hub, a competition, a team and a match with the channels
//! showing it.

use std::time::Duration;

use serde_json::Value;
use werk_app::action::Action;
use werk_app::load::Loader;
use werk_app::route::Route;
use werk_app::screen::{Badge, Block, Button, Card, Lead, Line, Screen, Shape, Tail};
use werk_core::sports::{Fixture, Hub, MatchDetail, MatchStatus, StandingRow, Team, lead};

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
        image: f.home.as_ref().and_then(|t| t.logo.clone()),
        image2: f.away.as_ref().and_then(|t| t.logo.clone()),
        badges: [badge(f.home.as_ref()), badge(f.away.as_ref())],
        ..Default::default()
    }
}

fn badge(team: Option<&Team>) -> Badge {
    team.map_or_else(Badge::default, |t| {
        Badge::new(&t.abbr, &t.short_name, t.color.as_deref())
    })
}

/// The match the day leads with, its Watch button first.
fn lead_block(f: &Fixture, competition: &str, channel: Option<&Feed>, hide: bool) -> Block {
    let mut buttons: Vec<Button> = channel.into_iter().map(watch_button).collect();
    let id = format!("match:{}/{}", f.competition, f.event_id);
    let mut details = Button::new(id, "Match details");
    details.primary = buttons.is_empty();
    buttons.push(details);
    scoreboard(f, format!("{competition}  ·  {}", state(f)), hide, buttons)
}

fn watch_button(feed: &Feed) -> Button {
    let label = format!("Watch · {}", feed.name);
    let mut watch = Button::new(format!("watch:{}", feed.id), label).icon("play");
    watch.primary = true;
    watch
}

/// Two sides large, with what stands between them.
fn scoreboard(f: &Fixture, heading: String, hide: bool, buttons: Vec<Button>) -> Block {
    let score = match (&f.home_score, &f.away_score) {
        (Some(x), Some(y)) if !hide => format!("{x} – {y}"),
        (Some(_), Some(_)) => "– –".into(),
        _ => "v".into(),
    };
    let called = |team: &Option<Team>| {
        team.as_ref()
            .map_or_else(String::new, |t| t.short_name.clone())
    };
    let crest = |team: &Option<Team>| team.as_ref().and_then(|t| t.logo.clone());
    // A race or a fight card has a title, not two sides.
    let two = f.home.is_some() && f.away.is_some();
    Block::Lead(Box::new(Lead {
        heading,
        home: if two {
            called(&f.home)
        } else {
            f.title.clone()
        },
        away: called(&f.away),
        score: if two { score } else { String::new() },
        crests: [crest(&f.home), crest(&f.away)],
        badges: [badge(f.home.as_ref()), badge(f.away.as_ref())],
        buttons,
    }))
}

/// Plays a live channel.
fn play(channel: &str) -> Action {
    Action::Open(Route::Play {
        item_id: channel.to_owned(),
        start_ms: None,
        version: None,
    })
}

/// A channel showing a match.
struct Feed {
    id: String,
    name: String,
    /// Every matched channel, to fall back on.
    all: Vec<String>,
}

/// The best of the channels matched to a match, which the server lists first.
fn best_feed(channels: &[Value]) -> Option<Feed> {
    let first = channels.first()?;
    Some(Feed {
        id: first["channelId"].as_str()?.to_owned(),
        name: first["channelName"].as_str()?.to_owned(),
        all: matched(channels),
    })
}

fn matched(channels: &[Value]) -> Vec<String> {
    let ids = channels.iter().filter_map(|c| c["channelId"].as_str());
    ids.map(str::to_owned).collect()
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

const HUB_TABS: [&str; 3] = ["Today", "Following", "Competitions"];

#[derive(Default)]
pub struct HubPage {
    hub: Option<Hub>,
    tab: usize,
    /// Days from today.
    day: i32,
    reveal: bool,
    live_only: bool,
    /// The one league Today is narrowed to.
    league: Option<String>,
    /// Followed teams (`sport/league/id`) and what the server says of each.
    followed: Vec<(String, TeamSheet)>,
    catalog: Vec<Value>,
    error: String,
    /// The lead match's id and the channel Watch opens for it.
    feed: Option<(String, Feed)>,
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
        let leagues = settings::list(cx.loader.store(), &user, "sportsLeagues").join(",");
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
            |v| serde_json::from_value(v).ok(),
            move |p, cx, answer| {
                if p.date() != asked {
                    return;
                }
                match answer {
                    Ok(hub) => {
                        p.hub = hub;
                        p.error.clear();
                        p.lead_channel(cx);
                    }
                    Err(error) => p.error = error,
                }
            },
        );
    }

    /// The match to lead with, out of the day's.
    fn lead(&self, pins: &[String]) -> Option<(&Fixture, &str)> {
        let hub = self.hub.as_ref()?;
        let all: Vec<&Fixture> = hub.groups.iter().flat_map(|g| &g.fixtures).collect();
        let lead = lead::lead_match(&all, pins)?;
        let group = hub
            .groups
            .iter()
            .find(|g| g.fixtures.iter().any(|f| f.id == lead.id));
        Some((lead, group.map_or("", |g| g.competition.name.as_str())))
    }

    /// Finds the lead match's channel, once it is worth opening.
    fn lead_channel(&mut self, cx: &mut Cx<Self>) {
        let user = cx.client().user();
        let pins = settings::list(cx.loader.store(), &user, "sportsTeams");
        let now = jiff::Timestamp::now().as_millisecond();
        let Some((f, _)) = self.lead(&pins) else {
            return;
        };
        if !lead::watch_soon(f, now) {
            return;
        }
        let (competition, event) = (f.competition.clone(), f.event_id.clone());
        let id = f.id.clone();
        streams(cx, &competition, &event, move |p: &mut Self, channels| {
            p.feed = best_feed(&channels).map(|feed| (id.clone(), feed));
        });
    }

    fn teams(&mut self, cx: &mut Cx<Self>) {
        let user = cx.client().user();
        for pin in settings::list(cx.loader.store(), &user, "sportsTeams") {
            cx.get(
                format!("/Werk/Sports/Teams/{pin}"),
                Vec::new(),
                team,
                move |p, _, answer| {
                    let team = answer.unwrap_or_default();
                    match p.followed.iter_mut().find(|f| f.0 == pin) {
                        Some(f) => f.1 = team,
                        None => p.followed.push((pin.clone(), team)),
                    }
                },
            );
        }
    }

    fn today(&self, loader: &Loader, blocks: &mut Vec<Block>) {
        let hide = hide_scores(loader) && !self.reveal;
        let user = loader.client().user();
        let label = match self.day {
            0 => "Today".to_owned(),
            -1 => "Yesterday".into(),
            1 => "Tomorrow".into(),
            _ => kickoff(&format!("{}T12:00:00Z", self.date()), "%a %-d %b"),
        };
        let mut buttons = vec![
            Button::new("earlier", "").icon("arrow-left"),
            Button::new("today", label),
            Button::new("later", "").icon("arrow-right"),
        ];
        let live_count = self.hub.as_ref().map_or(0, |h| h.live);
        if live_count > 0 || self.live_only {
            buttons.push(
                Button::new("live", format!("Live now ({live_count})")).selected(self.live_only),
            );
        }
        let playing: Vec<_> = self
            .hub
            .iter()
            .flat_map(|h| &h.groups)
            .filter(|g| !g.fixtures.is_empty())
            .map(|g| &g.competition)
            .collect();
        if playing.len() > 1 || self.league.is_some() {
            let name = playing
                .iter()
                .find(|c| Some(&c.key) == self.league.as_ref())
                .map_or("All leagues", |c| c.name.as_str());
            buttons.push(Button::new("league", name));
        }
        buttons.push(
            Button::new(
                "spoilers",
                if hide {
                    "Scores hidden"
                } else {
                    "Scores shown"
                },
            )
            .icon("eye"),
        );
        blocks.push(Block::Buttons(buttons));
        if settings::list(loader.store(), &user, "sportsLeagues").is_empty() {
            blocks.push(Block::Empty {
                title: "Pick your leagues".into(),
                body: "Today shows the matches of the leagues you choose.".into(),
            });
            blocks.push(Block::Buttons(vec![Button::new(
                "leagues",
                "Choose leagues",
            )]));
            return;
        }
        let Some(hub) = &self.hub else {
            if self.error.is_empty() {
                blocks.push(Block::Loading(Shape::Match));
            } else {
                blocks.extend(failed("Sports could not be read", &self.error));
            }
            return;
        };
        let shown = |f: &&Fixture| {
            (!self.live_only || live(f.status))
                && self.league.as_ref().is_none_or(|l| *l == f.competition)
        };
        // Followed teams lead the day.
        let pins = settings::list(loader.store(), &user, "sportsTeams");
        if let Some((f, competition)) = self.lead(&pins).filter(|(f, _)| shown(f)) {
            let feed = self.feed.as_ref().filter(|(id, _)| *id == f.id);
            blocks.push(lead_block(f, competition, feed.map(|x| &x.1), hide));
        }
        let mine: Vec<Card> = hub
            .groups
            .iter()
            .flat_map(|g| &g.fixtures)
            .filter(shown)
            .filter(|f| {
                [&f.home, &f.away]
                    .into_iter()
                    .flatten()
                    .any(|t| pins.contains(&format!("{}/{}", f.competition, t.id)))
            })
            .map(|f| card(f, hide))
            .collect();
        blocks.push(Block::Rail {
            key: "mine".into(),
            title: "Your teams".into(),
            shape: Shape::Match,
            cards: mine,
        });
        let mut any = false;
        for group in &hub.groups {
            let cards: Vec<Card> = group
                .fixtures
                .iter()
                .filter(shown)
                .map(|f| card(f, hide))
                .collect();
            any |= !cards.is_empty();
            blocks.push(Block::Rail {
                key: group.competition.key.clone(),
                title: group.competition.name.clone(),
                shape: Shape::Match,
                cards,
            });
        }
        if !any {
            blocks.push(Block::Empty {
                title: if self.live_only {
                    "Nothing is live right now."
                } else {
                    "No matches"
                }
                .into(),
                body: "No matches in your leagues on this day.".into(),
            });
        }
        if hub.partial {
            blocks.push(Block::Buttons(vec![
                Button::new("retry", "Some leagues could not be read. Retry").icon("retry"),
            ]));
        }
        if !self.live_only {
            blocks.push(Block::Rail {
                key: "latest".into(),
                title: "Latest results".into(),
                shape: Shape::Match,
                cards: hub.latest.iter().map(|f| card(f, hide)).collect(),
            });
        }
    }

    fn following(&self, loader: &Loader, blocks: &mut Vec<Block>) {
        let hide = hide_scores(loader);
        let user = loader.client().user();
        let pins = settings::list(loader.store(), &user, "sportsTeams");
        if pins.is_empty() {
            blocks.push(Block::Empty {
                title: "No teams followed yet".into(),
                body: "Open a team from its competition and choose Follow.".into(),
            });
            return;
        }
        for pin in pins {
            let Some((_, team)) = self.followed.iter().find(|f| f.0 == pin) else {
                blocks.push(Block::Loading(Shape::Match));
                continue;
            };
            let cards: Vec<Card> = team
                .upcoming
                .first()
                .into_iter()
                .chain(team.results.first())
                .map(|f| card(f, hide))
                .collect();
            let name = if team.name.is_empty() {
                "Team"
            } else {
                &team.name
            };
            blocks.push(Block::Heading(name.into()));
            blocks.push(Block::Buttons(vec![Button::new(
                format!("team:{pin}"),
                "Team page",
            )]));
            if cards.is_empty() {
                blocks.push(Block::Text("No matches to show for this team.".into()));
            } else {
                blocks.push(Block::Grid {
                    shape: Shape::Match,
                    cards,
                });
            }
        }
    }

    fn competitions(&self, loader: &Loader, blocks: &mut Vec<Block>) {
        let user = loader.client().user();
        let mine = settings::list(loader.store(), &user, "sportsLeagues");
        let row = |c: &Value| {
            let key = c["key"].as_str()?;
            let mut line =
                Line::new(format!("competition:{key}"), c["name"].as_str()?).tail(Tail::Chevron);
            line.image = c["logoDark"]
                .as_str()
                .or_else(|| c["logo"].as_str())
                .map(str::to_owned);
            Some(line)
        };
        let (chosen, rest): (Vec<_>, Vec<_>) = self
            .catalog
            .iter()
            .partition(|c| mine.iter().any(|k| c["key"] == k.as_str()));
        blocks.push(Block::Buttons(vec![Button::new(
            "leagues",
            "Choose leagues",
        )]));
        if self.catalog.is_empty() {
            blocks.push(Block::Loading(Shape::Match));
        }
        for (title, list) in [("Your leagues", chosen), ("More competitions", rest)] {
            if !list.is_empty() {
                blocks.push(Block::Heading(title.into()));
                blocks.push(Block::Lines(list.into_iter().filter_map(row).collect()));
            }
        }
    }
}

impl Page for HubPage {
    fn open(&mut self, cx: &mut Cx<Self>) {
        self.fetch(cx);
        self.teams(cx);
        cx.get(
            "/Werk/Sports/Catalog",
            Vec::new(),
            |v| listed(&v, "competitions"),
            |p, _, answer| {
                if let Ok(catalog) = answer {
                    p.catalog = catalog;
                }
            },
        );
    }

    fn screen(&self, loader: &Loader) -> Screen {
        let mut blocks = vec![
            Block::Title("Sports".into()),
            Block::Buttons(
                HUB_TABS
                    .iter()
                    .enumerate()
                    .map(|(i, name)| Button::new(format!("tab:{i}"), *name).selected(i == self.tab))
                    .collect(),
            ),
        ];
        match self.tab {
            1 => self.following(loader, &mut blocks),
            2 => self.competitions(loader, &mut blocks),
            _ => self.today(loader, &mut blocks),
        }
        Screen {
            blocks,
            bar: true,
            tab: Some(1),
            ..Default::default()
        }
    }

    fn activate(&mut self, cx: &mut Cx<Self>, id: &str) -> Option<Action> {
        if let Some(tab) = id.strip_prefix("tab:") {
            self.tab = tab.parse().unwrap_or(0);
            if self.tab == 1 {
                self.teams(cx);
            }
            return None;
        }
        match id {
            "earlier" | "later" | "today" => {
                self.day = match id {
                    "earlier" => self.day - 1,
                    "later" => self.day + 1,
                    _ => 0,
                };
                self.hub = None;
                self.league = None;
                self.fetch(cx);
            }
            "spoilers" => self.reveal = !self.reveal,
            "live" => self.live_only = !self.live_only,
            "league" => {
                let keys: Vec<&String> = self
                    .hub
                    .iter()
                    .flat_map(|h| &h.groups)
                    .filter(|g| !g.fixtures.is_empty())
                    .map(|g| &g.competition.key)
                    .collect();
                // Each in turn, then all of them again.
                let next = match &self.league {
                    None => 0,
                    Some(l) => keys
                        .iter()
                        .position(|k| *k == l)
                        .map_or(keys.len(), |i| i + 1),
                };
                self.league = keys.get(next).map(|k| (*k).clone());
            }
            "leagues" => {
                return Some(Action::Open(Route::Settings {
                    section: Some("live".into()),
                }));
            }
            "retry" => self.fetch(cx),
            _ => {
                if let Some(channel) = id.strip_prefix("watch:") {
                    let all = self.feed.as_ref().map(|(_, f)| f.all.as_slice());
                    cx.loader.set_backups(channel, all.unwrap_or_default());
                    return Some(play(channel));
                }
                return open(id);
            }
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
    tab: &'static str,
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
            tab: "watch",
            error: String::new(),
        }
    }

    fn fetch(&mut self, cx: &mut Cx<Self>) {
        cx.get(
            format!("/Werk/Sports/Matches/{}/{}", self.key, self.event),
            Vec::new(),
            |v| serde_json::from_value(v).ok(),
            |p, _, answer| match answer {
                Ok(detail) => {
                    p.detail = detail;
                    p.error.clear();
                }
                Err(error) => p.error = error,
            },
        );
    }

    fn watch(&mut self, cx: &mut Cx<Self>) {
        streams(cx, &self.key, &self.event, |p: &mut Self, channels| {
            p.channels = Some(channels);
        });
    }
}

/// Asks which of the user's channels show a match.
fn streams<P: 'static>(
    cx: &mut Cx<P>,
    competition: &str,
    event: &str,
    apply: impl Fn(&mut P, Vec<Value>) + Send + Sync + 'static,
) {
    let user = cx.client().user();
    let store = cx.loader.store().clone();
    let pref = |key| settings::get(&store, &user, key);
    cx.get(
        format!("/Werk/Sports/Matches/{competition}/{event}/Streams"),
        vec![
            ("userId", user.clone()),
            ("lang", pref("sportsLanguages")),
            ("region", pref("sportsRegions")),
            ("useBroadcasters", pref("sportsBroadcasters")),
            ("minQuality", pref("sportsQuality")),
        ],
        |v| match v {
            Value::Array(channels) => channels,
            _ => Vec::new(),
        },
        move |p, _, answer| apply(p, answer.unwrap_or_default()),
    );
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
        let mut buttons: Vec<Button> = self
            .channels
            .as_deref()
            .and_then(best_feed)
            .iter()
            .map(watch_button)
            .collect();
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
        let mut blocks = vec![Block::Space(16.0), scoreboard(f, facts, hide, buttons)];
        if !goals.is_empty() {
            blocks.push(Block::Text(goals));
        }
        let mut tabs = vec![("watch", "Watch")];
        if !detail.events.is_empty() {
            tabs.push(("actions", "Actions"));
        }
        if !detail.stats.is_empty() {
            tabs.push(("stats", "Stats"));
        }
        if !detail.lineups.is_empty() {
            tabs.push(("lineups", "Line-ups"));
        }
        if !detail.bouts.is_empty() {
            tabs.push(("card", "Fight card"));
        }
        if tabs.len() > 1 {
            blocks.push(Block::Buttons(
                tabs.iter()
                    .map(|(id, name)| {
                        Button::new(format!("tab:{id}"), *name).selected(*id == self.tab)
                    })
                    .collect(),
            ));
        }
        if hide && matches!(self.tab, "actions" | "stats") {
            blocks.push(Block::Text(
                "Hidden while scores are hidden. Reveal the score to see it.".into(),
            ));
        }
        match &self.channels {
            _ if self.tab != "watch" => {}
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
            if self.tab == "actions" {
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
            if self.tab == "stats" {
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
        for lineup in detail.lineups.iter().filter(|_| self.tab == "lineups") {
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
        for (i, bout) in detail
            .bouts
            .iter()
            .enumerate()
            .filter(|_| self.tab == "card")
        {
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
        let channel = id
            .strip_prefix("watch:")
            .or_else(|| id.strip_prefix("channel:"));
        if let Some(channel) = channel {
            let all = matched(self.channels.as_deref().unwrap_or_default());
            cx.loader.set_backups(channel, &all);
            return Some(play(channel));
        }
        if let Some(tab) = id.strip_prefix("tab:") {
            self.tab = ["watch", "actions", "stats", "lineups", "card"]
                .into_iter()
                .find(|t| *t == tab)?;
            return None;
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

/// What a team's answer holds.
#[derive(Default)]
struct TeamSheet {
    name: String,
    upcoming: Vec<Fixture>,
    results: Vec<Fixture>,
    standings: Vec<StandingRow>,
}

fn team(value: Value) -> TeamSheet {
    TeamSheet {
        name: value["team"]["name"]
            .as_str()
            .unwrap_or_default()
            .to_owned(),
        upcoming: listed(&value["upcoming"], "upcoming"),
        results: listed(&value["results"], "results"),
        standings: listed(&value["standings"], "standings"),
    }
}

fn competition_name(catalog: &Value, key: &str) -> String {
    let all = catalog["competitions"].as_array().into_iter().flatten();
    all.filter(|c| c["key"] == key)
        .find_map(|c| c["name"].as_str())
        .unwrap_or_default()
        .to_owned()
}

/// A list answer, bare or wrapped under `name`.
fn listed<T: serde::de::DeserializeOwned>(value: &Value, name: &str) -> Vec<T> {
    let list = value.get(name).unwrap_or(value);
    serde_json::from_value(list.clone()).unwrap_or_default()
}

impl Page for CompetitionPage {
    fn open(&mut self, cx: &mut Cx<Self>) {
        let key = self.key.clone();
        cx.get(
            "/Werk/Sports/Catalog",
            Vec::new(),
            move |v| competition_name(&v, &key),
            |p, _, answer| {
                if let Ok(name) = answer {
                    p.name = name;
                }
            },
        );
        let month = jiff::Zoned::now().strftime("%Y-%m").to_string();
        cx.get(
            format!("/Werk/Sports/Competitions/{}/Matches", self.key),
            vec![("month", month)],
            |v| listed(&v, "fixtures"),
            |p, _, answer| {
                p.loaded = true;
                if let Ok(fixtures) = answer {
                    p.fixtures = fixtures;
                }
            },
        );
        cx.get(
            format!("/Werk/Sports/Competitions/{}/Standings", self.key),
            Vec::new(),
            |v| listed(&v, "groups"),
            |p, _, answer| {
                if let Ok(groups) = answer {
                    p.groups = groups;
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
    team: Option<TeamSheet>,
}

impl TeamPage {
    pub fn new(sport: &str, league: &str, id: &str) -> Self {
        TeamPage {
            key: format!("{sport}/{league}"),
            id: id.into(),
            team: None,
        }
    }
}

impl Page for TeamPage {
    fn open(&mut self, cx: &mut Cx<Self>) {
        cx.get(
            format!("/Werk/Sports/Teams/{}/{}", self.key, self.id),
            Vec::new(),
            team,
            |p, _, answer| {
                if let Ok(team) = answer {
                    p.team = Some(team);
                }
            },
        );
    }

    fn screen(&self, loader: &Loader) -> Screen {
        let hide = hide_scores(loader);
        let user = loader.client().user();
        let followed = settings::list(loader.store(), &user, "sportsTeams")
            .contains(&format!("{}/{}", self.key, self.id));
        let none = TeamSheet::default();
        let team = self.team.as_ref().unwrap_or(&none);
        let name = team.name.as_str();
        let mut blocks = vec![
            Block::Title(name.into()),
            Block::Buttons(vec![
                Button::new("follow", if followed { "Following" } else { "Follow" })
                    .icon(if followed { "heart-fill" } else { "heart" })
                    .selected(followed),
            ]),
        ];
        if self.team.is_none() {
            blocks.push(Block::Loading(Shape::Match));
        }
        for (field, title, fixtures) in [
            ("upcoming", "Coming up", &team.upcoming),
            ("results", "Results", &team.results),
        ] {
            blocks.push(Block::Rail {
                key: field.into(),
                title: title.into(),
                shape: Shape::Match,
                cards: fixtures.iter().map(|f| card(f, hide)).collect(),
            });
        }
        if !team.standings.is_empty() {
            blocks.push(Block::Heading("Standings".into()));
            blocks.push(table(&self.key, &team.standings));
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
        settings::set(cx.loader.store(), &user, "sportsTeams", &teams.join(","));
        let save = settings::save(
            cx.client().clone(),
            cx.loader.store().clone(),
            "sportsTeams".into(),
        );
        cx.load(save, |_, _, _| {});
        None
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::pages::block::drive;
    use crate::pages::testing::loader;

    fn hub() -> Hub {
        let fixture = |competition: &str, id: &str, status: &str| {
            json!({
                "id": id, "eventId": id, "competition": competition,
                "start": "2026-12-21T20:00:00Z", "status": status,
                "statusText": "", "title": "A v B",
                "home": {"id": "1", "name": "Alpha", "shortName": "Alpha", "abbr": "ALP"},
                "away": {"id": "2", "name": "Beta", "shortName": "Beta", "abbr": "BET"},
                "homeScore": "1", "awayScore": "0",
            })
        };
        let group = |key: &str, name: &str, f: Value| {
            json!({
                "competition": {"key": key, "sport": "soccer", "league": "x", "name": name},
                "fixtures": [f],
            })
        };
        serde_json::from_value(json!({
            "date": "2026-12-21",
            "live": 1,
            "groups": [
                group("soccer/eng.1", "Premier League", fixture("soccer/eng.1", "10", "live")),
                group("soccer/esp.1", "La Liga", fixture("soccer/esp.1", "11", "scheduled")),
            ],
            "latest": [],
            "partial": false,
        }))
        .expect("hub")
    }

    fn rails(screen: &Screen) -> Vec<(String, usize)> {
        screen
            .blocks
            .iter()
            .filter_map(|b| match b {
                Block::Rail { key, cards, .. } if !cards.is_empty() => {
                    Some((key.clone(), cards.len()))
                }
                _ => None,
            })
            .collect()
    }

    #[test]
    fn today_narrows_to_live_and_to_a_league() {
        let runtime = tokio::runtime::Runtime::new().expect("runtime");
        let loader = loader(&runtime);
        let mut page = HubPage {
            hub: Some(hub()),
            ..Default::default()
        };
        assert_eq!(rails(&page.screen(&loader)).len(), 2);
        drive(&loader, &mut page, |p, cx| p.activate(cx, "live"));
        assert_eq!(
            rails(&page.screen(&loader)),
            [("soccer/eng.1".to_owned(), 1)]
        );
        drive(&loader, &mut page, |p, cx| p.activate(cx, "live"));
        drive(&loader, &mut page, |p, cx| p.activate(cx, "league"));
        drive(&loader, &mut page, |p, cx| p.activate(cx, "league"));
        assert_eq!(
            rails(&page.screen(&loader)),
            [("soccer/esp.1".to_owned(), 1)]
        );
        drive(&loader, &mut page, |p, cx| p.activate(cx, "league"));
        assert_eq!(rails(&page.screen(&loader)).len(), 2);
    }

    #[test]
    fn followed_teams_lead_the_day() {
        let runtime = tokio::runtime::Runtime::new().expect("runtime");
        let loader = loader(&runtime);
        settings::set(loader.store(), "u", "sportsTeams", "soccer/esp.1/2");
        let page = HubPage {
            hub: Some(hub()),
            ..Default::default()
        };
        assert_eq!(rails(&page.screen(&loader))[0], ("mine".to_owned(), 1));
    }

    #[test]
    fn with_no_leagues_it_asks_for_them() {
        let runtime = tokio::runtime::Runtime::new().expect("runtime");
        let loader = loader(&runtime);
        settings::set(loader.store(), "u", "sportsLeagues", "");
        let mut page = HubPage::default();
        let screen = page.screen(&loader);
        assert!(
            screen
                .blocks
                .iter()
                .any(|b| matches!(b, Block::Empty { title, .. } if title == "Pick your leagues"))
        );
        assert_eq!(
            drive(&loader, &mut page, |p, cx| p.activate(cx, "leagues")),
            Some(Action::Open(Route::Settings {
                section: Some("live".into())
            }))
        );
    }

    #[test]
    fn the_day_leads_with_a_match_and_watch_opens_its_channel() {
        let runtime = tokio::runtime::Runtime::new().expect("runtime");
        let loader = loader(&runtime);
        settings::set(loader.store(), "u", "sportsLeagues", "soccer/eng.1");
        let feed = Feed {
            id: "c1".into(),
            name: "Sports One".into(),
            all: vec!["c1".into(), "c2".into()],
        };
        let mut page = HubPage {
            hub: Some(hub()),
            feed: Some(("10".into(), feed)),
            ..Default::default()
        };
        let led = |page: &HubPage| {
            page.screen(&loader)
                .blocks
                .into_iter()
                .find_map(|b| match b {
                    Block::Lead(lead) => Some(*lead),
                    _ => None,
                })
        };
        let lead = led(&page).expect("a lead");
        assert_eq!((lead.home.as_str(), lead.away.as_str()), ("Alpha", "Beta"));
        assert_eq!(lead.badges[0].letters, "ALP");
        assert_eq!(lead.buttons[0].label, "Watch · Sports One");
        assert!(lead.buttons[0].primary && !lead.buttons[1].primary);
        let went = drive(&loader, &mut page, |p, cx| p.activate(cx, "watch:c1"));
        assert!(matches!(went, Some(Action::Open(Route::Play { item_id, .. })) if item_id == "c1"));
        assert_eq!(loader.backup_after("c1").as_deref(), Some("c2"));
        assert_eq!(loader.backup_after("c2"), None);
        // With no channel matched, the match's page is what Select opens.
        page.feed = None;
        let lead = led(&page).expect("a lead");
        assert_eq!(lead.buttons.len(), 1);
        assert!(lead.buttons[0].primary);
    }

    #[test]
    fn a_badge_takes_letters_and_a_colour() {
        let badge = Badge::new("", "Real Madrid", Some("#00529F"));
        assert_eq!(badge.letters, "RM");
        assert_eq!(badge.color, Some([0, 0x52, 0x9f]));
        assert_eq!(Badge::new("alp", "Alpha", Some("blue")).color, None);
    }
}
