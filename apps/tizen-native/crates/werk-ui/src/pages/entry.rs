//! The pages before the app: the servers, sign-in, and setup from a phone.

use std::time::{Duration, Instant};

use serde_json::{Value, json};
use werk_app::action::{Action, TextKind};
use werk_app::load::Loader;
use werk_app::route::Route;
use werk_app::screen::{Block, Button, Line, Screen, Shape, Tail};
use werk_core::jellyfin::Client;
use werk_core::pairing::{self, PairPayload};

use super::block::{Cx, Page};
use crate::session::{self, Server};

const RELAY: &str = env!("WERK_PAIR_RELAY");
const PHONE_PAGE: &str = env!("WERK_WEB_URL");

fn can_pair() -> bool {
    !RELAY.is_empty() && !PHONE_PAGE.is_empty()
}

/// The addresses a typed server name may stand for, most likely first.
fn candidates(typed: &str) -> Vec<String> {
    let typed = typed.trim().trim_end_matches('/');
    let with_scheme: Vec<String> = if typed.contains("://") {
        vec![typed.to_owned()]
    } else {
        vec![format!("https://{typed}"), format!("http://{typed}")]
    };
    with_scheme
        .into_iter()
        .flat_map(|base| {
            if base.ends_with("/jellyfin") {
                vec![base]
            } else {
                vec![format!("{base}/jellyfin"), base]
            }
        })
        .collect()
}

async fn probe(client: Client, typed: String) -> Result<Server, String> {
    for base in candidates(&typed) {
        let info: Result<Value, _> = client
            .at(base.clone())
            .get("/System/Info/Public", &[])
            .await;
        if let Ok(info) = info
            && info["Version"].is_string()
        {
            let name = info["ServerName"].as_str().unwrap_or("Server").to_owned();
            return Ok(Server { base, name });
        }
    }
    Err("That server couldn't be reached. Check the address.".into())
}

fn signed_in(base: &str, answer: &Value) -> Result<Action, String> {
    let text = |v: &Value| v.as_str().map(str::to_owned);
    match (text(&answer["AccessToken"]), text(&answer["User"]["Id"])) {
        (Some(token), Some(user_id)) => Ok(Action::SignedIn {
            base: base.to_owned(),
            token,
            user_id,
            name: text(&answer["User"]["Name"]).unwrap_or_default(),
        }),
        _ => Err("The sign-in answer has no session.".into()),
    }
}

/// A profile to sign in as, and what it asks for.
#[derive(Debug, Clone, PartialEq)]
struct Profile {
    name: String,
    needs: Needs,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Needs {
    Nothing,
    Pin,
    /// A password, with `/PIN` after it when the profile also has one.
    Password,
}

/// The server's picker says what each profile needs; a server without one
/// only lists names.
fn profiles(users: &[Value]) -> Vec<Profile> {
    users
        .iter()
        .filter_map(|u| {
            let needs = match u.get("needs").map(Value::as_str) {
                Some(None) => Needs::Nothing,
                Some(Some("pin")) => Needs::Pin,
                _ => Needs::Password,
            };
            let name = u["user"]["Name"].as_str().or(u["Name"].as_str())?;
            Some(Profile {
                name: name.to_owned(),
                needs,
            })
        })
        .collect()
}

async fn authenticate(
    client: Client,
    base: String,
    user: String,
    password: String,
) -> Result<Action, String> {
    let answer: Value = client
        .at(base.clone())
        .post(
            "/Users/AuthenticateByName",
            &json!({ "Username": user, "Pw": password }),
        )
        .await
        .map_err(|e| e.to_string())?;
    signed_in(&base, &answer)
}

#[derive(Default)]
pub struct ServersPage {
    address: String,
    busy: bool,
    error: String,
    pending: Option<Action>,
}

impl ServersPage {
    fn connect(&mut self, cx: &mut Cx<Self>, typed: String) {
        self.busy = true;
        self.error.clear();
        cx.load(probe(cx.client().clone(), typed), |p, cx, found| {
            p.busy = false;
            match found {
                Ok(server) => {
                    session::set_pending(cx.loader.store(), &server);
                    session::remember(cx.loader.store(), server);
                    p.pending = Some(Action::Open(Route::SignIn));
                }
                Err(error) => p.error = error,
            }
        });
    }
}

impl Page for ServersPage {
    fn screen(&self, loader: &Loader) -> Screen {
        let saved = session::servers(loader.store());
        let mut blocks = vec![
            Block::Space(40.0),
            Block::Title("Choose a server".into()),
            Block::Text("Your Werk or AIOStreams server holds your library and add-ons.".into()),
        ];
        blocks.push(Block::Lines(
            saved
                .iter()
                .map(|s| {
                    Line::new(format!("server:{}", s.base), &s.name)
                        .detail(&s.base)
                        .tail(Tail::Chevron)
                })
                .collect(),
        ));
        blocks.push(Block::Field {
            id: "address".into(),
            label: "Server address".into(),
            value: self.address.clone(),
            secret: false,
        });
        let mut buttons = vec![
            Button::new(
                "add",
                if self.busy {
                    "Connecting…"
                } else {
                    "Add server"
                },
            )
            .primary(),
        ];
        if can_pair() {
            buttons.push(Button::new("pair", "Set up with your phone"));
        }
        blocks.push(Block::Buttons(buttons));
        if !self.error.is_empty() {
            blocks.push(Block::Text(self.error.clone()));
        }
        Screen {
            blocks,
            narrow: true,
            ..Default::default()
        }
    }

    fn activate(&mut self, cx: &mut Cx<Self>, id: &str) -> Option<Action> {
        if let Some(base) = id.strip_prefix("server:") {
            self.connect(cx, base.to_owned());
        }
        match id {
            "address" => cx.edit("address", self.address.clone(), TextKind::Url),
            "add" if self.address.is_empty() => cx.edit("address", String::new(), TextKind::Url),
            "add" if !self.busy => self.connect(cx, self.address.clone()),
            "pair" => return Some(Action::Open(Route::Pair)),
            _ => {}
        }
        None
    }

    fn hold(&mut self, cx: &mut Cx<Self>, id: &str) {
        if let Some(base) = id.strip_prefix("server:") {
            cx.menu(
                "Saved server",
                vec![Line::new(format!("forget:{base}"), "Forget this server")],
            );
        }
    }

    fn text(&mut self, cx: &mut Cx<Self>, _id: &str, value: &str, done: bool) -> Option<Action> {
        self.address = value.to_owned();
        if done && !value.trim().is_empty() {
            self.connect(cx, value.to_owned());
            cx.focus("add");
        }
        None
    }

    fn action(&mut self) -> Option<Action> {
        self.pending.take()
    }
}

pub struct SignInPage {
    server: Server,
    user: String,
    password: String,
    profiles: Vec<Profile>,
    /// Quick Connect's code and the secret that asks after it.
    quick: Option<(String, String)>,
    busy: bool,
    error: String,
    done: Option<Action>,
}

impl SignInPage {
    pub fn new() -> Self {
        SignInPage {
            server: Server::default(),
            user: String::new(),
            password: String::new(),
            profiles: Vec::new(),
            quick: None,
            busy: false,
            error: String::new(),
            done: None,
        }
    }

    fn submit(&mut self, cx: &mut Cx<Self>) {
        if self.busy || self.user.is_empty() {
            return;
        }
        self.busy = true;
        self.error.clear();
        let work = authenticate(
            cx.client().clone(),
            self.server.base.clone(),
            self.user.clone(),
            self.password.clone(),
        );
        cx.load(work, Self::finished);
    }

    fn finished(&mut self, _cx: &mut Cx<Self>, result: Result<Action, String>) {
        self.busy = false;
        match result {
            Ok(action) => self.done = Some(action),
            Err(error) => self.error = error,
        }
    }
}

impl Page for SignInPage {
    fn open(&mut self, cx: &mut Cx<Self>) {
        self.server = session::pending(cx.loader.store()).unwrap_or_default();
        let client = cx.client().at(self.server.base.clone());
        cx.load(
            async move {
                match client.get::<Vec<Value>>("/AIOStreams/Users", &[]).await {
                    Ok(users) => Ok(users),
                    Err(_) => client.get::<Vec<Value>>("/Users/Public", &[]).await,
                }
            },
            |p, _, users| p.profiles = profiles(&users.unwrap_or_default()),
        );
    }

    fn screen(&self, _loader: &Loader) -> Screen {
        let mut blocks = vec![Block::Space(24.0), Block::Title("Sign in".into())];
        blocks.push(Block::Text(format!(
            "{} · {}",
            self.server.name, self.server.base
        )));
        if let Some((code, _)) = &self.quick {
            blocks.push(Block::Text(
                "Enter this code under Quick Connect on a device already signed in.".into(),
            ));
            blocks.push(Block::Code(code.clone()));
            blocks.push(Block::Buttons(vec![Button::new(
                "password",
                "Use a password",
            )]));
        } else {
            if !self.profiles.is_empty() {
                blocks.push(Block::Heading("Who's watching?".into()));
                blocks.push(Block::Buttons(
                    self.profiles
                        .iter()
                        .map(|profile| {
                            let name = &profile.name;
                            Button::new(format!("profile:{name}"), name)
                                .selected(*name == self.user)
                        })
                        .collect(),
                ));
            }
            blocks.push(Block::Field {
                id: "user".into(),
                label: "Name or configuration ID".into(),
                value: self.user.clone(),
                secret: false,
            });
            blocks.push(Block::Field {
                id: "secret".into(),
                label: "Password, or password/PIN".into(),
                value: self.password.clone(),
                secret: true,
            });
            blocks.push(Block::Buttons(vec![
                Button::new(
                    "submit",
                    if self.busy {
                        "Signing in…"
                    } else {
                        "Sign in"
                    },
                )
                .primary(),
                Button::new("quick", "Quick Connect"),
                Button::new("servers", "Change server"),
            ]));
        }
        if !self.error.is_empty() {
            blocks.push(Block::Text(self.error.clone()));
        }
        Screen {
            blocks,
            narrow: true,
            ..Default::default()
        }
    }

    fn activate(&mut self, cx: &mut Cx<Self>, id: &str) -> Option<Action> {
        if let Some(name) = id.strip_prefix("profile:") {
            self.user = name.to_owned();
            self.password.clear();
            match self
                .profiles
                .iter()
                .find(|p| p.name == name)
                .map(|p| p.needs)
            {
                Some(Needs::Nothing) => self.submit(cx),
                Some(Needs::Pin) => cx.edit("secret", "", TextKind::Number),
                _ => cx.edit("secret", "", TextKind::Password),
            }
            return None;
        }
        match id {
            "user" => cx.edit("user", self.user.clone(), TextKind::Text),
            "secret" => cx.edit("secret", self.password.clone(), TextKind::Password),
            "submit" => self.submit(cx),
            "servers" => return Some(Action::Back),
            "password" => self.quick = None,
            "quick" => {
                let client = cx.client().at(self.server.base.clone());
                cx.load(
                    async move {
                        client
                            .get::<Value>("/QuickConnect/Initiate", &[])
                            .await
                            .map_err(|e| e.to_string())
                    },
                    |p, _, answer| match answer {
                        Ok(v) => {
                            p.quick = v["Code"]
                                .as_str()
                                .zip(v["Secret"].as_str())
                                .map(|(c, s)| (c.to_owned(), s.to_owned()));
                        }
                        Err(error) => p.error = error,
                    },
                );
            }
            _ => {}
        }
        None
    }

    fn text(&mut self, cx: &mut Cx<Self>, id: &str, value: &str, done: bool) -> Option<Action> {
        match id {
            "user" => self.user = value.to_owned(),
            _ => self.password = value.to_owned(),
        }
        if done && id == "secret" {
            self.submit(cx);
            cx.focus("submit");
        }
        None
    }

    fn action(&mut self) -> Option<Action> {
        self.done.take()
    }

    fn every(&self) -> Option<Duration> {
        Some(Duration::from_secs(3))
    }

    fn tick(&mut self, cx: &mut Cx<Self>) {
        let Some((_, secret)) = self.quick.clone() else {
            return;
        };
        let client = cx.client().at(self.server.base.clone());
        let base = self.server.base.clone();
        cx.load(
            async move {
                let state: Value = client
                    .get("/QuickConnect/Connect", &[("secret", secret.clone())])
                    .await
                    .ok()?;
                if state["Authenticated"] != true {
                    return None;
                }
                let answer: Value = client
                    .post(
                        "/Users/AuthenticateWithQuickConnect",
                        &json!({ "Secret": secret }),
                    )
                    .await
                    .ok()?;
                signed_in(&base, &answer).ok()
            },
            |p, _, action| {
                if action.is_some() {
                    p.quick = None;
                    p.done = action;
                }
            },
        );
    }
}

enum Pairing {
    Waiting { code: String, since: Instant },
    Confirm { payload: Box<PairPayload> },
    SigningIn,
    Idle(String),
}

pub struct PairPage {
    state: Pairing,
    /// The relay's name for the code, and the key that opens what it holds.
    keys: Option<(String, [u8; 32])>,
    asking: bool,
    done: Option<Action>,
}

impl PairPage {
    pub fn new() -> Self {
        PairPage {
            state: Pairing::Idle(String::new()),
            keys: None,
            asking: false,
            done: None,
        }
    }

    fn start(&mut self, cx: &mut Cx<Self>) {
        let Ok(code) = pairing::new_code() else {
            return;
        };
        self.keys = None;
        self.state = Pairing::Waiting {
            code: code.clone(),
            since: werk_app::clock::now(),
        };
        let runtime = cx.loader.runtime().clone();
        // Deriving the key takes a TV a while.
        cx.load(
            async move {
                runtime
                    .spawn_blocking(move || pairing::pair_keys(&code))
                    .await
                    .ok()
            },
            |p, _, keys| p.keys = keys.map(|k| (k.id, k.key)),
        );
    }

    fn report(cx: &mut Cx<Self>, id: &str, ok: bool) {
        let request = cx
            .client()
            .http()
            .post(format!("{RELAY}/v1/{id}/result"))
            .json(&json!({ "ok": ok }));
        cx.load(async move { request.send().await.is_ok() }, |_, _, _| {});
    }
}

impl Page for PairPage {
    fn open(&mut self, cx: &mut Cx<Self>) {
        self.start(cx);
    }

    fn screen(&self, _loader: &Loader) -> Screen {
        let mut blocks = vec![Block::Title("Set up with your phone".into())];
        match &self.state {
            Pairing::Waiting { code, .. } => {
                blocks.push(Block::Text(
                    "Scan the code with your phone's camera, then sign in there. Your password goes straight to this screen, sealed with the code.".into(),
                ));
                blocks.push(Block::Qr(pairing::pair_link(PHONE_PAGE, code)));
                blocks.push(Block::Code(pairing::format_code(code)));
                let page = PHONE_PAGE.trim_start_matches("https://");
                blocks.push(Block::Text(format!("Or open {page} and enter the code.")));
                blocks.push(Block::Buttons(vec![Button::new("back", "Back")]));
            }
            Pairing::Confirm { payload } => {
                blocks.push(Block::Text(format!(
                    "A phone sent a sign-in for {} on {}. Is this you?",
                    payload.username, payload.name
                )));
                blocks.push(Block::Buttons(vec![
                    Button::new("yes", "Sign in").primary(),
                    Button::new("no", "Not me"),
                ]));
            }
            Pairing::SigningIn => blocks.push(Block::Loading(Shape::Wide)),
            Pairing::Idle(error) => {
                if !error.is_empty() {
                    blocks.push(Block::Text(error.clone()));
                }
                blocks.push(Block::Buttons(vec![
                    Button::new("again", "Show a new code").primary(),
                    Button::new("back", "Back"),
                ]));
            }
        }
        Screen {
            blocks,
            narrow: true,
            ..Default::default()
        }
    }

    fn activate(&mut self, cx: &mut Cx<Self>, id: &str) -> Option<Action> {
        match id {
            "back" => return Some(Action::Back),
            "again" => self.start(cx),
            "no" => {
                if let Some((id, _)) = &self.keys {
                    Self::report(cx, id, false);
                }
                self.state = Pairing::Idle("Sign-in turned down on this screen.".into());
            }
            "yes" => {
                let Pairing::Confirm { payload } =
                    std::mem::replace(&mut self.state, Pairing::SigningIn)
                else {
                    return None;
                };
                let server = Server {
                    base: payload.base.clone(),
                    name: payload.name.clone(),
                };
                session::remember(cx.loader.store(), server);
                let work = authenticate(
                    cx.client().clone(),
                    payload.base.clone(),
                    payload.username.clone(),
                    payload.password.clone(),
                );
                cx.load(work, |p, cx, result| {
                    if let Some((id, _)) = &p.keys {
                        Self::report(cx, id, result.is_ok());
                    }
                    match result {
                        Ok(action) => p.done = Some(action),
                        Err(error) => p.state = Pairing::Idle(error),
                    }
                });
            }
            _ => {}
        }
        None
    }

    fn action(&mut self) -> Option<Action> {
        self.done.take()
    }

    fn every(&self) -> Option<Duration> {
        Some(pairing::PAIR_POLL_INTERVAL)
    }

    fn tick(&mut self, cx: &mut Cx<Self>) {
        let Pairing::Waiting { since, .. } = &self.state else {
            return;
        };
        if since.elapsed() > pairing::PAIR_TTL {
            return self.start(cx);
        }
        let Some((id, key)) = self.keys.clone() else {
            return;
        };
        if self.asking {
            return;
        }
        self.asking = true;
        let request = cx.client().http().get(format!("{RELAY}/v1/{id}"));
        cx.load(
            async move {
                let response = request.send().await.ok()?;
                if response.status().as_u16() != 200 {
                    return None;
                }
                let body: Value = response.json().await.ok()?;
                pairing::unseal::<PairPayload>(&key, body["sealed"].as_str()?)
            },
            |p, _, payload| {
                p.asking = false;
                if let Some(payload) = payload.filter(|p| p.v == 1 && p.base.starts_with("http")) {
                    p.state = Pairing::Confirm {
                        payload: Box::new(payload),
                    };
                }
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_profile_says_what_it_asks_for() {
        let list = profiles(&[
            json!({"user": {"Name": "Kid"}, "needs": null}),
            json!({"user": {"Name": "Ann"}, "needs": "pin"}),
            json!({"user": {"Name": "Bo"}, "needs": "password-pin"}),
            json!({"Name": "Old"}),
        ]);
        let needs: Vec<_> = list.iter().map(|p| (p.name.as_str(), p.needs)).collect();
        assert_eq!(
            needs,
            [
                ("Kid", Needs::Nothing),
                ("Ann", Needs::Pin),
                ("Bo", Needs::Password),
                ("Old", Needs::Password),
            ]
        );
    }
}
