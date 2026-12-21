//! Spatial focus over a screen described as bands of zones.
//!
//! A screen is a stack of bands, top to bottom; a band holds zones side by side;
//! a zone is a row or a grid of equally sized items. The rules follow the web
//! app's (`lib/input/focus.ts`): a media row resumes its last item, the top bar
//! is entered on the current page, and anything else takes the item beside the
//! one focus came from. All lengths are logical pixels of the 1280 x 720 page.

use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ZoneId(pub u32);

/// What focus lands on when it comes into a zone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entry {
    /// The item last focused here, else the one beside.
    Resume,
    /// A given item, such as the current page's tab.
    At(usize),
    /// The item nearest where focus came from.
    Beside,
}

#[derive(Debug, Clone, Copy)]
pub struct Zone {
    pub id: ZoneId,
    pub len: usize,
    /// Items per line. A row is one line as long as `len`.
    pub cols: usize,
    pub entry: Entry,
    /// Left edge of the first item's slot, as drawn with no scroll.
    pub x: f32,
    pub item_width: f32,
    pub gap: f32,
    /// Width of the box the zone scrolls in, from `x`; a row that fits never scrolls.
    pub view_width: f32,
    pub align: Align,
    /// Zones of one group, such as a row and its header, share a memory:
    /// coming in from outside lands on the group's last focused item.
    pub group: Option<u32>,
}

/// Where a scrolling row puts the focused item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    /// Scroll as little as shows it.
    Nearest,
    /// At the start, as far as the row's end allows: a TV's media rows.
    Start,
}

impl Zone {
    /// A horizontally scrolling row.
    pub fn row(id: ZoneId, len: usize, x: f32, item_width: f32, gap: f32, view_width: f32) -> Self {
        Zone {
            id,
            len,
            cols: len.max(1),
            entry: Entry::Beside,
            x,
            item_width,
            gap,
            view_width,
            align: Align::Nearest,
            group: None,
        }
    }

    pub fn pin_start(mut self) -> Self {
        self.align = Align::Start;
        self
    }

    pub fn group(mut self, group: u32) -> Self {
        self.group = Some(group);
        self
    }

    pub fn entry(mut self, entry: Entry) -> Self {
        self.entry = entry;
        self
    }

    pub fn cols(mut self, cols: usize) -> Self {
        self.cols = cols.max(1);
        self
    }

    /// The centre of an item on screen, given the zone's scroll.
    fn centre(&self, index: usize, scroll: f32) -> f32 {
        let col = (index % self.cols) as f32;
        self.x + col * (self.item_width + self.gap) + self.item_width / 2.0 - scroll
    }

    /// The item whose centre is nearest `x`, among the first line's.
    fn nearest(&self, x: f32, scroll: f32) -> usize {
        (0..self.len.min(self.cols))
            .min_by(|a, b| {
                let da = (self.centre(*a, scroll) - x).abs();
                let db = (self.centre(*b, scroll) - x).abs();
                da.total_cmp(&db)
            })
            .unwrap_or(0)
    }
}

/// Room a row keeps between the focused item and its edges.
const ROW_ROOM: f32 = 16.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Position {
    pub zone: ZoneId,
    pub index: usize,
}

#[derive(Debug, Default)]
pub struct Screen {
    bands: Vec<Vec<Zone>>,
    at: Option<Position>,
    remembered: HashMap<ZoneId, usize>,
    groups: HashMap<u32, Position>,
    scroll: HashMap<ZoneId, f32>,
}

impl Screen {
    /// Replaces the layout, keeping focus, memory and scroll where they still fit.
    pub fn set_bands(&mut self, bands: Vec<Vec<Zone>>) {
        self.bands = bands
            .into_iter()
            .map(|band| band.into_iter().filter(|z| z.len > 0).collect::<Vec<_>>())
            .filter(|band| !band.is_empty())
            .collect();
        self.at = match self.at {
            Some(p) => match self.zone(p.zone) {
                Some(z) => Some(Position {
                    zone: p.zone,
                    index: p.index.min(z.len - 1),
                }),
                None => None,
            },
            None => None,
        };
    }

    pub fn position(&self) -> Option<Position> {
        self.at
    }

    /// The focused index in a zone, if focus is in it.
    pub fn focused_in(&self, zone: ZoneId) -> Option<usize> {
        self.at.filter(|p| p.zone == zone).map(|p| p.index)
    }

    pub fn scroll(&self, zone: ZoneId) -> f32 {
        self.scroll.get(&zone).copied().unwrap_or(0.0)
    }

    /// The index of the band that holds focus.
    pub fn band(&self) -> Option<usize> {
        let at = self.at?;
        self.bands
            .iter()
            .position(|b| b.iter().any(|z| z.id == at.zone))
    }

    pub fn zone(&self, id: ZoneId) -> Option<&Zone> {
        self.bands.iter().flatten().find(|z| z.id == id)
    }

    pub fn focus(&mut self, zone: ZoneId, index: usize) {
        let Some(z) = self.zone(zone).copied() else {
            return;
        };
        let index = index.min(z.len - 1);
        self.at = Some(Position { zone, index });
        self.remembered.insert(zone, index);
        if let Some(group) = z.group {
            self.groups.insert(group, Position { zone, index });
        }
        self.reveal(&z, index);
    }

    /// Moves focus one step. Returns false at an edge.
    pub fn step(&mut self, dir: Direction) -> bool {
        let Some(at) = self.at else {
            return self.enter_first();
        };
        let Some((band, column)) = self.find(at.zone) else {
            return self.enter_first();
        };
        let zone = self.bands[band][column];
        let index = at.index;
        let line = index / zone.cols;
        let col = index % zone.cols;
        let lines = zone.len.div_ceil(zone.cols);
        match dir {
            Direction::Left if col > 0 => self.focus(zone.id, index - 1),
            Direction::Right if col + 1 < zone.cols && index + 1 < zone.len => {
                self.focus(zone.id, index + 1)
            }
            Direction::Up if line > 0 => self.focus(zone.id, index - zone.cols),
            // Down into a short last line lands on its end.
            Direction::Down if line + 1 < lines => {
                self.focus(zone.id, (index + zone.cols).min(zone.len - 1))
            }
            Direction::Left | Direction::Right => {
                let next = match dir {
                    Direction::Left => column.checked_sub(1),
                    _ => Some(column + 1).filter(|c| *c < self.bands[band].len()),
                };
                let Some(next) = next else {
                    return false;
                };
                let to = self.bands[band][next];
                self.enter(to, zone.centre(index, self.scroll(zone.id)));
            }
            Direction::Up | Direction::Down => {
                let next = match dir {
                    Direction::Up => band.checked_sub(1),
                    _ => Some(band + 1).filter(|b| *b < self.bands.len()),
                };
                let Some(next) = next else {
                    return false;
                };
                let from = zone.centre(index, self.scroll(zone.id));
                let to = *self.bands[next]
                    .iter()
                    .min_by(|a, b| {
                        let da = (a.x + a.view_width / 2.0 - from).abs();
                        let db = (b.x + b.view_width / 2.0 - from).abs();
                        da.total_cmp(&db)
                    })
                    .expect("bands are never empty");
                self.enter(to, from);
            }
        }
        true
    }

    fn enter_first(&mut self) -> bool {
        let Some(zone) = self.bands.first().and_then(|b| b.first()).copied() else {
            return false;
        };
        let index = match zone.entry {
            Entry::At(i) => i,
            _ => self.remembered.get(&zone.id).copied().unwrap_or(0),
        };
        self.focus(zone.id, index);
        true
    }

    fn enter(&mut self, zone: Zone, from_x: f32) {
        let from = self
            .at
            .and_then(|p| self.zone(p.zone))
            .and_then(|z| z.group);
        if let Some(group) = zone.group.filter(|g| from != Some(*g))
            && let Some(last) = self.groups.get(&group).copied()
            && self.zone(last.zone).is_some()
        {
            self.focus(last.zone, last.index);
            return;
        }
        let beside = || zone.nearest(from_x, self.scroll(zone.id));
        let index = match zone.entry {
            Entry::At(i) => i,
            Entry::Resume => self
                .remembered
                .get(&zone.id)
                .copied()
                .unwrap_or_else(beside),
            Entry::Beside => beside(),
        };
        self.focus(zone.id, index);
    }

    fn find(&self, id: ZoneId) -> Option<(usize, usize)> {
        self.bands.iter().enumerate().find_map(|(b, band)| {
            band.iter()
                .position(|z| z.id == id)
                .map(|column| (b, column))
        })
    }

    /// Scrolls a row as little as shows the item with some room around it.
    fn reveal(&mut self, zone: &Zone, index: usize) {
        if zone.cols < zone.len {
            return;
        }
        let pitch = zone.item_width + zone.gap;
        let content = pitch * zone.len as f32 - zone.gap;
        let max = (content - zone.view_width).max(0.0);
        let start = pitch * index as f32;
        let end = start + zone.item_width;
        let mut scroll = self.scroll(zone.id);
        if zone.align == Align::Start {
            scroll = start;
        } else if start - scroll < ROW_ROOM {
            scroll = start - ROW_ROOM;
        } else if end - scroll > zone.view_width - ROW_ROOM {
            scroll = end - zone.view_width + ROW_ROOM;
        }
        self.scroll.insert(zone.id, scroll.clamp(0.0, max));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAV: ZoneId = ZoneId(0);
    const HERO: ZoneId = ZoneId(1);
    const ROW_A: ZoneId = ZoneId(2);
    const ROW_B: ZoneId = ZoneId(3);

    fn home() -> Screen {
        let mut screen = Screen::default();
        screen.set_bands(vec![
            vec![Zone::row(NAV, 6, 500.0, 40.0, 4.0, 280.0).entry(Entry::At(0))],
            vec![Zone::row(HERO, 2, 40.0, 100.0, 8.0, 300.0)],
            vec![Zone::row(ROW_A, 20, 40.0, 224.0, 16.0, 1240.0).entry(Entry::Resume)],
            vec![Zone::row(ROW_B, 20, 40.0, 144.0, 16.0, 1240.0).entry(Entry::Resume)],
        ]);
        screen
    }

    #[test]
    fn a_row_resumes_where_it_was_left() {
        let mut screen = home();
        screen.focus(ROW_A, 3);
        assert!(screen.step(Direction::Down));
        screen.step(Direction::Right);
        assert!(screen.step(Direction::Up));
        assert_eq!(screen.focused_in(ROW_A), Some(3));
    }

    #[test]
    fn a_row_not_visited_takes_the_item_beside() {
        let mut screen = home();
        screen.focus(ROW_A, 2);
        screen.step(Direction::Down);
        // The third wide card sits over the fourth narrow one.
        assert_eq!(screen.focused_in(ROW_B), Some(3));
    }

    #[test]
    fn the_bar_is_entered_on_the_current_page() {
        let mut screen = home();
        screen.focus(HERO, 1);
        screen.step(Direction::Up);
        assert_eq!(screen.focused_in(NAV), Some(0));
    }

    #[test]
    fn a_row_scrolls_only_as_far_as_shows_the_item() {
        let mut screen = home();
        screen.focus(ROW_A, 0);
        for _ in 0..4 {
            screen.step(Direction::Right);
        }
        // The fifth card ends at 1184, inside the view less its room.
        assert_eq!(screen.scroll(ROW_A), 0.0);
        screen.step(Direction::Right);
        assert_eq!(screen.scroll(ROW_A), 1424.0 - 1240.0 + ROW_ROOM);
        for _ in 0..5 {
            screen.step(Direction::Left);
        }
        assert_eq!(screen.scroll(ROW_A), 0.0);
    }

    #[test]
    fn a_grid_moves_by_lines_and_ends_on_a_short_one() {
        let mut screen = Screen::default();
        screen.set_bands(vec![vec![
            Zone::row(ROW_A, 8, 40.0, 144.0, 16.0, 1200.0).cols(6),
        ]]);
        screen.focus(ROW_A, 5);
        assert!(screen.step(Direction::Down));
        assert_eq!(screen.focused_in(ROW_A), Some(7));
        assert!(!screen.step(Direction::Down));
    }

    #[test]
    fn zones_side_by_side_are_reached_with_left_and_right() {
        let mut screen = Screen::default();
        screen.set_bands(vec![vec![
            Zone::row(ROW_A, 4, 40.0, 240.0, 8.0, 240.0).cols(1),
            Zone::row(ROW_B, 6, 320.0, 600.0, 8.0, 900.0).cols(1),
        ]]);
        screen.focus(ROW_A, 2);
        assert!(screen.step(Direction::Right));
        assert_eq!(screen.focused_in(ROW_B), Some(0));
        assert!(screen.step(Direction::Left));
        assert!(!screen.step(Direction::Left));
    }

    #[test]
    fn a_media_row_keeps_the_focused_card_at_its_start() {
        let mut screen = Screen::default();
        screen.set_bands(vec![vec![
            Zone::row(ROW_A, 20, 40.0, 165.7, 16.0, 1240.0).pin_start(),
        ]]);
        screen.focus(ROW_A, 6);
        assert!((screen.scroll(ROW_A) - 6.0 * 181.7).abs() < 0.01);
        screen.focus(ROW_A, 19);
        assert!((screen.scroll(ROW_A) - (20.0 * 181.7 - 16.0 - 1240.0)).abs() < 0.01);
    }

    #[test]
    fn a_group_brings_focus_back_to_where_it_was_left() {
        const HEADER: ZoneId = ZoneId(4);
        let mut screen = Screen::default();
        screen.set_bands(vec![
            vec![Zone::row(NAV, 6, 500.0, 52.0, 4.0, 340.0).entry(Entry::At(0))],
            vec![Zone::row(HEADER, 1, 1169.0, 95.0, 0.0, 95.0).group(0)],
            vec![
                Zone::row(ROW_A, 20, 40.0, 165.7, 16.0, 1240.0)
                    .entry(Entry::Resume)
                    .group(0),
            ],
        ]);
        screen.focus(NAV, 0);
        screen.step(Direction::Down);
        assert_eq!(screen.focused_in(HEADER), Some(0));
        screen.step(Direction::Down);
        assert_eq!(screen.focused_in(ROW_A), Some(6));
        screen.step(Direction::Up);
        assert_eq!(screen.focused_in(HEADER), Some(0));
        screen.step(Direction::Down);
        screen.focus(NAV, 0);
        screen.step(Direction::Down);
        assert_eq!(screen.focused_in(ROW_A), Some(6));
    }

    #[test]
    fn a_shorter_layout_keeps_focus_inside_it() {
        let mut screen = home();
        screen.focus(ROW_A, 10);
        screen.set_bands(vec![vec![Zone::row(ROW_A, 3, 40.0, 224.0, 16.0, 1240.0)]]);
        assert_eq!(screen.focused_in(ROW_A), Some(2));
    }
}
