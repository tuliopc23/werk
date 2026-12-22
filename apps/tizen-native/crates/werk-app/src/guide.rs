//! The guide: channels down the side, time across, one programme in focus.
//! Where focus goes and what is in view, without any drawing.

use std::ops::Range;

/// Channels shown at once.
pub const ROWS: usize = 6;
const MINUTE: i64 = 60_000;
/// Time across the screen.
pub const WINDOW: i64 = 180 * MINUTE;
/// The window moves and the ruler is marked in these.
pub const STEP: i64 = 30 * MINUTE;
/// How far ahead the guide goes.
pub const AHEAD: i64 = 24 * 60 * MINUTE;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Slot {
    pub start: i64,
    pub end: i64,
    pub title: String,
}

/// A channel's programmes from `from` to `to`, with the holes filled so that
/// every moment can be focused.
pub fn filled(slots: &[Slot], from: i64, to: i64) -> Vec<Slot> {
    let gap = |start, end| Slot {
        start,
        end,
        title: String::new(),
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
                title: slot.title.clone(),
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
}

impl Cursor {
    pub fn new(now: i64) -> Self {
        Cursor {
            top: 0,
            row: 0,
            at: now,
            from: floor(now),
        }
    }

    /// The channels on screen.
    pub fn shown(&self, channels: usize) -> Range<usize> {
        self.top.min(channels)..(self.top + ROWS).min(channels)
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
        self.row = self.row.saturating_add_signed(by).min(channels - 1);
        self.top = self.top.clamp(self.row.saturating_sub(ROWS - 1), self.row);
        true
    }

    /// To the programme after the focused one.
    pub fn later(&mut self, slots: &[Slot], now: i64) {
        let Some(slot) = self.slot(slots) else {
            return;
        };
        if slot.end >= floor(now) + AHEAD {
            return;
        }
        self.at = slot.end;
        // Keep the newly focused moment clear of the right edge.
        if self.at >= self.from + WINDOW - STEP {
            self.from = floor(self.at) - (WINDOW - 2 * STEP);
        }
    }

    /// To the programme before, no further back than what is on now.
    pub fn earlier(&mut self, slots: &[Slot], now: i64) {
        let Some(slot) = self.slot(slots) else {
            return;
        };
        if slot.start <= now {
            return;
        }
        let before = slot.start - 1;
        let start = slots
            .iter()
            .find(|s| s.start <= before && before < s.end)
            .map_or(before, |s| s.start);
        self.at = start.max(now);
        if self.at < self.from {
            self.from = floor(self.at);
        }
    }

    /// Time passes: what has ended leaves the window.
    pub fn tick(&mut self, now: i64) {
        self.from = self.from.max(floor(now));
        self.at = self.at.max(now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slot(start: i64, end: i64) -> Slot {
        Slot {
            start: start * MINUTE,
            end: end * MINUTE,
            title: format!("{start}"),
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
        let mut c = Cursor::new(0);
        assert!(!c.channel(-1, 100));
        for _ in 0..ROWS {
            assert!(c.channel(1, 100));
        }
        assert_eq!((c.row, c.top, c.shown(100)), (ROWS, 1, 1..ROWS + 1));
        assert!(c.channel(-1, 100));
        assert_eq!(c.top, 1);
        assert!(c.channel(1000, 100));
        assert_eq!((c.row, c.shown(100)), (99, 100 - ROWS..100));
        assert!(!Cursor::new(0).channel(1, 0));
    }

    #[test]
    fn time_moves_by_programmes_and_never_before_now() {
        let now = 45 * MINUTE;
        let slots = filled(
            &[slot(0, 60), slot(60, 200), slot(200, 260)],
            0,
            AHEAD + 60 * MINUTE,
        );
        let mut c = Cursor::new(now);
        assert_eq!(c.from, 30 * MINUTE);
        c.earlier(&slots, now);
        assert_eq!(c.at, now, "what is on now is the earliest");
        c.later(&slots, now);
        assert_eq!((c.at, c.from), (60 * MINUTE, 30 * MINUTE));
        c.later(&slots, now);
        assert_eq!(c.at, 200 * MINUTE);
        assert!(c.from <= c.at && c.at < c.from + WINDOW);
        c.earlier(&slots, now);
        assert_eq!(c.at, 60 * MINUTE);
        c.earlier(&slots, now);
        assert_eq!(c.at, now);
        // The filler after the last programme reaches the end; stop there.
        for _ in 0..5 {
            c.later(&slots, now);
        }
        assert_eq!(c.at, 260 * MINUTE);
        c.tick(300 * MINUTE);
        assert_eq!((c.at, c.from), (300 * MINUTE, 300 * MINUTE));
    }
}
