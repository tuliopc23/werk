//! Live TV as the web app lists it: channels with what is on, and the focused
//! one's programmes beside them.

use std::time::{Duration, Instant};

use serde_json::Value;
use werk_app::action::Action;
use werk_app::focus::Direction;
use werk_app::guide::Slot;
use werk_app::load::Loader;
use werk_app::route::Route;
use werk_app::screen::{Block, Button, Channels, Line, Row, Screen, Shape, Station, Tail};
use werk_core::jellyfin::Item;

use super::block::{Cx, Page};
use super::common::*;
use super::groups::Groups;
use super::guide::{Schedules, clock_time};
use crate::{reminders, settings};

#[derive(Default, Clone)]
struct Programme {
    title: String,
    start: Option<jiff::Timestamp>,
    end: Option<jiff::Timestamp>,
}

impl Programme {
    fn read(v: &Value) -> Self {
        let time = |k: &str| v[k].as_str().and_then(|s| s.parse().ok());
        Programme {
            title: v["Name"].as_str().unwrap_or_default().to_owned(),
            start: time("StartDate"),
            end: time("EndDate"),
        }
    }

    fn start_ms(&self) -> Option<i64> {
        self.start.map(|t| t.as_millisecond())
    }
}

pub(super) struct Channel {
    pub(super) item: Item,
    pub(super) number: String,
    now: Option<Programme>,
}

impl Channel {
    pub(super) fn favourite(&self) -> bool {
        self.item.user_data.as_ref().is_some_and(|d| d.is_favorite)
    }
}

/// Plays a live channel.
pub(super) fn play(channel: &str) -> Action {
    Action::Open(Route::Play {
        item_id: channel.to_owned(),
        start_ms: None,
        version: None,
    })
}

/// Keeps the first of the channels listed under one name. The player finds the
/// others again, to fall back on.
fn merge(channels: &mut Vec<Channel>) {
    let names = channels
        .iter()
        .map(|c| c.item.name.as_deref().unwrap_or_default());
    let first: std::collections::HashSet<usize> = werk_core::live::feeds(names)
        .iter()
        .filter_map(|feeds| feeds.first().copied())
        .collect();
    let mut at = 0;
    channels.retain(|_| {
        at += 1;
        first.contains(&(at - 1))
    });
}

pub(super) fn lineup(answer: Value, merged: bool, favourites_first: bool) -> Vec<Channel> {
    let mut all = channels(answer, false);
    if favourites_first {
        all.sort_by_key(|c| !c.favourite());
    }
    if merged {
        merge(&mut all);
    }
    all
}

pub(super) fn channels(mut answer: Value, merged: bool) -> Vec<Channel> {
    let list = answer["Items"].take();
    let mut channels: Vec<Channel> = list
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| {
            Some(Channel {
                item: serde_json::from_value(v.clone()).ok()?,
                number: v["ChannelNumber"]
                    .as_str()
                    .or(v["Number"].as_str())
                    .unwrap_or_default()
                    .to_owned(),
                now: v
                    .get("CurrentProgram")
                    .filter(|p| !p.is_null())
                    .map(Programme::read),
            })
        })
        .collect();
    if merged {
        merge(&mut channels);
    }
    channels
}

/// Channels of the list on screen at once.
const SHOWN: usize = 5;
/// Programmes to come shown beside the list.
const LATER: usize = 4;

#[derive(Default)]
pub struct LivePage {
    groups: Groups,
    channels: Vec<Channel>,
    schedules: Schedules,
    /// The channel the list is on, and the first one drawn.
    row: usize,
    top: usize,
    /// Channel number being typed, and when the last digit came.
    typed: Option<(String, Instant)>,
    loaded: bool,
    error: String,
}

impl LivePage {
    fn fetch(&mut self, cx: &mut Cx<Self>) {
        let user = cx.client().user();
        let merged = settings::get(cx.loader.store(), &user, "liveMerge") != "false";
        let first = settings::on(cx.loader.store(), &user, "liveFavouritesFirst");
        let (path, query) = self.groups.request(cx.loader);
        cx.get(
            path,
            query,
            move |answer| lineup(answer, merged, first),
            |p, cx, answer| {
                p.loaded = true;
                match answer {
                    Ok(channels) => {
                        let began = p.channels.is_empty();
                        p.channels = channels;
                        p.error.clear();
                        p.place(p.row);
                        p.ask(cx);
                        if began {
                            p.point(cx);
                        }
                    }
                    Err(error) => p.error = error,
                }
            },
        );
    }

    /// Puts the list on a channel, scrolled to keep it inside.
    fn place(&mut self, row: usize) {
        self.row = row.min(self.channels.len().saturating_sub(1));
        self.top = self.top.min(self.row);
        if self.row >= self.top + SHOWN {
            self.top = self.row + 1 - SHOWN;
        }
    }

    fn point(&self, cx: &mut Cx<Self>) {
        if let Some(c) = self.channels.get(self.row) {
            cx.focus(format!("row:{}", c.item.id));
        }
    }

    fn ask(&mut self, cx: &mut Cx<Self>) {
        let shown = self.top..(self.top + SHOWN).min(self.channels.len());
        let of: fn(&mut Self) -> &mut Schedules = |p| &mut p.schedules;
        self.schedules.ask(cx, &self.channels, shown, of, |_, _| {});
    }

    /// What is on a channel now, and what follows.
    fn airing(&self, c: &Channel) -> (Option<Slot>, Vec<Slot>) {
        let now = jiff::Timestamp::now().as_millisecond();
        let listed = self.schedules.listed.get(&c.item.id);
        let slots = listed.map_or(&[][..], Vec::as_slice);
        let on = slots.iter().find(|s| s.start <= now && now < s.end);
        let current = on.cloned().or_else(|| {
            let p = c.now.as_ref()?;
            Some(Slot {
                start: p.start_ms()?,
                end: p.end?.as_millisecond(),
                title: p.title.clone(),
            })
        });
        let later = slots.iter().filter(|s| s.start > now).take(LATER);
        (current, later.cloned().collect())
    }

    fn row(&self, loader: &Loader, c: &Channel) -> Row {
        let name = c.item.name.clone().unwrap_or_default();
        let (current, later) = self.airing(c);
        let now = jiff::Timestamp::now().as_millisecond();
        Row {
            id: format!("row:{}", c.item.id),
            now: current
                .as_ref()
                .map_or_else(|| name.clone(), |s| s.title.clone()),
            progress: current.map_or(0.0, |s| {
                ((now - s.start) as f32 / (s.end - s.start).max(1) as f32 * 100.0).clamp(0.0, 100.0)
            }),
            next: later
                .first()
                .map(|s| format!("{} → {}", clock_time(s.start), s.title))
                .unwrap_or_default(),
            station: Station {
                name,
                number: c.number.clone(),
                logo: item_card(loader.client(), &c.item, Shape::Channel).image,
            },
        }
    }

    fn view(&self, loader: &Loader) -> Channels {
        let user = loader.client().user();
        let reminded = reminders::list(loader.store(), &user);
        let rows = self
            .channels
            .iter()
            .skip(self.top)
            .take(SHOWN)
            .map(|c| self.row(loader, c))
            .collect();
        let Some(c) = self.channels.get(self.row) else {
            return Channels::default();
        };
        let id = &c.item.id;
        let (current, later) = self.airing(c);
        let favourite = c.favourite();
        Channels {
            rows,
            name: c.item.name.clone().unwrap_or_default(),
            title: current
                .as_ref()
                .map(|s| s.title.clone())
                .unwrap_or_default(),
            facts: current
                .map(|s| format!("{} – {}", clock_time(s.start), clock_time(s.end)))
                .unwrap_or_default(),
            buttons: vec![
                Button::new(format!("channel:{id}"), "Watch").icon("play"),
                Button::new(format!("favourite:{}:{id}", !favourite), "Favourite")
                    .icon(if favourite { "heart-fill" } else { "heart" }),
            ],
            upcoming: later
                .iter()
                .map(|s| {
                    let set = reminded
                        .iter()
                        .any(|r| r.channel_id == *id && r.start_ms == s.start);
                    Line::new(format!("programme:{}", s.start), &s.title)
                        .value(clock_time(s.start))
                        .tail(if set { Tail::Check } else { Tail::None })
                })
                .collect(),
        }
    }

    /// Sets or takes off a reminder for a programme to come on this channel.
    fn remind(&mut self, cx: &mut Cx<Self>, start: i64) -> Option<Action> {
        let c = self.channels.get(self.row)?;
        let (_, later) = self.airing(c);
        let reminder = reminders::Reminder {
            channel_id: c.item.id.clone(),
            channel: c.item.name.clone().unwrap_or_default(),
            title: later.into_iter().find(|s| s.start == start)?.title,
            start_ms: start,
        };
        let user = cx.client().user();
        let set = reminders::toggle(cx.loader.store(), &user, reminder);
        Some(Action::Toast(
            if set {
                "Reminder set"
            } else {
                "Reminder removed"
            }
            .into(),
        ))
    }
}

impl Page for LivePage {
    fn open(&mut self, cx: &mut Cx<Self>) {
        Groups::fetch(cx, |p: &mut Self| &mut p.groups);
        self.fetch(cx);
    }

    fn screen(&self, loader: &Loader) -> Screen {
        let mut header = self.groups.block(loader);
        if let Block::Buttons(buttons) = &mut header {
            buttons.push(Button::new("grid", "Guide").icon("calendar"));
        }
        let mut blocks = vec![Block::Title("Live TV".into()), header];
        if let Some((typed, _)) = &self.typed {
            blocks.push(Block::Code(typed.clone()));
        }
        if !self.loaded {
            blocks.push(Block::Loading(Shape::Channel));
        } else if self.channels.is_empty() {
            blocks.push(Block::Empty {
                title: "No channels".into(),
                body: if self.error.is_empty() {
                    "Add a live TV catalog on your server to watch channels here.".into()
                } else {
                    self.error.clone()
                },
            });
            blocks.push(Block::Buttons(vec![
                Button::new("retry", "Try again").icon("retry"),
            ]));
        } else {
            blocks.push(Block::Channels(Box::new(self.view(loader))));
        }
        Screen {
            blocks,
            bar: true,
            tab: Some(4),
            ..Default::default()
        }
    }

    fn steer(&mut self, cx: &mut Cx<Self>, direction: Direction, on: &str) -> bool {
        if self.channels.is_empty() {
            return false;
        }
        if !on.starts_with("row:") {
            // Down from the group buttons goes to where the list was left.
            let down = direction == Direction::Down && (on.starts_with("group") || on == "grid");
            if down {
                self.point(cx);
            }
            return down;
        }
        match direction {
            Direction::Up if self.row > 0 => self.place(self.row - 1),
            Direction::Down => self.place(self.row + 1),
            _ => return false,
        }
        self.ask(cx);
        self.point(cx);
        true
    }

    fn activate(&mut self, cx: &mut Cx<Self>, id: &str) -> Option<Action> {
        if let Some(channel) = id
            .strip_prefix("row:")
            .or_else(|| id.strip_prefix("channel:"))
        {
            return Some(play(channel));
        }
        if let Some(start) = id.strip_prefix("programme:") {
            return self.remind(cx, start.parse().ok()?);
        }
        if let Some(group) = id.strip_prefix("group:") {
            Groups::pick(cx.loader, group);
            (self.loaded, self.channels) = (false, Vec::new());
            (self.row, self.top) = (0, 0);
            self.schedules.asked.clear();
            self.fetch(cx);
            return None;
        }
        match id {
            "groups" => cx.menu("Groups", self.groups.lines(cx.loader)),
            "grid" => return Some(Action::Open(Route::Guide)),
            "retry" => self.fetch(cx),
            _ => {
                toggled(cx, id, Self::fetch);
            }
        }
        None
    }

    fn hold(&mut self, cx: &mut Cx<Self>, id: &str) {
        let Some(c) = id
            .strip_prefix("row:")
            .and_then(|id| self.channels.iter().find(|c| c.item.id == id))
        else {
            return;
        };
        let favourite = c.favourite();
        let id = &c.item.id;
        cx.menu(
            c.item.name.clone().unwrap_or_default(),
            vec![
                Line::new(format!("favourite:{}:{id}", !favourite), "Favourite")
                    .tail(if favourite { Tail::Check } else { Tail::None }),
            ],
        );
    }

    fn every(&self) -> Option<Duration> {
        Some(Duration::from_secs(1))
    }

    fn tick(&mut self, cx: &mut Cx<Self>) {
        // A typed channel number is gone to a moment after its last digit.
        if let Some((typed, at)) = &self.typed
            && at.elapsed() > Duration::from_millis(1500)
        {
            if let Some(row) = self.channels.iter().position(|c| &c.number == typed) {
                self.place(row);
                self.ask(cx);
                self.point(cx);
            }
            self.typed = None;
        }
        if jiff::Timestamp::now().as_second() % 60 == 0 {
            self.schedules.asked.clear();
            self.ask(cx);
        }
    }

    fn digit(&mut self, digit: u8) -> bool {
        let mut typed = self.typed.take().map(|t| t.0).unwrap_or_default();
        typed.push(char::from(b'0' + digit));
        self.typed = Some((typed, werk_app::clock::now()));
        true
    }
}

#[cfg(test)]
mod speed {
    use super::*;
    use crate::pages::testing::loader;

    fn answer(count: usize) -> Value {
        let channels: Vec<Value> = (0..count)
            .map(|i| {
                serde_json::json!({
                    "Id": format!("c{i}"),
                    "Name": format!("Channel {i}"),
                    "Type": "TvChannel",
                    "ChannelNumber": i.to_string(),
                    "CurrentProgram": {
                        "Name": "News",
                        "StartDate": "2026-01-01T10:00:00Z",
                        "EndDate": "2026-01-01T11:00:00Z",
                    },
                })
            })
            .collect();
        serde_json::json!({ "Items": channels })
    }

    /// The fastest of five goes at reading a list and laying its page out.
    fn cost(loader: &Loader, count: usize) -> Duration {
        let value = answer(count);
        (0..5)
            .map(|_| {
                let value = value.clone();
                let began = Instant::now();
                let page = LivePage {
                    channels: channels(value, true),
                    loaded: true,
                    ..Default::default()
                };
                let cells = werk_app::screen::layout(&page.screen(loader));
                assert!(cells.len() < 80, "{}", cells.len());
                began.elapsed()
            })
            .min()
            .unwrap_or_default()
    }

    #[test]
    fn four_times_the_channels_costs_about_four_times_as_much() {
        let runtime = tokio::runtime::Runtime::new().expect("runtime");
        let loader = loader(&runtime);
        let (small, large) = (cost(&loader, 500), cost(&loader, 2000));
        println!("500 channels {small:?}, 2000 channels {large:?}");
        // Work that grows with the square of the list would be 16 times.
        assert!(large < small * 9, "{small:?} -> {large:?}");
    }
}
