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
                Block::Text(format!("Starting now on {}", self.channel)),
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
            "watch" => Some(Action::Replace(Route::Play {
                item_id: self.channel_id.clone(),
                start_ms: None,
                version: None,
            })),
            "dismiss" => Some(Action::Back),
            _ => None,
        }
    }
}
