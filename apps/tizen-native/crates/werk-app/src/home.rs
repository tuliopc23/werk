//! The home screen's state: its rows, what has focus and what the hero shows.

use std::time::{Duration, Instant};

use werk_core::format;
use werk_core::home::{RowSource, RowSpec};
use werk_core::jellyfin::{Item, ItemExt as _};

use crate::action::Action;
use crate::chrome::{self, ACCOUNT, FIRST_PAGE_ZONE, TABS};
use crate::focus::Direction;
use crate::focus::{Entry, Position, Screen, Zone, ZoneId};
use crate::keys::{Input, Key};
use crate::metrics::*;
use crate::route::{Route, route_for};

pub use crate::chrome::Tab;

/// Where a row's "See all" leads, as the web's home page links it.
/// Where a card of "Live now" leads: a channel plays, a match opens its page.
fn live_action(item: &Item) -> Option<Action> {
    item.extras().live.as_ref()?;
    if let Some(key) = item.id.strip_prefix("match:") {
        let mut parts = key.splitn(3, '/');
        return Some(Action::Open(Route::Match {
            sport: parts.next()?.to_owned(),
            league: parts.next()?.to_owned(),
            event_id: parts.next()?.to_owned(),
        }));
    }
    Some(Action::Open(Route::Play {
        item_id: item.id.clone(),
        start_ms: None,
        version: None,
    }))
}

fn see_all(row: &Row) -> Route {
    let channels = || {
        row.items
            .iter()
            .any(|i| i.kind.as_deref() == Some("TvChannel"))
    };
    match &row.spec.source {
        RowSource::Resume | RowSource::NextUp => Route::History,
        RowSource::Upcoming => Route::Calendar,
        RowSource::Live { .. } if channels() => Route::Live,
        RowSource::Live { .. } => Route::Sports,
        RowSource::Library { view_id, .. } => Route::Discover {
            view_id: Some(view_id.clone()),
        },
    }
}

/// How long focus rests on a card before the hero follows it.
pub const FOLLOW_DELAY: Duration = Duration::from_millis(300);

fn header_zone(row: usize) -> ZoneId {
    ZoneId(FIRST_PAGE_ZONE + 2 * row as u32)
}

fn cards_zone(row: usize) -> ZoneId {
    ZoneId(FIRST_PAGE_ZONE + 1 + 2 * row as u32)
}

#[derive(Debug, Clone)]
pub struct Row {
    pub spec: RowSpec,
    pub items: Vec<Item>,
    /// Set once an answer, kept or fresh, has arrived.
    pub loaded: bool,
}

impl Row {
    pub fn wide(&self) -> bool {
        matches!(
            self.spec.source,
            RowSource::Resume | RowSource::NextUp | RowSource::Upcoming | RowSource::Live { .. }
        )
    }

    pub fn see_all(&self) -> bool {
        matches!(
            self.spec.source,
            RowSource::Resume
                | RowSource::Upcoming
                | RowSource::Live { .. }
                | RowSource::Library { .. }
        )
    }

    /// An empty row leaves the screen; one still loading holds its place.
    pub fn shown(&self) -> bool {
        !self.loaded || !self.items.is_empty()
    }

    pub fn card_size(&self) -> (f32, f32) {
        if self.wide() {
            (WIDE_WIDTH, WIDE_HEIGHT)
        } else {
            (POSTER_WIDTH, POSTER_HEIGHT)
        }
    }

    pub fn height(&self) -> f32 {
        ROW_HEADER + self.card_size().1 + ROW_CAPTION
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focused {
    Nothing,
    Tab(usize),
    Account,
    SeeAll(usize),
    Card { row: usize, index: usize },
}

pub struct Home {
    rows: Vec<Row>,
    screen: Screen,
    hero_items: Vec<Item>,
    picked: Option<Item>,
    follow: Option<(Instant, Item)>,
    /// How long each featured title stays; none while the hero follows focus.
    rotate: Option<Duration>,
    /// Which featured title is up, and when the next one is due.
    turn: (usize, Option<Instant>),
    /// How far the rows have scrolled up.
    scroll: f32,
    /// Once the remote has moved focus, arriving rows leave it where it is.
    steered: bool,
}

impl Default for Home {
    fn default() -> Self {
        let mut home = Home {
            rows: Vec::new(),
            screen: Screen::default(),
            hero_items: Vec::new(),
            picked: None,
            follow: None,
            rotate: None,
            turn: (0, None),
            scroll: 0.0,
            steered: false,
        };
        home.rebuild();
        home
    }
}

impl Home {
    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    /// Replaces the rows, keeping the items already held by ones that stay.
    pub fn set_rows(&mut self, specs: Vec<RowSpec>) {
        let mut old = std::mem::take(&mut self.rows);
        self.rows = specs
            .into_iter()
            .map(|spec| match old.iter().position(|r| r.spec.id == spec.id) {
                Some(i) => Row {
                    spec,
                    ..old.swap_remove(i)
                },
                None => Row {
                    spec,
                    items: Vec::new(),
                    loaded: false,
                },
            })
            .collect();
        self.rebuild();
    }

    pub fn set_items(&mut self, row_id: &str, items: Vec<Item>) {
        let Some(row) = self.rows.iter_mut().find(|r| r.spec.id == row_id) else {
            return;
        };
        row.items = items;
        row.loaded = true;
        self.rebuild();
    }

    pub fn set_hero_items(&mut self, items: Vec<Item>) {
        self.hero_items = items;
        if let Some(every) = self.rotate {
            self.turn.1 = Some(crate::clock::now() + every);
        }
    }

    /// The title the hero shows.
    pub fn hero(&self) -> Option<&Item> {
        self.picked.as_ref().or_else(|| {
            let art: Vec<&Item> = self
                .hero_items
                .iter()
                .filter(|i| !i.backdrop_image_tags.is_empty())
                .collect();
            match art.len() {
                0 => self.hero_items.first(),
                n => Some(art[self.turn.0 % n]),
            }
        })
    }

    pub fn set_rotate(&mut self, every: Option<Duration>) {
        self.rotate = every;
    }

    pub fn focused(&self) -> Focused {
        let Some(Position { zone, index }) = self.screen.position() else {
            return Focused::Nothing;
        };
        match zone {
            TABS => Focused::Tab(index),
            ACCOUNT => Focused::Account,
            ZoneId(z) => {
                let row = (z - FIRST_PAGE_ZONE) as usize / 2;
                if z % 2 == 0 {
                    Focused::SeeAll(row)
                } else {
                    Focused::Card { row, index }
                }
            }
        }
    }

    pub fn focused_row(&self) -> Option<usize> {
        match self.focused() {
            Focused::SeeAll(row) | Focused::Card { row, .. } => Some(row),
            _ => None,
        }
    }

    pub fn focused_item(&self) -> Option<&Item> {
        match self.focused() {
            Focused::Card { row, index } => self.rows.get(row)?.items.get(index),
            _ => None,
        }
    }

    /// The top bar steps aside while focus is in the rows.
    pub fn bar_shown(&self) -> bool {
        self.focused_row().is_none()
    }

    pub fn scroll(&self) -> f32 {
        self.scroll
    }

    /// A row's cards' horizontal scroll.
    pub fn row_scroll(&self, row: usize) -> f32 {
        self.screen.scroll(cards_zone(row))
    }

    /// A row's top within the scrolling area.
    pub fn row_top(&self, row: usize) -> f32 {
        ROWS_TOP
            + self.rows[..row]
                .iter()
                .filter(|r| r.shown())
                .map(|r| r.height() + ROWS_GAP)
                .sum::<f32>()
    }

    /// The first and last card of a row worth drawing: those in view and two
    /// either side.
    pub fn card_range(&self, row: usize) -> (usize, usize) {
        let Some(r) = self.rows.get(row) else {
            return (0, 0);
        };
        let pitch = r.card_size().0 + CARD_GAP;
        let scroll = self.row_scroll(row);
        let first = ((scroll / pitch).floor() as usize).saturating_sub(2);
        let last = ((scroll + WIDTH - ROW_X) / pitch).ceil() as usize + 2;
        (first, last)
    }

    fn zones(&self) -> Vec<Vec<Zone>> {
        let mut bands = vec![chrome::band(&chrome::default_tabs(), 0)];
        let mut first = true;
        for (i, row) in self.rows.iter().enumerate() {
            if !row.loaded || row.items.is_empty() {
                continue;
            }
            // Only the top row's header is in the way between rows.
            if first && row.see_all() {
                bands.push(vec![
                    Zone::row(
                        header_zone(i),
                        1,
                        SEE_ALL_X,
                        SEE_ALL_WIDTH,
                        0.0,
                        SEE_ALL_WIDTH,
                    )
                    .group(i as u32),
                ]);
            }
            first = false;
            let (width, _) = row.card_size();
            bands.push(vec![
                Zone::row(
                    cards_zone(i),
                    row.items.len(),
                    ROW_X,
                    width,
                    CARD_GAP,
                    WIDTH - ROW_X,
                )
                .entry(Entry::Resume)
                .pin_start()
                .group(i as u32),
            ]);
        }
        bands
    }

    fn rebuild(&mut self) {
        let bands = self.zones();
        self.screen.set_bands(bands);
        // Until then, the first card there is.
        if !self.steered
            && let Some(row) = self.rows.iter().position(|r| !r.items.is_empty())
        {
            self.screen.focus(cards_zone(row), 0);
        }
        self.settle();
    }

    /// Scrolls the focused row to its place under the hero.
    fn settle(&mut self) {
        if let Some(row) = self.focused_row() {
            self.scroll = (self.row_top(row) - ROW_SNAP).max(0.0);
        }
    }

    fn moved(&mut self, now: Instant) {
        self.settle();
        if self.rotate.is_none()
            // A live card has no art or story for the hero.
            && let Some(item) = self.focused_item().filter(|i| i.extras().live.is_none())
        {
            self.follow = Some((now + FOLLOW_DELAY, item.clone()));
        }
    }

    /// When `tick` next has something to do.
    pub fn deadline(&self) -> Option<Instant> {
        self.follow.as_ref().map(|(at, _)| *at).or(self.turn.1)
    }

    /// Returns whether the hero changed.
    pub fn tick(&mut self, now: Instant) -> bool {
        if let (Some(every), Some(due)) = (self.rotate, self.turn.1)
            && due <= now
        {
            self.turn = (self.turn.0 + 1, Some(now + every));
            return true;
        }
        match &self.follow {
            Some((at, _)) if *at <= now => {}
            _ => return false,
        }
        let Some((_, item)) = self.follow.take() else {
            return false;
        };
        self.picked = Some(item);
        true
    }

    /// Keys that do something else when held.
    pub fn holdable(&self, key: Key) -> bool {
        key == Key::Select && self.focused_item().is_some()
    }

    pub fn input(&mut self, input: Input, now: Instant) -> Option<Action> {
        match input {
            Input::Press { key, .. } => self.press(key, now),
            Input::Hold(Key::Select) => self
                .focused_item()
                .filter(|i| live_action(i).is_none())
                .map(|i| Action::ItemMenu(Box::new(i.clone()))),
            Input::Hold(_) | Input::HoldEnd(_) => None,
        }
    }

    /// Steps with the navigation down the side: Account at top, then tabs below,
    /// right out of it onto the leftmost card of the first visible row, and left
    /// into it from the start of a row.
    fn step_beside(&mut self, direction: Direction) -> bool {
        let last = chrome::default_tabs().len().saturating_sub(1);
        let first_row = self.rows.iter().position(|r| !r.items.is_empty());
        match (self.focused(), direction) {
            (Focused::Account, Direction::Down) => self.screen.focus(TABS, 0),
            (Focused::Tab(0), Direction::Up) => self.screen.focus(ACCOUNT, 0),
            (Focused::Tab(i), Direction::Up) if i > 0 => self.screen.focus(TABS, i - 1),
            (Focused::Tab(i), Direction::Down) if i < last => self.screen.focus(TABS, i + 1),
            (Focused::Tab(_) | Focused::Account, Direction::Right) => {
                if let Some(row) = first_row {
                    let card_zone = ZoneId(FIRST_PAGE_ZONE + (row as u32) * 2 + 1);
                    self.screen.focus(card_zone, 0);
                    return true;
                }
                return self.screen.step(Direction::Down);
            }
            (Focused::Tab(_) | Focused::Account, _) => return false,
            // The topmost visible row has nothing above it.
            (Focused::SeeAll(row) | Focused::Card { row, .. }, Direction::Up)
                if Some(row) == first_row =>
            {
                return false;
            }
            (_, Direction::Left) => {
                if !self.screen.step(direction) {
                    self.screen.focus(TABS, 0);
                }
            }
            _ => return self.screen.step(direction),
        }
        true
    }

    fn press(&mut self, key: Key, now: Instant) -> Option<Action> {
        if let Some(direction) = key.direction() {
            self.steered = true;
            let moved = if chrome::rail() {
                self.step_beside(direction)
            } else {
                self.screen.step(direction)
            };
            if moved {
                self.moved(now);
            }
            return None;
        }
        match key {
            Key::Select => match self.focused() {
                Focused::Tab(i) => chrome::default_tabs()
                    .get(i)
                    .map(|tab| Action::Open(route_for(*tab))),
                Focused::Account => Some(Action::Open(Route::Settings {
                    section: Some("account".into()),
                })),
                Focused::SeeAll(row) => Some(Action::Open(see_all(&self.rows[row]))),
                Focused::Card { .. } => self.focused_item().map(|i| {
                    live_action(i).unwrap_or(Action::Open(Route::Item { id: i.id.clone() }))
                }),
                Focused::Nothing => None,
            },
            Key::Play | Key::PlayPause => self.focused_item().map(|i| {
                live_action(i).unwrap_or(Action::Play {
                    resume: format::progress(i).is_some(),
                    item: Box::new(i.clone()),
                })
            }),
            // Back goes to the current page's tab first, then leaves the page.
            Key::Back => match self.focused() {
                Focused::Tab(_) | Focused::Account => Some(Action::Back),
                _ => {
                    self.screen.focus(TABS, 0);
                    None
                }
            },
            Key::Exit => Some(Action::Exit),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use werk_core::home::{Prefs, ServerInfo, rows};

    fn home() -> Home {
        let view = |id: &str, kind: &str| Item {
            id: id.into(),
            name: Some("Popular".into()),
            collection_type: Some(kind.into()),
            ..Item::default()
        };
        let views = [view("a", "movies"), view("b", "tvshows")];
        let mut home = Home::default();
        home.set_rows(rows(&views, &ServerInfo::default(), &Prefs::default()));
        for row in ["view:a", "view:b"] {
            let items = (0..20)
                .map(|i| Item {
                    id: format!("{row}-{i}"),
                    ..Item::default()
                })
                .collect();
            home.set_items(row, items);
        }
        home.set_items("resume", Vec::new());
        home.set_items("upcoming", Vec::new());
        home
    }

    fn press(home: &mut Home, key: Key) -> Option<Action> {
        home.input(Input::Press { key, repeat: false }, Instant::now())
    }

    #[test]
    fn the_side_rail_takes_up_down_and_right() {
        let mut home = Home::default();
        home.screen.focus(TABS, 0);
        assert!(home.step_beside(Direction::Down));
        assert_eq!(home.focused(), Focused::Tab(1));
        assert!(home.step_beside(Direction::Up));
        assert_eq!(home.focused(), Focused::Tab(0));
        assert!(!home.step_beside(Direction::Left));
        // Account sits above Tab(0) visually and logically.
        assert!(home.step_beside(Direction::Up));
        assert_eq!(home.focused(), Focused::Account);
        assert!(!home.step_beside(Direction::Up));
        assert!(home.step_beside(Direction::Down));
        assert_eq!(home.focused(), Focused::Tab(0));
    }

    #[test]
    fn the_first_card_has_focus_and_the_bar_is_up_from_it() {
        let mut home = home();
        // `resume` is empty, so the first row shown is the second.
        assert_eq!(home.focused(), Focused::Card { row: 1, index: 0 });
        press(&mut home, Key::Up);
        assert_eq!(home.focused(), Focused::SeeAll(1));
        press(&mut home, Key::Up);
        // "See all" sits at the right, under the account button.
        assert_eq!(home.focused(), Focused::Account);
        assert!(home.bar_shown());
    }

    #[test]
    fn arriving_rows_leave_a_moved_focus_alone() {
        let mut home = home();
        press(&mut home, Key::Right);
        home.set_items("resume", vec![Item::default()]);
        assert_eq!(home.focused(), Focused::Card { row: 1, index: 1 });
    }

    #[test]
    fn the_focused_row_sits_under_the_hero() {
        let mut home = home();
        for _ in 0..2 {
            press(&mut home, Key::Down);
        }
        assert!(matches!(home.focused(), Focused::Card { row: 2, .. }));
        assert_eq!(home.scroll(), home.row_top(2) - ROW_SNAP);
    }

    #[test]
    fn back_goes_to_the_bar_then_leaves() {
        let mut home = home();
        assert_eq!(press(&mut home, Key::Back), None);
        assert!(matches!(home.focused(), Focused::Tab(_)));
        assert!(home.bar_shown());
        assert_eq!(press(&mut home, Key::Back), Some(Action::Back));
    }

    #[test]
    fn select_opens_the_focused_title_and_see_all_its_list() {
        let mut home = home();
        let id = home.focused_item().unwrap().id.clone();
        assert_eq!(
            press(&mut home, Key::Select),
            Some(Action::Open(Route::Item { id }))
        );
        press(&mut home, Key::Up);
        assert_eq!(
            press(&mut home, Key::Select),
            Some(Action::Open(Route::Discover {
                view_id: Some("a".into())
            }))
        );
    }

    #[test]
    fn a_tab_opens_its_page() {
        let mut home = home();
        press(&mut home, Key::Back);
        press(&mut home, Key::Right);
        assert_eq!(
            press(&mut home, Key::Select),
            Some(Action::Open(Route::Sports))
        );
    }

    #[test]
    fn the_hero_follows_a_card_that_keeps_focus() {
        let mut home = home();
        let start = Instant::now();
        for _ in 0..2 {
            home.input(
                Input::Press {
                    key: Key::Down,
                    repeat: false,
                },
                start,
            );
        }
        let focused = home.focused_item().unwrap().id.clone();
        assert!(!home.tick(start));
        assert!(home.tick(start + FOLLOW_DELAY));
        assert_eq!(home.hero().unwrap().id, focused);
    }
}
