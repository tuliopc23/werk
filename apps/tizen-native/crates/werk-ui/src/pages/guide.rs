//! The guide: every channel's programmes against time.

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use serde_json::Value;
use werk_app::action::Action;
use werk_app::focus::Direction;
use werk_app::guide::{AHEAD, Cursor, STEP, Slot, WINDOW, filled};
use werk_app::load::Loader;
use werk_app::screen::{Block, Guide, Screen, Shape, Span, Station};

use super::block::{Cx, Page};
use super::common::item_card;
use super::groups::Groups;
use super::live::{Channel, lineup, play};
use crate::{reminders, settings};

/// Programmes are asked for this many channels at a time.
const BATCH: usize = 24;

/// The programmes of the channels looked at, asked for a batch at a time.
#[derive(Default)]
pub(super) struct Schedules {
    /// Programmes by channel id.
    pub(super) listed: HashMap<String, Vec<Slot>>,
    /// Batches of channels already asked about.
    pub(super) asked: HashSet<usize>,
}

impl Schedules {
    pub(super) fn ask<P: Page + 'static>(
        &mut self,
        cx: &mut Cx<P>,
        channels: &[Channel],
        shown: std::ops::Range<usize>,
        of: fn(&mut P) -> &mut Schedules,
        then: fn(&mut P, &mut Cx<P>),
    ) {
        if shown.is_empty() {
            return;
        }
        for batch in shown.start / BATCH..=(shown.end - 1) / BATCH {
            if !self.asked.insert(batch) {
                continue;
            }
            let ids: Vec<&str> = channels
                .iter()
                .skip(batch * BATCH)
                .take(BATCH)
                .map(|c| c.item.id.as_str())
                .collect();
            let user = cx.client().user();
            let from = jiff::Timestamp::now();
            let to = from
                .checked_add(jiff::Span::new().milliseconds(AHEAD))
                .unwrap_or(from);
            cx.get(
                "/LiveTv/Programs",
                vec![
                    ("userId", user),
                    ("channelIds", ids.join(",")),
                    ("minEndDate", from.to_string()),
                    ("maxStartDate", to.to_string()),
                    ("sortBy", "StartDate".into()),
                ],
                programmes,
                move |p, cx, answer| match answer {
                    Ok(found) => {
                        of(p).listed.extend(found);
                        then(p, cx);
                    }
                    // Asked again when the batch is next in view.
                    Err(_) => {
                        of(p).asked.remove(&batch);
                    }
                },
            );
        }
    }
}

#[derive(Default)]
pub struct GuidePage {
    groups: Groups,
    channels: Vec<Channel>,
    schedules: Schedules,
    cursor: Cursor,
    loaded: bool,
    error: String,
}

/// The programmes of an answer, by channel.
pub(super) fn programmes(answer: Value) -> HashMap<String, Vec<Slot>> {
    let mut all: HashMap<String, Vec<Slot>> = HashMap::new();
    for item in answer["Items"].as_array().into_iter().flatten() {
        let time = |key: &str| {
            let text = item[key].as_str()?;
            text.parse::<jiff::Timestamp>()
                .ok()
                .map(|t| t.as_millisecond())
        };
        let (Some(channel), Some(start), Some(end)) = (
            item["ChannelId"].as_str(),
            time("StartDate"),
            time("EndDate"),
        ) else {
            continue;
        };
        all.entry(channel.to_owned()).or_default().push(Slot {
            start,
            end,
            title: item["Name"].as_str().unwrap_or_default().to_owned(),
        });
    }
    for slots in all.values_mut() {
        slots.sort_by_key(|s| s.start);
    }
    all
}

fn now_ms() -> i64 {
    jiff::Timestamp::now().as_millisecond()
}

pub(super) fn clock_time(ms: i64) -> String {
    jiff::Timestamp::from_millisecond(ms).map_or_else(
        |_| String::new(),
        |t| {
            t.to_zoned(jiff::tz::TimeZone::system())
                .strftime("%H:%M")
                .to_string()
        },
    )
}

impl GuidePage {
    pub fn new() -> Self {
        GuidePage {
            cursor: Cursor::new(now_ms()),
            ..Default::default()
        }
    }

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
                    Ok(all) => {
                        p.channels = all;
                        p.error.clear();
                        p.guide(cx);
                        p.point(cx);
                    }
                    Err(error) => p.error = error,
                }
            },
        );
    }

    /// Asks for the programmes of the channels in view that haven't any yet.
    fn guide(&mut self, cx: &mut Cx<Self>) {
        let shown = self.cursor.shown(self.channels.len());
        let of: fn(&mut Self) -> &mut Schedules = |p| &mut p.schedules;
        self.schedules
            .ask(cx, &self.channels, shown, of, |p, cx| p.point(cx));
    }

    /// The focused channel's programmes, the holes filled.
    fn slots(&self, row: usize) -> Vec<Slot> {
        let listed = self
            .channels
            .get(row)
            .and_then(|c| self.schedules.listed.get(&c.item.id));
        let end = self.cursor.from + AHEAD + WINDOW;
        filled(listed.map_or(&[], Vec::as_slice), self.cursor.from, end)
    }

    fn focused(&self) -> Option<Slot> {
        self.cursor.slot(&self.slots(self.cursor.row)).cloned()
    }

    fn id(&self, row: usize, slot: &Slot) -> Option<String> {
        let channel = &self.channels.get(row)?.item.id;
        Some(format!("slot:{}:{channel}", slot.start))
    }

    /// Puts focus on the cursor's programme.
    fn point(&self, cx: &mut Cx<Self>) {
        if let Some(slot) = self.focused()
            && let Some(id) = self.id(self.cursor.row, &slot)
        {
            cx.focus(id);
        }
    }

    fn view(&self, loader: &Loader) -> Guide {
        let user = loader.client().user();
        let reminded = reminders::list(loader.store(), &user);
        let now = now_ms();
        let from = self.cursor.from;
        let share = |ms: i64| (ms - from) as f32 / WINDOW as f32;
        let rows = self
            .cursor
            .shown(self.channels.len())
            .map(|row| {
                let c = &self.channels[row];
                let station = Station {
                    name: c.item.name.clone().unwrap_or_default(),
                    number: c.number.clone(),
                    logo: item_card(loader.client(), &c.item, Shape::Channel).image,
                };
                let spans = self
                    .slots(row)
                    .iter()
                    .filter(|s| s.start < from + WINDOW)
                    .filter_map(|s| {
                        let (x, end) = (share(s.start).max(0.0), share(s.end).min(1.0));
                        Some(Span {
                            id: self.id(row, s)?,
                            title: s.title.clone(),
                            x,
                            w: end - x,
                            reminder: reminded
                                .iter()
                                .any(|r| r.channel_id == c.item.id && r.start_ms == s.start),
                        })
                    })
                    .collect();
                (station, spans)
            })
            .collect();
        let (title, facts) = self.about(now);
        Guide {
            title,
            facts,
            times: (0..WINDOW / STEP)
                .map(|i| clock_time(from + i * STEP))
                .collect(),
            now: Some(share(now)).filter(|at| (0.0..1.0).contains(at)),
            rows,
        }
    }

    /// What the focused programme is, where and when.
    fn about(&self, now: i64) -> (String, String) {
        let (Some(c), Some(slot)) = (self.channels.get(self.cursor.row), self.focused()) else {
            return Default::default();
        };
        let title = if slot.title.is_empty() {
            "No information".to_owned()
        } else {
            slot.title.clone()
        };
        let channel = c.item.name.as_deref().unwrap_or_default();
        let hours = if slot.title.is_empty() {
            String::new()
        } else {
            format!("  ·  {} – {}", clock_time(slot.start), clock_time(slot.end))
        };
        let when = if slot.start <= now {
            "  ·  On now"
        } else {
            ""
        };
        (title, format!("{} {channel}{hours}{when}", c.number))
    }

    /// Watches what is on; remembers what is to come.
    fn choose(&mut self, cx: &mut Cx<Self>) -> Option<Action> {
        let channel = self.channels.get(self.cursor.row)?;
        let channel_id = channel.item.id.clone();
        let slot = self.focused()?;
        if slot.start <= now_ms() || slot.title.is_empty() {
            return Some(play(&channel_id));
        }
        let user = cx.client().user();
        let reminder = reminders::Reminder {
            channel: channel.item.name.clone().unwrap_or_default(),
            channel_id,
            title: slot.title,
            start_ms: slot.start,
        };
        let set = reminders::toggle(cx.loader.store(), &user, reminder);
        let said = if set {
            "Reminder set"
        } else {
            "Reminder removed"
        };
        Some(Action::Toast(said.into()))
    }
}

impl Page for GuidePage {
    fn open(&mut self, cx: &mut Cx<Self>) {
        Groups::fetch(cx, |p: &mut Self| &mut p.groups);
        self.fetch(cx);
    }

    fn screen(&self, loader: &Loader) -> Screen {
        let blocks = if !self.loaded {
            vec![Block::Loading(Shape::Channel)]
        } else if self.channels.is_empty() {
            let body = if self.error.is_empty() {
                "Add a live TV catalog on your server to see its guide here.".into()
            } else {
                self.error.clone()
            };
            vec![
                self.groups.block(loader),
                Block::Empty {
                    title: "No channels".into(),
                    body,
                },
            ]
        } else {
            vec![
                self.groups.block(loader),
                Block::Guide(Box::new(self.view(loader))),
            ]
        };
        Screen {
            blocks,
            bar: true,
            tab: Some(4),
            ..Default::default()
        }
    }

    fn steer(&mut self, cx: &mut Cx<Self>, direction: Direction, on: &str) -> bool {
        let count = self.channels.len();
        if count == 0 {
            return false;
        }
        // Down from the group buttons goes to where the guide was left.
        if !on.starts_with("slot:") {
            let down = direction == Direction::Down && on.starts_with("group");
            if down {
                self.point(cx);
            }
            return down;
        }
        match direction {
            Direction::Up => {
                if !self.cursor.channel(-1, count) {
                    return false;
                }
            }
            Direction::Down => {
                self.cursor.channel(1, count);
            }
            Direction::Left => {
                let slots = self.slots(self.cursor.row);
                self.cursor.earlier(&slots, now_ms());
            }
            Direction::Right => {
                let slots = self.slots(self.cursor.row);
                self.cursor.later(&slots, now_ms());
            }
        }
        self.guide(cx);
        self.point(cx);
        true
    }

    fn activate(&mut self, cx: &mut Cx<Self>, id: &str) -> Option<Action> {
        if id.starts_with("slot:") {
            return self.choose(cx);
        }
        if let Some(group) = id.strip_prefix("group:") {
            Groups::pick(cx.loader, group);
            (self.loaded, self.channels) = (false, Vec::new());
            self.schedules.asked.clear();
            self.cursor = Cursor::new(now_ms());
            self.fetch(cx);
        } else if id == "groups" {
            cx.menu("Groups", self.groups.lines(cx.loader));
        }
        None
    }

    fn every(&self) -> Option<Duration> {
        Some(Duration::from_secs(30))
    }

    fn tick(&mut self, cx: &mut Cx<Self>) {
        self.cursor.tick(now_ms());
        self.point(cx);
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use werk_app::guide::ROWS;

    use super::*;
    use crate::pages::block::drive;
    use crate::pages::testing::loader;

    /// A page with `count` channels, each with a programme on now and one
    /// after it.
    fn page(count: usize) -> GuidePage {
        let items: Vec<Value> = (0..count)
            .map(|i| json!({"Id": format!("c{i}"), "Name": format!("Ch {i}"), "Type": "TvChannel"}))
            .collect();
        let at = |ms: i64| {
            jiff::Timestamp::from_millisecond(ms)
                .expect("time")
                .to_string()
        };
        let now = now_ms();
        let shows: Vec<Value> = (0..count)
            .flat_map(|i| {
                [(-600_000, 3_600_000, "Now"), (3_600_000, 7_200_000, "Next")].map(
                    |(from, to, name)| {
                        json!({
                            "ChannelId": format!("c{i}"), "Name": name,
                            "StartDate": at(now + from), "EndDate": at(now + to),
                        })
                    },
                )
            })
            .collect();
        GuidePage {
            channels: lineup(json!({ "Items": items }), false, false),
            schedules: Schedules {
                listed: programmes(json!({ "Items": shows })),
                ..Default::default()
            },
            loaded: true,
            ..GuidePage::new()
        }
    }

    fn guide(page: &GuidePage, loader: &Loader) -> Guide {
        let block = page.screen(loader).blocks.into_iter().nth(1);
        match block {
            Some(Block::Guide(guide)) => *guide,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_long_line_up_draws_only_its_rows_and_scrolls_with_focus() {
        let runtime = tokio::runtime::Runtime::new().expect("runtime");
        let loader = loader(&runtime);
        let mut page = page(1000);
        assert_eq!(guide(&page, &loader).rows.len(), ROWS);
        for _ in 0..10 {
            assert!(drive(&loader, &mut page, |p, cx| p.steer(
                cx,
                Direction::Down,
                "slot:0"
            )));
        }
        let view = guide(&page, &loader);
        assert_eq!(view.rows.last().map(|r| r.0.name.as_str()), Some("Ch 10"));
        assert_eq!(view.title, "Now");
        assert!(view.facts.contains("Ch 10") && view.facts.ends_with("On now"));
    }

    #[test]
    fn select_watches_what_is_on_and_remembers_what_is_next() {
        let runtime = tokio::runtime::Runtime::new().expect("runtime");
        let loader = loader(&runtime);
        let mut page = page(2);
        let chosen = drive(&loader, &mut page, |p, cx| p.activate(cx, "slot:x"));
        assert_eq!(chosen, Some(play("c0")));
        drive(&loader, &mut page, |p, cx| {
            p.steer(cx, Direction::Right, "slot:0")
        });
        assert_eq!(guide(&page, &loader).title, "Next");
        let chosen = drive(&loader, &mut page, |p, cx| p.activate(cx, "slot:x"));
        assert_eq!(chosen, Some(Action::Toast("Reminder set".into())));
        let spans = &guide(&page, &loader).rows[0].1;
        assert!(spans.iter().any(|s| s.title == "Next" && s.reminder));
        // Up from the first channel leaves the guide for the top bar.
        assert!(!drive(&loader, &mut page, |p, cx| p.steer(
            cx,
            Direction::Up,
            "slot:0"
        )));
    }
}
