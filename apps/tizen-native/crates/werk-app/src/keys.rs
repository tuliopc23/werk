//! Remote keys, and the difference between a press and a held key.
//!
//! The web app (`lib/input/dispatch.ts`) holds a key back only when something is
//! bound to holding it: the press then happens on release, unless the key stayed
//! down for half a second.

use std::time::{Duration, Instant};

pub const HOLD: Duration = Duration::from_millis(500);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Up,
    Down,
    Left,
    Right,
    Select,
    Back,
    Play,
    Pause,
    PlayPause,
    Stop,
    FastForward,
    Rewind,
    ChannelUp,
    ChannelDown,
    PreviousChannel,
    Previous,
    Next,
    Digit(u8),
    Info,
    Guide,
    Red,
    Green,
    Yellow,
    Blue,
    Exit,
}

impl Key {
    pub fn direction(self) -> Option<crate::focus::Direction> {
        use crate::focus::Direction;
        match self {
            Key::Up => Some(Direction::Up),
            Key::Down => Some(Direction::Down),
            Key::Left => Some(Direction::Left),
            Key::Right => Some(Direction::Right),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Input {
    /// A key was pressed. `repeat` is set while it stays down.
    Press { key: Key, repeat: bool },
    /// A key with a hold action stayed down long enough.
    Hold(Key),
    /// The key that fired a hold was let go.
    HoldEnd(Key),
}

#[derive(Debug, Clone, Copy)]
struct Held {
    key: Key,
    since: Instant,
    fired: bool,
}

/// Turns key-down and key-up into presses and holds.
#[derive(Debug, Default)]
pub struct KeyTracker {
    down: Option<Key>,
    held: Option<Held>,
}

impl KeyTracker {
    /// `holdable` says whether holding this key does something where focus is.
    pub fn down(&mut self, key: Key, holdable: bool, now: Instant) -> Option<Input> {
        let repeat = self.down == Some(key);
        self.down = Some(key);
        if self.held.is_some_and(|h| h.key == key) {
            return None;
        }
        if holdable && !repeat {
            self.held = Some(Held {
                key,
                since: now,
                fired: false,
            });
            return None;
        }
        Some(Input::Press { key, repeat })
    }

    pub fn up(&mut self, key: Key) -> Option<Input> {
        if self.down == Some(key) {
            self.down = None;
        }
        let held = self.held.filter(|h| h.key == key)?;
        self.held = None;
        Some(if held.fired {
            Input::HoldEnd(key)
        } else {
            Input::Press { key, repeat: false }
        })
    }

    /// The hold that has come due, if any.
    pub fn tick(&mut self, now: Instant) -> Option<Input> {
        let held = self.held.as_mut()?;
        if held.fired || now.duration_since(held.since) < HOLD {
            return None;
        }
        held.fired = true;
        Some(Input::Hold(held.key))
    }

    /// When `tick` next needs calling.
    pub fn deadline(&self) -> Option<Instant> {
        self.held.filter(|h| !h.fired).map(|h| h.since + HOLD)
    }

    /// Forgets what is down, as when the app leaves the screen.
    pub fn reset(&mut self) {
        self.down = None;
        self.held = None;
    }
}

/// The key the TV's remote, or a keyboard on it, calls by this name.
pub fn from_tizen(name: &str) -> Option<Key> {
    Some(match name {
        "Up" => Key::Up,
        "Down" => Key::Down,
        "Left" => Key::Left,
        "Right" => Key::Right,
        "Return" | "KP_Enter" => Key::Select,
        "XF86Back" | "Escape" => Key::Back,
        "XF86AudioPlay" => Key::Play,
        "XF86AudioPause" => Key::Pause,
        "XF86PlayBack" | "XF86AudioPlayPause" => Key::PlayPause,
        "XF86AudioStop" => Key::Stop,
        "XF86AudioRewind" => Key::Rewind,
        "XF86AudioForward" => Key::FastForward,
        "XF86AudioNext" => Key::Next,
        "XF86AudioPrev" => Key::Previous,
        "XF86RaiseChannel" => Key::ChannelUp,
        "XF86LowerChannel" => Key::ChannelDown,
        "XF86PreviousChannel" => Key::PreviousChannel,
        "XF86Info" => Key::Info,
        "XF86ChannelGuide" | "XF86ChannelList" => Key::Guide,
        "XF86Red" => Key::Red,
        "XF86Green" => Key::Green,
        "XF86Yellow" => Key::Yellow,
        "XF86Blue" => Key::Blue,
        "XF86Exit" => Key::Exit,
        _ => {
            let digit = name.strip_prefix("KP_").unwrap_or(name);
            let mut chars = digit.chars();
            match (chars.next().and_then(|c| c.to_digit(10)), chars.next()) {
                (Some(d), None) => Key::Digit(d as u8),
                _ => return None,
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_press_of_a_holdable_key_fires_on_release() {
        let mut keys = KeyTracker::default();
        let t = Instant::now();
        assert_eq!(keys.down(Key::Select, true, t), None);
        assert_eq!(keys.tick(t + Duration::from_millis(200)), None);
        assert_eq!(
            keys.up(Key::Select),
            Some(Input::Press {
                key: Key::Select,
                repeat: false
            })
        );
    }

    #[test]
    fn a_held_key_fires_the_hold_and_not_the_press() {
        let mut keys = KeyTracker::default();
        let t = Instant::now();
        keys.down(Key::Select, true, t);
        assert_eq!(keys.deadline(), Some(t + HOLD));
        assert_eq!(keys.tick(t + HOLD), Some(Input::Hold(Key::Select)));
        assert_eq!(keys.down(Key::Select, true, t + HOLD), None);
        assert_eq!(keys.up(Key::Select), Some(Input::HoldEnd(Key::Select)));
    }

    #[test]
    fn arrows_repeat_while_down() {
        let mut keys = KeyTracker::default();
        let t = Instant::now();
        assert_eq!(
            keys.down(Key::Right, false, t),
            Some(Input::Press {
                key: Key::Right,
                repeat: false
            })
        );
        assert_eq!(
            keys.down(Key::Right, false, t),
            Some(Input::Press {
                key: Key::Right,
                repeat: true
            })
        );
        assert_eq!(keys.up(Key::Right), None);
        assert_eq!(
            keys.down(Key::Right, false, t),
            Some(Input::Press {
                key: Key::Right,
                repeat: false
            })
        );
    }

    #[test]
    fn the_tvs_key_names_are_known() {
        for (name, key) in [
            ("Return", Key::Select),
            ("XF86Back", Key::Back),
            ("XF86PlayBack", Key::PlayPause),
            ("XF86RaiseChannel", Key::ChannelUp),
            ("XF86ChannelGuide", Key::Guide),
            ("7", Key::Digit(7)),
        ] {
            assert_eq!(from_tizen(name), Some(key), "{name}");
        }
        assert_eq!(from_tizen("XF86Nothing"), None);
    }
}
