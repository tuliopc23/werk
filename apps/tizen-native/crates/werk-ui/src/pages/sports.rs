//! Sports: the day's hub, a competition, a team and a match with the channels
//! showing it.

use std::time::Duration;
use werk_app::chrome::Tab;

use serde_json::Value;
use werk_app::action::Action;
use werk_app::load::Loader;
use werk_app::route::Route;
use werk_app::screen::{
    Badge, Block, Button, Card, Lead, Line, MatchRow, Pitch, Screen, Shape, Standing, Stat, Tail,
};
use werk_core::sports::detail::{bar_colour, pitch_rows};
use werk_core::sports::{
    Fixture, Hub, MatchDetail, MatchEvent, MatchStatus, StandingRow, Team, TeamLineup, lead,
};

use super::block::{Cx, Page};
use super::common::item_card;
use super::live::{Channel, lineup, play};
use crate::{reminders, settings};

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

const UNREADABLE: &str = "The answer couldn't be read";

/// A match's state as the web app words it.
fn state(f: &Fixture) -> String {
    match f.status {
        MatchStatus::Halftime => "Half-time".into(),
        MatchStatus::Live => f
            .clock
            .clone()
            .filter(|c| !c.is_empty() && c != "0.0")
            .unwrap_or_else(|| "Live".into()),
        MatchStatus::Postponed => "Postponed".into(),
        MatchStatus::Cancelled => "Cancelled".into(),
        MatchStatus::Finished => "Full time".into(),
        MatchStatus::Scheduled => kickoff(&f.start, werk_core::i18n::current::clock_format()),
    }
}

fn day_of(start: &str) -> String {
    kickoff(start, "%a %-d %b")
}

fn side(name: Option<&str>, score: Option<&str>, hide: bool) -> String {
    match (name, score) {
        (Some(name), Some(score)) if !hide => format!("{score}   {name}"),
        (Some(name), _) => name.to_owned(),
        _ => String::new(),
    }
}

/// A match as a row of a list; `note` goes beside its state.
fn match_row(f: &Fixture, hide: bool, note: &str) -> MatchRow {
    let two = f.home.is_some() && f.away.is_some();
    let called = |team: &Option<Team>| {
        team.as_ref()
            .map_or_else(String::new, |t| t.short_name.clone())
    };
    let score = match (&f.home_score, &f.away_score) {
        (Some(x), Some(y)) if two && !hide => format!("{x} – {y}"),
        (Some(_), Some(_)) if two => "– –".into(),
        _ if two => "–".into(),
        _ => String::new(),
    };
    // Who won, where there are no two sides to say it with a score.
    let winner = f
        .entrants
        .first()
        .filter(|_| !hide && f.status == MatchStatus::Finished)
        .map(|e| e.name.as_str());
    let event = || {
        let parts = [
            Some(f.title.as_str()),
            f.subtitle.as_deref(),
            f.venue.as_deref(),
            winner,
        ];
        parts.into_iter().flatten().collect::<Vec<_>>().join(" · ")
    };
    MatchRow {
        id: format!("match:{}/{}", f.competition, f.event_id),
        state: [state(f).as_str(), note]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" · "),
        home: if two { called(&f.home) } else { event() },
        away: if two { called(&f.away) } else { String::new() },
        score,
        crests: [
            f.home.as_ref().and_then(|t| t.logo.clone()),
            f.away.as_ref().and_then(|t| t.logo.clone()),
        ],
        badges: [badge(f.home.as_ref()), badge(f.away.as_ref())],
        live: live(f.status),
    }
}

/// Rows with each one's day beside its state.
fn dated(fixtures: &[Fixture], hide: bool) -> Block {
    let row = |f: &Fixture| match_row(f, hide, &day_of(&f.start));
    Block::Matches(fixtures.iter().map(row).collect())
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
        meta: if f.status == MatchStatus::Scheduled {
            day_of(&f.start)
        } else {
            state(f)
        },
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
        ..Default::default()
    }))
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

/// Every sport offered on the hub, in the web app's order, with its Material icon.
const SPORTS_LIST: [(&str, &str, &str); 9] = [
    ("soccer", "Football", "sports-soccer"),
    ("rugby", "Rugby", "sports-rugby"),
    ("basketball", "Basketball", "sports-basketball"),
    ("racing", "Motor racing", "sports-motorsport"),
    ("football", "American football", "sports-football"),
    ("hockey", "Ice hockey", "sports-hockey"),
    ("baseball", "Baseball", "sports-baseball"),
    ("tennis", "Tennis", "sports-tennis"),
    ("mma", "Fighting", "sports-mma"),
];

pub(super) fn open(id: &str) -> Option<Action> {
    let (kind, rest) = id.split_once(':')?;
    if kind == "sport" {
        return Some(Action::Open(Route::Sport {
            sport: rest.to_owned(),
        }));
    }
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

/// The web app's one spoiler switch.
fn hide_scores(loader: &Loader) -> bool {
    let on = |key| settings::on(loader.store(), &loader.client().user(), key);
    // The old switch for scores alone folds into the one for spoilers.
    on("blurSpoilers") || on("sportsHideScores")
}

fn spoiler_button(hide: bool) -> Button {
    let label = if hide {
        "Spoilers hidden"
    } else {
        "Hide spoilers"
    };
    Button::new("spoilers", label)
        .icon(if hide { "eye-off" } else { "eye" })
        .selected(hide)
}

/// Keeps a setting here and sends it to the server.
fn keep<P: Page + 'static>(cx: &mut Cx<P>, key: &str, value: &str) {
    let user = cx.client().user();
    settings::set(cx.loader.store(), &user, key, value);
    let save = settings::save(cx.client().clone(), cx.loader.store().clone(), key.into());
    cx.load(save, |_, _, _| {});
}

fn flip_spoilers<P: Page + 'static>(cx: &mut Cx<P>) {
    let value = if hide_scores(cx.loader) {
        "false"
    } else {
        "true"
    };
    keep(cx, "blurSpoilers", value);
    keep(cx, "sportsHideScores", "false");
}

/// Adds to or takes from a list setting.
fn flip_pin<P: Page + 'static>(cx: &mut Cx<P>, key: &str, id: &str) {
    let user = cx.client().user();
    let mut list = settings::list(cx.loader.store(), &user, key);
    if list.iter().any(|x| x == id) {
        list.retain(|x| x != id);
    } else {
        list.push(id.to_owned());
    }
    keep(cx, key, &list.join(","));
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

const HUB_TABS: [&str; 4] = ["Home", "Today", "Following", "Leagues"];

#[derive(Default)]
pub struct HubPage {
    hub: Option<Hub>,
    tab: usize,
    /// Days from today.
    day: i32,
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
                    Ok(None) => p.error = UNREADABLE.into(),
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
            let channels = channels.unwrap_or_default();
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

    fn home(&self, loader: &Loader, blocks: &mut Vec<Block>) {
        let hide = hide_scores(loader);
        let user = loader.client().user();
        let live_count = self.hub.as_ref().map_or(0, |h| h.live);
        let mut quick = vec![
            Button::new("tab:1", "Today"),
            Button::new("tab:3", "Leagues"),
            spoiler_button(hide),
        ];
        if live_count > 0 {
            quick.push(Button::new("home-live", format!("Live now ({live_count})")));
        }
        blocks.push(Block::Buttons(quick));
        if settings::list(loader.store(), &user, "sportsLeagues").is_empty() {
            blocks.push(Block::Empty {
                title: "Pick your leagues".into(),
                body: "Today shows the matches of the leagues you choose.".into(),
            });
            blocks.push(Block::Buttons(vec![Button::new("tab:3", "Choose leagues")]));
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
        let pins = settings::list(loader.store(), &user, "sportsTeams");
        if let Some((f, competition)) = self.lead(&pins) {
            let feed = self.feed.as_ref().filter(|(id, _)| *id == f.id);
            blocks.push(lead_block(f, competition, feed.map(|x| &x.1), hide));
        }
        let mut dont_miss: Vec<&Fixture> = hub
            .groups
            .iter()
            .flat_map(|g| g.fixtures.iter())
            .filter(|f| live(f.status) || f.status == MatchStatus::Scheduled)
            .collect();
        dont_miss.sort_by(|a, b| {
            (!live(a.status), !lead::follows(a, &pins), a.start.as_str()).cmp(&(
                !live(b.status),
                !lead::follows(b, &pins),
                b.start.as_str(),
            ))
        });
        dont_miss.truncate(12);
        if !dont_miss.is_empty() {
            blocks.push(Block::Rail {
                key: "dont-miss".into(),
                title: "Don't miss".into(),
                shape: Shape::Match,
                cards: dont_miss.into_iter().map(|f| card(f, hide)).collect(),
            });
        }
        if !hub.latest.is_empty() {
            blocks.push(Block::Rail {
                key: "latest".into(),
                title: "Latest results".into(),
                shape: Shape::Match,
                cards: hub.latest.iter().take(12).map(|f| card(f, hide)).collect(),
            });
        }
        let pinned_sports = settings::list(loader.store(), &user, "sportsPinnedSports");
        let mut ordered: Vec<(&str, &str, &str)> = SPORTS_LIST.to_vec();
        ordered.sort_by_key(|(key, _, _)| !pinned_sports.iter().any(|p| p == key));
        blocks.push(Block::Heading("Browse by sport".into()));
        blocks.push(Block::Buttons(
            ordered
                .into_iter()
                .map(|(key, name, icon)| {
                    let pinned = pinned_sports.iter().any(|p| p == key);
                    Button::new(format!("sport:{key}"), name)
                        .icon(icon)
                        .selected(pinned)
                })
                .collect(),
        ));
    }

    fn today(&self, loader: &Loader, blocks: &mut Vec<Block>) {
        let hide = hide_scores(loader);
        let user = loader.client().user();
        let label = match self.day {
            0 => "Today".to_owned(),
            -1 => "Yesterday".into(),
            1 => "Tomorrow".into(),
            _ => day_of(&format!("{}T12:00:00Z", self.date())),
        };
        let mut buttons = vec![
            Button::new("earlier", "").icon("arrow-left"),
            Button::new("today", label),
            Button::new("later", "").icon("arrow-right"),
            spoiler_button(hide),
        ];
        let live_count = self.hub.as_ref().map_or(0, |h| h.live);
        if live_count > 0 || self.live_only {
            buttons.push(
                Button::new("live", format!("Live now ({live_count})")).selected(self.live_only),
            );
        }
        blocks.push(Block::Buttons(buttons));
        if settings::list(loader.store(), &user, "sportsLeagues").is_empty() {
            blocks.push(Block::Empty {
                title: "Pick your leagues".into(),
                body: "Today shows the matches of the leagues you choose.".into(),
            });
            blocks.push(Block::Buttons(vec![Button::new("tab:3", "Choose leagues")]));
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
        let lead = self.lead(&pins).filter(|_| !self.live_only);
        if let Some((f, competition)) = lead {
            let feed = self.feed.as_ref().filter(|(id, _)| *id == f.id);
            blocks.push(lead_block(f, competition, feed.map(|x| &x.1), hide));
        }
        let playing: Vec<_> = hub
            .groups
            .iter()
            .filter(|g| !g.fixtures.is_empty())
            .map(|g| &g.competition)
            .collect();
        if playing.len() > 1 {
            let pill = |id: &str, name: &str, on: bool| Button::new(id, name).selected(on);
            let mut pills = vec![pill("league:", "All leagues", self.league.is_none())];
            pills.extend(playing.iter().map(|c| {
                let on = self.league.as_ref() == Some(&c.key);
                pill(&format!("league:{}", c.key), &c.name, on)
            }));
            blocks.push(Block::Buttons(pills));
        }
        let mut any = false;
        for group in &hub.groups {
            let rows: Vec<MatchRow> = group
                .fixtures
                .iter()
                .filter(shown)
                .map(|f| match_row(f, hide, ""))
                .collect();
            if rows.is_empty() {
                continue;
            }
            any = true;
            let competition = &group.competition;
            blocks.push(Block::Buttons(vec![Button::new(
                format!("competition:{}", competition.key),
                &competition.name,
            )]));
            blocks.push(Block::Matches(rows));
        }
        if !any {
            if self.live_only {
                blocks.push(Block::Text("Nothing is live right now.".into()));
                blocks.push(Block::Buttons(vec![Button::new(
                    "live",
                    "Show every match",
                )]));
            } else {
                blocks.push(Block::Text(
                    "No matches in your leagues on this day.".into(),
                ));
                blocks.push(Block::Buttons(vec![Button::new("later", "Next day")]));
            }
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
            // Browse by sport: pinned sports first, each opening its dedicated SportPage.
            let pinned_sports = settings::list(loader.store(), &user, "sportsPinnedSports");
            let mut ordered: Vec<(&str, &str, &str)> = SPORTS_LIST.to_vec();
            ordered.sort_by_key(|(key, _, _)| !pinned_sports.iter().any(|p| p == key));
            blocks.push(Block::Heading("Browse by sport".into()));
            blocks.push(Block::Buttons(
                ordered
                    .into_iter()
                    .map(|(key, name, icon)| {
                        let pinned = pinned_sports.iter().any(|p| p == key);
                        Button::new(format!("sport:{key}"), name)
                            .icon(icon)
                            .selected(pinned)
                    })
                    .collect(),
            ));
        }
    }

    fn following(&self, loader: &Loader, blocks: &mut Vec<Block>) {
        let hide = hide_scores(loader);
        let user = loader.client().user();
        let pins = settings::list(loader.store(), &user, "sportsTeams");
        if pins.is_empty() {
            blocks.push(Block::Empty {
                title: "No teams followed yet".into(),
                body: "Open a team from its competition and choose Follow. Its next match and \
                       latest result show here."
                    .into(),
            });
            blocks.push(Block::Buttons(vec![Button::new("tab:3", "Find a team")]));
            return;
        }
        for pin in pins {
            let Some((_, team)) = self.followed.iter().find(|f| f.0 == pin) else {
                blocks.push(Block::Loading(Shape::Match));
                continue;
            };
            let name = if team.name.is_empty() {
                "Team"
            } else {
                &team.name
            };
            blocks.push(Block::Buttons(vec![Button::new(
                format!("team:{pin}"),
                name,
            )]));
            let fixtures: Vec<Fixture> = team
                .upcoming
                .first()
                .into_iter()
                .chain(team.results.first())
                .cloned()
                .collect();
            if fixtures.is_empty() {
                blocks.push(Block::Text("No matches to show for this team.".into()));
            } else {
                blocks.push(dated(&fixtures, hide));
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
        blocks.push(Block::Heading("Your leagues".into()));
        blocks.push(Block::Buttons(vec![Button::new(
            "leagues",
            "Choose leagues",
        )]));
        if self.catalog.is_empty() {
            blocks.push(Block::Loading(Shape::Match));
            return;
        }
        let chosen: Vec<Line> = mine
            .iter()
            .filter_map(|k| self.catalog.iter().find(|c| c["key"] == k.as_str()))
            .filter_map(row)
            .collect();
        if chosen.is_empty() {
            blocks.push(Block::Text(
                "No leagues chosen. Their matches fill the Today page once you pick some.".into(),
            ));
        } else {
            blocks.push(Block::Lines(chosen));
        }
        for (sport, name, _) in SPORTS_LIST {
            let list: Vec<Line> = self
                .catalog
                .iter()
                .filter(|c| c["sport"] == sport)
                .filter_map(row)
                .collect();
            if !list.is_empty() {
                blocks.push(Block::Heading(name.into()));
                blocks.push(Block::Lines(list));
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
            1 => self.today(loader, &mut blocks),
            2 => self.following(loader, &mut blocks),
            3 => self.competitions(loader, &mut blocks),
            _ => self.home(loader, &mut blocks),
        }
        Screen {
            blocks,
            bar: true,
            tab: Some(Tab::Sports),
            ..Default::default()
        }
    }

    fn activate(&mut self, cx: &mut Cx<Self>, id: &str) -> Option<Action> {
        if let Some(tab) = id.strip_prefix("tab:") {
            self.tab = tab.parse().unwrap_or(0);
            if self.tab == 2 {
                self.teams(cx);
            }
            return None;
        }
        match id {
            "home-live" => {
                self.tab = 1;
                self.live_only = true;
            }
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
            "spoilers" => flip_spoilers(cx),
            "live" => self.live_only = !self.live_only,
            "leagues" => {
                return Some(Action::Open(Route::Settings {
                    section: Some("live".into()),
                }));
            }
            "retry" => self.fetch(cx),
            _ => {
                if let Some(league) = id.strip_prefix("league:") {
                    self.league = Some(league.to_owned()).filter(|l| !l.is_empty());
                    return None;
                }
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

/// Dedicated page for a single sport (`/sports/<sport>`): pin the sport,
/// browse its competitions, and view today's live & scheduled fixtures.
pub struct SportPage {
    sport: String,
    catalog: Vec<Value>,
    hub: Option<Hub>,
    error: String,
}

impl SportPage {
    pub fn new(sport: &str) -> Self {
        SportPage {
            sport: sport.to_owned(),
            catalog: Vec::new(),
            hub: None,
            error: String::new(),
        }
    }

    fn label(&self) -> &str {
        SPORTS_LIST
            .iter()
            .find(|(k, _, _)| *k == self.sport)
            .map_or(self.sport.as_str(), |(_, name, _)| *name)
    }

    fn fetch_hub(&mut self, cx: &mut Cx<Self>) {
        let leagues: Vec<String> = self
            .catalog
            .iter()
            .filter(|c| c["sport"] == self.sport)
            .filter_map(|c| c["key"].as_str().map(str::to_owned))
            .collect();
        if leagues.is_empty() {
            return;
        }
        let date = jiff::Zoned::now().date().to_string();
        let tz = jiff::Zoned::now().offset().seconds() / 60;
        cx.get(
            "/Werk/Sports/Hub",
            vec![
                ("date", date),
                ("leagues", leagues.join(",")),
                ("tz", (-tz).to_string()),
            ],
            |v| serde_json::from_value(v).ok(),
            |p, _, answer| match answer {
                Ok(None) => p.error = UNREADABLE.into(),
                Ok(hub) => {
                    p.hub = hub;
                    p.error.clear();
                }
                Err(error) => p.error = error,
            },
        );
    }
}

impl Page for SportPage {
    fn open(&mut self, cx: &mut Cx<Self>) {
        cx.get(
            "/Werk/Sports/Catalog",
            Vec::new(),
            |v| listed(&v, "competitions"),
            |p, cx, answer| {
                if let Ok(catalog) = answer {
                    p.catalog = catalog;
                    p.fetch_hub(cx);
                }
            },
        );
    }

    fn screen(&self, loader: &Loader) -> Screen {
        let user = loader.client().user();
        let hide = hide_scores(loader);
        let pinned_sports = settings::list(loader.store(), &user, "sportsPinnedSports");
        let is_pinned = pinned_sports.iter().any(|s| s == &self.sport);
        let followed_leagues = settings::list(loader.store(), &user, "sportsLeagues");

        let mut blocks = vec![
            Block::Title(self.label().to_owned()),
            Block::Buttons(vec![
                Button::new("pin-sport", if is_pinned { "Pinned" } else { "Pin sport" })
                    .icon("pin")
                    .selected(is_pinned),
                spoiler_button(hide),
            ]),
        ];

        // Today's fixtures for this sport.
        if let Some(hub) = &self.hub {
            let mut any = false;
            for group in &hub.groups {
                if group.fixtures.is_empty() {
                    continue;
                }
                any = true;
                blocks.push(Block::Buttons(vec![Button::new(
                    format!("competition:{}", group.competition.key),
                    &group.competition.name,
                )]));
                blocks.push(Block::Matches(
                    group
                        .fixtures
                        .iter()
                        .map(|f| match_row(f, hide, ""))
                        .collect(),
                ));
            }
            if !any {
                blocks.push(Block::Text("No matches scheduled today.".into()));
            }
        } else if !self.error.is_empty() {
            blocks.extend(failed("Sport could not be read", &self.error));
        } else if !self.catalog.is_empty() {
            blocks.push(Block::Loading(Shape::Match));
        }

        // Competitions for this sport, followed leagues first.
        let mut comps: Vec<&Value> = self
            .catalog
            .iter()
            .filter(|c| c["sport"] == self.sport)
            .collect();
        comps.sort_by_key(|c| {
            let key = c["key"].as_str().unwrap_or("");
            !followed_leagues.iter().any(|l| l == key)
        });
        if !comps.is_empty() {
            blocks.push(Block::Heading("Competitions".into()));
            let lines: Vec<Line> = comps
                .into_iter()
                .filter_map(|c| {
                    let key = c["key"].as_str()?;
                    let followed = followed_leagues.iter().any(|l| l == key);
                    let mut line = Line::new(format!("competition:{key}"), c["name"].as_str()?)
                        .tail(Tail::Chevron);
                    if followed {
                        line = line.value("Pinned");
                    }
                    line.image = c["logoDark"]
                        .as_str()
                        .or_else(|| c["logo"].as_str())
                        .map(str::to_owned);
                    Some(line)
                })
                .collect();
            blocks.push(Block::Lines(lines));
        }

        Screen {
            blocks,
            bar: true,
            tab: Some(Tab::Sports),
            ..Default::default()
        }
    }

    fn activate(&mut self, cx: &mut Cx<Self>, id: &str) -> Option<Action> {
        match id {
            "pin-sport" => flip_pin(cx, "sportsPinnedSports", &self.sport),
            "spoilers" => flip_spoilers(cx),
            "retry" => self.fetch_hub(cx),
            _ => {
                if let Some(key) = id.strip_prefix("pin-league:") {
                    flip_pin(cx, "sportsLeagues", key);
                    return None;
                }
                return open(id);
            }
        }
        None
    }

    fn hold(&mut self, cx: &mut Cx<Self>, id: &str) {
        if let Some(key) = id.strip_prefix("competition:") {
            let user = cx.client().user();
            let followed = settings::list(cx.loader.store(), &user, "sportsLeagues")
                .iter()
                .any(|l| l == key);
            let label = if followed {
                "Unpin competition"
            } else {
                "Pin competition"
            };
            cx.menu(
                "Competition",
                vec![Line::new(format!("pin-league:{key}"), label)],
            );
        }
    }
}

pub struct MatchPage {
    key: String,
    event: String,
    detail: Option<MatchDetail>,
    channels: Option<Vec<Value>>,
    /// The channels could not be asked for.
    unread: bool,
    logos_asked: bool,
    /// The matched channels themselves, for their logos.
    found: Vec<Channel>,
    /// The channel language listed, empty for all.
    language: String,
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
            unread: false,
            logos_asked: false,
            found: Vec::new(),
            language: String::new(),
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
                Ok(None) => p.error = UNREADABLE.into(),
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
            p.unread = channels.is_none();
            p.channels = channels;
        });
    }

    /// Reads the matched channels, once.
    fn logos(&mut self, cx: &mut Cx<Self>) {
        let ids = matched(self.channels.as_deref().unwrap_or_default());
        if ids.is_empty() || self.logos_asked {
            return;
        }
        self.logos_asked = true;
        let user = cx.client().user();
        cx.get(
            "/Items",
            vec![("userId", user), ("ids", ids.join(","))],
            |answer| lineup(answer, false, false),
            |p, _, answer| p.found = answer.unwrap_or_default(),
        );
    }

    fn reminder_id(&self) -> String {
        format!("match:{}/{}", self.key, self.event)
    }

    fn reminded(&self, loader: &Loader) -> bool {
        let id = self.reminder_id();
        reminders::list(loader.store(), &loader.client().user())
            .iter()
            .any(|r| r.channel_id == id)
    }

    /// The channels carrying the match, best first, in the language picked.
    fn feeds(&self, loader: &Loader, f: &Fixture, blocks: &mut Vec<Block>) {
        if self.unread {
            blocks.push(Block::Text("Your channels couldn't be checked.".into()));
            blocks.push(Block::Buttons(vec![
                Button::new("rewatch", "Try again").icon("retry"),
            ]));
            return;
        }
        let Some(list) = &self.channels else {
            blocks.push(Block::Text("Checking your guide…".into()));
            return;
        };
        if list.is_empty() {
            let listed = f.broadcasts.join(", ");
            blocks.push(Block::Text(if listed.is_empty() {
                "None of your channels carries this yet.".into()
            } else {
                format!("None of your channels carries this yet. Listed broadcasters: {listed}.")
            }));
            return;
        }
        let mut languages: Vec<&str> = list.iter().filter_map(|c| c["language"].as_str()).collect();
        languages.sort_unstable();
        languages.dedup();
        if languages.len() > 1 {
            let mut pills = vec![Button::new("lang:", "All").selected(self.language.is_empty())];
            pills.extend(languages.iter().map(|l| {
                Button::new(format!("lang:{l}"), l.to_uppercase()).selected(self.language == *l)
            }));
            blocks.push(Block::Buttons(pills));
        }
        let lines = list
            .iter()
            .filter(|c| {
                self.language.is_empty() || c["language"].as_str() == Some(self.language.as_str())
            })
            .take(12)
            .filter_map(|c| {
                let id = c["channelId"].as_str()?;
                let reason = match c["source"].as_str() {
                    Some("guide") => "In your TV guide",
                    Some("event") => "Live event channel",
                    Some("search") => "Found by your addons",
                    _ => "Official broadcaster",
                };
                let detail = [Some(reason), c["programme"].as_str(), c["badge"].as_str()]
                    .into_iter()
                    .flatten()
                    .collect::<Vec<_>>()
                    .join(" · ");
                let quality = c["qualityBadges"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join(" · ");
                let logo = self
                    .found
                    .iter()
                    .find(|x| x.item.id == id)
                    .and_then(|x| item_card(loader.client(), &x.item, Shape::Channel).image);
                Some(
                    Line::new(format!("channel:{id}"), c["channelName"].as_str()?)
                        .detail(detail)
                        .value(quality)
                        .image(logo),
                )
            })
            .collect();
        blocks.push(Block::Lines(lines));
    }
}

fn goals(f: &Fixture, side: &str) -> Vec<String> {
    let of = f.goals.iter().filter(|g| g.side == side);
    of.map(|g| {
        let note = match g.note.as_deref() {
            Some("penalty") => " (pen)",
            Some("own-goal") => " (og)",
            _ => "",
        };
        format!("{} {}{note}", g.player, g.minute)
    })
    .collect()
}

/// What happened, in words: the TV's fonts have no emoji for it.
fn event_line(i: usize, e: &MatchEvent) -> Option<Line> {
    let kind = match e.kind.as_str() {
        "kickoff" | "halftime" | "fulltime" => return None,
        "goal" => "Goal",
        "penalty_goal" => "Penalty",
        "own_goal" => "Own goal",
        "penalty_missed" => "Penalty missed",
        "substitution" => "Substitution",
        "var" => "VAR",
        "yellow_card" => "Yellow card",
        "red_card" => "Red card",
        "second_yellow" => "Second yellow",
        _ => "",
    };
    let between = if e.kind == "substitution" {
        " ← "
    } else {
        ", "
    };
    let who = if e.players.is_empty() {
        e.text.clone().unwrap_or_default()
    } else {
        e.players.join(between)
    };
    let title = format!("{}  {who}", e.minute).trim().to_owned();
    let side = e.side.as_deref().unwrap_or_default();
    let value = if side == "away" {
        format!("{kind} · Away")
    } else {
        kind.to_owned()
    };
    Some(Line::new(format!("event:{i}"), title).value(value))
}

fn stats(detail: &MatchDetail) -> Vec<Stat> {
    let f = &detail.fixture;
    let colours = |t: &Option<Team>, taken: Option<&str>| {
        let t = t.as_ref();
        bar_colour(
            &[
                t.and_then(|t| t.color.as_deref()),
                t.and_then(|t| t.alt_color.as_deref()),
            ],
            taken,
        )
        .map(str::to_owned)
    };
    let home = colours(&f.home, None);
    let away = colours(&f.away, home.as_deref());
    let tint = |c: &Option<String>| Badge::new("", "", c.as_deref());
    detail
        .stats
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let both = s.home_value + s.away_value;
            Stat {
                id: format!("stat:{i}"),
                label: s.label.clone(),
                home: s.home_display.clone(),
                away: s.away_display.clone(),
                share: if both > 0.0 {
                    (s.home_value / both * 100.0) as f32
                } else {
                    50.0
                },
                colours: [tint(&home), tint(&away)],
            }
        })
        .collect()
}

/// Each side's starters on a pitch where the formation can be told, then
/// whoever else is named.
fn lineups(f: &Fixture, sides: &[TeamLineup], blocks: &mut Vec<Block>) {
    let name = |l: &TeamLineup| {
        let team = if l.side == "home" { &f.home } else { &f.away };
        team.as_ref()
            .map_or_else(String::new, |t| t.short_name.clone())
    };
    let pitches: Vec<Pitch> = sides
        .iter()
        .filter_map(|l| {
            let rows = pitch_rows(l)?;
            let formation = l.formation.clone().unwrap_or_default();
            Some(Pitch {
                title: format!("{}  {formation}", name(l)),
                // Forwards at the top.
                rows: rows
                    .iter()
                    .rev()
                    .map(|row| {
                        row.iter()
                            .map(|p| {
                                let off = match (p.subbed_out, p.subbed_in) {
                                    (true, _) => " ↓",
                                    (_, true) => " ↑",
                                    _ => "",
                                };
                                let short = p.name.rsplit(' ').next().unwrap_or(&p.name);
                                [
                                    format!("player:{}:{}", l.side, p.id),
                                    p.jersey.clone().unwrap_or_default(),
                                    format!("{short}{off}"),
                                ]
                            })
                            .collect()
                    })
                    .collect(),
            })
        })
        .collect();
    let drawn = pitches.len();
    if !pitches.is_empty() {
        blocks.push(Block::Pitches(pitches));
    }
    for l in sides {
        let placed = drawn > 0 && pitch_rows(l).is_some();
        let lines: Vec<Line> = l
            .players
            .iter()
            .filter(|p| !placed || !p.starter)
            .map(|p| {
                Line::new(
                    format!("player:{}:{}", l.side, p.id),
                    format!("{}  {}", p.jersey.clone().unwrap_or_default(), p.name),
                )
                .value(p.position.clone().unwrap_or_default())
            })
            .collect();
        if !lines.is_empty() {
            let what = if placed { "substitutes" } else { "line-up" };
            blocks.push(Block::Heading(format!("{} {what}", name(l))));
            blocks.push(Block::Lines(lines));
        }
    }
}

/// Asks which of the user's channels show a match.
fn streams<P: 'static>(
    cx: &mut Cx<P>,
    competition: &str,
    event: &str,
    apply: impl Fn(&mut P, Option<Vec<Value>>) + Send + Sync + 'static,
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
        move |p, _, answer| apply(p, answer.ok()),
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
            (f.status != MatchStatus::Scheduled).then(|| state(f)),
            Some(kickoff(
                &f.start,
                &format!("%a %-d %b, {}", werk_core::i18n::current::clock_format()),
            )),
            f.venue.clone(),
            f.city.clone(),
            detail.attendance.map(|n| format!("{n} in the ground")),
        ]
        .into_iter()
        .flatten()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("  ·  ");
        let soon = lead::watch_soon(f, jiff::Timestamp::now().as_millisecond());
        let mut buttons: Vec<Button> = self
            .channels
            .as_deref()
            .filter(|_| soon)
            .and_then(best_feed)
            .iter()
            .map(watch_button)
            .collect();
        if f.status == MatchStatus::Scheduled {
            let set = self.reminded(loader);
            let label = if set { "Reminder set" } else { "Remind me" };
            buttons.push(Button::new("remind", label).icon("bell").selected(set));
        }
        for team in [&f.home, &f.away].into_iter().flatten() {
            buttons.push(Button::new(
                format!("team:{}/{}", self.key, team.id),
                &team.short_name,
            ));
        }
        buttons.push(spoiler_button(hide_scores(loader)));
        if hide && f.home_score.is_some() {
            buttons.push(Button::new("reveal", "Reveal score"));
        }
        let mut hero = scoreboard(f, facts, hide, buttons);
        if let Block::Lead(lead) = &mut hero {
            let form = |t: &Option<Team>| t.as_ref().map(|t| t.form.clone()).unwrap_or_default();
            lead.form = [form(&f.home), form(&f.away)];
            if !hide {
                lead.goals = [goals(f, "home"), goals(f, "away")];
            }
        }
        let mut blocks = vec![Block::Space(16.0), hero];
        let events: Vec<Line> = detail
            .events
            .iter()
            .enumerate()
            .filter_map(|(i, e)| event_line(i, e))
            .collect();
        let mut tabs = vec![("watch", "Watch")];
        if !events.is_empty() {
            tabs.push(("actions", "Actions"));
        }
        if !detail.stats.is_empty() {
            tabs.push(("stats", "Stats"));
        }
        if !detail.lineups.is_empty() {
            tabs.push(("lineups", "Line-ups"));
        }
        if !detail.bouts.is_empty() {
            let name = if self.key.starts_with("mma") {
                "Fight card"
            } else {
                "Order"
            };
            tabs.push(("card", name));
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
        match self.tab {
            "actions" | "stats" | "card" if hide => blocks.push(Block::Text(
                "Hidden while scores are hidden. Reveal the score to see it.".into(),
            )),
            "actions" => blocks.push(Block::Lines(events)),
            "stats" => blocks.push(Block::Stats(stats(detail))),
            "lineups" => lineups(f, &detail.lineups, &mut blocks),
            "card" => blocks.push(Block::Lines(
                detail
                    .bouts
                    .iter()
                    .enumerate()
                    .map(|(i, bout)| {
                        let fighters: Vec<&str> =
                            bout.fighters.iter().map(|f| f.name.as_str()).collect();
                        let winner = bout.fighters.iter().find(|f| f.winner == Some(true));
                        let mut line = Line::new(format!("bout:{i}"), fighters.join("  v  "))
                            .detail(&bout.label)
                            .value(winner.map(|w| w.name.clone()).unwrap_or_default());
                        line.image = winner
                            .or(bout.fighters.first())
                            .and_then(|f| f.flag.clone());
                        line
                    })
                    .collect(),
            )),
            _ => self.feeds(loader, f, &mut blocks),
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
        if let Some(language) = id.strip_prefix("lang:") {
            language.clone_into(&mut self.language);
            return None;
        }
        match id {
            "reveal" => self.reveal = true,
            "spoilers" => {
                self.reveal = false;
                flip_spoilers(cx);
            }
            "retry" => self.fetch(cx),
            "rewatch" => {
                self.unread = false;
                self.watch(cx);
            }
            "remind" => {
                let f = &self.detail.as_ref()?.fixture;
                let reminder = reminders::Reminder {
                    channel_id: self.reminder_id(),
                    channel: String::new(),
                    title: f.title.clone(),
                    start_ms: f.start.parse::<jiff::Timestamp>().ok()?.as_millisecond(),
                };
                let user = cx.client().user();
                let set = reminders::toggle(cx.loader.store(), &user, reminder);
                let said = if set {
                    "You'll be asked at kickoff, while the app is open."
                } else {
                    "Reminder removed"
                };
                return Some(Action::Toast(said.into()));
            }
            _ => return open(id),
        }
        None
    }

    fn every(&self) -> Option<Duration> {
        Some(Duration::from_secs(1))
    }

    fn tick(&mut self, cx: &mut Cx<Self>) {
        self.logos(cx);
        if jiff::Timestamp::now().as_second() % 30 == 0
            && self.detail.as_ref().is_some_and(|d| live(d.fixture.status))
        {
            self.fetch(cx);
        }
    }
}

fn table(key: &str, rows: &[StandingRow], current: &str) -> Block {
    let points = rows.iter().any(|r| r.points.is_some() && r.draws.is_some());
    let head: &[&str] = if points {
        &["P", "W", "D", "L", "GD", "Pts"]
    } else {
        &["P", "W", "L", "Win %"]
    };
    let n = |v: Option<u32>| v.map_or_else(|| "–".to_owned(), |v| v.to_string());
    Block::Table {
        head: head.iter().map(|s| (*s).to_owned()).collect(),
        rows: rows
            .iter()
            .map(|r| {
                let played = r
                    .played
                    .or_else(|| Some(r.wins.unwrap_or(0) + r.losses.unwrap_or(0)));
                let columns = if points {
                    vec![
                        n(played),
                        n(r.wins),
                        n(r.draws),
                        n(r.losses),
                        r.difference.clone().unwrap_or_default(),
                        n(r.points),
                    ]
                } else {
                    vec![
                        n(played),
                        n(r.wins),
                        n(r.losses),
                        r.percent.clone().unwrap_or_default(),
                    ]
                };
                Standing {
                    id: format!("team:{key}/{}", r.team.id),
                    rank: r.rank.to_string(),
                    name: r.team.short_name.clone(),
                    crest: r.team.logo.clone(),
                    badge: badge(Some(&r.team)),
                    columns,
                    zone: Badge::new("", "", r.zone.as_ref().map(|z| z.color_hex.as_str())),
                    current: r.team.id == current,
                }
            })
            .collect(),
    }
}

const COMPETITION_TABS: [&str; 3] = ["Matches", "Standings", "Teams"];

pub struct CompetitionPage {
    key: String,
    name: String,
    tab: usize,
    /// Months from this one.
    month: i32,
    fixtures: Vec<Fixture>,
    groups: Vec<werk_core::sports::StandingGroup>,
    teams: Option<Vec<Team>>,
    loaded: bool,
}

impl CompetitionPage {
    pub fn new(sport: &str, league: &str) -> Self {
        CompetitionPage {
            key: format!("{sport}/{league}"),
            name: String::new(),
            tab: 0,
            month: 0,
            fixtures: Vec::new(),
            groups: Vec::new(),
            teams: None,
            loaded: false,
        }
    }

    fn month(&self) -> jiff::civil::Date {
        let first = jiff::Zoned::now().date().first_of_month();
        first
            .checked_add(jiff::Span::new().months(self.month))
            .unwrap_or(first)
    }

    fn matches(&mut self, cx: &mut Cx<Self>) {
        let asked = self.month;
        cx.get(
            format!("/Werk/Sports/Competitions/{}/Matches", self.key),
            vec![("month", self.month().strftime("%Y-%m").to_string())],
            |v| listed(&v, "fixtures"),
            move |p, _, answer| {
                if p.month != asked {
                    return;
                }
                p.loaded = true;
                if let Ok(fixtures) = answer {
                    p.fixtures = fixtures;
                }
            },
        );
    }

    fn month_of_matches(&self, hide: bool, blocks: &mut Vec<Block>) {
        blocks.push(Block::Buttons(vec![
            Button::new("month:-1", "").icon("arrow-left"),
            Button::new("month:0", self.month().strftime("%B %Y").to_string()),
            Button::new("month:1", "").icon("arrow-right"),
        ]));
        if !self.loaded {
            blocks.push(Block::Loading(Shape::Match));
            return;
        }
        if self.fixtures.is_empty() {
            blocks.push(Block::Text("No matches this month.".into()));
        }
        let mut day = String::new();
        let mut rows = Vec::new();
        for f in &self.fixtures {
            let on = day_of(&f.start);
            if on != day {
                if !rows.is_empty() {
                    blocks.push(Block::Matches(std::mem::take(&mut rows)));
                }
                day = on;
                blocks.push(Block::Heading(day.clone()));
            }
            rows.push(match_row(f, hide, ""));
        }
        if !rows.is_empty() {
            blocks.push(Block::Matches(rows));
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
        self.matches(cx);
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
        let user = loader.client().user();
        let pinned = settings::list(loader.store(), &user, "sportsLeagues").contains(&self.key);
        let mut blocks = vec![
            Block::Title(self.name.clone()),
            Block::Buttons(vec![
                Button::new("pin", if pinned { "Pinned" } else { "Pin" })
                    .icon(if pinned { "heart-fill" } else { "heart" })
                    .selected(pinned),
                spoiler_button(hide),
            ]),
            Block::Buttons(
                COMPETITION_TABS
                    .iter()
                    .enumerate()
                    .map(|(i, name)| Button::new(format!("tab:{i}"), *name).selected(i == self.tab))
                    .collect(),
            ),
        ];
        match self.tab {
            1 => {
                for group in &self.groups {
                    if self.groups.len() > 1 {
                        blocks.push(Block::Heading(group.name.clone()));
                    }
                    blocks.push(table(&self.key, &group.rows, ""));
                }
                if self.groups.is_empty() {
                    blocks.push(Block::Text("No table for this competition.".into()));
                }
            }
            2 => match &self.teams {
                None => blocks.push(Block::Loading(Shape::Match)),
                Some(teams) if teams.is_empty() => {
                    blocks.push(Block::Text("No teams listed.".into()));
                }
                Some(teams) => blocks.push(Block::Lines(
                    teams
                        .iter()
                        .map(|t| {
                            Line::new(format!("team:{}/{}", self.key, t.id), &t.short_name)
                                .image(t.logo.clone())
                                .tail(Tail::Chevron)
                        })
                        .collect(),
                )),
            },
            _ => self.month_of_matches(hide, &mut blocks),
        }
        Screen {
            blocks,
            ..Default::default()
        }
    }

    fn activate(&mut self, cx: &mut Cx<Self>, id: &str) -> Option<Action> {
        if let Some(tab) = id.strip_prefix("tab:") {
            self.tab = tab.parse().unwrap_or(0);
            if self.tab == 2 && self.teams.is_none() {
                cx.get(
                    format!("/Werk/Sports/Competitions/{}/Teams", self.key),
                    Vec::new(),
                    |v| listed(&v, "teams"),
                    |p, _, answer| p.teams = Some(answer.unwrap_or_default()),
                );
            }
        } else if let Some(by) = id.strip_prefix("month:") {
            let by: i32 = by.parse().ok()?;
            self.month = if by == 0 { 0 } else { self.month + by };
            (self.loaded, self.fixtures) = (false, Vec::new());
            self.matches(cx);
        } else if id == "pin" {
            flip_pin(cx, "sportsLeagues", &self.key);
        } else if id == "spoilers" {
            flip_spoilers(cx);
        } else {
            return open(id);
        }
        None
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

    /// The last five results, oldest first.
    fn form(&self, results: &[Fixture]) -> Vec<&'static str> {
        let last = results.iter().take(5).rev();
        last.filter(|f| f.home_score.is_some())
            .map(|f| {
                let home = f.home.as_ref().is_some_and(|t| t.id == self.id);
                match f.winner.as_deref() {
                    None => "D",
                    Some(w) if (w == "home") == home => "W",
                    Some(_) => "L",
                }
            })
            .collect()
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
        let mut blocks = vec![
            Block::Title(team.name.clone()),
            Block::Buttons(vec![
                Button::new("follow", if followed { "Following" } else { "Follow" })
                    .icon(if followed { "heart-fill" } else { "heart" })
                    .selected(followed),
                spoiler_button(hide),
            ]),
        ];
        if self.team.is_none() {
            blocks.push(Block::Loading(Shape::Match));
        }
        let form = self.form(&team.results);
        if !hide && !form.is_empty() {
            blocks.push(Block::Text(format!("Form  {}", form.join("  "))));
        }
        if let Some(next) = team.upcoming.first() {
            blocks.push(Block::Heading("Next match".into()));
            blocks.push(dated(std::slice::from_ref(next), hide));
        }
        if !team.standings.is_empty() {
            blocks.push(Block::Heading("Table".into()));
            blocks.push(table(&self.key, &team.standings, &self.id));
        }
        for (title, fixtures) in [
            ("Recent results", team.results.as_slice()),
            ("Coming up", team.upcoming.get(1..).unwrap_or_default()),
        ] {
            if !fixtures.is_empty() {
                blocks.push(Block::Heading(title.into()));
                blocks.push(dated(fixtures, hide));
            }
        }
        Screen {
            blocks,
            ..Default::default()
        }
    }

    fn activate(&mut self, cx: &mut Cx<Self>, id: &str) -> Option<Action> {
        match id {
            "follow" => flip_pin(cx, "sportsTeams", &format!("{}/{}", self.key, self.id)),
            "spoilers" => flip_spoilers(cx),
            _ => return open(id),
        }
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

    /// The match rows shown, list by list.
    fn lists(screen: &Screen) -> Vec<Vec<String>> {
        screen
            .blocks
            .iter()
            .filter_map(|b| match b {
                Block::Matches(rows) => Some(rows.iter().map(|r| r.id.clone()).collect()),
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
            tab: 1,
            ..Default::default()
        };
        let premier = "match:soccer/eng.1/10".to_owned();
        let liga = "match:soccer/esp.1/11".to_owned();
        assert_eq!(lists(&page.screen(&loader)).len(), 2);
        drive(&loader, &mut page, |p, cx| p.activate(cx, "live"));
        assert_eq!(lists(&page.screen(&loader)), [vec![premier]]);
        drive(&loader, &mut page, |p, cx| p.activate(cx, "live"));
        drive(&loader, &mut page, |p, cx| {
            p.activate(cx, "league:soccer/esp.1")
        });
        assert_eq!(lists(&page.screen(&loader)), [vec![liga]]);
        drive(&loader, &mut page, |p, cx| p.activate(cx, "league:"));
        assert_eq!(lists(&page.screen(&loader)).len(), 2);
    }

    #[test]
    fn a_followed_teams_match_leads_the_day() {
        let runtime = tokio::runtime::Runtime::new().expect("runtime");
        let loader = loader(&runtime);
        settings::set(loader.store(), "u", "sportsLeagues", "soccer/eng.1");
        settings::set(loader.store(), "u", "sportsTeams", "soccer/esp.1/2");
        let page = HubPage {
            hub: Some(hub()),
            ..Default::default()
        };
        let lead = page
            .screen(&loader)
            .blocks
            .into_iter()
            .find_map(|b| match b {
                Block::Lead(lead) => Some(lead.heading),
                _ => None,
            });
        assert!(lead.is_some_and(|h| h.starts_with("La Liga")));
    }

    #[test]
    fn a_table_lines_up_points_or_percentages() {
        let row = |points: Option<u32>| {
            serde_json::from_value::<StandingRow>(json!({
                "rank": 1, "points": points, "draws": points, "wins": 2, "losses": 1,
                "percent": ".667", "difference": "+3",
                "team": {"id": "1", "name": "Alpha", "shortName": "Alpha", "abbr": "ALP"},
            }))
            .expect("row")
        };
        let head = |block: Block| match block {
            Block::Table { head, rows } => (head.len(), rows[0].columns.clone(), rows[0].current),
            other => panic!("{other:?}"),
        };
        let (width, columns, current) = head(table("soccer/x", &[row(Some(6))], "1"));
        assert_eq!((width, columns[0].as_str(), current), (6, "3", true));
        let (width, columns, _) = head(table("nba/x", &[row(None)], ""));
        assert_eq!((width, columns[3].as_str()), (4, ".667"));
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
    fn home_tab_shows_featured_dont_miss_latest_and_sports() {
        let runtime = tokio::runtime::Runtime::new().expect("runtime");
        let loader = loader(&runtime);
        settings::set(loader.store(), "u", "sportsLeagues", "soccer/eng.1");
        let mut data = hub();
        let finished: Fixture = serde_json::from_value(json!({
            "id": "12", "eventId": "12", "competition": "soccer/eng.1",
            "start": "2026-12-20T18:00:00Z", "status": "finished",
            "statusText": "", "title": "C v D",
            "home": {"id": "3", "name": "Gamma", "shortName": "Gamma", "abbr": "GAM"},
            "away": {"id": "4", "name": "Delta", "shortName": "Delta", "abbr": "DEL"},
            "homeScore": "2", "awayScore": "1",
        }))
        .expect("finished");
        data.latest.push(finished);
        let mut page = HubPage {
            hub: Some(data),
            ..Default::default()
        };
        let screen = page.screen(&loader);
        assert!(screen.blocks.iter().any(|b| matches!(b, Block::Lead(_))));
        assert!(
            screen
                .blocks
                .iter()
                .any(|b| matches!(b, Block::Rail { title, .. } if title == "Don't miss"))
        );
        assert!(
            screen
                .blocks
                .iter()
                .any(|b| matches!(b, Block::Rail { title, .. } if title == "Latest results"))
        );
        assert!(
            screen
                .blocks
                .iter()
                .any(|b| matches!(b, Block::Heading(h) if h == "Browse by sport"))
        );
        assert!(screen.blocks.iter().any(|b| matches!(
            b,
            Block::Buttons(buttons) if buttons.iter().any(|btn| btn.id == "sport:soccer")
        )));
        drive(&loader, &mut page, |p, cx| p.activate(cx, "home-live"));
        assert_eq!((page.tab, page.live_only), (1, true));
    }

    #[test]
    fn a_badge_takes_letters_and_a_colour() {
        let badge = Badge::new("", "Real Madrid", Some("#00529F"));
        assert_eq!(badge.letters, "RM");
        assert_eq!(badge.color, Some([0, 0x52, 0x9f]));
        assert_eq!(Badge::new("alp", "Alpha", Some("blue")).color, None);
    }
}
