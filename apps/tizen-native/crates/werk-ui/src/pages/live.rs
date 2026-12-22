//! Live TV: channels led by what is on now, favourites first, with each
//! channel's guide.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use serde_json::Value;
use werk_app::action::Action;
use werk_app::load::Loader;
use werk_app::route::Route;
use werk_app::screen::{Block, Button, Card, Line, Screen, Shape, Tail};
use werk_core::jellyfin::Item;

use super::block::{Cx, Page};
use super::common::*;
use super::groups::Groups;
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

    fn hours(&self) -> String {
        let at = |t: Option<jiff::Timestamp>| {
            t.map(|t| {
                t.to_zoned(jiff::tz::TimeZone::system())
                    .strftime("%H:%M")
                    .to_string()
            })
            .unwrap_or_default()
        };
        format!("{} – {}", at(self.start), at(self.end))
    }

    fn start_ms(&self) -> Option<i64> {
        self.start.map(|t| t.as_millisecond())
    }

    fn progress(&self) -> f32 {
        let (Some(start), Some(end)) = (self.start, self.end) else {
            return 0.0;
        };
        let total = (end.as_second() - start.as_second()) as f32;
        let done = (jiff::Timestamp::now().as_second() - start.as_second()) as f32;
        if total > 0.0 {
            (done / total * 100.0).clamp(0.0, 100.0)
        } else {
            0.0
        }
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

fn programmes(answer: Value) -> Vec<Programme> {
    let list = answer["Items"].as_array().into_iter().flatten();
    list.map(Programme::read).collect()
}

#[derive(Default)]
pub struct LivePage {
    groups: Groups,
    channels: Vec<Channel>,
    guide: HashMap<String, Vec<Programme>>,
    /// The channel whose guide is shown.
    open: Option<String>,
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
            |p, _, answer| {
                p.loaded = true;
                match answer {
                    Ok(channels) => {
                        p.channels = channels;
                        p.error.clear();
                    }
                    Err(error) => p.error = error,
                }
            },
        );
    }

    fn guide(&mut self, cx: &mut Cx<Self>, id: String) {
        self.open = Some(id.clone());
        let user = cx.client().user();
        let now = jiff::Timestamp::now();
        let later = now.checked_add(jiff::Span::new().hours(24)).unwrap_or(now);
        cx.get(
            "/LiveTv/Programs",
            vec![
                ("userId", user),
                ("channelIds", id.clone()),
                ("minEndDate", now.to_string()),
                ("maxStartDate", later.to_string()),
                ("sortBy", "StartDate".into()),
            ],
            programmes,
            move |p, _, answer| {
                if let Ok(list) = answer {
                    p.guide.insert(id.clone(), list);
                }
            },
        );
    }

    /// A programme to come is remembered; what is on now is watched.
    fn remind(&mut self, cx: &mut Cx<Self>, index: usize) -> Option<Action> {
        let channel_id = self.open.clone()?;
        let programme = self.guide.get(&channel_id)?.get(index)?;
        let start_ms = programme.start_ms()?;
        if start_ms <= jiff::Timestamp::now().as_millisecond() {
            return Some(Action::Open(Route::Play {
                item_id: channel_id,
                start_ms: None,
                version: None,
            }));
        }
        let channel = self
            .channels
            .iter()
            .find(|c| c.item.id == channel_id)
            .and_then(|c| c.item.name.clone())
            .unwrap_or_default();
        let title = programme.title.clone();
        let user = cx.client().user();
        let reminder = reminders::Reminder {
            channel_id,
            channel,
            title,
            start_ms,
        };
        let set = reminders::toggle(cx.loader.store(), &user, reminder);
        Some(Action::Toast(
            if set {
                "You'll be asked when it starts"
            } else {
                "Reminder taken off"
            }
            .into(),
        ))
    }

    fn card(loader: &Loader, c: &Channel) -> Card {
        let mut card = item_card(loader.client(), &c.item, Shape::Channel);
        card.id = format!("channel:{}", c.item.id);
        let name = c.item.name.clone().unwrap_or_default();
        card.info = if c.number.is_empty() {
            name.clone()
        } else {
            format!("{} · {name}", c.number)
        };
        match &c.now {
            Some(now) => {
                card.title = now.title.clone();
                card.meta = now.hours();
                card.progress = now.progress();
            }
            None => card.title = name,
        }
        card
    }
}

impl Page for LivePage {
    fn open(&mut self, cx: &mut Cx<Self>) {
        Groups::fetch(cx, |p: &mut Self| &mut p.groups);
        self.fetch(cx);
    }

    fn screen(&self, loader: &Loader) -> Screen {
        let user = loader.client().user();
        let mut blocks = vec![
            Block::Title("Live TV".into()),
            Block::Buttons(vec![Button::new("grid", "Guide").icon("calendar")]),
            self.groups.block(loader),
        ];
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
        }
        if let Some(open) = &self.open
            && let Some(c) = self.channels.iter().find(|c| &c.item.id == open)
        {
            blocks.push(Block::Heading(c.item.name.clone().unwrap_or_default()));
            blocks.push(Block::Buttons(vec![
                Button::new(format!("channel:{open}"), "Watch")
                    .icon("play")
                    .primary(),
                Button::new("close", "All channels"),
            ]));
            let reminded = reminders::list(loader.store(), &user);
            match self.guide.get(open) {
                None => blocks.push(Block::Text("Loading the guide…".into())),
                Some(list) if list.is_empty() => {
                    blocks.push(Block::Text("This channel has no guide.".into()))
                }
                Some(list) => blocks.push(Block::Lines(
                    list.iter()
                        .enumerate()
                        .map(|(i, p)| {
                            let set = reminded
                                .iter()
                                .any(|r| r.channel_id == *open && Some(r.start_ms) == p.start_ms());
                            Line::new(format!("programme:{i}"), &p.title)
                                .value(p.hours())
                                .tail(if set { Tail::Check } else { Tail::None })
                        })
                        .collect(),
                )),
            }
            return Screen {
                blocks,
                bar: true,
                tab: Some(4),
                ..Default::default()
            };
        }
        blocks.push(Block::Grid {
            shape: Shape::Channel,
            cards: self
                .channels
                .iter()
                .map(|c| Self::card(loader, c))
                .collect(),
        });
        Screen {
            blocks,
            bar: true,
            tab: Some(4),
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
        if let Some(channel) = id.strip_prefix("guide:") {
            self.guide(cx, channel.to_owned());
            return None;
        }
        if let Some(index) = id.strip_prefix("programme:") {
            return self.remind(cx, index.parse().ok()?);
        }
        if let Some(group) = id.strip_prefix("group:") {
            Groups::pick(cx.loader, group);
            self.loaded = false;
            self.channels.clear();
            self.fetch(cx);
            return None;
        }
        match id {
            "groups" => cx.menu("Groups", self.groups.lines(cx.loader)),
            "grid" => return Some(Action::Open(Route::Guide)),
            "close" => self.open = None,
            "retry" => self.fetch(cx),
            _ => {
                toggled(cx, id, Self::fetch);
            }
        }
        None
    }

    fn hold(&mut self, cx: &mut Cx<Self>, id: &str) {
        let Some(c) = id
            .strip_prefix("channel:")
            .and_then(|id| self.channels.iter().find(|c| c.item.id == id))
        else {
            return;
        };
        let favourite = c.favourite();
        let id = &c.item.id;
        cx.menu(
            c.item.name.clone().unwrap_or_default(),
            vec![
                Line::new(format!("guide:{id}"), "Guide").tail(Tail::Chevron),
                Line::new(format!("favourite:{}:{id}", !favourite), "Favourite")
                    .tail(if favourite { Tail::Check } else { Tail::None }),
            ],
        );
    }

    fn back(&mut self, _cx: &mut Cx<Self>) -> bool {
        self.open.take().is_some()
    }

    fn every(&self) -> Option<Duration> {
        Some(Duration::from_secs(1))
    }

    fn tick(&mut self, cx: &mut Cx<Self>) {
        // A typed channel number is tuned a moment after its last digit.
        if let Some((typed, at)) = &self.typed
            && at.elapsed() > Duration::from_millis(1500)
        {
            if let Some(c) = self.channels.iter().find(|c| &c.number == typed) {
                cx.focus(format!("channel:{}", c.item.id));
            }
            self.typed = None;
        }
        if jiff::Timestamp::now().as_second() % 60 == 0 {
            self.fetch(cx);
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
                assert!(cells.len() >= count);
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
