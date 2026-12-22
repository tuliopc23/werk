//! The pages before the app: the servers, sign-in, and setup from a phone.

use std::time::{Duration, Instant};

use serde_json::{Value, json};
use werk_app::action::{Action, TextKind};
use werk_app::load::Loader;
use werk_app::route::Route;
use werk_app::screen::{Block, Button, Card, Line, Screen, Shape, Tail};
use werk_core::CoreError;
use werk_core::i18n::current::{tr, tr1};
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

/// Must match the server's word for wanting a PIN as well.
const PIN_REQUIRED: &str = "PIN required";

/// A user the server lists before anyone signs in.
#[derive(Debug, Clone, Default, PartialEq)]
struct Listed {
    id: String,
    name: String,
    has_password: bool,
    picture: Option<String>,
}

fn listed(users: &[Value]) -> Vec<Listed> {
    let text = |v: &Value| v.as_str().map(str::to_owned);
    users
        .iter()
        .filter_map(|u| {
            Some(Listed {
                id: text(&u["Id"]).unwrap_or_default(),
                name: text(&u["Name"])?,
                has_password: u["HasPassword"] != false,
                picture: text(&u["PrimaryImageTag"]),
            })
        })
        .collect()
}

/// What the server takes to sign in.
#[derive(Debug, Clone, Copy, Default)]
struct Takes {
    /// A configuration's UUID or alias and its password.
    config: bool,
    pin: bool,
    /// One user's own address.
    personal: bool,
    quick: bool,
    /// Codes can also be approved on the configuration page.
    configurable: bool,
}

/// The form's help line, and what its two fields are called.
fn copy(takes: Takes, user: bool) -> (&'static str, &'static str, &'static str) {
    if takes.personal {
        return if takes.pin {
            ("Use your PIN.", "User name", "PIN")
        } else {
            (
                "Use Quick Connect, or the configuration’s password.",
                "User name",
                "Password",
            )
        };
    }
    if !takes.config {
        let help = if user {
            "Enter your password."
        } else {
            "Use your user name and password."
        };
        return (help, "User name", "Password");
    }
    let help = match (user, takes.pin) {
        (true, true) => "Use your PIN, or the configuration’s password.",
        (true, false) => "Use the configuration’s password.",
        (false, true) => {
            "Use your user name and PIN, or the configuration’s UUID and its password."
        }
        (false, false) => "Use your configuration’s UUID or alias and its password.",
    };
    if takes.pin {
        (help, "User or UUID", "PIN or password")
    } else {
        (help, "UUID or alias", "Password")
    }
}

/// Why signing in failed: the app's words where the status says, else the
/// server's.
fn why(error: &CoreError) -> String {
    match error {
        CoreError::Api { status: 401, .. } => "That did not match. Try again.".into(),
        CoreError::Api { status: 429, .. } => {
            "Too many tries. Wait a moment, then try again.".into()
        }
        CoreError::Connection(_) => "Can't reach the server".into(),
        CoreError::Api { message, .. } if !message.is_empty() => message.clone(),
        _ => "Sign in failed".into(),
    }
}

async fn authenticate(
    client: Client,
    base: String,
    user: String,
    password: String,
) -> Result<Action, Refused> {
    let answer: Value = client
        .at(base.clone())
        .post(
            "/Users/AuthenticateByName",
            &json!({ "Username": user, "Pw": password }),
        )
        .await
        .map_err(|e| match e {
            CoreError::Api { message, .. } if message == PIN_REQUIRED => Refused::Pin,
            e => Refused::Why(why(&e)),
        })?;
    signed_in(&base, &answer).map_err(Refused::Why)
}

/// Why a sign-in didn't go through.
enum Refused {
    /// The password was taken and a PIN is wanted too.
    Pin,
    Why(String),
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

#[derive(Default)]
pub struct SignInPage {
    server: Server,
    takes: Takes,
    users: Vec<Listed>,
    loaded: bool,
    /// The server didn't answer at all.
    unreachable: bool,
    /// The user picked from the list.
    chosen: Option<Listed>,
    /// Typing a name instead of picking.
    typing: bool,
    user: String,
    password: String,
    /// Asked for once the server has taken the password.
    pin: Option<String>,
    quick: Quick,
    busy: bool,
    error: String,
    done: Option<Action>,
}

/// Quick Connect: a code another signed-in app approves.
#[derive(Default)]
enum Quick {
    #[default]
    Off,
    Asking,
    /// The code, and the secret that asks after it.
    Waiting(String, String),
    Approved,
    /// The server forgot the code, or never gave one.
    Lost(String),
}

impl SignInPage {
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether the list of users is what shows.
    fn picking(&self) -> bool {
        !self.users.is_empty() && self.chosen.is_none() && !self.typing
    }

    fn fetch(&mut self, cx: &mut Cx<Self>) {
        self.loaded = false;
        self.unreachable = false;
        let client = cx.client().at(self.server.base.clone());
        cx.load(
            async move {
                let info = client.get::<Value>("/System/Info/Public", &[]).await?;
                let users = client.get::<Vec<Value>>("/Users/Public", &[]).await;
                let quick = client.get::<bool>("/QuickConnect/Enabled", &[]).await;
                let extension = &info["aiostreams"];
                let takes = Takes {
                    config: !extension["features"]["configSignIn"].is_null(),
                    pin: extension["pinSignIn"] == true,
                    personal: extension["personal"] == true,
                    quick: quick.unwrap_or(false),
                    configurable: extension["configureUrl"].is_string(),
                };
                Ok::<_, CoreError>((takes, listed(&users.unwrap_or_default())))
            },
            |p, _, answer| {
                p.loaded = true;
                match answer {
                    Ok((takes, users)) => {
                        // A user's own address opens on them.
                        p.chosen = users
                            .first()
                            .filter(|_| takes.personal && users.len() == 1)
                            .cloned();
                        if let Some(user) = &p.chosen {
                            p.user.clone_from(&user.name);
                        }
                        p.takes = takes;
                        p.users = users;
                    }
                    Err(_) => p.unreachable = true,
                }
            },
        );
    }

    fn submit(&mut self, cx: &mut Cx<Self>) {
        let wants = self.takes.config && self.password.is_empty();
        if self.busy || self.user.is_empty() || wants {
            return;
        }
        self.busy = true;
        self.error.clear();
        let secret = match &self.pin {
            Some(pin) => format!("{}/{pin}", self.password),
            None => self.password.clone(),
        };
        let work = authenticate(
            cx.client().clone(),
            self.server.base.clone(),
            self.user.trim().to_owned(),
            secret,
        );
        cx.load(work, Self::finished);
    }

    fn finished(&mut self, cx: &mut Cx<Self>, result: Result<Action, Refused>) {
        self.busy = false;
        match result {
            Ok(action) => self.done = Some(action),
            Err(Refused::Pin) => {
                if self.pin.as_ref().is_some_and(|p| !p.is_empty()) {
                    self.error = "That did not match. Try again.".into();
                }
                self.pin = Some(String::new());
                cx.edit("pin", "", TextKind::Number);
            }
            Err(Refused::Why(error)) => self.error = error,
        }
    }

    fn connect(&mut self, cx: &mut Cx<Self>) {
        self.quick = Quick::Asking;
        let client = cx.client().at(self.server.base.clone());
        cx.load(
            async move { client.get::<Value>("/QuickConnect/Initiate", &[]).await },
            |p, _, answer| {
                if !matches!(p.quick, Quick::Asking) {
                    return;
                }
                p.quick = match answer {
                    Ok(v) => match (v["Code"].as_str(), v["Secret"].as_str()) {
                        (Some(code), Some(secret)) => {
                            Quick::Waiting(code.to_owned(), secret.to_owned())
                        }
                        _ => Quick::Lost(String::new()),
                    },
                    Err(error) => Quick::Lost(tr1(
                        "Quick Connect is unavailable: {message}",
                        "message",
                        &error.to_string(),
                    )),
                };
            },
        );
    }

    fn quick_screen(&self, blocks: &mut Vec<Block>) {
        blocks.push(Block::Title("Quick Connect".into()));
        let how = if self.takes.configurable {
            "Enter this code under Quick Connect in an app already signed in, or approve it on the configuration page."
        } else {
            "Enter this code under Quick Connect in an app already signed in to this server."
        };
        blocks.push(Block::Text(how.into()));
        let mut buttons = Vec::new();
        match &self.quick {
            Quick::Off | Quick::Asking => blocks.push(Block::Loading(Shape::Wide)),
            Quick::Waiting(code, _) => {
                blocks.push(Block::Code(code.clone()));
                blocks.push(Block::Text("Waiting for approval…".into()));
            }
            Quick::Approved => blocks.push(Block::Text("Approved. Signing in…".into())),
            Quick::Lost(why) => {
                blocks.push(Block::Text("This code has expired.".into()));
                blocks.push(Block::Text(why.clone()));
                buttons.push(Button::new("quick", "New code").primary());
            }
        }
        buttons.push(Button::new("back", "Back"));
        blocks.push(Block::Buttons(buttons));
    }

    /// The other ways in.
    fn ways(&self) -> Vec<Button> {
        let mut buttons = Vec::new();
        if can_pair() {
            buttons.push(Button::new("pair", "Set up with your phone"));
        }
        if self.takes.quick {
            buttons.push(Button::new("quick", "Quick Connect"));
        }
        buttons.push(Button::new("servers", "Change server"));
        buttons
    }

    fn form(&self, blocks: &mut Vec<Block>) {
        let user = self.chosen.as_ref();
        let (help, name, secret) = copy(self.takes, user.is_some());
        let title = user.map_or_else(|| tr("Sign in"), |u| u.name.clone());
        blocks.push(Block::Title(title));
        blocks.push(Block::Text(help.into()));
        if user.is_none() {
            blocks.push(Block::Field {
                id: "user".into(),
                label: name.into(),
                value: self.user.clone(),
                secret: false,
            });
        }
        blocks.push(Block::Field {
            id: "secret".into(),
            label: secret.into(),
            value: self.password.clone(),
            secret: true,
        });
        if let Some(pin) = &self.pin {
            blocks.push(Block::Text("This profile has a PIN.".into()));
            blocks.push(Block::Field {
                id: "pin".into(),
                label: "PIN".into(),
                value: pin.clone(),
                secret: true,
            });
        }
        let go = if self.busy {
            "Signing in…"
        } else {
            "Sign in"
        };
        let mut buttons = vec![Button::new("submit", go).primary()];
        if !self.users.is_empty() && !self.takes.personal {
            buttons.push(Button::new("back", "Back"));
        }
        buttons.extend(self.ways());
        blocks.push(Block::Buttons(buttons));
    }

    fn picker(&self, blocks: &mut Vec<Block>) {
        blocks.push(Block::Title("Who's watching?".into()));
        let cards = self
            .users
            .iter()
            .enumerate()
            .map(|(i, u)| Card {
                id: format!("profile:{i}"),
                title: u.name.clone(),
                image: u.picture.as_ref().map(|tag| {
                    let base = &self.server.base;
                    format!(
                        "{base}/Users/{}/Images/Primary?tag={tag}&maxWidth=256",
                        u.id
                    )
                }),
                ..Default::default()
            })
            .collect();
        blocks.push(Block::Grid {
            shape: Shape::Person,
            cards,
        });
        let mut buttons = Vec::new();
        if !self.takes.personal {
            buttons.push(Button::new("other", "Other profile"));
        }
        buttons.extend(self.ways());
        blocks.push(Block::Buttons(buttons));
    }
}

impl Page for SignInPage {
    fn open(&mut self, cx: &mut Cx<Self>) {
        self.server = session::pending(cx.loader.store()).unwrap_or_default();
        self.fetch(cx);
    }

    fn screen(&self, _loader: &Loader) -> Screen {
        let mut blocks = vec![Block::Space(24.0)];
        if !self.loaded {
            blocks.push(Block::Loading(Shape::Person));
        } else if self.unreachable {
            blocks.push(Block::Empty {
                title: "Can’t reach the server".into(),
                body: tr1(
                    "{address} did not answer. Check that it is running, then try again.",
                    "address",
                    &self.server.base,
                ),
            });
            blocks.push(Block::Buttons(vec![
                Button::new("retry", "Try again").primary(),
                Button::new("servers", "Change server"),
            ]));
        } else if !matches!(self.quick, Quick::Off) {
            self.quick_screen(&mut blocks);
        } else if self.picking() {
            self.picker(&mut blocks);
        } else {
            self.form(&mut blocks);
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
        if let Some(i) = id.strip_prefix("profile:") {
            let user = self.users.get(i.parse::<usize>().ok()?)?.clone();
            self.user.clone_from(&user.name);
            self.password.clear();
            self.pin = None;
            self.error.clear();
            if user.has_password {
                self.chosen = Some(user);
                let kind = if self.takes.personal && self.takes.pin {
                    TextKind::Number
                } else {
                    TextKind::Password
                };
                cx.edit("secret", "", kind);
            } else {
                // Without a password there is nothing to ask.
                let work = authenticate(
                    cx.client().clone(),
                    self.server.base.clone(),
                    user.name,
                    String::new(),
                );
                self.busy = true;
                cx.load(work, Self::finished);
            }
            return None;
        }
        match id {
            "user" => cx.edit("user", self.user.clone(), TextKind::Text),
            "secret" => cx.edit("secret", self.password.clone(), TextKind::Password),
            "pin" => cx.edit("pin", "", TextKind::Number),
            "submit" => self.submit(cx),
            "servers" => return Some(Action::Back),
            "pair" => return Some(Action::Open(Route::Pair)),
            "quick" => self.connect(cx),
            "retry" => self.fetch(cx),
            "other" => {
                self.typing = true;
                self.user.clear();
            }
            "back" => {
                self.back(cx);
            }
            _ => {}
        }
        None
    }

    fn back(&mut self, _cx: &mut Cx<Self>) -> bool {
        self.error.clear();
        if !matches!(self.quick, Quick::Off) {
            self.quick = Quick::Off;
            return true;
        }
        if !self.users.is_empty() && !self.takes.personal && !self.picking() {
            self.chosen = None;
            self.typing = false;
            self.pin = None;
            self.password.clear();
            return true;
        }
        false
    }

    fn text(&mut self, cx: &mut Cx<Self>, id: &str, value: &str, done: bool) -> Option<Action> {
        match id {
            "user" => self.user = value.to_owned(),
            "pin" => {
                self.pin = Some(
                    value
                        .chars()
                        .filter(char::is_ascii_digit)
                        .take(12)
                        .collect(),
                )
            }
            _ => {
                self.password = value.to_owned();
                self.pin = None;
            }
        }
        if done && id != "user" {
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
        let Quick::Waiting(_, secret) = &self.quick else {
            return;
        };
        let secret = secret.clone();
        let client = cx.client().at(self.server.base.clone());
        let base = self.server.base.clone();
        cx.load(
            async move {
                let asked = [("secret", secret.clone())];
                let state: Value = client.get("/QuickConnect/Connect", &asked).await?;
                if state["Authenticated"] != true {
                    return Ok(None);
                }
                let body = json!({ "Secret": secret });
                let answer: Value = client
                    .post("/Users/AuthenticateWithQuickConnect", &body)
                    .await?;
                Ok::<_, CoreError>(Some(signed_in(&base, &answer)))
            },
            |p, _, answer| {
                if !matches!(p.quick, Quick::Waiting(..)) {
                    return;
                }
                match answer {
                    Ok(Some(Ok(action))) => {
                        p.quick = Quick::Approved;
                        p.done = Some(action);
                    }
                    Ok(Some(Err(error))) => p.quick = Quick::Lost(error),
                    Ok(None) => {}
                    Err(CoreError::Connection(_)) => {}
                    Err(_) => p.quick = Quick::Lost(String::new()),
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
                        Err(Refused::Why(error)) => p.state = Pairing::Idle(error),
                        Err(Refused::Pin) => {
                            p.state = Pairing::Idle("This profile has a PIN.".into());
                        }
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
    fn the_form_asks_for_what_the_server_takes() {
        let takes = |config, pin, personal| Takes {
            config,
            pin,
            personal,
            quick: false,
            configurable: false,
        };
        assert_eq!(
            copy(takes(false, false, false), true).0,
            "Enter your password."
        );
        assert_eq!(copy(takes(true, false, false), false).1, "UUID or alias");
        assert_eq!(copy(takes(true, true, false), false).2, "PIN or password");
        assert_eq!(
            copy(takes(true, true, true), true),
            ("Use your PIN.", "User name", "PIN")
        );
    }

    #[test]
    fn a_listed_user_without_a_password_needs_none() {
        let users = listed(&[
            json!({"Id": "1", "Name": "Kid", "HasPassword": false}),
            json!({"Id": "2", "Name": "Ann"}),
        ]);
        assert!(!users[0].has_password && users[1].has_password);
    }
}
