//! A route whose page is not built yet: its name, centred, so Back and the
//! stack can be walked.

use std::time::Instant;

use slint::ComponentHandle;
use werk_app::action::Action;
use werk_app::keys::{Input, Key};
use werk_app::route::Route;

use crate::Router;
use crate::page::{Ctx, View};

pub struct Placeholder {
    route: Route,
}

impl Placeholder {
    pub fn new(route: Route) -> Self {
        Placeholder { route }
    }
}

impl View for Placeholder {
    fn route(&self) -> &Route {
        &self.route
    }

    fn open(&mut self, _cx: &mut Ctx) {}

    fn input(&mut self, _cx: &mut Ctx, input: Input, _now: Instant) -> Option<Action> {
        match input {
            Input::Press {
                key: Key::Back | Key::Exit,
                ..
            } => Some(Action::Back),
            _ => None,
        }
    }

    fn sync(&mut self, cx: &mut Ctx) {
        cx.app.global::<Router>().set_name(self.route.name().into());
    }
}
