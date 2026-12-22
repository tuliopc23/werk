//! What a page is to the shell: state that takes keys and messages, and keeps
//! the Slint models in step with itself. Each page is one `View`; the shell
//! holds the ones visited, the last on top.

use std::any::Any;
use std::time::Instant;

use slint::{Model, VecModel};
use werk_app::action::{Action, FieldId};
use werk_app::keys::{Input, Key};
use werk_app::load::{Loader, Msg};
use werk_app::route::Route;

use crate::App;
use crate::pictures::Pictures;

/// What a page may reach while it handles something.
pub struct Ctx<'a> {
    pub app: &'a App,
    pub loader: &'a Loader,
    pub pictures: &'a mut Pictures,
    /// Device pixels to a logical one.
    pub ratio: f32,
    /// This page's number: work it asks of the loader comes back under it.
    // Read by the pages that load their own data (Item, Live, Sports, ...).
    #[allow(dead_code)]
    pub token: u64,
}

impl Ctx<'_> {
    /// A length in logical pixels as device pixels.
    pub fn px(&self, logical: f32) -> u32 {
        (logical * self.ratio).round() as u32
    }
}

/// How the top bar shows while a page is up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Chrome {
    /// The tab with focus.
    pub tab: Option<usize>,
    pub account: bool,
    /// The tab of the page that is up, if it is one.
    pub current: Option<usize>,
    /// The bar steps aside while focus is in the page's rows.
    pub shown: bool,
}

impl Default for Chrome {
    fn default() -> Self {
        Chrome {
            tab: None,
            account: false,
            current: None,
            shown: true,
        }
    }
}

/// What the keyboard did with a field the page asked for.
#[derive(Debug, Clone, PartialEq)]
pub enum TextEvent {
    /// The text so far, where the app has the editing (the desktop preview).
    Changed(String),
    Entered(String),
    Cancelled,
}

pub trait View {
    fn route(&self) -> &Route;

    /// Puts focus on the `at`th thing that takes it, of the open menu or
    /// else the page; false past the last.
    #[cfg(test)]
    fn focus_nth(&mut self, _at: usize) -> bool {
        false
    }

    /// The page has opened: start what it shows loading.
    fn open(&mut self, cx: &mut Ctx);

    /// What a key asks of the app, or nothing when the page took it.
    fn input(&mut self, cx: &mut Ctx, input: Input, now: Instant) -> Option<Action>;

    /// Keys that do something else when held, where focus is.
    fn holdable(&self, _key: Key) -> bool {
        false
    }

    /// Something that moves on its own, such as a hero changing over, is due.
    fn tick(&mut self, _now: Instant) {}

    fn deadline(&self) -> Option<Instant> {
        None
    }

    /// A message from the loader that is not the shell's own; handed back
    /// when it isn't the page's.
    fn message(&mut self, _cx: &mut Ctx, msg: Msg) -> Option<Msg> {
        Some(msg)
    }

    /// What the page asked `Loader::spawn` for has come back.
    fn data(&mut self, _cx: &mut Ctx, _data: Box<dyn Any + Send>) {}

    /// What happened to a field the page asked the keyboard to fill.
    fn text(&mut self, _cx: &mut Ctx, _field: FieldId, _event: TextEvent) {}

    /// The page is leaving; anything it still has for the host's player.
    fn close(&mut self, _cx: &mut Ctx) -> Vec<werk_media::Command> {
        Vec::new()
    }

    /// What the host's player saw.
    fn player(&mut self, _cx: &mut Ctx, _event: werk_media::Event) {}

    /// An action the page's own work arrived at, to be carried out.
    fn take_action(&mut self) -> Option<Action> {
        None
    }

    /// The page's deadline has come.
    fn timed(&mut self, _cx: &mut Ctx, _now: Instant) {}

    /// Brings the Slint models up to date with the page's state. Called after
    /// anything that may have changed it, and when the page comes back to the
    /// top, so it must leave a screen another page has drawn over right.
    fn sync(&mut self, cx: &mut Ctx);

    /// A number that changes whenever focus moves, so the shell can make the
    /// sound of it.
    /// The art of the title one is on, for the wash behind the page.
    fn art(&self) -> Option<String> {
        None
    }

    fn focus_mark(&self) -> u64 {
        0
    }

    fn chrome(&self) -> Chrome {
        Chrome::default()
    }

    /// Whether what the page first shows has arrived, for the start motion to
    /// leave.
    fn ready(&self) -> bool {
        true
    }
}

/// Sets a model to `next`, telling Slint only about the entries that changed.
pub fn update<T: Clone + PartialEq + 'static>(model: &VecModel<T>, next: Vec<T>) {
    for (i, value) in next.iter().enumerate() {
        match model.row_data(i) {
            Some(old) if old == *value => {}
            Some(_) => model.set_row_data(i, value.clone()),
            None => model.push(value.clone()),
        }
    }
    while model.row_count() > next.len() {
        model.remove(model.row_count() - 1);
    }
}
