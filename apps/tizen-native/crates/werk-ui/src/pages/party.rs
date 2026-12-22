//! The watch party: starting or joining one, then the party itself. The web
//! app's `features/party`. A TV sends reactions; typing is the phone's.

use std::time::{Duration, Instant};

use serde_json::{Value, json};
use werk_app::action::{Action, TextKind};
use werk_app::load::Loader;
use werk_app::screen::{Block, Button, Line, Screen, Tail};
use werk_core::i18n::current::{tr, tr1, trn, trp};
use werk_core::jellyfin::Client;
use werk_core::party::codes::{
    DEFAULT_RELAY, Invite, Keys, format_code, new_code, parse_invite, relay_base,
};
use werk_core::party::session::{Member, PartyItem, State, Status};

use super::block::{Cx, Page};
use crate::party;
use crate::settings;

const EVERY: Duration = Duration::from_millis(500);
/// How often the parties on this server are asked for.
const LIST_EVERY: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, PartialEq)]
struct Relay {
    base: String,
    /// Lets in people from other servers.
    open: bool,
    own: bool,
}

impl Relay {
    fn label(&self) -> String {
        if self.own {
            tr("This server")
        } else {
            host(&self.base)
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
struct Listed {
    code: String,
    host: String,
    members: i64,
}

#[derive(Debug, Clone, PartialEq)]
struct Preview {
    host: String,
    others: Vec<String>,
    full: bool,
    /// Title, where it is, and whether paused.
    playing: Option<(String, i64, bool)>,
}

fn host(relay: &str) -> String {
    url::Url::parse(relay)
        .ok()
        .and_then(|u| {
            let host = u.host_str()?.to_owned();
            Some(
                u.port()
                    .map_or_else(|| host.clone(), |p| format!("{host}:{p}")),
            )
        })
        .unwrap_or_else(|| relay.to_owned())
}

/// The relays a party can start on: this server's, then the one it suggests.
fn relays(info: &Value, base: &str) -> Vec<Relay> {
    let own = relay_base(base);
    let about = &info["aiostreams"];
    let parties = &about["parties"];
    let has = about["features"]
        .as_array()
        .is_some_and(|f| f.iter().any(|f| f == "parties"));
    let mut relays = Vec::new();
    if let Some(own) = own.as_ref().filter(|_| has) {
        relays.push(Relay {
            base: own.clone(),
            open: parties["relay"] != "off",
            own: true,
        });
    }
    // A server with no party info gets the public relay; one that sends none
    // means none.
    let fallback = if parties.is_object() {
        parties["defaultRelay"].as_str()
    } else {
        Some(DEFAULT_RELAY)
    };
    if let Some(suggested) = fallback.and_then(relay_base)
        && Some(&suggested) != own.as_ref()
    {
        relays.push(Relay {
            base: suggested,
            open: true,
            own: false,
        });
    }
    relays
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

/// Up to three names, the rest counted.
fn names(all: &[String]) -> String {
    let mut shown: Vec<String> = all.iter().take(3).cloned().collect();
    if all.len() > 3 {
        shown.truncate(2);
        shown.push(trp("# more", "count", (all.len() - 2) as i64));
    }
    shown.join(", ")
}

async fn keys(code: String) -> Option<Keys> {
    tokio::task::spawn_blocking(move || Keys::of(&code))
        .await
        .ok()
}

async fn peek(invite: Invite, token: Option<String>) -> Result<Preview, String> {
    let relay = host(&invite.relay);
    let keys = keys(invite.code.clone()).await.ok_or_else(String::new)?;
    let mut message = json!({"t": "peek", "v": 1, "party": keys.id});
    if let Some(token) = token {
        message["token"] = json!(token);
    }
    let answer = werk_app::party::ask(&invite.relay, message)
        .await
        .ok_or_else(|| tr1("Couldn't reach {relay}.", "relay", &relay))?;
    match answer["t"].as_str() {
        Some("preview") => {}
        Some("error") if answer["code"] == "not-found" => {
            return Err(tr1("No party has that code on {relay}.", "relay", &relay));
        }
        Some("error") => {
            let code = answer["code"].as_str().unwrap_or_default();
            return Err(tr(werk_core::party::session::refusal(code)));
        }
        _ => return Err(tr1("{relay} didn't answer.", "relay", &relay)),
    }
    let preview = &answer["preview"];
    let name = |v: &Value| {
        v.as_str()
            .and_then(|s| keys.unseal::<String>(s))
            .unwrap_or_else(|| tr("Someone"))
    };
    let members = preview["members"].as_array().cloned().unwrap_or_default();
    let owner = members.iter().position(|m| m["host"] == true);
    let playing = preview["playing"]["ref"].as_str().map(|sealed| {
        let title = keys
            .unseal::<PartyItem>(sealed)
            .map_or_else(|| tr("Something this device cannot read"), |i| i.title());
        let position = preview["playing"]["positionMs"].as_f64().unwrap_or(0.0);
        (title, position as i64, preview["state"] == "Paused")
    });
    Ok(Preview {
        host: owner.map_or_else(|| tr("Someone"), |i| name(&members[i]["name"])),
        others: members
            .iter()
            .enumerate()
            .filter(|(i, _)| Some(*i) != owner)
            .map(|(_, m)| name(&m["name"]))
            .collect(),
        full: preview["full"] == true,
        playing,
    })
}

async fn listed(client: Client, own: String) -> Vec<Listed> {
    let Some(token) = client.token.clone() else {
        return Vec::new();
    };
    let answer = client
        .http()
        .get(format!("{own}/party/v1/parties"))
        .header("Authorization", format!("MediaBrowser Token=\"{token}\""))
        .send()
        .await;
    let Ok(answer) = answer else {
        return Vec::new();
    };
    let Ok(answer) = answer.json::<Value>().await else {
        return Vec::new();
    };
    answer["parties"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| {
            Some(Listed {
                code: p["code"].as_str()?.to_owned(),
                host: p["host"].as_str().unwrap_or_default().to_owned(),
                members: p["members"].as_i64().unwrap_or(1),
            })
        })
        .collect()
}

pub struct PartyPage {
    /// A title that starting a party plays for everyone, and from where.
    item_id: Option<String>,
    start_ms: i64,
    title: String,
    name: String,
    relays: Vec<Relay>,
    picked: usize,
    other: String,
    code: String,
    household: Vec<Listed>,
    listed_at: Option<Instant>,
    /// The invite being looked at before joining, and what was found.
    looking: Option<Invite>,
    found: Option<Result<Preview, String>>,
    /// Starting or joining, and what is waiting for the party to let in.
    entering: bool,
    play_on_entry: bool,
    done: Option<Action>,
}

impl PartyPage {
    pub fn new(item_id: Option<&str>, start_ms: i64) -> Self {
        PartyPage {
            item_id: item_id.map(str::to_owned),
            start_ms,
            title: String::new(),
            name: String::new(),
            relays: Vec::new(),
            picked: 0,
            other: String::new(),
            code: String::new(),
            household: Vec::new(),
            listed_at: None,
            looking: None,
            found: None,
            entering: false,
            play_on_entry: false,
            done: None,
        }
    }

    fn relay(&self) -> Option<String> {
        match self.relays.get(self.picked) {
            Some(relay) => Some(relay.base.clone()),
            None => relay_base(&self.other),
        }
    }

    fn enter(&mut self, cx: &mut Cx<Self>, invite: Invite, creating: bool) {
        if self.entering {
            return;
        }
        self.entering = true;
        self.play_on_entry = creating && self.item_id.is_some();
        let code = invite.code.clone();
        cx.load(keys(code), move |p, cx, keys| {
            let Some(keys) = keys else {
                p.entering = false;
                return;
            };
            let identity = party::identity(cx.client(), &p.name);
            party::enter(cx.loader, invite, keys, identity, creating);
            p.looking = None;
        });
    }

    /// The party let this member in: play what it was started with.
    fn entered(&mut self, cx: &mut Cx<Self>) {
        if !self.entering || !party::live() {
            return;
        }
        self.entering = false;
        let Some(item) = self.item_id.clone().filter(|_| self.play_on_entry) else {
            return;
        };
        self.play_on_entry = false;
        let client = cx.client().clone();
        let start = self.start_ms;
        cx.load(party::items_for(client, item, None), move |p, _, items| {
            party::play(&items, start);
            p.done = Some(Action::Back);
        });
    }

    fn look(&mut self, cx: &mut Cx<Self>, invite: Invite) {
        self.looking = Some(invite.clone());
        self.found = None;
        let identity = party::identity(cx.client(), &self.name);
        let on_relay = invite.relay == identity.server
            || identity.server.starts_with(&format!("{}/", invite.relay));
        let token = identity.token.filter(|_| on_relay);
        cx.load(peek(invite, token), |p, cx, found| {
            if found.as_ref().is_ok_and(|f| !f.full) {
                cx.focus("join-found");
            }
            p.found = Some(found);
        });
    }

    fn list(&mut self, cx: &mut Cx<Self>) {
        let now = werk_app::clock::now();
        let Some(own) = self.relays.iter().find(|r| r.own) else {
            return;
        };
        if party::state().is_some() || self.listed_at.is_some_and(|at| now < at + LIST_EVERY) {
            return;
        }
        self.listed_at = Some(now);
        let (client, own) = (cx.client().clone(), own.base.clone());
        cx.load(listed(client, own), |p, _, all| p.household = all);
    }

    fn outside(&self, screen: &mut Screen) {
        let blocks = &mut screen.blocks;
        blocks.push(Block::Title(tr("Watch together")));
        blocks.push(Block::Heading(tr("Start a party")));
        if !self.title.is_empty() {
            blocks.push(Block::Text(tr1(
                "Plays {title} for everyone who joins.",
                "title",
                &self.title,
            )));
        }
        let pick = |i: usize, title: String, help: &str| {
            let tail = if i == self.picked {
                Tail::Check
            } else {
                Tail::None
            };
            Line::new(format!("relay:{i}"), title)
                .detail(tr(help))
                .tail(tail)
        };
        let mut lines: Vec<Line> = self
            .relays
            .iter()
            .enumerate()
            .map(|(i, r)| {
                let help = if r.open {
                    "Anyone with the invite can join, from any server."
                } else {
                    "Only people signed in to this server can join."
                };
                pick(i, r.label(), help)
            })
            .collect();
        lines.push(pick(
            self.relays.len(),
            tr("Another relay"),
            "A relay someone else runs, for people on other servers.",
        ));
        blocks.push(Block::Lines(lines));
        if self.picked >= self.relays.len() {
            blocks.push(Block::Field {
                id: "other".into(),
                label: tr("Relay address"),
                value: self.other.clone(),
                secret: false,
            });
        }
        blocks.push(Block::Buttons(vec![
            Button::new("start", tr("Start a party")).primary(),
        ]));
        blocks.push(Block::Heading(tr("Join a party")));
        blocks.push(Block::Field {
            id: "code".into(),
            label: tr("Invite code or link"),
            value: self.code.clone(),
            secret: false,
        });
        blocks.push(Block::Buttons(vec![Button::new("join", tr("Join"))]));
        blocks.push(Block::Text(tr(
            "A code is looked up on the relay picked above.",
        )));
        if !self.household.is_empty() {
            blocks.push(Block::Heading(tr("On this server")));
            blocks.push(Block::Lines(
                self.household
                    .iter()
                    .map(|p| {
                        Line::new(
                            format!("listed:{}", p.code),
                            tr1("{host}'s party", "host", &p.host),
                        )
                        .value(trp("# watching", "count", p.members))
                        .tail(Tail::Chevron)
                    })
                    .collect(),
            ));
        }
    }

    fn preview(&self, invite: &Invite, screen: &mut Screen) {
        let blocks = &mut screen.blocks;
        blocks.push(Block::Title(tr("Join a party")));
        let mut buttons = Vec::new();
        match &self.found {
            None => blocks.push(Block::Text(tr("Looking for the party…"))),
            Some(Err(error)) => {
                blocks.push(Block::Text(error.clone()));
                buttons.push(Button::new("again", tr("Try again")).primary());
            }
            Some(Ok(found)) => {
                blocks.push(Block::Heading(tr1("{host}'s party", "host", &found.host)));
                blocks.push(Block::Text(trn(
                    "{count} watching · on {relay}",
                    &[
                        ("count", &(found.others.len() + 1).to_string()),
                        ("relay", &host(&invite.relay)),
                    ],
                )));
                let playing = match &found.playing {
                    None => tr("Nothing playing yet."),
                    Some((title, at, paused)) => {
                        let text = match (*paused, *at >= 1000) {
                            (true, true) => "Paused on {name}, {at} in",
                            (true, false) => "Paused on {name}",
                            (false, true) => "Watching {name}, {at} in",
                            (false, false) => "Watching {name}",
                        };
                        trn(text, &[("name", title), ("at", &clock(*at))])
                    }
                };
                blocks.push(Block::Text(playing));
                if !found.others.is_empty() {
                    blocks.push(Block::Text(tr1(
                        "With {names}",
                        "names",
                        &names(&found.others),
                    )));
                }
                if party::state().is_some() {
                    blocks.push(Block::Text(tr("Joining leaves the party you're in.")));
                }
                let label = if found.full {
                    "The party is full"
                } else {
                    "Join"
                };
                buttons.push(Button::new("join-found", tr(label)).primary());
            }
        }
        buttons.push(Button::new("not-now", tr("Back")));
        blocks.push(Block::Buttons(buttons));
    }

    fn member_line(member: &Member, host: bool) -> Line {
        let status = if member.away {
            Some(tr("Connection lost"))
        } else if member.buffering {
            Some(tr("Loading"))
        } else {
            member.offset_ms.map(|ms| {
                let seconds = format!("{:.1}", ms.unsigned_abs() as f64 / 1000.0);
                let text = if ms > 0 {
                    "{seconds}s behind"
                } else {
                    "{seconds}s ahead"
                };
                tr1(text, "seconds", &seconds)
            })
        };
        let said: Vec<String> = [member.host.then(|| tr("Host")), status]
            .into_iter()
            .flatten()
            .collect();
        let name = if member.you {
            format!("{} {}", member.name, tr("(you)"))
        } else {
            member.name.clone()
        };
        let line = Line::new(format!("member:{}", member.id), name).detail(if said.is_empty() {
            tr("Watching")
        } else {
            said.join(" · ")
        });
        if host && !member.you {
            line.value(tr("Remove"))
        } else {
            line
        }
    }

    fn inside(&self, loader: &Loader, state: &State, screen: &mut Screen) {
        let store = loader.store();
        let user = loader.client().user();
        let Some(invite) = party::invite() else {
            return;
        };
        let blocks = &mut screen.blocks;
        blocks.push(Block::Title(tr("Watch party")));
        match state.status {
            Status::Joining => blocks.push(Block::Text(tr("Joining the party…"))),
            Status::Reconnecting => blocks.push(Block::Text(tr1(
                "Lost the connection to {relay}. Reconnecting… Your player carries on, and gets back in step once it's back.",
                "relay",
                &host(&invite.relay),
            ))),
            Status::Live => {}
        }
        let playing = state.playing().map(|e| {
            e.item
                .as_ref()
                .map_or_else(|| tr("Something this device cannot read"), PartyItem::title)
        });
        if party::away()
            && let Some(title) = &playing
        {
            blocks.push(Block::Text(tr1(
                "The party is watching {title}",
                "title",
                title,
            )));
            blocks.push(Block::Buttons(vec![
                Button::new("along", tr("Watch along")).primary(),
            ]));
        }
        blocks.push(Block::Heading(tr("Invite")));
        blocks.push(Block::Code(format_code(&invite.code)));
        blocks.push(Block::Text(tr1(
            "on {relay}",
            "relay",
            &host(&invite.relay),
        )));
        blocks.push(Block::Qr(invite.link()));
        blocks.push(Block::Heading(tr("Playing")));
        blocks.push(Block::Text(playing.unwrap_or_else(|| {
            tr("Nothing yet. Anything anyone plays now plays for everyone.")
        })));
        let is_host = state.is_host();
        blocks.push(Block::Heading(tr1(
            "Watching ({watching})",
            "watching",
            &state.members.len().to_string(),
        )));
        blocks.push(Block::Lines(
            state
                .members
                .iter()
                .map(|m| Self::member_line(m, is_host))
                .collect(),
        ));
        let toggle = |id: &str, label: &str, on: bool| Line::new(id, tr(label)).toggle(on);
        if is_host {
            blocks.push(Block::Heading(tr("As the host")));
            blocks.push(Block::Lines(vec![
                toggle(
                    "lock-control",
                    "Only I control playback",
                    state.lock_control,
                ),
                toggle("lock-joins", "Let new people join", !state.lock_joins),
            ]));
        }
        blocks.push(Block::Heading(tr("Over the video")));
        blocks.push(Block::Text(tr(
            "What others send shows over the video for a few seconds. It always stays in the chat.",
        )));
        let on = |key: &str| settings::get(store, &user, key) != "false";
        blocks.push(Block::Lines(vec![
            toggle("partyMessages", "Messages", on("partyMessages")),
            toggle("partyReactions", "Reactions", on("partyReactions")),
        ]));
        blocks.push(Block::Heading(tr("Keeping in step")));
        blocks.push(Block::Lines(vec![
            toggle(
                "partySpeedSync",
                "Change speed to catch up",
                on("partySpeedSync"),
            )
            .detail(tr("Off, the video jumps instead.")),
        ]));
        blocks.push(Block::Heading(tr("Chat")));
        if state.chat.is_empty() {
            blocks.push(Block::Text(tr("What the others say shows here.")));
        } else {
            let last = state.chat.len().saturating_sub(8);
            blocks.push(Block::Lines(
                state.chat[last..]
                    .iter()
                    .enumerate()
                    .map(|(i, m)| {
                        let line = Line::new(format!("chat:{i}"), m.text.clone()).detail(&m.name);
                        if m.sending {
                            line.value(tr("Sending…"))
                        } else {
                            line
                        }
                    })
                    .collect(),
            ));
        }
        let live = state.status == Status::Live;
        let reactions = settings::list(store, &user, "partyReactionSet");
        if live && !reactions.is_empty() {
            blocks.push(Block::Buttons(
                reactions
                    .into_iter()
                    .map(|e| Button::new(format!("react:{e}"), e))
                    .collect(),
            ));
        }
        blocks.push(Block::Buttons(vec![Button::new(
            "leave",
            tr("Leave the party"),
        )]));
    }

    fn flip(&self, cx: &mut Cx<Self>, key: &'static str) {
        let store = cx.loader.store().clone();
        let user = cx.client().user();
        let on = settings::get(&store, &user, key) != "false";
        settings::set(&store, &user, key, if on { "false" } else { "true" });
        let client = cx.client().clone();
        cx.load(settings::save(client, store, key.to_owned()), |_, _, _| {});
    }
}

impl Page for PartyPage {
    fn open(&mut self, cx: &mut Cx<Self>) {
        let base = cx.client().base.clone();
        cx.get(
            "/System/Info/Public",
            Vec::new(),
            |v| v,
            move |p, cx, answer| {
                if let Ok(info) = answer {
                    p.relays = relays(&info, &base);
                    p.list(cx);
                }
            },
        );
        let user = cx.client().user();
        cx.get(
            format!("/Users/{user}"),
            Vec::new(),
            |v| v["Name"].as_str().unwrap_or_default().to_owned(),
            |p, _, answer| p.name = answer.unwrap_or_default(),
        );
        if let Some(item) = &self.item_id {
            let user = cx.client().user();
            cx.get(
                format!("/Items/{item}"),
                vec![("userId", user)],
                |v| {
                    let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
                    let name = text(&v["Name"]);
                    match v["SeriesName"].as_str() {
                        Some(series) => format!("{series} · {name}"),
                        None => name,
                    }
                },
                |p, _, answer| p.title = answer.unwrap_or_default(),
            );
        }
        party::mark_read();
    }

    fn screen(&self, loader: &Loader) -> Screen {
        let mut screen = Screen {
            narrow: true,
            ..Default::default()
        };
        match (&self.looking, party::state()) {
            (Some(invite), _) => self.preview(invite, &mut screen),
            (None, Some(state)) => self.inside(loader, &state, &mut screen),
            (None, None) => self.outside(&mut screen),
        }
        screen
    }

    fn activate(&mut self, cx: &mut Cx<Self>, id: &str) -> Option<Action> {
        if let Some(i) = id.strip_prefix("relay:") {
            self.picked = i.parse().unwrap_or(0);
        } else if let Some(code) = id.strip_prefix("listed:") {
            let own = self.relays.iter().find(|r| r.own)?;
            let invite = Invite {
                relay: own.base.clone(),
                code: code.to_owned(),
            };
            self.look(cx, invite);
        } else if let Some(emoji) = id.strip_prefix("react:") {
            party::react(emoji);
        } else if let Some(member) = id.strip_prefix("member:") {
            let state = party::state()?;
            let other = state.members.iter().find(|m| m.id == member && !m.you)?;
            if state.is_host() {
                let label = tr1("Remove {name}", "name", &other.name);
                cx.menu(
                    other.name.clone(),
                    vec![Line::new(format!("kick:{member}"), label)],
                );
            }
        } else if let Some(member) = id.strip_prefix("kick:") {
            party::kick(member);
        } else {
            match id {
                "other" => cx.edit(id, self.other.clone(), TextKind::Url),
                "code" => cx.edit(id, self.code.clone(), TextKind::Text),
                "start" => {
                    let Some(relay) = self.relay() else {
                        return Some(Action::Toast(tr("Enter the address of a relay")));
                    };
                    let invite = Invite {
                        relay,
                        code: new_code(),
                    };
                    self.enter(cx, invite, true);
                }
                "join" => {
                    let Some(invite) = parse_invite(&self.code, self.relay().as_deref()) else {
                        return Some(Action::Toast(tr(
                            "Enter an invite link, or a code and its relay",
                        )));
                    };
                    self.look(cx, invite);
                }
                "again" => {
                    if let Some(invite) = self.looking.clone() {
                        self.look(cx, invite);
                    }
                }
                "not-now" => self.looking = None,
                "join-found" => {
                    let full = self.found.as_ref()?.as_ref().ok()?.full;
                    if let Some(invite) = self.looking.clone().filter(|_| !full) {
                        self.enter(cx, invite, false);
                    }
                }
                "along" => {
                    party::rejoin();
                    return Some(Action::Back);
                }
                "leave" => {
                    party::leave();
                    return Some(Action::Back);
                }
                "lock-control" => {
                    let on = party::state()?.lock_control;
                    party::lock(Some(!on), None);
                }
                "lock-joins" => {
                    let locked = party::state()?.lock_joins;
                    party::lock(None, Some(!locked));
                }
                "partyMessages" => self.flip(cx, "partyMessages"),
                "partyReactions" => self.flip(cx, "partyReactions"),
                "partySpeedSync" => self.flip(cx, "partySpeedSync"),
                _ => {}
            }
        }
        None
    }

    fn text(&mut self, _cx: &mut Cx<Self>, id: &str, value: &str, _done: bool) -> Option<Action> {
        match id {
            "other" => self.other = value.to_owned(),
            "code" => self.code = value.to_owned(),
            _ => {}
        }
        None
    }

    fn back(&mut self, _cx: &mut Cx<Self>) -> bool {
        self.looking.take().is_some()
    }

    fn every(&self) -> Option<Duration> {
        Some(EVERY)
    }

    fn tick(&mut self, cx: &mut Cx<Self>) {
        self.entered(cx);
        party::mark_read();
        self.list(cx);
    }

    fn action(&mut self) -> Option<Action> {
        self.done.take()
    }
}
