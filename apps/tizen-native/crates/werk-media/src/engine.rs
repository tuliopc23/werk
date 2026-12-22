//! One watching of one title: the version playing, where it is, the reports
//! the server is owed, stalls, failover and skips.

use std::collections::{HashMap, HashSet};

use serde_json::{Value, json};

use crate::source::decodes;
use crate::{Command, Event, STALL_MS, START_MS, Segment, StallWatch, Track, Version};

/// How far short of its length a title may end and still have finished.
const CUT_SHORT_MS: i64 = 30_000;
const LIVE_AGENT: &str = "VLC/3.0.24 LibVLC/3.0.24";
const PROGRESS_EVERY_MS: u64 = 10_000;
/// A version that has played this long may be reopened again.
const HEALTHY_MS: u64 = 60_000;
/// A channel is joined again after these waits
/// (`lib/playback/live-recovery.ts`), fewer times when it never played.
const LIVE_WAITS: [u64; 4] = [0, 1_000, 3_000, 5_000];
const LIVE_UNPLAYED_TRIES: usize = 2;
const LIVE_HEALTHY_MS: u64 = 15_000;
const LIVE_START_MS: u64 = 20_000;
const LIVE_STALL_MS: u64 = 10_000;
/// Reading a file to convert it can take several tries of the link.
const CONVERT_START_MS: u64 = 75_000;
/// A skip button shows while this much of its segment is left.
const SKIP_MARGIN_MS: i64 = 1_000;

#[derive(Debug, Clone, PartialEq)]
pub enum Out {
    Do(Command),
    /// A body to post to a `/Sessions/Playing` path.
    Report {
        path: &'static str,
        body: Value,
    },
    /// A conversion under this play session is no longer wanted.
    Converted(String),
    /// Something worth a passing word.
    Notice(&'static str),
    /// Every version has failed.
    Failed(String),
    /// Played to the end.
    Finished,
}

pub struct Playback {
    pub item_id: String,
    base: String,
    token: String,
    pub versions: Vec<Version>,
    pub current: usize,
    session: Option<String>,
    live: bool,
    failed: HashSet<usize>,
    pub position_ms: i64,
    pub duration_ms: i64,
    pub paused: bool,
    pub buffering: bool,
    pub started: bool,
    reopened: bool,
    /// Times this channel has been joined again since it last played well.
    live_tries: usize,
    live_played: bool,
    /// Milliseconds until it is joined again.
    reopen_in: Option<u64>,
    /// It dropped while paused, and is joined again on play.
    reopen_on_play: bool,
    pub audio: Option<i64>,
    pub subtitle: Option<i64>,
    /// The subtitle track inside the file being shown, and its line.
    pub embedded: Option<usize>,
    defaulted: bool,
    pub cue: String,
    cue_left: i64,
    player_audio: Vec<String>,
    player_subtitles: Vec<String>,
    audio_nth: usize,
    /// The host converts the sound the TV's player can't decode.
    pub converts: bool,
    /// Whether a version that fails is opened again, then passed over.
    pub failover: bool,
    /// Converting this version failed, so its file is opened as it is.
    unconverted: bool,
    pub segments: Vec<Segment>,
    /// `ask`, `skip` or `none` for each segment kind.
    pub actions: HashMap<String, String>,
    skipped: HashSet<i64>,
    watch: StallWatch,
    since_report: u64,
    healthy: u64,
    over: bool,
}

impl Playback {
    pub fn new(
        item_id: impl Into<String>,
        base: impl Into<String>,
        token: impl Into<String>,
        versions: Vec<Version>,
        current: usize,
        session: Option<String>,
        live: bool,
    ) -> Self {
        let mut playback = Playback {
            item_id: item_id.into(),
            base: base.into(),
            token: token.into(),
            versions,
            current,
            session,
            live,
            failed: HashSet::new(),
            position_ms: 0,
            duration_ms: 0,
            paused: false,
            buffering: true,
            started: false,
            reopened: false,
            live_tries: 0,
            live_played: false,
            reopen_in: None,
            reopen_on_play: false,
            audio: None,
            subtitle: None,
            embedded: None,
            defaulted: false,
            cue: String::new(),
            cue_left: 0,
            player_audio: Vec::new(),
            player_subtitles: Vec::new(),
            audio_nth: 0,
            converts: false,
            failover: true,
            unconverted: false,
            segments: Vec::new(),
            actions: HashMap::new(),
            skipped: HashSet::new(),
            watch: StallWatch::new(START_MS, None),
            since_report: 0,
            healthy: 0,
            over: false,
        };
        playback.take_tracks();
        playback
    }

    pub fn version(&self) -> Option<&Version> {
        self.versions.get(self.current)
    }

    pub fn live(&self) -> bool {
        self.live
    }

    fn take_tracks(&mut self) {
        if let Some(v) = self.versions.get(self.current) {
            self.audio = v
                .default_audio
                .or_else(|| v.audio.iter().find(|t| t.default).map(|t| t.index))
                .or_else(|| v.audio.first().map(|t| t.index));
            self.subtitle = v
                .default_subtitle
                .filter(|i| v.subtitles.iter().any(|t| t.index == *i && t.url.is_some()));
            self.audio_nth = v
                .audio
                .iter()
                .position(|t| Some(t.index) == self.audio)
                .unwrap_or(0);
            self.embedded = None;
            self.defaulted = false;
            self.unconverted = false;
            self.cue.clear();
            self.player_audio.clear();
            self.player_subtitles.clear();
            self.duration_ms = v.runtime_ms;
        }
    }

    /// Opens the current version at `start_ms`.
    pub fn open(&mut self, start_ms: i64) -> Vec<Out> {
        let Some(version) = self.versions.get(self.current) else {
            return vec![Out::Failed("No version of this plays here.".into())];
        };
        // A channel is joined where it is now, never where it was left.
        let start_ms = if self.live { 0 } else { start_ms };
        let mut headers = version.headers.clone();
        // IPTV panels can refuse a player library's own user agent.
        if self.live
            && !headers
                .iter()
                .any(|(name, _)| name.eq_ignore_ascii_case("user-agent"))
        {
            headers.push(("User-Agent".into(), LIVE_AGENT.into()));
        }
        self.position_ms = start_ms;
        self.started = false;
        self.buffering = true;
        self.over = false;
        self.reopen_in = None;
        self.reopen_on_play = false;
        self.watch = if self.live {
            StallWatch::exact(LIVE_START_MS)
        } else if self.converting() {
            // The file is read through before the player hears of it.
            StallWatch::exact(CONVERT_START_MS)
        } else {
            StallWatch::new(START_MS, None)
        };
        vec![Out::Do(Command::Load {
            url: version.url(&self.base, &self.token, &self.item_id),
            headers,
            start_ms,
            convert: self.converting().then_some(self.audio_nth),
        })]
    }

    /// Whether the track that is on has to be converted for this TV.
    fn converting(&self) -> bool {
        self.converts
            && !self.unconverted
            && !self.live
            && self.version().is_some_and(|v| {
                v.direct && v.audio.get(self.audio_nth).is_some_and(|t| !decodes(t))
            })
    }

    pub fn choose_version(&mut self, index: usize) -> Vec<Out> {
        let at = self.position_ms;
        let mut out = self.stop();
        self.current = index;
        self.failed.remove(&index);
        self.take_tracks();
        out.extend(self.open(at));
        out
    }

    /// The audio tracks to offer, and which is on. The server's names, unless
    /// the player found more in the file than the server knows of.
    pub fn audio_tracks(&self) -> (Vec<(String, String)>, usize) {
        let server = self.version().map_or(&[][..], |v| &v.audio);
        let list = if self.player_audio.len() > server.len() {
            self.player_audio
                .iter()
                .map(|name| (name.clone(), String::new()))
                .collect()
        } else {
            server
                .iter()
                .map(|t| {
                    let detail = format!("{} {}", t.codec.to_uppercase(), t.layout);
                    (t.label.clone(), detail.trim().to_owned())
                })
                .collect()
        };
        (list, self.audio_nth)
    }

    pub fn choose_audio(&mut self, nth: usize) -> Vec<Out> {
        if nth >= self.audio_tracks().0.len() {
            return Vec::new();
        }
        let was = self.converting();
        self.audio_nth = nth;
        self.unconverted = false;
        self.audio = self
            .version()
            .and_then(|v| v.audio.get(nth))
            .map(|t| t.index);
        // A converted stream holds one track, so another is another stream.
        let mut out = if was || self.converting() {
            self.paused = false;
            self.open(self.position_ms)
        } else {
            vec![Out::Do(Command::Audio(nth))]
        };
        out.extend(self.progress("AudioTrackChange"));
        out
    }

    /// The server's subtitle tracks that are inside the video with no file of
    /// their own, in the video's order.
    fn server_inside(&self) -> impl Iterator<Item = &Track> {
        self.version()
            .into_iter()
            .flat_map(|v| &v.subtitles)
            .filter(|t| t.url.is_none() && !t.external)
    }

    /// The names of the tracks inside the video: the player's, or the
    /// server's where the player is given a converted stream without them.
    fn inside_names(&self) -> Vec<String> {
        if self.converting() {
            self.server_inside().map(|t| t.label.clone()).collect()
        } else {
            self.player_subtitles.clone()
        }
    }

    /// The track of the file, counted among its subtitle tracks, that the app
    /// has to draw itself: pictures and styled text, which the TV's player
    /// can't, and any track of a converted stream.
    pub fn drawn(&self) -> Option<usize> {
        let track = self.server_inside().nth(self.embedded?)?;
        let beyond = ["pgs", "pgssub", "ass", "ssa"].contains(&track.codec.as_str());
        if !self.converts || self.live || !(self.converting() || beyond) {
            return None;
        }
        self.version()?
            .subtitles
            .iter()
            .filter(|t| !t.external)
            .position(|t| t.index == track.index)
    }

    /// What the player is to show of the file's own tracks.
    fn for_player(&self) -> Command {
        Command::Subtitle(self.embedded.filter(|_| self.drawn().is_none()))
    }

    /// The subtitles to offer under "Off", and which row is on, counting
    /// "Off" as the first: the server's files, then those inside the video.
    pub fn subtitle_tracks(&self) -> (Vec<(String, String)>, usize) {
        let files: Vec<_> = self
            .version()
            .into_iter()
            .flat_map(|v| &v.subtitles)
            .filter(|t| t.url.is_some())
            .collect();
        let on = match (self.subtitle, self.embedded) {
            (Some(index), _) => files
                .iter()
                .position(|t| t.index == index)
                .map_or(0, |i| i + 1),
            (None, Some(nth)) => files.len() + 1 + nth,
            (None, None) => 0,
        };
        let list = files
            .iter()
            .map(|t| (t.label.clone(), t.codec.to_uppercase()))
            .chain(
                self.inside_names()
                    .into_iter()
                    .map(|name| (name, "In the video".to_owned())),
            )
            .collect();
        (list, on)
    }

    /// Takes a row of `subtitle_tracks`, nought for off.
    pub fn choose_subtitle(&mut self, row: usize) -> Vec<Out> {
        let files: Vec<i64> = self
            .version()
            .into_iter()
            .flat_map(|v| &v.subtitles)
            .filter(|t| t.url.is_some())
            .map(|t| t.index)
            .collect();
        self.subtitle = row.checked_sub(1).and_then(|i| files.get(i).copied());
        self.embedded = row
            .checked_sub(files.len() + 1)
            .filter(|n| *n < self.inside_names().len());
        self.defaulted = true;
        self.cue.clear();
        let mut out = vec![Out::Do(self.for_player())];
        out.extend(self.progress("SubtitleTrackChange"));
        out
    }

    /// Turns on the server's preferred subtitles where they are inside the
    /// video, which only the player can draw. Once a version.
    fn default_inside(&mut self) -> Option<Out> {
        let names = self.inside_names().len();
        if self.defaulted || self.subtitle.is_some() || names == 0 {
            return None;
        }
        self.defaulted = true;
        let version = self.version()?;
        let nth = version
            .subtitles
            .iter()
            .filter(|t| t.url.is_none())
            .position(|t| Some(t.index) == version.default_subtitle)
            .filter(|n| *n < names)?;
        self.embedded = Some(nth);
        Some(Out::Do(self.for_player()))
    }

    /// The languages picked for this show before, ahead of the server's
    /// defaults: `off` for no subtitles. Call before the version opens.
    pub fn prefer(&mut self, audio: Option<&str>, subtitle: Option<&str>) {
        let Some(version) = self.versions.get_mut(self.current) else {
            return;
        };
        let same = |t: &Track, lang: &str| t.language.eq_ignore_ascii_case(lang);
        if let Some(track) = audio.and_then(|lang| {
            let can = |t: &&Track| same(t, lang) && (self.converts || decodes(t));
            version.audio.iter().find(can)
        }) {
            version.default_audio = Some(track.index);
        }
        match subtitle {
            Some("off") => version.default_subtitle = None,
            Some(lang) => {
                // A subtitle's type can follow its language, as `eng:forced`.
                let (lang, forced) = lang
                    .split_once(':')
                    .map_or((lang, false), |(l, kind)| (l, kind == "forced"));
                let found = version
                    .subtitles
                    .iter()
                    .filter(|t| same(t, lang))
                    .max_by_key(|t| t.forced == forced);
                if let Some(track) = found {
                    version.default_subtitle = Some(track.index);
                }
            }
            None => {}
        }
        self.take_tracks();
    }

    /// The language of the audio and of the subtitles that are on.
    pub fn languages(&self) -> (Option<&str>, Option<&str>) {
        let Some(version) = self.version() else {
            return (None, None);
        };
        let audio = version
            .audio
            .get(self.audio_nth)
            .map(|t| t.language.as_str());
        let subtitle = match (self.subtitle, self.embedded) {
            (Some(index), _) => version.subtitles.iter().find(|t| t.index == index),
            (None, Some(nth)) => version
                .subtitles
                .iter()
                .filter(|t| t.url.is_none())
                .nth(nth),
            (None, None) => return (audio, Some("off")),
        };
        (audio, subtitle.map(|t| t.language.as_str()))
    }

    /// Takes the subtitle files a version has gained since it was listed.
    pub fn add_subtitles(&mut self, version: &str, tracks: Vec<Track>) {
        let Some(v) = self.versions.iter_mut().find(|v| v.id == version) else {
            return;
        };
        let have = v.subtitles.iter().filter(|t| t.url.is_some()).count();
        let mut index = v
            .audio
            .iter()
            .chain(&v.subtitles)
            .map(|t| t.index)
            .max()
            .unwrap_or(-1);
        let added: Vec<Track> = tracks
            .into_iter()
            .filter(|t| t.url.is_some())
            .skip(have)
            .map(|t| {
                index += 1;
                Track { index, ..t }
            })
            .collect();
        v.subtitles.extend(added);
    }

    pub fn toggle(&mut self) -> Vec<Out> {
        self.set_paused(!self.paused)
    }

    pub fn set_paused(&mut self, paused: bool) -> Vec<Out> {
        self.paused = paused;
        let mut out = if !paused && std::mem::take(&mut self.reopen_on_play) {
            self.open(0)
        } else {
            vec![Out::Do(Command::Pause(paused))]
        };
        out.extend(self.progress(if paused { "Pause" } else { "Unpause" }));
        out
    }

    pub fn seek(&mut self, ms: i64) -> Vec<Out> {
        let end = if self.duration_ms > 0 {
            self.duration_ms - 500
        } else {
            i64::MAX
        };
        self.position_ms = ms.clamp(0, end.max(0));
        let mut out = vec![Out::Do(Command::Seek(self.position_ms))];
        out.extend(self.progress("TimeUpdate"));
        out
    }

    /// The segment to offer a skip of, if the settings ask.
    pub fn offered(&self) -> Option<&Segment> {
        self.segments.iter().find(|s| {
            let action = self.action(&s.kind);
            self.position_ms >= s.start_ms
                && self.position_ms < s.end_ms - SKIP_MARGIN_MS
                && (action == "ask" || (action == "skip" && self.skipped.contains(&s.start_ms)))
        })
    }

    fn action(&self, kind: &str) -> &str {
        self.actions.get(kind).map_or("ask", String::as_str)
    }

    pub fn event(&mut self, event: Event) -> Vec<Out> {
        if self.over {
            return Vec::new();
        }
        match event {
            Event::Loaded { duration_ms } => {
                if duration_ms > 0 {
                    self.duration_ms = duration_ms;
                }
                self.buffering = false;
                if self.started {
                    return Vec::new();
                }
                self.started = true;
                self.since_report = 0;
                let mut out = vec![Out::Report {
                    path: "/Sessions/Playing",
                    body: self.body(None),
                }];
                let converted = self.converting();
                if let Some(nth) = self.version().filter(|_| !converted).and_then(|v| {
                    v.audio
                        .iter()
                        .position(|t| Some(t.index) == self.audio)
                        .filter(|n| *n > 0)
                }) {
                    out.push(Out::Do(Command::Audio(nth)));
                }
                // A converted stream reports no tracks of its own.
                if converted {
                    out.extend(self.default_inside());
                }
                out
            }
            Event::Position { ms, duration_ms } => {
                if duration_ms > 0 {
                    self.duration_ms = duration_ms;
                }
                if !self.started {
                    return Vec::new();
                }
                self.position_ms = ms;
                let auto = self.segments.iter().find(|s| {
                    ms >= s.start_ms
                        && ms < s.end_ms - SKIP_MARGIN_MS
                        && self.action(&s.kind) == "skip"
                        && !self.skipped.contains(&s.start_ms)
                });
                match auto.map(|s| (s.start_ms, s.end_ms, s.skipped())) {
                    Some((start, end, said)) => {
                        self.skipped.insert(start);
                        let mut out = self.seek(end);
                        out.push(Out::Notice(said));
                        out
                    }
                    None => Vec::new(),
                }
            }
            Event::Buffering(buffering) => {
                if buffering && !self.buffering {
                    self.watch = if !self.live {
                        StallWatch::new(STALL_MS, None)
                    } else if self.started {
                        StallWatch::exact(LIVE_STALL_MS)
                    } else {
                        StallWatch::exact(LIVE_START_MS)
                    };
                }
                self.buffering = buffering;
                Vec::new()
            }
            Event::Paused(paused) => {
                if paused == self.paused {
                    Vec::new()
                } else {
                    self.paused = paused;
                    self.progress(if paused { "Pause" } else { "Unpause" })
                        .into_iter()
                        .collect()
                }
            }
            // A channel has no end, and a title that stops well short of
            // its own was cut off.
            Event::Ended
                if self.live
                    || (self.duration_ms > 0
                        && self.position_ms > 0
                        && self.duration_ms - self.position_ms > CUT_SHORT_MS) =>
            {
                self.fail("The stream ended early.".into())
            }
            Event::Ended => {
                if !self.live && self.duration_ms > 0 {
                    self.position_ms = self.duration_ms;
                }
                let mut out = self.stop();
                out.push(Out::Finished);
                out
            }
            Event::Error(error) => self.fail(error),
            Event::Tracks { audio, subtitles } => {
                self.player_audio = audio;
                self.player_subtitles = subtitles;
                self.default_inside().into_iter().collect()
            }
            Event::Cue { text, ms } => {
                if self.embedded.is_some() && self.drawn().is_none() {
                    self.cue = text;
                    self.cue_left = ms;
                }
                Vec::new()
            }
        }
    }

    /// Time passing: progress reports and the stall watch.
    pub fn tick(&mut self, step_ms: u64) -> Vec<Out> {
        if self.over {
            return Vec::new();
        }
        if self.cue_left > 0 && !self.paused {
            self.cue_left -= step_ms as i64;
            if self.cue_left <= 0 {
                self.cue.clear();
            }
        }
        if let Some(left) = self.reopen_in {
            if left > step_ms {
                self.reopen_in = Some(left - step_ms);
                return Vec::new();
            }
            return self.open(0);
        }
        if self.buffering && !self.paused {
            self.healthy = 0;
            if self.watch.over(None, step_ms) {
                let why = if self.started {
                    "the stream stalled"
                } else {
                    "the stream did not start"
                };
                return self.fail(why.into());
            }
            return Vec::new();
        }
        if self.started && !self.paused {
            self.healthy += step_ms;
            if self.healthy >= HEALTHY_MS {
                self.reopened = false;
            }
            self.live_played = true;
            if self.live && self.healthy >= LIVE_HEALTHY_MS {
                self.live_tries = 0;
            }
        }
        self.since_report += step_ms;
        if self.started && self.since_report >= PROGRESS_EVERY_MS {
            return self.progress("TimeUpdate").into_iter().collect();
        }
        Vec::new()
    }

    /// The version playing has failed: opens it once more if it had started,
    /// else the next one not yet tried.
    fn fail(&mut self, error: String) -> Vec<Out> {
        let at = self.position_ms;
        // A paused channel stays quiet, after a sleep timer above all.
        if self.live && self.paused {
            self.reopen_on_play = true;
            self.buffering = false;
            return Vec::new();
        }
        if self.live {
            let most = if self.live_played {
                LIVE_WAITS.len()
            } else {
                LIVE_UNPLAYED_TRIES
            };
            if let Some(wait) = LIVE_WAITS
                .get(self.live_tries)
                .filter(|_| self.live_tries < most)
            {
                self.live_tries += 1;
                if *wait == 0 {
                    return self.open(at);
                }
                self.reopen_in = Some(*wait);
                // Quicker reconnects pass without a word.
                return match *wait {
                    0..2_000 => Vec::new(),
                    _ => vec![Out::Notice("Reconnecting…")],
                };
            }
            self.live_tries = 0;
            self.live_played = false;
        }
        // Converting is how such a file plays at all, so its own file is
        // still tried with failover off.
        if !self.failover && !self.converting() {
            let mut out = self.stop();
            out.push(Out::Failed(error));
            return out;
        }
        if self.failover && self.started && !self.reopened {
            self.reopened = true;
            return self.open(at);
        }
        if self.converting() {
            self.unconverted = true;
            return self.open(at);
        }
        self.failed.insert(self.current);
        let next = (self.current + 1..self.versions.len()).find(|i| !self.failed.contains(i));
        let mut out = self.stop();
        match next {
            Some(next) => {
                self.current = next;
                self.reopened = false;
                self.take_tracks();
                out.extend(self.open(at));
            }
            None => out.push(Out::Failed(error)),
        }
        out
    }

    /// Ends the watching: the player stops and the server hears where.
    pub fn stop(&mut self) -> Vec<Out> {
        if self.over {
            return Vec::new();
        }
        self.over = true;
        let mut out = vec![Out::Do(Command::Stop)];
        if self.converting() {
            out.extend(self.session.clone().map(Out::Converted));
        }
        if self.started {
            out.push(Out::Report {
                path: "/Sessions/Playing/Stopped",
                body: self.body(None),
            });
        }
        self.started = false;
        out
    }

    fn progress(&mut self, event: &str) -> Option<Out> {
        if !self.started {
            return None;
        }
        self.since_report = 0;
        Some(Out::Report {
            path: "/Sessions/Playing/Progress",
            body: self.body(Some(event)),
        })
    }

    fn body(&self, event: Option<&str>) -> Value {
        let version = self.version();
        let transcoding = version.is_some_and(|v| !v.direct);
        let mut body = json!({
            "ItemId": self.item_id,
            "MediaSourceId": version.map(|v| v.id.as_str()),
            "PlaySessionId": self.session,
            "PositionTicks": self.position_ms * 10_000,
            "IsPaused": self.paused,
            "AudioStreamIndex": self.audio,
            "SubtitleStreamIndex": self.subtitle.unwrap_or(-1),
            "CanSeek": true,
            "PlayMethod": if transcoding { "Transcode" } else { "DirectPlay" },
        });
        if !self.live && self.duration_ms > 0 {
            body["RunTimeTicks"] = (self.duration_ms * 10_000).into();
        }
        if let Some(event) = event {
            body["EventName"] = event.into();
        }
        body
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn playback() -> Playback {
        let version = |id: &str| Version {
            id: id.into(),
            path: format!("http://cdn/{id}"),
            direct: true,
            ..Default::default()
        };
        Playback::new(
            "i",
            "http://s",
            "t",
            vec![version("a"), version("b")],
            0,
            None,
            false,
        )
    }

    fn loaded(p: &mut Playback) {
        p.event(Event::Loaded {
            duration_ms: 100_000,
        });
    }

    fn url(out: &[Out]) -> Option<&str> {
        out.iter().find_map(|o| match o {
            Out::Do(Command::Load { url, .. }) => Some(url.as_str()),
            _ => None,
        })
    }

    fn tracks() -> Playback {
        let track = |index, label: &str, url: Option<&str>| Track {
            index,
            label: label.into(),
            url: url.map(str::to_owned),
            ..Default::default()
        };
        let version = Version {
            id: "a".into(),
            path: "http://cdn/a".into(),
            direct: true,
            audio: vec![track(1, "English", None)],
            subtitles: vec![track(3, "Inside", None), track(4, "File", Some("/s.vtt"))],
            default_subtitle: Some(3),
            ..Default::default()
        };
        let mut p = Playback::new("i", "http://s", "t", vec![version], 0, None, false);
        p.open(0);
        loaded(&mut p);
        p
    }

    #[test]
    fn a_title_cut_off_is_opened_again_not_marked_watched() {
        let mut p = playback();
        p.open(0);
        loaded(&mut p);
        p.event(Event::Position {
            ms: 20_000,
            duration_ms: 100_000,
        });
        let out = p.event(Event::Ended);
        assert!(url(&out).is_some());
        assert!(!out.contains(&Out::Finished));
    }

    #[test]
    fn a_channel_that_ends_is_joined_again_at_its_edge() {
        let mut p = playback();
        p.live = true;
        p.open(0);
        loaded(&mut p);
        p.event(Event::Position {
            ms: 20_000,
            duration_ms: 0,
        });
        let out = p.event(Event::Ended);
        let load = out.iter().find_map(|o| match o {
            Out::Do(Command::Load {
                start_ms, headers, ..
            }) => Some((*start_ms, headers.clone())),
            _ => None,
        });
        let (start_ms, headers) = load.expect("reopened");
        assert_eq!(start_ms, 0);
        assert_eq!(headers[0].0, "User-Agent");
    }

    #[test]
    fn a_dead_channel_is_tried_again_with_waits_before_it_is_given_up() {
        let mut p = playback();
        p.live = true;
        p.failover = false;
        p.open(0);
        let fail = |p: &mut Playback| p.event(Event::Error("gone".into()));
        assert_eq!(loads(&fail(&mut p)).len(), 1);
        assert!(fail(&mut p).is_empty());
        assert!(p.tick(500).is_empty());
        assert_eq!(loads(&p.tick(500)).len(), 1);
        assert!(fail(&mut p).contains(&Out::Failed("gone".into())));
    }

    #[test]
    fn a_paused_channel_that_drops_waits_for_play() {
        let mut p = playback();
        p.live = true;
        p.open(0);
        loaded(&mut p);
        p.set_paused(true);
        assert!(p.event(Event::Error("gone".into())).is_empty());
        assert_eq!(loads(&p.set_paused(false)).len(), 1);
    }

    fn loads(out: &[Out]) -> Vec<Option<usize>> {
        out.iter()
            .filter_map(|o| match o {
                Out::Do(Command::Load { convert, .. }) => Some(*convert),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn sound_the_tv_cannot_decode_is_converted_and_falls_back_to_the_file() {
        let mut p = tracks();
        p.converts = true;
        let track = |index, codec: &str| Track {
            index,
            codec: codec.into(),
            ..Default::default()
        };
        p.versions[0].audio = vec![track(1, "truehd"), track(2, "ac3")];
        let mut second = p.versions[0].clone();
        second.id = "b".into();
        p.versions.push(second);
        assert_eq!(loads(&p.open(0)), [Some(0)]);
        // Its one track is the converted one: none is picked in the player.
        let out = p.event(Event::Loaded {
            duration_ms: 100_000,
        });
        assert!(!out.iter().any(|o| matches!(o, Out::Do(Command::Audio(_)))));
        // Leaving it opens the file itself, and coming back converts again.
        assert_eq!(loads(&p.choose_audio(1)), [None]);
        assert_eq!(loads(&p.choose_audio(0)), [Some(0)]);
        // A converted stream that fails: the file as it is, then the next.
        assert_eq!(loads(&p.event(Event::Error("no".into()))), [None]);
        assert_eq!(p.current, 0);
        p.event(Event::Error("no".into()));
        assert_eq!(p.current, 1);
    }

    #[test]
    fn what_the_player_cannot_draw_is_left_to_the_app() {
        let mut p = tracks();
        p.converts = true;
        p.versions[0].subtitles[0].codec = "pgssub".into();
        let out = p.event(Event::Tracks {
            audio: Vec::new(),
            subtitles: vec!["eng".into()],
        });
        assert_eq!(out, [Out::Do(Command::Subtitle(None))]);
        assert_eq!(p.drawn(), Some(0));
        p.event(Event::Cue {
            text: "the player's".into(),
            ms: 1000,
        });
        assert_eq!(p.cue, "");
        p.choose_subtitle(0);
        assert_eq!(p.drawn(), None);
    }

    #[test]
    fn the_players_own_tracks_are_offered_after_the_servers_files() {
        let mut p = tracks();
        // A track the server gives no file for cannot be drawn from a file, so
        // the preferred one inside the video is turned on in the player.
        assert_eq!(p.subtitle, None);
        let out = p.event(Event::Tracks {
            audio: vec!["eng".into(), "por".into()],
            subtitles: vec!["eng".into()],
        });
        assert_eq!(out, [Out::Do(Command::Subtitle(Some(0)))]);
        assert_eq!(p.audio_tracks().0.len(), 2);
        assert!(p.choose_audio(1).contains(&Out::Do(Command::Audio(1))));
        assert_eq!(p.audio_tracks().1, 1);

        let (rows, on) = p.subtitle_tracks();
        assert_eq!((rows.len(), on), (2, 2));
        assert!(
            p.choose_subtitle(1)
                .contains(&Out::Do(Command::Subtitle(None)))
        );
        assert_eq!(p.subtitle, Some(4));
        assert!(
            p.choose_subtitle(2)
                .contains(&Out::Do(Command::Subtitle(Some(0))))
        );
        assert_eq!((p.subtitle, p.embedded), (None, Some(0)));
    }

    #[test]
    fn a_shows_picks_come_before_the_defaults() {
        let mut p = tracks();
        for track in &mut p.versions[0].subtitles {
            track.language = if track.index == 3 { "eng" } else { "por" }.into();
        }
        p.prefer(None, Some("por"));
        assert_eq!(p.subtitle, Some(4));
        assert_eq!(p.languages().1, Some("por"));
        p.prefer(None, Some("off"));
        assert_eq!((p.subtitle, p.languages().1), (None, Some("off")));
    }

    #[test]
    fn a_line_from_inside_the_video_leaves_when_its_time_is_up() {
        let mut p = tracks();
        p.event(Event::Buffering(false));
        p.event(Event::Tracks {
            audio: Vec::new(),
            subtitles: vec!["eng".into()],
        });
        let line = || Event::Cue {
            text: "Hello".into(),
            ms: 1_000,
        };
        p.choose_subtitle(0);
        p.event(line());
        assert_eq!(p.cue, "");
        p.choose_subtitle(2);
        p.event(line());
        p.tick(900);
        assert_eq!(p.cue, "Hello");
        p.tick(200);
        assert_eq!(p.cue, "");
    }

    #[test]
    fn a_failure_reopens_once_then_moves_on_then_gives_up() {
        let mut p = playback();
        p.open(0);
        loaded(&mut p);
        p.event(Event::Position {
            ms: 5_000,
            duration_ms: 100_000,
        });
        let again = p.event(Event::Error("x".into()));
        assert_eq!(url(&again), Some("http://cdn/a"));
        let next = p.event(Event::Error("x".into()));
        assert_eq!(url(&next), Some("http://cdn/b"));
        let out = p.event(Event::Error("x".into()));
        assert_eq!(out.last(), Some(&Out::Failed("x".into())));
    }

    #[test]
    fn progress_is_reported_and_a_stop_says_where() {
        let mut p = playback();
        p.open(0);
        loaded(&mut p);
        assert!(p.tick(9_000).is_empty());
        assert_eq!(p.tick(1_000).len(), 1);
        p.seek(40_000);
        let out = p.stop();
        let Some(Out::Report { body, .. }) = out.get(1) else {
            panic!("no report");
        };
        assert_eq!(body["PositionTicks"], 400_000_000_i64);
        assert!(p.stop().is_empty());
    }

    #[test]
    fn a_start_that_never_comes_fails() {
        let mut p = playback();
        p.open(0);
        let mut out = Vec::new();
        for _ in 0..45 {
            out = p.tick(1_000);
        }
        assert_eq!(url(&out), Some("http://cdn/b"));
    }

    #[test]
    fn segments_are_offered_or_skipped_as_set() {
        let mut p = playback();
        p.segments = vec![Segment {
            kind: "Intro".into(),
            start_ms: 10_000,
            end_ms: 30_000,
        }];
        p.open(0);
        loaded(&mut p);
        let at = |p: &mut Playback, ms| {
            p.event(Event::Position {
                ms,
                duration_ms: 100_000,
            })
        };
        at(&mut p, 12_000);
        assert!(p.offered().is_some());
        p.actions.insert("Intro".into(), "skip".into());
        let out = at(&mut p, 12_000);
        assert_eq!(out.first(), Some(&Out::Do(Command::Seek(30_000))));
    }
}
