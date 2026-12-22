//! The guide as the web app draws it: the focused programme on top, then every
//! channel's day against time.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};
use werk_app::chrome::Tab;

use serde_json::{Value, json};
use werk_app::action::{Action, TextKind};
use werk_app::focus::Direction;
use werk_app::guide::{Cursor, DAYS, STEP, Slot, ZOOMS, filled};
use werk_app::load::Loader;
use werk_app::route::Route;
use werk_app::screen::{Block, Button, Guide, Line, Screen, Shape, Span, Station, Tail};
use werk_core::jellyfin::Item;
use werk_core::live::channel_meta;

use super::block::{Cx, Page};
use super::common::{item_card, toggled};
use super::groups::{self, ALL, Groups};
use super::live::{Channel, lineup, play};
use crate::{reminders, settings};

/// Programmes are asked for this many channels at a time.
const BATCH: usize = 24;
const DAY_MS: i64 = 86_400_000;
/// Where the list or the guide, whichever was left, is kept.
pub const VIEW_KEY: &str = "aiostreams-web-live-view";

/// The programmes of the channels looked at, asked for a batch at a time.
#[derive(Default)]
pub(super) struct Schedules {
    /// Programmes by channel id.
    pub(super) listed: HashMap<String, Vec<Slot>>,
    /// Channels already asked about.
    asked: HashSet<String>,
    /// Counts the clears, so an answer for another day is dropped.
    epoch: u32,
}

impl Schedules {
    /// Asks again about everything, keeping what is listed until then.
    pub(super) fn stale(&mut self) {
        self.asked.clear();
    }

    /// Forgets what is listed, as another day is shown.
    pub(super) fn clear(&mut self) {
        self.stale();
        self.listed.clear();
        self.epoch += 1;
    }

    /// Asks for the programmes between two moments of the channels from the
    /// first of `ids`, when one of the `shown` first of them has none yet.
    pub(super) fn ask<P: Page + 'static>(
        &mut self,
        cx: &mut Cx<P>,
        ids: Vec<&str>,
        shown: usize,
        (from, to): (i64, i64),
        of: fn(&mut P) -> &mut Schedules,
        then: fn(&mut P, &mut Cx<P>),
    ) {
        if ids.iter().take(shown).all(|id| self.asked.contains(*id)) {
            return;
        }
        let batch: Vec<String> = ids
            .into_iter()
            .take(BATCH)
            .filter(|id| !self.asked.contains(*id))
            .map(str::to_owned)
            .collect();
        self.asked.extend(batch.iter().cloned());
        let user = cx.client().user();
        let time = |ms| {
            jiff::Timestamp::from_millisecond(ms)
                .unwrap_or_default()
                .to_string()
        };
        let epoch = self.epoch;
        cx.get(
            "/LiveTv/Programs",
            vec![
                ("userId", user),
                ("channelIds", batch.join(",")),
                ("minEndDate", time(from)),
                ("maxStartDate", time(to)),
                ("sortBy", "StartDate".into()),
                ("fields", "Overview".into()),
            ],
            programmes,
            move |p, cx, answer| {
                let kept = of(p);
                if kept.epoch != epoch {
                    return;
                }
                match answer {
                    Ok(found) => {
                        kept.listed.extend(found);
                        then(p, cx);
                    }
                    // Asked again when the channels are next in view.
                    Err(_) => {
                        for id in &batch {
                            kept.asked.remove(id);
                        }
                    }
                }
            },
        );
    }
}

/// A channel number being typed on the remote.
#[derive(Default)]
pub(super) struct Typed(Option<(String, Instant)>);

impl Typed {
    pub(super) fn push(&mut self, digit: u8) {
        let mut typed = self.0.take().map(|t| t.0).unwrap_or_default();
        typed.push(char::from(b'0' + digit));
        self.0 = Some((typed, werk_app::clock::now()));
    }

    pub(super) fn shown(&self) -> Option<Block> {
        self.0.as_ref().map(|(typed, _)| Block::Code(typed.clone()))
    }

    /// The number, a moment after its last digit.
    pub(super) fn due(&mut self) -> Option<String> {
        let waited = |at: Instant| at.elapsed() > Duration::from_millis(1500);
        if !self.0.as_ref().is_some_and(|(_, at)| waited(*at)) {
            return None;
        }
        self.0.take().map(|t| t.0)
    }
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
        let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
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
            title: text(&item["Name"]),
            id: text(&item["Id"]),
            // A series' programme says which episode it is.
            overview: match (
                item["IsSeries"] == true,
                werk_core::format::episode_code(
                    item["ParentIndexNumber"].as_i64(),
                    item["IndexNumber"].as_i64(),
                ),
            ) {
                (true, Some(code)) => {
                    let about = text(&item["Overview"]);
                    if about.is_empty() {
                        code
                    } else {
                        format!("{code} · {about}")
                    }
                }
                _ => text(&item["Overview"]),
            },
            art: item["ImageTags"]["Primary"].as_str().map(str::to_owned),
            catchup: item["aiostreams"]["catchup"] == true,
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
    local(ms, werk_core::i18n::current::clock_format())
}

fn local(ms: i64, format: &str) -> String {
    jiff::Timestamp::from_millisecond(ms).map_or_else(
        |_| String::new(),
        |t| {
            t.to_zoned(jiff::tz::TimeZone::system())
                .strftime(format)
                .to_string()
        },
    )
}

/// The midnights a day runs between, `offset` days from today.
fn day(offset: i64) -> (i64, i64) {
    let today = jiff::Zoned::now().start_of_day().ok();
    let at = |offset: i64| {
        let span = jiff::Span::new().days(offset);
        today
            .as_ref()
            .and_then(|t| t.checked_add(span).ok())
            .map_or_else(
                || now_ms() + offset * DAY_MS,
                |t| t.timestamp().as_millisecond(),
            )
    };
    (at(offset), at(offset + 1))
}

fn day_name(offset: i64) -> String {
    match offset {
        -1 => "Yesterday".into(),
        0 => "Today".into(),
        1 => "Tomorrow".into(),
        _ => local(day(offset).0, "%a %-d %b"),
    }
}

/// Days from today the guide covers, by the server's range where it has one.
fn offsets(range: Option<(i64, i64)>) -> std::ops::Range<i64> {
    let today = day(0).0;
    let days = |from: i64, to: i64| (to - from + DAY_MS / 2) / DAY_MS;
    let (from, to) = range.unwrap_or((today, today));
    let back = if from < today {
        days(from, today).max(1)
    } else {
        0
    };
    let ahead = if to > today { days(today, to) } else { DAYS };
    -back..ahead.max(1)
}

fn guide_range(answer: Value) -> Option<(i64, i64)> {
    let time = |key: &str| {
        let text = answer[key].as_str()?;
        text.parse::<jiff::Timestamp>()
            .ok()
            .map(|t| t.as_millisecond())
    };
    Some((time("StartDate")?, time("EndDate")?))
}

fn short(text: &str, most: usize) -> String {
    if text.chars().count() <= most {
        return text.to_owned();
    }
    text.chars().take(most - 3).chain("...".chars()).collect()
}

pub struct GuidePage {
    groups: Groups,
    /// The group's channels, and those the search leaves of them.
    all: Vec<Channel>,
    found: Vec<usize>,
    query: String,
    schedules: Schedules,
    cursor: Cursor,
    offset: i64,
    zoom: usize,
    range: Option<(i64, i64)>,
    typed: Typed,
    /// A typed number to go to once the channels are read.
    seeking: Option<String>,
    loaded: bool,
    error: String,
}

impl GuidePage {
    pub fn new() -> Self {
        let (start, end) = day(0);
        GuidePage {
            groups: Groups::default(),
            all: Vec::new(),
            found: Vec::new(),
            query: String::new(),
            schedules: Schedules::default(),
            cursor: Cursor::new(now_ms(), start, end, ZOOMS[1]),
            offset: 0,
            zoom: 1,
            range: None,
            typed: Typed::default(),
            seeking: None,
            loaded: false,
            error: String::new(),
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
                let began = !p.loaded;
                p.loaded = true;
                match answer {
                    Ok(all) => {
                        p.all = all;
                        p.error.clear();
                        p.search();
                        if let Some(number) = p.seeking.take() {
                            p.go_to(&number);
                        } else if began {
                            // It opens on the channel last watched.
                            if let Some(last) = groups::recent(cx.loader).first() {
                                p.stand_on(|c| &c.item.id == last);
                            }
                        }
                        p.ask(cx);
                        p.point(cx);
                    }
                    Err(error) => p.error = error,
                }
            },
        );
    }

    /// Lists the channels the search leaves.
    fn search(&mut self) {
        let query = self.query.trim().to_lowercase();
        let has = |text: &str| text.to_lowercase().contains(&query);
        self.found = (0..self.all.len())
            .filter(|&i| {
                let c = &self.all[i];
                query.is_empty()
                    || has(c.item.name.as_deref().unwrap_or_default())
                    || has(&c.number)
                    || self
                        .schedules
                        .listed
                        .get(&c.item.id)
                        .is_some_and(|slots| slots.iter().any(|s| has(&s.title)))
            })
            .collect();
        self.cursor.place(self.cursor.row, self.found.len());
    }

    fn channel(&self, row: usize) -> Option<&Channel> {
        self.all.get(*self.found.get(row)?)
    }

    fn stand_on(&mut self, is: impl Fn(&Channel) -> bool) -> bool {
        let row = self.found.iter().position(|&i| is(&self.all[i]));
        if let Some(row) = row {
            self.cursor.place(row, self.found.len());
        }
        row.is_some()
    }

    fn go_to(&mut self, number: &str) -> bool {
        self.stand_on(|c| c.number == number)
    }

    /// Asks for the programmes of the channels in view that haven't any yet.
    fn ask(&mut self, cx: &mut Cx<Self>) {
        let shown = self.cursor.shown(self.found.len());
        let ids = self.found[shown.start..]
            .iter()
            .take(BATCH)
            .map(|&i| self.all[i].item.id.as_str())
            .collect();
        let of: fn(&mut Self) -> &mut Schedules = |p| &mut p.schedules;
        let day = (self.cursor.start, self.cursor.end);
        self.schedules
            .ask(cx, ids, shown.len(), day, of, |p, cx| p.point(cx));
    }

    /// A row's programmes over the day, the holes filled.
    fn slots(&self, row: usize) -> Vec<Slot> {
        let listed = self
            .channel(row)
            .and_then(|c| self.schedules.listed.get(&c.item.id));
        filled(
            listed.map_or(&[], Vec::as_slice),
            self.cursor.start,
            self.cursor.end,
        )
    }

    fn focused(&self) -> Option<Slot> {
        self.cursor.slot(&self.slots(self.cursor.row)).cloned()
    }

    fn id(&self, row: usize, slot: &Slot) -> Option<String> {
        let channel = &self.channel(row)?.item.id;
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

    /// Fills in the strip on the focused programme.
    fn about(&self, loader: &Loader, guide: &mut Guide, now: i64) {
        let (Some(c), Some(slot)) = (self.channel(self.cursor.row), self.focused()) else {
            return;
        };
        let (name, tags) = channel_meta(c.item.name.as_deref().unwrap_or_default());
        guide.channel = [c.number.as_str(), &name, &tags]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" · ");
        guide.name.clone_from(&name);
        let listed = !slot.title.is_empty();
        let airing = !listed || (slot.start <= now && now < slot.end);
        guide.title = if listed {
            slot.title.clone()
        } else {
            name.clone()
        };
        if listed {
            let mut facts = vec![format!(
                "{} – {}",
                clock_time(slot.start),
                clock_time(slot.end)
            )];
            if self.offset != 0 {
                facts.insert(0, day_name(self.offset));
            }
            if airing {
                facts.push(format!("{} min left", (slot.end - now) / 60_000));
                guide.progress = (now - slot.start) as f32 / (slot.end - slot.start) as f32 * 100.0;
            }
            guide.facts = facts.join(" · ");
            guide.overview = short(&slot.overview, 80);
        }
        let logo = item_card(loader.client(), &c.item, Shape::Channel).image;
        let art = slot.art.as_ref().and_then(|tag| {
            let item: Item = serde_json::from_value(
                json!({"Id": slot.id, "Type": "Program", "ImageTags": {"Primary": tag}}),
            )
            .ok()?;
            item_card(loader.client(), &item, Shape::Channel).image
        });
        guide.art_fills = art.is_some();
        guide.art = art.or(logo);
        let user = loader.client().user();
        if airing {
            guide
                .buttons
                .push(Button::new("guide:watch", "Watch").icon("play"));
        }
        if slot.catchup {
            let label = if airing { "From the start" } else { "Play" };
            guide
                .buttons
                .push(Button::new("guide:start", label).icon("retry"));
        }
        if !airing && slot.start > now {
            let set = reminders::list(loader.store(), &user)
                .iter()
                .any(|r| r.channel_id == c.item.id && r.start_ms == slot.start);
            let label = if set { "Reminder set" } else { "Remind me" };
            guide.buttons.push(
                Button::new("guide:remind", label)
                    .icon("bell")
                    .selected(set),
            );
        }
        let favourite = c.favourite();
        guide.buttons.push(
            Button::new(format!("favourite:{}:{}", !favourite, c.item.id), "").icon(if favourite {
                "heart-fill"
            } else {
                "heart"
            }),
        );
    }

    fn view(&self, loader: &Loader) -> Guide {
        let user = loader.client().user();
        let reminded = reminders::list(loader.store(), &user);
        let now = now_ms();
        let (from, window) = (self.cursor.from, self.cursor.window);
        let share = |ms: i64| (ms - from) as f32 / window as f32;
        let rows = self
            .cursor
            .shown(self.found.len())
            .filter_map(|row| {
                let c = self.channel(row)?;
                let (name, tags) = channel_meta(c.item.name.as_deref().unwrap_or_default());
                let station = Station {
                    name,
                    tags,
                    number: c.number.clone(),
                    logo: item_card(loader.client(), &c.item, Shape::Channel).image,
                };
                let spans = self
                    .slots(row)
                    .iter()
                    .filter(|s| s.start < from + window && s.end > from)
                    .filter_map(|s| {
                        let (x, end) = (share(s.start).max(0.0), share(s.end).min(1.0));
                        let listed = !s.title.is_empty();
                        let airing = listed && s.start <= now && now < s.end;
                        let set = reminded
                            .iter()
                            .any(|r| r.channel_id == c.item.id && r.start_ms == s.start);
                        Some(Span {
                            id: self.id(row, s)?,
                            title: s.title.clone(),
                            time: if listed {
                                clock_time(s.start)
                            } else {
                                String::new()
                            },
                            detail: short(&s.overview, 90),
                            x,
                            w: end - x,
                            progress: if airing {
                                (now - s.start) as f32 / (s.end - s.start) as f32 * 100.0
                            } else {
                                0.0
                            },
                            past: listed && s.end <= now && !s.catchup,
                            icon: match (set, s.catchup) {
                                (true, _) => "bell",
                                (false, true) => "retry",
                                _ => "",
                            },
                        })
                    })
                    .collect();
                Some((station, spans))
            })
            .collect();
        let mut guide = Guide {
            times: (0..window / STEP)
                .map(|i| (share(from + i * STEP), clock_time(from + i * STEP)))
                .collect(),
            now: Some(share(now))
                .filter(|at| (0.0..1.0).contains(at))
                .map(|at| (at, clock_time(now))),
            rows,
            ..Default::default()
        };
        self.about(loader, &mut guide, now);
        guide
    }

    /// The row of controls over the guide.
    fn toolbar(&self, loader: &Loader) -> Block {
        let mut header = self.groups.block(loader);
        if let Block::Buttons(buttons) = &mut header {
            buttons.push(Button::new("view:guide", "Guide").selected(true));
            buttons.push(Button::new("view:list", "Channels"));
            buttons.push(Button::new("search", search_label(&self.query)));
            if !self.query.is_empty() {
                buttons.push(Button::new("clear", "").icon("close"));
            }
            buttons.push(Button::new("now", "Now"));
            buttons.push(Button::new("zoom:-1", "").icon("minus"));
            buttons.push(Button::new("zoom:1", "").icon("plus"));
            buttons.push(Button::new("day", day_name(self.offset)).icon("calendar"));
        }
        header
    }

    /// Another day, at the same time of day.
    fn show_day(&mut self, cx: &mut Cx<Self>, offset: i64) {
        let (start, end) = day(offset);
        let at = start + (now_ms() - day(0).0);
        self.offset = offset;
        let row = (self.cursor.row, self.cursor.top);
        self.cursor = Cursor::new(at, start, end, self.cursor.window);
        (self.cursor.row, self.cursor.top) = row;
        self.schedules.clear();
        self.ask(cx);
        self.point(cx);
    }

    fn remind(&mut self, cx: &mut Cx<Self>) -> Option<Action> {
        let slot = self.focused()?;
        let c = self.channel(self.cursor.row)?;
        let reminder = reminders::Reminder {
            channel: c.item.name.clone().unwrap_or_default(),
            channel_id: c.item.id.clone(),
            title: slot.title,
            start_ms: slot.start,
        };
        let user = cx.client().user();
        let set = reminders::toggle(cx.loader.store(), &user, reminder);
        let said = if set {
            "Reminder set"
        } else {
            "Reminder removed"
        };
        Some(Action::Toast(said.into()))
    }

    fn watch(&self) -> Option<Action> {
        Some(play(&self.channel(self.cursor.row)?.item.id))
    }

    fn play_from_start(&self) -> Option<Action> {
        Some(Action::Open(Route::Play {
            item_id: self.focused()?.id,
            start_ms: Some(0),
            version: None,
        }))
    }

    /// One on now plays its channel, an earlier one from its start where the
    /// channel keeps it, and a later one sets a reminder.
    fn choose(&mut self, cx: &mut Cx<Self>) -> Option<Action> {
        let slot = self.focused()?;
        let now = now_ms();
        if slot.title.is_empty() || (slot.start <= now && now < slot.end) {
            self.watch()
        } else if slot.start > now {
            self.remind(cx)
        } else if slot.catchup {
            self.play_from_start()
        } else {
            None
        }
    }
}

pub(super) fn search_label(query: &str) -> String {
    if query.is_empty() {
        "Search".into()
    } else {
        format!("\u{201c}{}\u{201d}", short(query, 18))
    }
}

impl Page for GuidePage {
    fn open(&mut self, cx: &mut Cx<Self>) {
        Groups::fetch(cx, |p: &mut Self| &mut p.groups);
        let user = cx.client().user();
        cx.get(
            "/LiveTv/GuideInfo",
            vec![("userId", user)],
            guide_range,
            |p, _, answer| p.range = answer.unwrap_or_default(),
        );
        self.fetch(cx);
    }

    fn screen(&self, loader: &Loader) -> Screen {
        let mut blocks = vec![self.toolbar(loader)];
        blocks.extend(self.typed.shown());
        if !self.loaded {
            blocks.push(Block::Loading(Shape::Channel));
        } else if self.found.is_empty() {
            blocks.push(Block::Empty {
                title: if self.query.is_empty() {
                    "No channels".into()
                } else {
                    "Nothing matches".into()
                },
                body: if !self.error.is_empty() {
                    self.error.clone()
                } else if self.query.is_empty() {
                    "Add a live TV catalog on your server to see its guide here.".into()
                } else {
                    String::new()
                },
            });
        } else {
            blocks.push(Block::Guide(Box::new(self.view(loader))));
        }
        Screen {
            blocks,
            bar: true,
            tab: Some(Tab::Live),
            ..Default::default()
        }
    }

    fn steer(&mut self, cx: &mut Cx<Self>, direction: Direction, on: &str) -> bool {
        let count = self.found.len();
        if count == 0 {
            return false;
        }
        // Down from the strip's buttons goes back into the guide.
        if !on.starts_with("slot:") {
            let strip = on.starts_with("guide:") || on.starts_with("favourite:");
            let down = direction == Direction::Down && strip;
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
                self.cursor.earlier(&slots);
            }
            Direction::Right => {
                let slots = self.slots(self.cursor.row);
                self.cursor.later(&slots);
            }
        }
        self.ask(cx);
        self.point(cx);
        true
    }

    fn activate(&mut self, cx: &mut Cx<Self>, id: &str) -> Option<Action> {
        if id.starts_with("slot:") {
            return self.choose(cx);
        }
        if let Some(group) = id.strip_prefix("group:") {
            Groups::pick(cx.loader, group);
            (self.loaded, self.all, self.found) = (false, Vec::new(), Vec::new());
            self.cursor.place(0, 0);
            self.fetch(cx);
        } else if let Some(by) = id.strip_prefix("zoom:") {
            let by: isize = by.parse().ok()?;
            self.zoom = self.zoom.saturating_add_signed(by).min(ZOOMS.len() - 1);
            self.cursor.zoom(ZOOMS[self.zoom]);
        } else if let Some(offset) = id.strip_prefix("day:") {
            self.show_day(cx, offset.parse().ok()?);
        } else {
            match id {
                "guide:watch" => return self.watch(),
                "guide:start" => return self.play_from_start(),
                "guide:remind" => return self.remind(cx),
                "groups" => cx.menu("Groups", self.groups.lines(cx.loader)),
                "day" => {
                    let lines = offsets(self.range)
                        .map(|o| {
                            Line::new(format!("day:{o}"), day_name(o)).tail(if o == self.offset {
                                Tail::Check
                            } else {
                                Tail::None
                            })
                        })
                        .collect();
                    cx.menu("Day", lines);
                }
                "now" => {
                    if self.offset != 0 {
                        self.show_day(cx, 0);
                    }
                    self.cursor.go(now_ms());
                    self.point(cx);
                }
                "view:list" => {
                    let user = cx.client().user();
                    settings::set(cx.loader.store(), &user, VIEW_KEY, "list");
                    return Some(Action::Replace(Route::Live));
                }
                "search" => cx.edit("search", self.query.clone(), TextKind::Text),
                "clear" => {
                    self.query.clear();
                    self.search();
                    self.ask(cx);
                }
                _ => {
                    toggled(cx, id, Self::fetch);
                }
            }
        }
        None
    }

    fn text(&mut self, cx: &mut Cx<Self>, _id: &str, value: &str, _done: bool) -> Option<Action> {
        self.query = value.to_owned();
        self.search();
        self.ask(cx);
        None
    }

    fn digit(&mut self, digit: u8) -> bool {
        self.typed.push(digit);
        true
    }

    fn every(&self) -> Option<Duration> {
        Some(Duration::from_secs(1))
    }

    fn tick(&mut self, cx: &mut Cx<Self>) {
        if let Some(number) = self.typed.due() {
            if self.go_to(&number) {
                self.ask(cx);
                self.point(cx);
            } else if self.groups.current(cx.loader) != ALL {
                // Numbers run through the whole lineup.
                Groups::pick(cx.loader, ALL);
                self.seeking = Some(number);
                self.fetch(cx);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use werk_app::guide::ROWS;

    use super::*;
    use crate::pages::block::drive;
    use crate::pages::testing::loader;

    /// A page with `count` channels, each with a programme kept from the
    /// start, one on now and one after it.
    fn page(count: usize) -> GuidePage {
        let items: Vec<Value> = (0..count)
            .map(|i| {
                json!({"Id": format!("c{i}"), "Name": format!("UK: Ch {i} HD"), "Type": "TvChannel",
                    "ChannelNumber": i.to_string()})
            })
            .collect();
        let at = |ms: i64| {
            jiff::Timestamp::from_millisecond(ms)
                .expect("time")
                .to_string()
        };
        let now = now_ms();
        let shows: Vec<Value> = (0..count)
            .flat_map(|i| {
                [
                    (-1_200_000, -600_000, "Then"),
                    (-600_000, 600_000, "Now"),
                    (600_000, 1_200_000, "Next"),
                ]
                .map(|(from, to, name)| {
                    json!({
                        "Id": format!("p{name}{i}"), "ChannelId": format!("c{i}"), "Name": name,
                        "StartDate": at(now + from), "EndDate": at(now + to),
                        "Overview": "About it.", "aiostreams": {"catchup": name == "Then"},
                    })
                })
            })
            .collect();
        let mut page = GuidePage {
            all: lineup(json!({ "Items": items }), false, false),
            loaded: true,
            ..GuidePage::new()
        };
        page.schedules.listed = programmes(json!({ "Items": shows }));
        // A day around now, so the test does not depend on the time it runs.
        page.cursor = Cursor::new(now, now - DAY_MS / 2, now + DAY_MS / 2, ZOOMS[1]);
        page.search();
        page
    }

    fn guide(page: &GuidePage, loader: &Loader) -> Guide {
        let found = page
            .screen(loader)
            .blocks
            .into_iter()
            .find_map(|b| match b {
                Block::Guide(guide) => Some(*guide),
                _ => None,
            });
        found.expect("a guide")
    }

    fn labels(guide: &Guide) -> Vec<&str> {
        guide.buttons.iter().map(|b| b.label.as_str()).collect()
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
        assert_eq!(view.channel, "10 · Ch 10 · UK · HD");
        assert!(view.facts.ends_with("min left"), "{}", view.facts);
    }

    #[test]
    fn select_plays_what_is_on_or_kept_and_remembers_what_is_next() {
        let runtime = tokio::runtime::Runtime::new().expect("runtime");
        let loader = loader(&runtime);
        let mut page = page(2);
        let select = |page: &mut GuidePage| drive(&loader, page, |p, cx| p.activate(cx, "slot:x"));
        let turn = |page: &mut GuidePage, way| {
            drive(&loader, page, |p, cx| p.steer(cx, way, "slot:0"));
        };
        assert_eq!(select(&mut page), Some(play("c0")));
        assert_eq!(labels(&guide(&page, &loader)), ["Watch", ""]);
        turn(&mut page, Direction::Left);
        assert_eq!(labels(&guide(&page, &loader)), ["Play", ""]);
        assert!(matches!(
            select(&mut page),
            Some(Action::Open(Route::Play { item_id, start_ms: Some(0), .. })) if item_id == "pThen0"
        ));
        turn(&mut page, Direction::Right);
        turn(&mut page, Direction::Right);
        assert_eq!(labels(&guide(&page, &loader)), ["Remind me", ""]);
        assert_eq!(
            select(&mut page),
            Some(Action::Toast("Reminder set".into()))
        );
        let spans = &guide(&page, &loader).rows[0].1;
        assert!(spans.iter().any(|s| s.title == "Next" && s.icon == "bell"));
        // Up from the first channel leaves the guide for the strip above.
        assert!(!drive(&loader, &mut page, |p, cx| p.steer(
            cx,
            Direction::Up,
            "slot:0"
        )));
    }

    #[test]
    fn search_zoom_and_days_change_what_is_shown() {
        let runtime = tokio::runtime::Runtime::new().expect("runtime");
        let loader = loader(&runtime);
        let mut page = page(20);
        drive(&loader, &mut page, |p, cx| {
            p.text(cx, "search", "ch 1", true)
        });
        // "Ch 1" and "Ch 10" to "Ch 19".
        assert_eq!(page.found.len(), 11);
        drive(&loader, &mut page, |p, cx| p.activate(cx, "clear"));
        assert_eq!(page.found.len(), 20);
        for (id, times) in [("zoom:-1", 10), ("zoom:1", 6), ("zoom:1", 4), ("zoom:1", 4)] {
            drive(&loader, &mut page, |p, cx| p.activate(cx, id));
            assert_eq!(guide(&page, &loader).times.len(), times, "{id}");
        }
        drive(&loader, &mut page, |p, cx| p.activate(cx, "day:1"));
        assert_eq!(page.cursor.start, day(1).0);
        assert!(page.schedules.listed.is_empty());
        assert_eq!(guide(&page, &loader).title, "Ch 0");
    }

    #[test]
    fn the_days_offered_follow_what_the_server_keeps() {
        let today = day(0).0;
        assert_eq!(offsets(None), 0..DAYS);
        assert_eq!(
            offsets(Some((today - 2 * DAY_MS, today + 3 * DAY_MS))),
            -2..3
        );
        assert_eq!(day_name(0), "Today");
        assert_eq!(day_name(-1), "Yesterday");
        assert_eq!(
            guide_range(json!({"StartDate": "2026-01-01T00:00:00Z",
                "EndDate": "2026-01-02T00:00:00Z"})),
            Some((1_767_225_600_000, 1_767_312_000_000))
        );
    }
}
