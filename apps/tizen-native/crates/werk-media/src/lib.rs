//! Playback without a player. `Playback` holds what is being watched; the
//! host's player carries out its `Command`s and answers with `Event`s.

pub mod align;
mod engine;
pub mod languages;
pub mod mkv;
pub mod pgs;
pub mod picks;
mod profile;
mod segments;
mod source;
mod stall;
mod trickplay;
pub mod wire;

pub use engine::{Out, Playback};
pub use picks::Prefs;
pub use profile::{Device, profile};
pub use segments::{Segment, chapter_segments, guessed_segments, parse_segments, shown_segments};
pub use source::{Track, Version, open_subtitles, versions};
pub use stall::{STALL_MS, START_MS, StallWatch};

/// How the picture fills the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Fit {
    #[default]
    Fit,
    Crop,
    Stretch,
}

impl Fit {
    pub fn parse(text: &str) -> Fit {
        match text {
            "crop" => Fit::Crop,
            "stretch" => Fit::Stretch,
            _ => Fit::Fit,
        }
    }
}

/// What the host's player is asked to do.
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    Load {
        url: String,
        headers: Vec<(String, String)>,
        start_ms: i64,
        /// The file's audio track, counted from nought, that the host has to
        /// convert to Dolby Digital before the player can open the file.
        convert: Option<usize>,
        /// True for live TV / IPTV channels so hosts skip redirect pre-probes.
        live: bool,
    },
    Pause(bool),
    Seek(i64),
    Speed(f32),
    Fit(Fit),
    /// The nth audio track of the file, counted from nought.
    Audio(usize),
    /// From 1 (as it is) down to 0, for the sleep timer's fade.
    Volume(f32),
    /// The nth subtitle track inside the file, whose cues come back as events.
    Subtitle(Option<usize>),
    Stop,
}

/// What the host's player saw.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// The first picture is up.
    Loaded {
        duration_ms: i64,
    },
    Position {
        ms: i64,
        duration_ms: i64,
    },
    Buffering(bool),
    Paused(bool),
    Ended,
    Error(String),
    /// What the player found inside the file, by name, in its own order.
    Tracks {
        audio: Vec<String>,
        subtitles: Vec<String>,
    },
    /// A line from inside the file; `ms` of nought stays until the next.
    Cue {
        text: String,
        ms: i64,
    },
}

pub use trickplay::{Sheets, Tile};
