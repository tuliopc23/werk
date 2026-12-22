//! "Who's watching?": moving to another profile of this configuration with the
//! session already held. The web app's picker in `lib/jellyfin/session.tsx`.

use serde_json::{Value, json};
use werk_app::action::{Action, TextKind};
use werk_app::load::Loader;
use werk_app::screen::{Block, Button, Card, Screen, Shape};
use werk_core::CoreError;

use super::block::{Cx, Page};

/// What picking a profile asks for.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Needs {
    Nothing,
    Password,
    Pin,
    PasswordAndPin,
}

#[derive(Debug, Clone, PartialEq)]
struct Profile {
    id: String,
    name: String,
    picture: Option<String>,
    needs: Needs,
}

fn profiles(users: &[Value]) -> Vec<Profile> {
    let text = |v: &Value| v.as_str().map(str::to_owned);
    users
        .iter()
        .filter_map(|u| {
            Some(Profile {
                id: text(&u["user"]["Id"])?,
                name: text(&u["user"]["Name"]).unwrap_or_default(),
                picture: text(&u["avatar"]),
                needs: match u["needs"].as_str() {
                    Some("pin") => Needs::Pin,
                    Some("password") => Needs::Password,
                    Some("password-pin") => Needs::PasswordAndPin,
                    _ => Needs::Nothing,
                },
            })
        })
        .collect()
}

#[derive(Default)]
pub struct WhoPage {
    users: Vec<Profile>,
    loaded: bool,
    asking: Option<Profile>,
    password: String,
    pin: String,
    busy: bool,
    error: String,
    done: Option<Action>,
}

impl WhoPage {
    fn switch(&mut self, cx: &mut Cx<Self>, user: &Profile, secret: Option<String>) {
        if self.busy {
            return;
        }
        self.busy = true;
        self.error.clear();
        let client = cx.client().clone();
        let mut body = json!({ "UserId": user.id });
        if let Some(secret) = &secret {
            body["Pw"] = json!(secret);
        }
        cx.load(
            async move {
                let answer: Value = client.post("/AIOStreams/Token", &body).await?;
                Ok::<_, CoreError>((client.base.clone(), answer))
            },
            move |p, _, answer| {
                p.busy = false;
                let session = answer.ok().and_then(|(base, a)| {
                    Some(Action::SignedIn {
                        base,
                        token: a["AccessToken"].as_str()?.to_owned(),
                        user_id: a["User"]["Id"].as_str()?.to_owned(),
                        name: a["User"]["Name"].as_str().unwrap_or_default().to_owned(),
                    })
                });
                if session.is_some() {
                    p.done = session;
                } else {
                    p.error = if secret.is_some() {
                        "That did not match. Try again.".into()
                    } else {
                        "Sign in failed".into()
                    };
                    p.password.clear();
                    p.pin.clear();
                }
            },
        );
    }

    fn secret(&self, needs: Needs) -> Option<String> {
        match needs {
            Needs::Nothing => None,
            Needs::Password => Some(self.password.clone()).filter(|p| !p.is_empty()),
            Needs::Pin => Some(self.pin.clone()).filter(|p| p.len() >= 4),
            Needs::PasswordAndPin => (!self.password.is_empty() && self.pin.len() >= 4)
                .then(|| format!("{}/{}", self.password, self.pin)),
        }
    }

    fn submit(&mut self, cx: &mut Cx<Self>) {
        let Some(user) = self.asking.clone() else {
            return;
        };
        if let Some(secret) = self.secret(user.needs) {
            self.switch(cx, &user, Some(secret));
        }
    }
}

impl Page for WhoPage {
    fn open(&mut self, cx: &mut Cx<Self>) {
        cx.get(
            "/AIOStreams/Users",
            Vec::new(),
            |v| profiles(v.as_array().map_or(&[], Vec::as_slice)),
            |p, _, users| {
                p.loaded = true;
                p.users = users.unwrap_or_default();
            },
        );
    }

    fn screen(&self, loader: &Loader) -> Screen {
        let base = &loader.client().base;
        let mut blocks = vec![Block::Space(24.0)];
        if !self.loaded {
            blocks.push(Block::Loading(Shape::Person));
        } else if let Some(user) = &self.asking {
            blocks.push(Block::Title(user.name.clone()));
            if matches!(user.needs, Needs::Password | Needs::PasswordAndPin) {
                blocks.push(Block::Text("Needed to switch to this profile.".into()));
                blocks.push(Block::Field {
                    id: "password".into(),
                    label: "Configuration password".into(),
                    value: self.password.clone(),
                    secret: true,
                });
            }
            if matches!(user.needs, Needs::Pin | Needs::PasswordAndPin) {
                blocks.push(Block::Field {
                    id: "pin".into(),
                    label: "PIN".into(),
                    value: self.pin.clone(),
                    secret: true,
                });
            }
            blocks.push(Block::Buttons(vec![
                Button::new("continue", "Continue").primary(),
                Button::new("back", "Back"),
            ]));
        } else {
            blocks.push(Block::Title("Who's watching?".into()));
            let me = loader.client().user();
            let cards = self
                .users
                .iter()
                .enumerate()
                .map(|(i, u)| Card {
                    id: format!("profile:{i}"),
                    title: u.name.clone(),
                    image: u.picture.as_ref().map(|p| {
                        if p.starts_with("http") {
                            p.clone()
                        } else {
                            format!("{base}{p}")
                        }
                    }),
                    watched: u.id == me,
                    ..Default::default()
                })
                .collect();
            blocks.push(Block::Grid {
                shape: Shape::Person,
                cards,
            });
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
            // Whoever is watching carries on without their PIN.
            if user.id == cx.client().user() {
                return Some(Action::Back);
            }
            self.password.clear();
            self.pin.clear();
            self.error.clear();
            match user.needs {
                Needs::Nothing => self.switch(cx, &user, None),
                Needs::Pin => cx.edit("pin", "", TextKind::Number),
                _ => cx.edit("password", "", TextKind::Password),
            }
            if user.needs != Needs::Nothing {
                self.asking = Some(user);
            }
            return None;
        }
        match id {
            "password" => cx.edit("password", self.password.clone(), TextKind::Password),
            "pin" => cx.edit("pin", "", TextKind::Number),
            "continue" => self.submit(cx),
            "back" => {
                self.back(cx);
            }
            _ => {}
        }
        None
    }

    fn back(&mut self, _cx: &mut Cx<Self>) -> bool {
        self.error.clear();
        self.asking.take().is_some()
    }

    fn text(&mut self, cx: &mut Cx<Self>, id: &str, value: &str, done: bool) -> Option<Action> {
        if id == "pin" {
            self.pin = value
                .chars()
                .filter(char::is_ascii_digit)
                .take(12)
                .collect();
        } else {
            self.password = value.to_owned();
        }
        if done {
            self.submit(cx);
            cx.focus("continue");
        }
        None
    }

    fn action(&mut self) -> Option<Action> {
        self.done.take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_profile_takes_what_it_asks_for() {
        let users = profiles(&[
            json!({"user": {"Id": "1", "Name": "Kid"}, "needs": null}),
            json!({"user": {"Id": "2", "Name": "Ann"}, "needs": "password-pin"}),
        ]);
        assert_eq!(users[0].needs, Needs::Nothing);
        let mut page = WhoPage {
            password: "secret".into(),
            pin: "123".into(),
            ..Default::default()
        };
        assert_eq!(
            page.secret(users[1].needs),
            None,
            "a PIN is four digits or more"
        );
        page.pin = "1234".into();
        assert_eq!(page.secret(users[1].needs).as_deref(), Some("secret/1234"));
    }
}
