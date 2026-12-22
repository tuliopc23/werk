//! The watch party this TV is in, at most one, and the player bound to it.
//! It lives on the UI thread. The web app's `lib/party/{party,follow,actions}.ts`.

use std::cell::RefCell;
use std::collections::HashSet;

use serde_json::{Value, json};
use werk_app::load::{Loader, Msg};
use werk_app::party::{Link, Wire, now_ms};
use werk_core::i18n::current::{tr, tr1, trn};
use werk_core::jellyfin::Client;
use werk_core::party::codes::{Invite, Keys, relay_base};
use werk_core::party::follow::{Act, Follower, Player};
use werk_core::party::session::{
    Clock, Event, Identity, PartyItem, QUEUE, Session, State, Status, Wanted, matching_version,
};

use crate::settings;

/// The title of the party's this device plays.
#[derive(Debug, Clone)]
struct Binding {
    playlist_item_id: String,
    item_id: String,
    binge_group: Option<String>,
}

#[derive(Default)]
struct Hub {
    session: Option<Session>,
    link: Option<Link>,
    binding: Option<Binding>,
    /// Items this member left the player for.
    away: HashSet<String>,
    opening: Option<String>,
    follower: Option<Follower>,
    /// What the follower has yet to tell the player.
    acts: Vec<Act>,
}

thread_local! {
    static HUB: RefCell<Hub> = RefCell::default();
}

fn with<T>(f: impl FnOnce(&mut Hub) -> T) -> T {
    HUB.with(|hub| f(&mut hub.borrow_mut()))
}

/// What the shell has to do about the party.
#[derive(Debug)]
pub enum Effect {
    Toast(String),
    /// The party plays something this device has yet to open.
    Find {
        playlist_item_id: String,
        item: Box<PartyItem>,
        binge_group: Option<String>,
    },
    /// The party stopped: the player that followed it closes.
    Close(String),
}

pub fn state() -> Option<State> {
    with(|h| h.session.as_ref().map(|s| s.state.clone()))
}

pub fn invite() -> Option<Invite> {
    with(|h| h.session.as_ref().map(|s| s.invite.clone()))
}

/// Whether pressing play should play for everyone.
pub fn live() -> bool {
    with(|h| {
        h.session
            .as_ref()
            .is_some_and(|s| s.state.status == Status::Live)
    })
}

/// Who this member is to a relay.
pub fn identity(client: &Client, name: &str) -> Identity {
    Identity {
        name: if name.is_empty() {
            tr("Someone")
        } else {
            name.to_owned()
        },
        server: relay_base(&client.base).unwrap_or_else(|| client.base.clone()),
        token: client.token.clone(),
    }
}

/// Starts or joins a party. The keys are slow to derive, so they arrive made.
pub fn enter(loader: &Loader, invite: Invite, keys: Keys, identity: Identity, creating: bool) {
    leave();
    let link = loader.party(&invite.relay);
    let wall = jiff::Timestamp::now().as_millisecond() as f64;
    let session = Session::new(invite, keys, identity, creating, Clock::new(wall, now_ms()));
    with(|h| {
        h.session = Some(session);
        h.link = Some(link);
    });
}

impl Hub {
    fn send(&self, message: Value) {
        if let Some(link) = &self.link {
            link.send(message);
        }
    }

    fn request(&self, request: Value) {
        self.send(json!({"t": "request", "request": request}));
    }

    fn end(&mut self) -> Vec<Effect> {
        self.session = None;
        self.link = None;
        self.follower = None;
        self.acts.clear();
        self.away.clear();
        self.opening = None;
        self.binding
            .take()
            .map(|b| Effect::Close(b.item_id))
            .into_iter()
            .collect()
    }

    /// Opens what the party plays, and lets go of what it stopped.
    fn follow(&mut self) -> Vec<Effect> {
        let Some(session) = &self.session else {
            return Vec::new();
        };
        if session.state.status != Status::Live {
            return Vec::new();
        }
        let Some(entry) = session.state.playing() else {
            self.follower = None;
            return self
                .binding
                .take()
                .map(|b| Effect::Close(b.item_id))
                .into_iter()
                .collect();
        };
        let id = entry.playlist_item_id.clone();
        let bound = self.binding.as_ref().map(|b| &b.playlist_item_id);
        if bound == Some(&id) || self.away.contains(&id) || self.opening.as_ref() == Some(&id) {
            return Vec::new();
        }
        let Some(item) = entry.item.clone().map(Box::new) else {
            return self.sit_out(
                &id,
                tr("This device couldn't read what the party is playing."),
            );
        };
        self.opening = Some(id.clone());
        vec![Effect::Find {
            playlist_item_id: id,
            item,
            binge_group: self.binding.as_ref().and_then(|b| b.binge_group.clone()),
        }]
    }

    fn sit_out(&mut self, playlist_item_id: &str, why: String) -> Vec<Effect> {
        self.away.insert(playlist_item_id.to_owned());
        self.request(json!({"type": "IgnoreWait", "ignoreWait": true}));
        vec![Effect::Toast(why)]
    }
}

/// What the relay's socket did.
pub fn wire(wire: Wire, show_messages: bool, show_reactions: bool) -> Vec<Effect> {
    with(|h| {
        let Some(session) = &mut h.session else {
            return Vec::new();
        };
        let message = match wire {
            Wire::Open => {
                let hello = session.hello();
                h.send(hello);
                return Vec::new();
            }
            Wire::Closed => {
                if session.welcomed() {
                    session.disconnected();
                    return Vec::new();
                }
                let relay = session.invite.relay.clone();
                let mut effects = h.end();
                effects.push(Effect::Toast(tr1(
                    "Couldn't reach {relay}.",
                    "relay",
                    &relay,
                )));
                return effects;
            }
            Wire::Heard(message) => message,
        };
        let now = now_ms();
        let outcome = session.receive(&message, now);
        let relay_now = session.clock.at(now);
        let mut effects = Vec::new();
        for event in outcome.events {
            match event {
                Event::Command(command) => {
                    if let Some(follower) = &mut h.follower {
                        let acts = follower.command(&command, now, relay_now);
                        h.acts.extend(acts);
                    }
                }
                Event::Chat(chat) if !chat.you && show_messages => {
                    effects.push(Effect::Toast(format!("{}: {}", chat.name, chat.text)));
                }
                Event::React { name, emoji } if show_reactions => {
                    effects.push(Effect::Toast(format!("{emoji} {name}")));
                }
                Event::Joined(name) => {
                    effects.push(Effect::Toast(tr1("{name} joined the party", "name", &name)))
                }
                Event::Left(name) => {
                    effects.push(Effect::Toast(tr1("{name} left the party", "name", &name)));
                }
                Event::Action { name, what, detail } => effects.push(Effect::Toast(trn(
                    what,
                    &[("name", &name), ("to", &detail), ("title", &detail)],
                ))),
                Event::Notice(text) => effects.push(Effect::Toast(tr(text))),
                Event::Chat(_) | Event::React { .. } => {}
            }
        }
        for message in outcome.send {
            h.send(message);
        }
        if let Some(why) = outcome.ended {
            effects.extend(h.end());
            effects.push(Effect::Toast(tr(&why)));
            return effects;
        }
        effects.extend(h.follow());
        effects
    })
}

/// The shell found the party's title on this server, or couldn't: what to
/// open, at where.
pub fn found(
    playlist_item_id: &str,
    found: Result<(String, String), String>,
) -> (Vec<Effect>, Option<(String, String, i64)>) {
    with(|h| {
        h.opening = None;
        let Some(session) = &h.session else {
            return (Vec::new(), None);
        };
        // The party may have moved on while it was looked for.
        if session
            .state
            .playing()
            .is_none_or(|e| e.playlist_item_id != playlist_item_id)
        {
            return (h.follow(), None);
        }
        let start = session
            .state
            .timeline
            .as_ref()
            .map_or(0.0, |t| t.position_at(session.clock.at(now_ms())));
        match found {
            Err(why) => (h.sit_out(playlist_item_id, why), None),
            Ok((item_id, version)) => {
                h.binding = Some(Binding {
                    playlist_item_id: playlist_item_id.to_owned(),
                    item_id: item_id.clone(),
                    binge_group: None,
                });
                h.follower = None;
                (Vec::new(), Some((item_id, version, start as i64)))
            }
        }
    })
}

/// This server's copy of what the party plays: by its id, else by its name.
async fn find_item(client: &Client, item: &PartyItem) -> Option<Value> {
    let user = client.user();
    let asked = [("userId", user.clone())];
    for id in [Some(&item.id), item.shared_id.as_ref()]
        .into_iter()
        .flatten()
    {
        if let Ok(found) = client.get::<Value>(&format!("/Items/{id}"), &asked).await
            && found["Id"].is_string()
        {
            return Some(found);
        }
    }
    let episode = item.kind == "Episode";
    let name = if episode {
        item.series_name.as_ref()?
    } else {
        &item.name
    };
    let query = [
        ("userId", user.clone()),
        ("SearchTerm", name.clone()),
        ("Recursive", "true".into()),
        (
            "IncludeItemTypes",
            if episode { "Series" } else { "Movie" }.into(),
        ),
        ("Limit", "10".into()),
    ];
    let answer = client.get::<Value>("/Items", &query).await.ok()?;
    let found = answer["Items"].as_array()?.iter().find(|i| {
        let named = i["Name"]
            .as_str()
            .is_some_and(|n| n.to_lowercase() == name.to_lowercase());
        let year = i["ProductionYear"].as_i64();
        named && (episode || item.year.zip(year).is_none_or(|(a, b)| a == b))
    })?;
    if !episode {
        return Some(found.clone());
    }
    let show = found["Id"].as_str()?;
    let episodes = client
        .get::<Value>(&format!("/Shows/{show}/Episodes"), &asked)
        .await
        .ok()?;
    episodes["Items"].as_array()?.iter().find_map(|e| {
        let same = e["ParentIndexNumber"].as_i64() == item.season
            && e["IndexNumber"].as_i64() == item.episode;
        same.then(|| e.clone())
    })
}

async fn playable(client: &Client, id: &str) -> Vec<Value> {
    let body = json!({"UserId": client.user()});
    let info = client
        .post::<Value>(&format!("/Items/{id}/PlaybackInfo"), &body)
        .await
        .unwrap_or_default();
    info["MediaSources"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|s| s["Type"] != "Placeholder")
        .cloned()
        .collect()
}

/// Looks up the party's title and picks this member's version of it.
pub async fn lookup(
    client: Client,
    playlist_item_id: String,
    item: Box<PartyItem>,
    binge_group: Option<String>,
) -> Msg {
    let title = item.title();
    let found = async {
        let local = find_item(&client, &item)
            .await
            .ok_or_else(|| tr1("{title} isn't on your server.", "title", &title))?;
        let id = local["Id"].as_str().unwrap_or_default().to_owned();
        let sources = playable(&client, &id).await;
        let about: Vec<Value> = sources.iter().map(|s| s["aiostreams"].clone()).collect();
        // The party's file or release, else one like the last played.
        let exact = item
            .version
            .as_ref()
            .filter(|w| w.filename.is_some() || w.release_group.is_some());
        let same_group = || {
            let group = binge_group.as_deref()?;
            about.iter().position(|a| a["bingeGroup"] == group)
        };
        let pick = match matching_version(&about, exact) {
            Some(0) if exact.is_none() => same_group().or(Some(0)),
            other => other,
        };
        let version = pick
            .and_then(|i| sources.get(i))
            .and_then(|s| s["Id"].as_str())
            .ok_or_else(|| tr1("No version of {title} plays here.", "title", &title))?;
        Ok((id, version.to_owned()))
    }
    .await;
    Msg::PartyFound {
        playlist_item_id,
        found,
    }
}

fn party_item(item: &Value, source: Option<&Value>) -> PartyItem {
    let text = |v: &Value| v.as_str().map(str::to_owned);
    let ticks = source
        .and_then(|s| s["RunTimeTicks"].as_i64())
        .or_else(|| item["RunTimeTicks"].as_i64());
    PartyItem {
        id: text(&item["Id"]).unwrap_or_default(),
        shared_id: text(&item["aiostreams"]["sharedId"]),
        kind: text(&item["Type"]).unwrap_or_else(|| "Movie".into()),
        name: text(&item["Name"]).unwrap_or_default(),
        year: item["ProductionYear"].as_i64(),
        series_name: text(&item["SeriesName"]),
        season: item["ParentIndexNumber"].as_i64(),
        episode: item["IndexNumber"].as_i64(),
        runtime_ms: ticks.map(|t| t / 10_000),
        version: source.map(|s| &s["aiostreams"]).map(|a| Wanted {
            filename: text(&a["filename"]),
            size: a["size"].as_i64(),
            release_group: text(&a["releaseGroup"]),
            resolution: text(&a["resolution"]),
        }),
    }
}

/// What starting `id` for the party plays: it, and the episodes after it.
pub async fn items_for(client: Client, id: String, version: Option<String>) -> Vec<PartyItem> {
    let user = client.user();
    let Ok(found) = client.title(&id).await else {
        return Vec::new();
    };
    let item = serde_json::to_value(found).unwrap_or_default();
    let source = match &version {
        Some(version) => playable(&client, &id)
            .await
            .into_iter()
            .find(|s| s["Id"] == version.as_str()),
        None => None,
    };
    let mut all = vec![party_item(&item, source.as_ref())];
    let asked = [("userId", user)];
    if let Some(show) = item["SeriesId"]
        .as_str()
        .filter(|_| item["Type"] == "Episode")
        && let Ok(episodes) = client
            .get::<Value>(&format!("/Shows/{show}/Episodes"), &asked)
            .await
    {
        let after = episodes["Items"]
            .as_array()
            .into_iter()
            .flatten()
            .skip_while(|e| e["Id"] != id.as_str())
            .skip(1)
            .take(QUEUE - 1);
        all.extend(after.map(|e| party_item(e, None)));
    }
    all
}

/// Starts these for everyone, from `start_ms`.
pub fn play(items: &[PartyItem], start_ms: i64) {
    with(|h| {
        let Some(session) = &h.session else {
            return;
        };
        let entries: Vec<Value> = items.iter().filter_map(|i| session.entry(i)).collect();
        if !entries.is_empty() {
            h.request(json!({"type": "Play", "items": entries, "index": 0, "startMs": start_ms}));
        }
    });
}

pub fn request(request: Value) {
    with(|h| h.request(request));
}

pub fn leave() -> Vec<Effect> {
    with(|h| {
        if h.session.is_none() {
            return Vec::new();
        }
        h.send(json!({"t": "leave"}));
        h.end()
    })
}

pub fn react(emoji: &str) {
    with(|h| {
        if let Some(message) = h.session.as_ref().and_then(|s| s.react(emoji)) {
            h.send(message);
        }
    });
}

pub fn kick(member: &str) {
    with(|h| h.send(json!({"t": "kick", "member": member})));
}

/// Only the host's say counts: who controls playback, and who may join.
pub fn lock(control: Option<bool>, joins: Option<bool>) {
    let mut message = json!({"t": "lock"});
    if let Some(control) = control {
        message["control"] = json!(control);
    }
    if let Some(joins) = joins {
        message["joins"] = json!(joins);
    }
    with(|h| h.send(message));
}

pub fn mark_read() {
    with(|h| {
        if let Some(session) = &mut h.session {
            session.state.unread = 0;
        }
    });
}

/// The party's entry the player of `item_id` plays, while the party plays it.
pub fn bound(item_id: &str) -> Option<String> {
    with(|h| {
        let binding = h.binding.as_ref().filter(|b| b.item_id == item_id)?;
        let playing = h.session.as_ref()?.state.playing()?;
        (playing.playlist_item_id == binding.playlist_item_id)
            .then(|| binding.playlist_item_id.clone())
    })
}

/// The member left the player, staying in the party.
pub fn left_player(item_id: &str) {
    let Some(playing) = bound(item_id) else {
        return;
    };
    with(|h| {
        h.away.insert(playing);
        h.binding = None;
        h.follower = None;
        h.acts.clear();
        h.request(json!({"type": "IgnoreWait", "ignoreWait": true}));
    });
}

/// Whether the member sat out what the party plays now.
pub fn away() -> bool {
    with(|h| {
        h.session
            .as_ref()
            .and_then(|s| s.state.playing())
            .is_some_and(|e| h.away.contains(&e.playlist_item_id))
    })
}

pub fn rejoin() -> Vec<Effect> {
    with(|h| {
        let playing = h.session.as_ref().and_then(|s| s.state.playing());
        if let Some(id) = playing.map(|e| e.playlist_item_id.clone())
            && h.away.remove(&id)
        {
            return h.follow();
        }
        Vec::new()
    })
}

/// Keeps the player of `item_id` on the party's timeline: what it has to do
/// now. Called every frame.
pub fn drive(item_id: &str, player: Player, speed_sync: bool) -> Vec<Act> {
    let Some(playing) = bound(item_id) else {
        return Vec::new();
    };
    with(|h| {
        let now = now_ms();
        let Some(session) = &mut h.session else {
            return Vec::new();
        };
        if h.follower
            .as_ref()
            .is_none_or(|f| f.playlist_item_id != playing)
        {
            h.follower = Some(Follower::new(&playing, speed_sync, player, now));
        }
        let Some(follower) = &mut h.follower else {
            return Vec::new();
        };
        follower.nudges = speed_sync;
        let live = session.state.status == Status::Live;
        let relay_now = session.clock.at(now);
        let mut acts = std::mem::take(&mut h.acts);
        acts.extend(follower.tick(
            player,
            session.state.timeline.as_ref(),
            live,
            now,
            relay_now,
        ));
        let mut out = Vec::new();
        let mut say = Vec::new();
        for act in acts {
            match act {
                Act::Request(request) => say.push(json!({"t": "request", "request": request})),
                Act::Offset(behind) => say.extend(session.offset(behind)),
                Act::ResumeAt(position) => session.resume_at(Some(position)),
                Act::PlayOn { position_ms, when } => {
                    if let Some(timeline) = &mut session.state.timeline {
                        timeline.position_ms = position_ms;
                        timeline.when = when;
                        timeline.playing = true;
                    }
                }
                act => out.push(act),
            }
        }
        for message in say {
            h.send(message);
        }
        out
    })
}

/// Whether drift may be taken up by speed: the TV's player has no dependable
/// speed control.
pub fn speed_sync(store: &werk_storage::WerkStorage, user: &str) -> bool {
    crate::device() == werk_media::Device::Any
        && settings::get(store, user, "partySpeedSync") != "false"
}
