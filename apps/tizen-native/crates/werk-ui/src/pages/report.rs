//! Sending a report of a problem to the server. The web app's
//! `components/send-report.tsx`.

use serde_json::{Value, json};
use werk_app::action::{Action, TextKind};
use werk_app::load::Loader;
use werk_app::screen::{Block, Button, Screen};
use werk_core::i18n::current::tr1;

use super::block::{Cx, Page};

pub struct ReportPage {
    note: String,
    /// Whether the server can pass it on to the developer, and whether to.
    can_forward: bool,
    forward: bool,
    sending: bool,
    /// The code to give whoever looks into it, and why it stayed here.
    sent: Option<(String, Option<String>)>,
    error: String,
}

impl Default for ReportPage {
    fn default() -> Self {
        ReportPage {
            note: String::new(),
            can_forward: false,
            forward: true,
            sending: false,
            sent: None,
            error: String::new(),
        }
    }
}

fn player() -> String {
    match crate::device() {
        werk_media::Device::Tizen(major) => format!("Samsung TV, Tizen {major}"),
        werk_media::Device::Any => "computer".into(),
    }
}

impl ReportPage {
    fn send(&mut self, cx: &mut Cx<Self>) {
        if self.sending {
            return;
        }
        self.sending = true;
        self.error.clear();
        let client = cx.client().clone();
        let version = env!("CARGO_PKG_VERSION");
        let summary = format!("Werk {version} · {} · {}", player(), client.base);
        let body = json!({
            "kind": "report",
            "summary": summary,
            "details": werk_app::logbook::recent(),
            "note": self.note.trim(),
            "platform": "tizen",
            "appVersion": version,
            "device": player(),
            "forward": self.forward && self.can_forward,
        });
        cx.load(
            async move {
                client
                    .post::<Value>("/AIOStreams/Reports", &body)
                    .await
                    .map_err(|e| e.to_string())
            },
            |p, _, answer| {
                p.sending = false;
                match answer {
                    Ok(sent) => {
                        let text = |v: &Value| v.as_str().map(str::to_owned);
                        let code = text(&sent["forwarded"]).or_else(|| text(&sent["code"]));
                        p.sent = Some((code.unwrap_or_default(), text(&sent["forwardError"])));
                    }
                    Err(error) => p.error = error,
                }
            },
        );
    }
}

impl Page for ReportPage {
    fn open(&mut self, cx: &mut Cx<Self>) {
        cx.get(
            "/System/Info/Public",
            Vec::new(),
            |v| v["aiostreams"]["reports"]["forward"] == true,
            |p, _, forward| p.can_forward = forward.unwrap_or(false),
        );
    }

    fn screen(&self, _loader: &Loader) -> Screen {
        let mut blocks = vec![Block::Title("Send a report".into())];
        if let Some((code, stayed)) = &self.sent {
            blocks.push(Block::Text(
                "Give this code to whoever looks into it.".into(),
            ));
            blocks.push(Block::Code(code.clone()));
            if let Some(why) = stayed {
                blocks.push(Block::Text(tr1(
                    "It didn't reach the developer, only this server: {forwardError}",
                    "forwardError",
                    why,
                )));
            }
            blocks.push(Block::Buttons(vec![Button::new("done", "Done").primary()]));
        } else {
            blocks.push(Block::Text(
                "It carries this device's details and the app's recent log. Passwords and tokens are left out."
                    .into(),
            ));
            blocks.push(Block::Field {
                id: "note".into(),
                label: "What happened".into(),
                value: self.note.clone(),
                secret: false,
            });
            let mut buttons = vec![Button::new("send", "Send").primary()];
            if self.can_forward {
                let toggle = Button::new("forward", "Also send to the developer");
                buttons.push(if self.forward {
                    toggle.icon("check")
                } else {
                    toggle
                });
            }
            buttons.push(Button::new("done", "Cancel"));
            blocks.push(Block::Buttons(buttons));
            if !self.error.is_empty() {
                blocks.push(Block::Text(self.error.clone()));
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
            "note" => cx.edit("note", self.note.clone(), TextKind::Text),
            "forward" => self.forward = !self.forward,
            "send" => self.send(cx),
            "done" => return Some(Action::Back),
            _ => {}
        }
        None
    }

    fn text(&mut self, _cx: &mut Cx<Self>, _id: &str, value: &str, _done: bool) -> Option<Action> {
        self.note = value.chars().take(2000).collect();
        None
    }
}
