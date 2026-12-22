//! One party as this member sees it: what goes to the relay and what its
//! answers change. The web app's `lib/party/{party,clock}.ts`. Members' names,
//! chat and what's playing are sealed before they leave the device.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::codes::{Invite, Keys};

const PROTOCOL: u8 = 1;
const MAX_CHAT: usize = 100;
const SAMPLES: usize = 8;
/// Offsets are rounded to this, and smaller ones than the minimum not sent.
const OFFSET_STEP_MS: f64 = 500.0;
const OFFSET_MIN_MS: f64 = 1000.0;
/// A relay takes this many items in a queue.
pub const QUEUE: usize = 20;

/// The relay's clock, from ping round trips: the trip that took least time of
/// the last few says the most about the offset.
#[derive(Debug, Clone, Default)]
pub struct Clock {
    samples: Vec<(f64, f64)>,
    offset: f64,
    pub rtt: f64,
}

impl Clock {
    /// `wall` is this device's time of day at `monotonic`.
    pub fn new(wall: f64, monotonic: f64) -> Self {
        Clock {
            offset: wall - monotonic,
            ..Default::default()
        }
    }

    pub fn synced(&self) -> bool {
        !self.samples.is_empty()
    }

    /// Sent at `t0` and back at `t3` here; received and answered at `t1` and
    /// `t2` there.
    pub fn add(&mut self, t0: f64, t1: f64, t2: f64, t3: f64) {
        let rtt = t3 - t0 - (t2 - t1);
        if rtt < 0.0 {
            return;
        }
        if self.samples.len() == SAMPLES {
            self.samples.remove(0);
        }
        self.samples.push(((t1 - t0 + (t2 - t3)) / 2.0, rtt));
        if let Some(best) = self.samples.iter().min_by(|a, b| a.1.total_cmp(&b.1)) {
            (self.offset, self.rtt) = *best;
        }
    }

    /// The relay's time at this device's `monotonic`.
    pub fn at(&self, monotonic: f64) -> f64 {
        monotonic + self.offset
    }
}

/// What a party plays, as its members read it: sealed, so the relay never does.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PartyItem {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shared_id: Option<String>,
    #[serde(rename = "type")]
    pub kind: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub year: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub series_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub season: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub episode: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub runtime_ms: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<Wanted>,
}

/// The starter's version, which members play too where they have it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Wanted {
    pub filename: Option<String>,
    pub size: Option<i64>,
    pub release_group: Option<String>,
    pub resolution: Option<String>,
}

impl PartyItem {
    pub fn title(&self) -> String {
        let series = self
            .series_name
            .as_deref()
            .filter(|_| self.kind == "Episode");
        let Some(series) = series else {
            return self.name.clone();
        };
        let code = self
            .season
            .zip(self.episode)
            .map(|(s, e)| format!("S{s} E{e}"));
        [Some(series.to_owned()), code, Some(self.name.clone())]
            .into_iter()
            .flatten()
            .filter(|p| !p.is_empty())
            .collect::<Vec<_>>()
            .join(" · ")
    }
}

/// Which of this member's versions is closest to the one the party started
/// with: the same file, else the same release, else the first. Each is its
/// `aiostreams` object.
pub fn matching_version(versions: &[Value], wanted: Option<&Wanted>) -> Option<usize> {
    let text = |v: &Value, key: &str| v[key].as_str().map(str::to_owned);
    if let Some(wanted) = wanted {
        if let Some(name) = &wanted.filename {
            let file = versions.iter().position(|v| {
                text(v, "filename").as_ref() == Some(name)
                    && wanted
                        .size
                        .zip(v["size"].as_i64())
                        .is_none_or(|(a, b)| a == b)
            });
            if file.is_some() {
                return file;
            }
        }
        if wanted.release_group.is_some() {
            let release = versions.iter().position(|v| {
                text(v, "releaseGroup") == wanted.release_group
                    && text(v, "resolution") == wanted.resolution
            });
            if release.is_some() {
                return release;
            }
        }
    }
    (!versions.is_empty()).then_some(0)
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Member {
    pub id: String,
    pub name: String,
    pub host: bool,
    pub away: bool,
    pub buffering: bool,
    pub you: bool,
    /// Behind the party when positive.
    pub offset_ms: Option<i64>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Chat {
    pub from: String,
    pub name: String,
    pub text: String,
    pub at: i64,
    pub you: bool,
    /// Still on its way to the relay.
    pub sending: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Entry {
    pub playlist_item_id: String,
    /// Nothing when this device couldn't read it.
    pub item: Option<PartyItem>,
    pub reference: String,
    pub runtime_ms: i64,
}

/// Where the group is: from `position_ms` at `when` on the relay's clock,
/// moving while playing.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Timeline {
    pub playlist_item_id: String,
    pub position_ms: f64,
    pub when: f64,
    pub playing: bool,
}

impl Timeline {
    pub fn position_at(&self, now: f64) -> f64 {
        if self.playing && now > self.when {
            self.position_ms + (now - self.when)
        } else {
            self.position_ms
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Status {
    #[default]
    Joining,
    Live,
    Reconnecting,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct State {
    pub status: Status,
    pub you: String,
    pub lock_control: bool,
    pub lock_joins: bool,
    pub members: Vec<Member>,
    pub chat: Vec<Chat>,
    pub queue: Vec<Entry>,
    pub playing_index: i64,
    pub timeline: Option<Timeline>,
    /// Messages from others since the chat was last seen.
    pub unread: u32,
}

impl State {
    pub fn playing(&self) -> Option<&Entry> {
        self.timeline.as_ref()?;
        self.queue.get(usize::try_from(self.playing_index).ok()?)
    }

    pub fn is_host(&self) -> bool {
        self.members.iter().any(|m| m.you && m.host)
    }
}

/// What the relay told the player to do, at a time on its clock.
#[derive(Debug, Clone, PartialEq)]
pub struct Command {
    pub playlist_item_id: String,
    pub command: String,
    pub position_ms: f64,
    pub when: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    Command(Command),
    Chat(Chat),
    React {
        name: String,
        emoji: String,
    },
    Joined(String),
    Left(String),
    /// What another member did: the message, and the name it is said with.
    Action {
        name: String,
        what: &'static str,
        detail: String,
    },
    /// The relay turned down a request.
    Notice(&'static str),
}

/// What comes of a message from the relay.
#[derive(Debug, Default)]
pub struct Outcome {
    pub send: Vec<Value>,
    pub events: Vec<Event>,
    /// The party is over for this member, and why.
    pub ended: Option<String>,
}

/// Why the relay said no, in its own words to the app.
pub fn refusal(code: &str) -> &'static str {
    match code {
        "version" => "That relay runs a different version of watch parties.",
        "not-found" => "That party has ended.",
        "exists" => "Try starting the party again.",
        "full" => "That party is full.",
        "locked" => "That party is not letting anyone new in.",
        "denied" => "That relay doesn't let you in.",
        "busy" => "That relay is too busy for another party.",
        "rate" => "Too many tries. Wait a moment and try again.",
        "control" => "Only the host controls playback.",
        _ => "The relay could not read that.",
    }
}

fn ending(reason: &str) -> &'static str {
    match reason {
        "removed" => "The host removed you from the party.",
        "idle" => "The party ended after a long time with nothing playing.",
        "left" => "You left the party.",
        _ => "The party ended.",
    }
}

#[derive(Clone)]
pub struct Identity {
    pub name: String,
    /// Proves the member to a relay on the server it is signed in to.
    pub server: String,
    pub token: Option<String>,
}

impl Identity {
    fn token_for(&self, relay: &str) -> Option<&str> {
        let on_relay = relay == self.server || self.server.starts_with(&format!("{relay}/"));
        self.token.as_deref().filter(|_| on_relay)
    }
}

pub struct Session {
    pub invite: Invite,
    pub keys: Keys,
    identity: Identity,
    creating: bool,
    pub state: State,
    pub clock: Clock,
    seat: Option<String>,
    ticket: Option<String>,
    host_ticket: Option<String>,
    /// What the party played last, which brings it back after the relay
    /// restarts.
    resume: Option<Value>,
    resuming: bool,
    welcomed: bool,
    /// The offset the relay last heard: `None` before any.
    offset_sent: Option<Option<i64>>,
}

fn text(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_owned()
}

impl Session {
    pub fn new(
        invite: Invite,
        keys: Keys,
        identity: Identity,
        creating: bool,
        clock: Clock,
    ) -> Self {
        Session {
            invite,
            keys,
            identity,
            creating,
            state: State::default(),
            clock,
            seat: None,
            ticket: None,
            host_ticket: None,
            resume: None,
            resuming: false,
            welcomed: false,
            offset_sent: None,
        }
    }

    pub fn welcomed(&self) -> bool {
        self.welcomed
    }

    /// What to say on each new connection.
    pub fn hello(&self) -> Value {
        let mut hello = json!({
            "v": PROTOCOL,
            "party": self.keys.id,
            "name": self.keys.seal(&json!(self.identity.name)),
        });
        let token = self.identity.token_for(&self.invite.relay);
        if let Some(token) = token {
            hello["token"] = json!(token);
        }
        if self.creating && !self.welcomed {
            hello["t"] = json!("create");
            // Listed for the household, which may read the code.
            if token.is_some() {
                hello["code"] = json!(self.invite.code);
            }
            return hello;
        }
        if self.resuming
            && let Some((ticket, state)) = self.ticket.as_ref().zip(self.resume.as_ref())
        {
            hello["t"] = json!("resume");
            hello["ticket"] = json!(ticket);
            hello["state"] = state.clone();
            if let Some(host) = &self.host_ticket {
                let lock =
                    json!({"control": self.state.lock_control, "joins": self.state.lock_joins});
                hello["host"] = json!({"ticket": host, "lock": lock});
            }
            return hello;
        }
        hello["t"] = json!("join");
        if let Some(seat) = &self.seat {
            hello["seat"] = json!(seat);
        }
        hello
    }

    /// The connection dropped and is being retried.
    pub fn disconnected(&mut self) {
        if self.welcomed {
            self.state.status = Status::Reconnecting;
        }
        self.offset_sent = None;
    }

    fn name_of(&self, sealed: &Value) -> String {
        sealed
            .as_str()
            .and_then(|s| self.keys.unseal(s))
            .unwrap_or_else(|| "Someone".into())
    }

    fn member(&self, m: &Value) -> Member {
        let id = text(&m["id"]);
        Member {
            name: self.name_of(&m["name"]),
            you: id == self.state.you,
            id,
            host: m["host"] == true,
            away: m["away"] == true,
            buffering: m["buffering"] == true,
            offset_ms: m["offsetMs"].as_i64(),
        }
    }

    fn named(&self, id: &str) -> String {
        self.state
            .members
            .iter()
            .find(|m| m.id == id)
            .map_or_else(|| "Someone".into(), |m| m.name.clone())
    }

    fn chat_of(&self, chat: &Value) -> Chat {
        let from = text(&chat["from"]);
        Chat {
            name: self.named(&from),
            text: chat["text"]
                .as_str()
                .and_then(|s| self.keys.unseal(s))
                .unwrap_or_default(),
            at: chat["at"].as_i64().unwrap_or(0),
            you: from == self.state.you,
            from,
            sending: false,
        }
    }

    fn trim_chat(&mut self) {
        let extra = self.state.chat.len().saturating_sub(MAX_CHAT);
        self.state.chat.drain(..extra);
    }

    /// Shows at once; goes out now, or once the relay is back.
    pub fn chat(&mut self, said: &str) -> Option<Value> {
        let said: String = said.trim().chars().take(500).collect();
        if said.is_empty() {
            return None;
        }
        let name = self.named(&self.state.you);
        self.state.chat.push(Chat {
            from: self.state.you.clone(),
            name,
            text: said.clone(),
            at: 0,
            you: true,
            sending: true,
        });
        self.trim_chat();
        (self.state.status == Status::Live)
            .then(|| json!({"t": "chat", "text": self.keys.seal(&json!(said))}))
    }

    pub fn react(&self, emoji: &str) -> Option<Value> {
        (self.state.status == Status::Live)
            .then(|| json!({"t": "react", "emoji": self.keys.seal(&json!(emoji))}))
    }

    /// A queue entry for what the starter plays.
    pub fn entry(&self, item: &PartyItem) -> Option<Value> {
        let sealed = self.keys.seal(&serde_json::to_value(item).ok()?)?;
        Some(json!({"ref": sealed, "runtimeMs": item.runtime_ms.unwrap_or(0)}))
    }

    /// How far behind the party this member plays, said as it changes.
    pub fn offset(&mut self, behind_ms: f64) -> Option<Value> {
        if !self.clock.synced() {
            return None;
        }
        let offset = (behind_ms.abs() >= OFFSET_MIN_MS)
            .then(|| ((behind_ms / OFFSET_STEP_MS).round() * OFFSET_STEP_MS) as i64);
        if self.offset_sent == Some(offset) {
            return None;
        }
        self.offset_sent = Some(offset);
        let mut message = json!({"t": "offset"});
        if let Some(offset) = offset {
            message["offsetMs"] = json!(offset);
        }
        Some(message)
    }

    /// Where the party plays, for bringing it back after the relay restarts.
    pub fn resume_at(&mut self, position_ms: Option<f64>) {
        let Some(timeline) = &self.state.timeline else {
            return;
        };
        if self.state.queue.is_empty() {
            return;
        }
        let items: Vec<Value> = self
            .state
            .queue
            .iter()
            .map(|e| json!({"ref": e.reference, "runtimeMs": e.runtime_ms}))
            .collect();
        self.resume = Some(json!({
            "items": items,
            "index": self.state.playing_index.max(0),
            "positionMs": position_ms.unwrap_or(timeline.position_ms),
            "playing": timeline.playing,
        }));
    }

    fn queue(&mut self, queue: &Value, now: f64) {
        let entries: Vec<Entry> = queue["playlist"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|p| {
                let reference = text(&p["ref"]);
                Entry {
                    playlist_item_id: text(&p["playlistItemId"]),
                    item: self.keys.unseal(&reference),
                    reference,
                    runtime_ms: p["runtimeMs"].as_i64().unwrap_or(0),
                }
            })
            .collect();
        let index = queue["playingIndex"].as_i64().unwrap_or(-1);
        let playing = usize::try_from(index).ok().and_then(|i| entries.get(i));
        let is_playing = queue["isPlaying"] == true;
        self.state.timeline = playing.map(|p| Timeline {
            playlist_item_id: p.playlist_item_id.clone(),
            position_ms: queue["startPositionMs"].as_f64().unwrap_or(0.0),
            when: now,
            playing: is_playing,
        });
        self.state.queue = entries;
        self.state.playing_index = index;
    }

    fn action(&self, by: &Value, reason: &str) -> Option<Event> {
        let by = by.as_str().filter(|by| *by != self.state.you)?;
        let playing = || {
            self.state.playing().map(|e| {
                e.item.as_ref().map_or_else(
                    || "something this device cannot read".into(),
                    PartyItem::title,
                )
            })
        };
        let (what, detail) = match reason {
            "Pause" => ("{name} paused", String::new()),
            "Unpause" => ("{name} resumed", String::new()),
            "Seek" => {
                let s = (self.state.timeline.as_ref()?.position_ms / 1000.0) as i64;
                let (h, m, s) = (s / 3600, s / 60 % 60, s % 60);
                let time = if h > 0 {
                    format!("{h}:{m:02}:{s:02}")
                } else {
                    format!("{m}:{s:02}")
                };
                ("{name} jumped to {to}", time)
            }
            "NewPlaylist" | "SetCurrentItem" | "PreviousItem" => {
                ("{name} started {title}", playing()?)
            }
            _ => return None,
        };
        Some(Event::Action {
            name: self.named(by),
            what,
            detail,
        })
    }

    /// Takes a message from the relay. `now` is this device's monotonic time.
    pub fn receive(&mut self, m: &Value, now: f64) -> Outcome {
        let mut out = Outcome::default();
        match m["t"].as_str().unwrap_or_default() {
            "pong" => {
                let n = |k: &str| m[k].as_f64().unwrap_or(0.0);
                self.clock.add(n("t0"), n("t1"), n("t2"), now);
            }
            "welcome" => {
                self.welcomed = true;
                self.resuming = false;
                self.offset_sent = None;
                self.seat = m["seat"].as_str().map(str::to_owned);
                self.ticket = m["ticket"].as_str().map(str::to_owned);
                self.host_ticket = m["host"].as_str().map(str::to_owned);
                self.state.you = text(&m["you"]);
                self.state.members = m["members"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|x| self.member(x))
                    .collect();
                let mut history: Vec<Chat> = m["chat"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|c| self.chat_of(c))
                    .collect();
                // What the relay's history shows it never got goes again.
                for unsent in self.state.chat.iter().filter(|c| c.sending) {
                    if !history.iter().any(|h| h.you && h.text == unsent.text) {
                        out.send.push(
                            json!({"t": "chat", "text": self.keys.seal(&json!(unsent.text))}),
                        );
                        history.push(unsent.clone());
                    }
                }
                self.state.chat = history;
                self.trim_chat();
                self.state.status = Status::Live;
                self.state.lock_control = m["lock"]["control"] == true;
                self.state.lock_joins = m["lock"]["joins"] == true;
            }
            "members" => {
                let before = std::mem::take(&mut self.state.members);
                self.state.members = m["members"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|x| self.member(x))
                    .collect();
                let joined = m["joined"]
                    .as_str()
                    .and_then(|id| self.state.members.iter().find(|x| x.id == id && !x.you));
                if let Some(joined) = joined {
                    out.events.push(Event::Joined(joined.name.clone()));
                }
                let left = m["left"]
                    .as_str()
                    .and_then(|id| before.iter().find(|x| x.id == id));
                if let Some(left) = left {
                    out.events.push(Event::Left(left.name.clone()));
                }
            }
            "status" => {
                for s in m["members"].as_array().into_iter().flatten() {
                    let id = text(&s["id"]);
                    if let Some(x) = self.state.members.iter_mut().find(|x| x.id == id) {
                        x.host = s["host"] == true;
                        x.away = s["away"] == true;
                        x.buffering = s["buffering"] == true;
                        x.offset_ms = s["offsetMs"].as_i64();
                    }
                }
            }
            "queue" => {
                let at = self.clock.at(now);
                self.queue(&m["queue"], at);
                self.resume_at(None);
                let reason = text(&m["queue"]["reason"]);
                out.events.extend(self.action(&m["by"], &reason));
            }
            "state" => {
                out.events
                    .extend(self.action(&m["by"], &text(&m["reason"])));
            }
            "command" => {
                let c = &m["command"];
                let command = Command {
                    playlist_item_id: text(&c["playlistItemId"]),
                    command: text(&c["command"]),
                    position_ms: c["positionMs"].as_f64().unwrap_or(0.0),
                    when: c["when"].as_f64().unwrap_or(0.0),
                };
                // The relay forgets offsets at a command.
                self.offset_sent = None;
                self.state.timeline = (command.command != "Stop").then(|| Timeline {
                    playlist_item_id: command.playlist_item_id.clone(),
                    position_ms: command.position_ms,
                    when: command.when,
                    playing: command.command == "Unpause",
                });
                out.events.push(Event::Command(command));
            }
            "chat" => {
                let chat = self.chat_of(&m["message"]);
                // The relay passing on this member's own message sends it.
                let own = self
                    .state
                    .chat
                    .iter()
                    .position(|c| chat.you && c.sending && c.text == chat.text);
                match own {
                    Some(at) => self.state.chat[at] = chat.clone(),
                    None => self.state.chat.push(chat.clone()),
                }
                self.trim_chat();
                if !chat.you {
                    self.state.unread += 1;
                }
                out.events.push(Event::Chat(chat));
            }
            "react" => {
                let emoji = m["emoji"]
                    .as_str()
                    .and_then(|s| self.keys.unseal::<String>(s));
                if let Some(emoji) = emoji {
                    let name = self.named(&text(&m["from"]));
                    out.events.push(Event::React { name, emoji });
                }
            }
            "lock" => {
                self.state.lock_control = m["lock"]["control"] == true;
                self.state.lock_joins = m["lock"]["joins"] == true;
            }
            "host" => self.host_ticket = m["ticket"].as_str().map(str::to_owned),
            "error" => self.refused(&text(&m["code"]), &mut out),
            "closed" => out.ended = Some(ending(&text(&m["reason"])).to_owned()),
            _ => {}
        }
        out
    }

    fn refused(&mut self, code: &str, out: &mut Outcome) {
        // A rejoin after the relay restarted brings the party back from its
        // ticket.
        if code == "not-found" && !self.resuming && self.ticket.is_some() && self.resume.is_some() {
            self.resuming = true;
            out.send.push(self.hello());
            return;
        }
        if code == "not-found" && !self.welcomed {
            out.ended = Some("No party has that code.".into());
            return;
        }
        // These turn down one request; the rest turn down the member.
        if self.welcomed && matches!(code, "control" | "rate" | "invalid") {
            out.events.push(Event::Notice(refusal(code)));
            return;
        }
        out.ended = Some(refusal(code).into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session(creating: bool) -> Session {
        let identity = Identity {
            name: "Ann".into(),
            server: "https://h.tv/jellyfin".into(),
            token: Some("t".into()),
        };
        let invite = Invite {
            relay: "https://h.tv".into(),
            code: "ABCDE12345".into(),
        };
        let keys = Keys::of(&invite.code);
        Session::new(invite, keys, identity, creating, Clock::new(1000.0, 0.0))
    }

    fn welcome(s: &mut Session) {
        let name = s.keys.seal(&json!("Bo"));
        let message = json!({"t": "welcome", "you": "me", "seat": "s", "ticket": "k",
            "state": "Idle", "lock": {"control": false, "joins": false}, "chat": [],
            "members": [
                {"id": "me", "name": s.keys.seal(&json!("Ann")), "host": false},
                {"id": "b", "name": name, "host": true}]});
        s.receive(&message, 0.0);
    }

    #[test]
    fn the_starter_creates_and_later_rejoins_its_seat() {
        let mut s = session(true);
        let hello = s.hello();
        assert_eq!(hello["t"], "create");
        assert_eq!(hello["code"], "ABCDE12345", "the relay is this server");
        welcome(&mut s);
        assert_eq!(s.state.status, Status::Live);
        assert_eq!(s.state.members[1].name, "Bo");
        assert_eq!(
            (s.hello()["t"].as_str(), s.hello()["seat"].as_str()),
            (Some("join"), Some("s"))
        );
    }

    #[test]
    fn a_queue_and_commands_move_the_timeline() {
        let mut s = session(false);
        welcome(&mut s);
        let item = PartyItem {
            id: "1".into(),
            kind: "Episode".into(),
            name: "Pilot".into(),
            series_name: Some("Show".into()),
            season: Some(1),
            episode: Some(2),
            ..Default::default()
        };
        let entry = s.entry(&item).unwrap_or_default();
        let out = s.receive(
            &json!({"t": "queue", "by": "b", "queue": {"reason": "NewPlaylist",
                "playlist": [{"playlistItemId": "p", "ref": entry["ref"], "runtimeMs": 9}],
                "playingIndex": 0, "startPositionMs": 5000, "isPlaying": false}}),
            10.0,
        );
        assert_eq!(
            out.events,
            [Event::Action {
                name: "Bo".into(),
                what: "{name} started {title}",
                detail: "Show · S1 E2 · Pilot".into()
            }]
        );
        s.receive(
            &json!({"t": "command", "command": {"playlistItemId": "p", "command": "Unpause",
                "positionMs": 5000, "when": 2000}}),
            20.0,
        );
        let timeline = s.state.timeline.clone().unwrap_or_default();
        assert_eq!(timeline.position_at(3000.0), 6000.0);
    }

    #[test]
    fn chat_shows_at_once_and_refusals_are_told_apart() {
        let mut s = session(false);
        welcome(&mut s);
        assert!(s.chat("  hi ").is_some());
        assert!(s.state.chat[0].sending);
        let sealed = s.keys.seal(&json!("hi"));
        s.receive(
            &json!({"t": "chat", "message": {"from": "me", "text": sealed, "at": 5}}),
            0.0,
        );
        assert_eq!(
            (s.state.chat.len(), s.state.chat[0].sending, s.state.unread),
            (1, false, 0)
        );
        let out = s.receive(&json!({"t": "error", "code": "control"}), 0.0);
        assert_eq!(
            out.events,
            [Event::Notice("Only the host controls playback.")]
        );
        let out = s.receive(&json!({"t": "closed", "reason": "removed"}), 0.0);
        assert_eq!(
            out.ended.as_deref(),
            Some("The host removed you from the party.")
        );
    }

    #[test]
    fn the_quickest_round_trip_sets_the_clock() {
        let mut clock = Clock::new(0.0, 0.0);
        clock.add(0.0, 1010.0, 1010.0, 20.0);
        clock.add(100.0, 1200.0, 1200.0, 300.0);
        assert_eq!((clock.rtt, clock.at(0.0)), (20.0, 1000.0));
        let item = |name: &str| json!({"filename": name, "releaseGroup": "g", "resolution": "4k"});
        let wanted = Wanted {
            filename: Some("b".into()),
            ..Default::default()
        };
        assert_eq!(
            matching_version(&[item("a"), item("b")], Some(&wanted)),
            Some(1)
        );
        assert_eq!(matching_version(&[], Some(&wanted)), None);
    }
}
