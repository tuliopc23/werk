//! What asks whether to watch a programme as it starts.

use werk_app::action::Action;
use werk_app::load::Loader;
use werk_app::route::Route;
use werk_app::screen::{Block, Button, Screen};

use super::block::{Cx, Page};

pub struct ReminderPage {
    pub channel_id: String,
    pub title: String,
    pub channel: String,
}

impl Page for ReminderPage {
    fn screen(&self, _loader: &Loader) -> Screen {
        Screen {
            blocks: vec![
                Block::Space(160.0),
                Block::Title(self.title.clone()),
                Block::Text(if self.channel.is_empty() {
                    "Kicking off now".into()
                } else {
                    format!("Starting now on {}", self.channel)
                }),
                Block::Buttons(vec![
                    Button::new("watch", "Watch").icon("play").primary(),
                    Button::new("dismiss", "Dismiss"),
                ]),
            ],
            ..Default::default()
        }
    }

    fn activate(&mut self, _cx: &mut Cx<Self>, id: &str) -> Option<Action> {
        match id {
            // A match's reminder leads to its page, which finds the channel.
            "watch" => match super::sports::open(&self.channel_id) {
                Some(Action::Open(page)) => Some(Action::Replace(page)),
                _ => Some(Action::Replace(Route::Play {
                    item_id: self.channel_id.clone(),
                    start_ms: None,
                    version: None,
                })),
            },
            "dismiss" => Some(Action::Back),
            _ => None,
        }
    }
}
