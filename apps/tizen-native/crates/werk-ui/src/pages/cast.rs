//! Playing on another of the account's devices and working its player from
//! here. The web app's `features/remote`.

use std::time::Duration;

use serde_json::{Value, json};
use werk_app::action::Action;
use werk_app::load::Loader;
use werk_app::route::Route;
use werk_app::screen::{Block, Button, Line, Screen, Shape, Tail};
use werk_core::i18n::current::{tr, tr1};

use werk_app::focus::Direction;
use werk_core::jellyfin::Item;

use super::block::{Cx, Page};
use super::common::hides_length;

const POLL: Duration = Duration::from_secs(5);
const SEEK_STEP_MS: i64 = 10_000;
const UNREACHABLE: &str = "The other device could not be reached";

#[derive(Debug, Clone, Default, PartialEq)]
struct Track {
    index: i64,
    label: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
struct Device {
    id: String,
    name: String,
    client: String,
    user_id: String,
    user: String,
    /// The title playing there, and what it is under.
    playing: Option<(String, String, String)>,
    position_ms: i64,
    duration_ms: i64,
    /// When the device last reported, to move the position on from.
    reported_at: Option<i64>,
    /// A replay with spoilers hidden gets no position or times.
    hides_length: bool,
    paused: bool,
    controls: bool,
    audio: Vec<Track>,
    subtitles: Vec<Track>,
    audio_now: Option<i64>,
    subtitle_now: Option<i64>,
    commands: Vec<String>,
}

/// The sessions that can be given something to play, but this one.
fn devices(sessions: &Value, own: &str) -> Vec<Device> {
    let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    let lists = |v: &Value, word: &str| {
        v.as_array()
            .into_iter()
            .flatten()
            .any(|t| t.as_str() == Some(word))
    };
    sessions
        .as_array()
        .into_iter()
        .flatten()
        .filter(|s| {
            s["SupportsRemoteControl"] == true
                && !text(&s["DeviceId"]).eq_ignore_ascii_case(own)
                && lists(&s["PlayableMediaTypes"], "Video")
        })
        .map(|s| {
            let item = &s["NowPlayingItem"];
            let tracks = |kind: &str| -> Vec<Track> {
                item["MediaStreams"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|m| m["Type"] == kind)
                    .map(|m| Track {
                        index: m["Index"].as_i64().unwrap_or(-1),
                        label: text(&m["DisplayTitle"]),
                    })
                    .collect()
            };
            let playing = item["Name"].as_str().map(|name| {
                let under = text(&item["SeriesName"]);
                (text(&item["Id"]), name.to_owned(), under)
            });
            Device {
                id: text(&s["Id"]),
                name: text(&s["DeviceName"]),
                client: text(&s["Client"]),
                user_id: text(&s["UserId"]),
                user: text(&s["UserName"]),
                playing,
                position_ms: s["PlayState"]["PositionTicks"].as_i64().unwrap_or(0) / 10_000,
                duration_ms: item["RunTimeTicks"].as_i64().unwrap_or(0) / 10_000,
                reported_at: s["LastPlaybackCheckIn"]
                    .as_str()
                    .and_then(|d| d.parse::<jiff::Timestamp>().ok())
                    .map(|t| t.as_millisecond()),
                hides_length: serde_json::from_value::<Item>(item.clone())
                    .is_ok_and(|i| hides_length(&i)),
                paused: s["PlayState"]["IsPaused"] == true,
                controls: s["SupportsMediaControl"] == true,
                audio: tracks("Audio"),
                subtitles: tracks("Subtitle"),
                audio_now: s["PlayState"]["AudioStreamIndex"].as_i64(),
                subtitle_now: s["PlayState"]["SubtitleStreamIndex"].as_i64(),
                commands: s["SupportedCommands"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(text)
                    .collect(),
            }
        })
        .collect()
}

impl Device {
    /// Where its player is now: the last report, moved on while it plays.
    fn position(&self, now: i64) -> i64 {
        let moved = self
            .reported_at
            .filter(|_| !self.paused)
            .map_or(0, |at| (now - at).max(0));
        let at = self.position_ms + moved;
        if self.duration_ms > 0 {
            at.min(self.duration_ms)
        } else {
            at
        }
    }
}

/// Whether there is another device to give something to.
pub fn any_other(sessions: &Value, own: &str) -> bool {
    !devices(sessions, own).is_empty()
}

fn clock(ms: i64) -> String {
    let s = ms / 1000;
    let (h, m, s) = (s / 3600, s / 60 % 60, s % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

#[derive(Default)]
pub struct CastPage {
    /// What picking a device plays there.
    item: Option<(String, i64)>,
    devices: Vec<Device>,
    loaded: bool,
    device: Option<String>,
    /// A title was just sent, which takes a while to start.
    starting: bool,
    said: Option<Action>,
    /// Seconds ticked, so the position moves between the server's answers.
    ticks: u64,
}

impl CastPage {
    pub fn new(item: Option<&str>, start_ms: i64) -> Self {
        CastPage {
            item: item.map(|i| (i.to_owned(), start_ms)),
            ..Default::default()
        }
    }

    fn fetch(&mut self, cx: &mut Cx<Self>) {
        let client = cx.client().clone();
        cx.load(
            async move {
                let asked = [("ControllableByUserId", client.user())];
                let sessions = client.get::<Value>("/Sessions", &asked).await;
                devices(&sessions.unwrap_or_default(), client.device_id())
            },
            |p, _, found| {
                p.loaded = true;
                p.devices = found;
            },
        );
    }

    /// Posts to the other device, then asks what it made of it.
    fn send(
        &mut self,
        cx: &mut Cx<Self>,
        path: String,
        query: Vec<(&'static str, String)>,
        body: Value,
    ) {
        let client = cx.client().clone();
        cx.load(
            async move {
                let mut url = format!("{}{path}", client.base);
                for (i, (name, value)) in query.iter().enumerate() {
                    let join = if i == 0 { '?' } else { '&' };
                    url = format!("{url}{join}{name}={value}");
                }
                let request = client
                    .http()
                    .post(url)
                    .header("Authorization", client.authorization());
                let request = if body.is_null() {
                    request
                } else {
                    request
                        .header("Content-Type", "application/json")
                        .body(body.to_string())
                };
                let sent = request.send().await.is_ok_and(|r| r.status().is_success());
                tokio::time::sleep(Duration::from_millis(600)).await;
                sent
            },
            |p, cx, sent| {
                if !sent {
                    p.starting = false;
                    p.said = Some(Action::Toast(tr(UNREACHABLE)));
                }
                p.fetch(cx);
            },
        );
    }

    fn current(&self) -> Option<&Device> {
        let id = self.device.as_ref()?;
        self.devices.iter().find(|d| &d.id == id)
    }

    fn list(&self, loader: &Loader, blocks: &mut Vec<Block>) {
        if self.devices.is_empty() {
            blocks.push(Block::Text(
                "No other device is ready. Open the app on another device signed in here, and it shows up."
                    .into(),
            ));
            return;
        }
        let me = loader.client().user();
        blocks.push(Block::Lines(
            self.devices
                .iter()
                .map(|d| {
                    let mut detail = vec![d.client.clone()];
                    if d.user_id != me {
                        detail.push(d.user.clone());
                    }
                    detail.extend(d.playing.as_ref().map(|p| p.1.clone()));
                    detail.retain(|t| !t.is_empty());
                    Line::new(format!("device:{}", d.id), d.name.clone())
                        .detail(detail.join(" · "))
                        .tail(Tail::Chevron)
                })
                .collect(),
        ));
    }

    fn remote(&self, device: &Device, blocks: &mut Vec<Block>) {
        let Some((_, title, under)) = &device.playing else {
            blocks.push(Block::Text(if self.starting {
                "Starting…".into()
            } else {
                "Nothing is playing there.".into()
            }));
            blocks.push(Block::Buttons(vec![Button::new(
                "devices",
                "Other devices",
            )]));
            return;
        };
        blocks.push(Block::Lines(vec![
            Line::new("title", title.clone())
                .detail(under.clone())
                .tail(Tail::Chevron),
        ]));
        if device.controls {
            if device.duration_ms > 0 && !device.hides_length {
                let now = jiff::Timestamp::now().as_millisecond();
                let times = format!(
                    "{} / {}",
                    clock(device.position(now)),
                    clock(device.duration_ms)
                );
                // Left and right on it move the other player.
                blocks.push(Block::Lines(vec![
                    Line::new("seek", "Position").value(times),
                ]));
            }
            let (play, icon) = if device.paused {
                ("Play", "play")
            } else {
                ("Pause", "pause")
            };
            blocks.push(Block::Buttons(vec![
                Button::new("state:PreviousTrack", "Previous"),
                Button::new("state:Rewind", "Rewind"),
                Button::new("toggle", play).icon(icon).primary(),
                Button::new("state:FastForward", "Fast forward"),
                Button::new("state:NextTrack", "Next"),
                Button::new("state:Stop", "Stop"),
            ]));
        }
        let can = |name: &str| device.commands.iter().any(|c| c == name);
        let mut tracks = Vec::new();
        if device.audio.len() > 1 && can("SetAudioStreamIndex") {
            tracks.push(Button::new("audio", "Audio"));
        }
        if !device.subtitles.is_empty() && can("SetSubtitleStreamIndex") {
            tracks.push(Button::new("subtitles", "Subtitles"));
        }
        tracks.push(Button::new("devices", "Other devices"));
        blocks.push(Block::Buttons(tracks));
    }

    fn tracks(cx: &mut Cx<Self>, device: &Device, kind: &str) {
        let (heading, list, now) = if kind == "audio" {
            ("Audio", &device.audio, device.audio_now)
        } else {
            ("Subtitles", &device.subtitles, device.subtitle_now)
        };
        let mut lines = Vec::new();
        if kind != "audio" {
            lines.push(Line::new(format!("set:{kind}:-1"), "Off"));
        }
        lines.extend(list.iter().map(|t| {
            let line = Line::new(format!("set:{kind}:{}", t.index), t.label.clone());
            if now == Some(t.index) {
                line.tail(Tail::Check)
            } else {
                line
            }
        }));
        cx.menu(heading, lines);
    }
}

impl Page for CastPage {
    fn open(&mut self, cx: &mut Cx<Self>) {
        self.fetch(cx);
    }

    fn screen(&self, loader: &Loader) -> Screen {
        let device = self.current();
        let title = device.map_or_else(|| tr("Play on another device"), |d| d.name.clone());
        let mut blocks = vec![Block::Title(title)];
        match device {
            _ if !self.loaded => blocks.push(Block::Loading(Shape::Wide)),
            Some(device) => self.remote(device, &mut blocks),
            None => self.list(loader, &mut blocks),
        }
        if let Some(name) = device.filter(|d| d.playing.is_some()).map(|d| &d.name) {
            blocks.push(Block::Text(tr1("Playing on {name}", "name", name)));
        }
        Screen {
            blocks,
            narrow: true,
            ..Default::default()
        }
    }

    fn activate(&mut self, cx: &mut Cx<Self>, id: &str) -> Option<Action> {
        let device = self.current().cloned();
        if let Some(chosen) = id.strip_prefix("device:") {
            self.device = Some(chosen.to_owned());
            if let Some((item, start)) = self.item.take() {
                self.starting = true;
                // The version last played here plays there.
                let key = format!("last-version:{}:{item}", cx.client().user());
                let version = cx.loader.store().get_setting("device", &key);
                let mut query = vec![
                    ("playCommand", "PlayNow".to_owned()),
                    ("itemIds", item),
                    ("startPositionTicks", (start * 10_000).to_string()),
                ];
                if let Ok(Some(version)) = version {
                    query.push(("mediaSourceId", version));
                }
                let path = format!("/Sessions/{chosen}/Playing");
                self.send(cx, path, query, Value::Null);
            }
            return None;
        }
        if id == "devices" {
            self.device = None;
            return None;
        }
        let device = device?;
        let session = &device.id;
        match id {
            "title" => {
                let id = device.playing.as_ref()?.0.clone();
                return Some(Action::Open(Route::Item { id }));
            }
            "audio" | "subtitles" => Self::tracks(cx, &device, id),
            "toggle" => {
                let command = if device.paused { "Unpause" } else { "Pause" };
                let path = format!("/Sessions/{session}/Playing/{command}");
                self.send(cx, path, Vec::new(), Value::Null);
            }
            _ => {
                if let Some(command) = id.strip_prefix("state:") {
                    let path = format!("/Sessions/{session}/Playing/{command}");
                    self.send(cx, path, Vec::new(), Value::Null);
                } else if let Some(set) = id.strip_prefix("set:") {
                    let (kind, index) = set.split_once(':')?;
                    let name = if kind == "audio" {
                        "SetAudioStreamIndex"
                    } else {
                        "SetSubtitleStreamIndex"
                    };
                    let body = json!({ "Name": name, "Arguments": { "Index": index } });
                    let path = format!("/Sessions/{session}/Command");
                    self.send(cx, path, Vec::new(), body);
                }
            }
        }
        None
    }

    fn back(&mut self, _cx: &mut Cx<Self>) -> bool {
        self.device.take().is_some()
    }

    fn steer(&mut self, cx: &mut Cx<Self>, direction: Direction, on: &str) -> bool {
        let step = match direction {
            Direction::Left => -SEEK_STEP_MS,
            Direction::Right => SEEK_STEP_MS,
            _ => return false,
        };
        let now = jiff::Timestamp::now().as_millisecond();
        let chosen = self.device.clone();
        let Some(device) = self
            .devices
            .iter_mut()
            .find(|d| Some(&d.id) == chosen.as_ref())
            .filter(|_| on == "seek")
        else {
            return false;
        };
        let to = (device.position(now) + step).clamp(0, device.duration_ms);
        // Shown at once, so the next press counts from here.
        device.position_ms = to;
        device.reported_at = Some(now);
        let path = format!("/Sessions/{}/Playing/Seek", device.id);
        let query = vec![("seekPositionTicks", (to * 10_000).to_string())];
        self.send(cx, path, query, Value::Null);
        true
    }

    fn every(&self) -> Option<Duration> {
        Some(Duration::from_secs(1))
    }

    fn tick(&mut self, cx: &mut Cx<Self>) {
        self.ticks += 1;
        if self.ticks.is_multiple_of(POLL.as_secs()) {
            self.fetch(cx);
        }
    }

    fn action(&mut self) -> Option<Action> {
        self.said.take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_other_devices_that_play_video_are_listed() {
        let session = |id: &str, device: &str, video: bool| {
            json!({"Id": id, "DeviceId": device, "DeviceName": id, "SupportsRemoteControl": true,
                "PlayableMediaTypes": if video { json!(["Video"]) } else { json!(["Audio"]) }})
        };
        let found = devices(
            &json!([
                session("a", "tv", true),
                session("b", "ME", true),
                session("c", "radio", false)
            ]),
            "me",
        );
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].id, "a");
    }

    #[test]
    fn the_position_moves_on_from_the_last_report_until_paused() {
        let mut device = Device {
            position_ms: 5_000,
            duration_ms: 60_000,
            reported_at: Some(1_000),
            ..Default::default()
        };
        assert_eq!(device.position(11_000), 15_000);
        assert_eq!(device.position(1_000_000), 60_000);
        device.paused = true;
        assert_eq!(device.position(11_000), 5_000);
    }
}
