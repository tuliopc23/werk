//! The guide: channels down the side, time across, one programme in focus.
//! Where focus goes and what is in view, without any drawing.

use std::ops::Range;

/// Channels shown at once.
pub const ROWS: usize = 5;
const MINUTE: i64 = 60_000;
/// Time across the screen at each zoom, widest first: the web app's three.
pub const ZOOMS: [i64; 3] = [300 * MINUTE, 180 * MINUTE, 120 * MINUTE];
/// The window moves and the ruler is marked in these.
pub const STEP: i64 = 30 * MINUTE;
/// The days ahead the guide offers, where the server does not say.
pub const DAYS: i64 = 7;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Slot {
    pub start: i64,
    pub end: i64,
    pub title: String,
    pub id: String,
    pub overview: String,
    /// The tag of the programme's own picture.
    pub art: Option<String>,
    /// Plays from its start, as its channel keeps it.
    pub catchup: bool,
}

/// A channel's programmes from `from` to `to`, with the holes filled so that
/// every moment can be focused.
pub fn filled(slots: &[Slot], from: i64, to: i64) -> Vec<Slot> {
    let gap = |start, end| Slot {
        start,
        end,
        ..Default::default()
    };
    let mut all = Vec::new();
    let mut at = from;
    for slot in slots.iter().filter(|s| s.end > from && s.start < to) {
        if slot.start > at {
            all.push(gap(at, slot.start));
        }
        // Overlapping listings: the later one starts where the last ended.
        let start = slot.start.max(at.min(slot.end));
        if slot.end > start {
            all.push(Slot {
                start,
                end: slot.end,
                ..slot.clone()
            });
            at = slot.end;
        }
    }
    if at < to {
        all.push(gap(at, to));
    }
    all
}

fn floor(at: i64) -> i64 {
    at - at.rem_euclid(STEP)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Cursor {
    /// The first channel shown, and the one focused.
    pub top: usize,
    pub row: usize,
    /// The moment focus stands on, and the first one shown.
    pub at: i64,
    pub from: i64,
    /// The day shown.
    pub start: i64,
    pub end: i64,
    /// Time across the screen.
    pub window: i64,
}

impl Cursor {
    pub fn new(at: i64, start: i64, end: i64, window: i64) -> Self {
        let mut cursor = Cursor {
            start,
            end,
            window,
            ..Default::default()
        };
        cursor.go(at);
        cursor
    }

    fn keep(&self, from: i64) -> i64 {
        from.min(self.end - self.window).max(self.start)
    }

    /// Stands on a moment, shown a little in from the left.
    pub fn go(&mut self, at: i64) {
        self.at = at.clamp(self.start, self.end - 1);
        self.from = self.keep(floor(self.at - STEP));
    }

    pub fn zoom(&mut self, window: i64) {
        self.window = window;
        self.go(self.at);
    }

    /// The channels on screen.
    pub fn shown(&self, channels: usize) -> Range<usize> {
        self.top.min(channels)..(self.top + ROWS).min(channels)
    }

    /// Puts focus on a channel, scrolled to keep it in view.
    pub fn place(&mut self, row: usize, channels: usize) {
        self.row = row.min(channels.saturating_sub(1));
        self.top = self.top.clamp(self.row.saturating_sub(ROWS - 1), self.row);
    }

    /// The programme focus is on, among a channel's filled slots.
    pub fn slot<'a>(&self, slots: &'a [Slot]) -> Option<&'a Slot> {
        slots.iter().find(|s| s.start <= self.at && self.at < s.end)
    }

    /// Moves by channels, keeping the moment. False at the first channel going
    /// up, where focus leaves the guide.
    pub fn channel(&mut self, by: isize, channels: usize) -> bool {
        if channels == 0 || (by < 0 && self.row == 0) {
            return false;
        }
        self.place(self.row.saturating_add_signed(by), channels);
        true
    }

    /// To the programme after the focused one, within the day.
    pub fn later(&mut self, slots: &[Slot]) {
        let Some(slot) = self.slot(slots) else {
            return;
        };
        if slot.end >= self.end {
            return;
        }
        self.at = slot.end;
        // Keep the newly focused moment clear of the right edge.
        if self.at >= self.from + self.window - STEP {
            self.from = self.keep(floor(self.at) - (self.window - 2 * STEP));
        }
    }

    /// To the programme before, within the day.
    pub fn earlier(&mut self, slots: &[Slot]) {
        let Some(slot) = self.slot(slots) else {
            return;
        };
        if slot.start <= self.start {
            return;
        }
        let before = slot.start - 1;
        self.at = slots
            .iter()
            .find(|s| s.start <= before && before < s.end)
            .map_or(before, |s| s.start)
            .max(self.start);
        if self.at < self.from {
            self.from = self.keep(floor(self.at));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: i64 = 24 * 60 * MINUTE;

    fn slot(start: i64, end: i64) -> Slot {
        Slot {
            start: start * MINUTE,
            end: end * MINUTE,
            title: format!("{start}"),
            ..Default::default()
        }
    }

    fn spans(slots: &[Slot]) -> Vec<(i64, i64, bool)> {
        let of = |s: &Slot| (s.start / MINUTE, s.end / MINUTE, s.title.is_empty());
        slots.iter().map(of).collect()
    }

    #[test]
    fn holes_and_overlaps_still_cover_every_moment_once() {
        let listed = [slot(10, 40), slot(30, 60), slot(90, 100), slot(95, 98)];
        let got = filled(&listed, 0, 120 * MINUTE);
        assert_eq!(
            spans(&got),
            [
                (0, 10, true),
                (10, 40, false),
                (40, 60, false),
                (60, 90, true),
                (90, 100, false),
                (100, 120, true),
            ]
        );
        assert_eq!(spans(&filled(&[], 0, MINUTE)), [(0, 1, true)]);
    }

    #[test]
    fn channels_scroll_to_keep_focus_in_view_and_up_leaves_from_the_first() {
        let mut c = Cursor::new(0, 0, DAY, ZOOMS[1]);
        assert!(!c.channel(-1, 100));
        for _ in 0..ROWS {
            assert!(c.channel(1, 100));
        }
        assert_eq!((c.row, c.top, c.shown(100)), (ROWS, 1, 1..ROWS + 1));
        assert!(c.channel(-1, 100));
        assert_eq!(c.top, 1);
        assert!(c.channel(1000, 100));
        assert_eq!((c.row, c.shown(100)), (99, 100 - ROWS..100));
        assert!(!c.channel(1, 0));
    }

    #[test]
    fn time_moves_by_programmes_within_the_day() {
        let slots = filled(&[slot(0, 60), slot(60, 200), slot(200, 260)], 0, DAY);
        let mut c = Cursor::new(100 * MINUTE, 0, DAY, ZOOMS[1]);
        assert_eq!(c.from, 60 * MINUTE);
        c.earlier(&slots);
        assert_eq!((c.at, c.from), (0, 0), "what has passed can be read");
        c.earlier(&slots);
        assert_eq!(c.at, 0, "the day starts here");
        c.later(&slots);
        c.later(&slots);
        assert_eq!(c.at, 200 * MINUTE);
        assert!(c.from <= c.at && c.at < c.from + c.window);
        // The filler after the last programme reaches the end of the day.
        for _ in 0..5 {
            c.later(&slots);
        }
        assert_eq!(c.at, 260 * MINUTE);
        c.go(DAY * 2);
        assert_eq!(c.from, DAY - ZOOMS[1]);
        c.zoom(ZOOMS[0]);
        assert_eq!(c.from, DAY - ZOOMS[0]);
    }
}
