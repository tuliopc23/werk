//! The pages visited and what is open over them. Back closes what is open
//! over the page first, then leaves the page, then leaves the app.

use crate::route::Route;

/// Something shown over a page, which Back closes before it leaves the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModalKind {
    Menu,
    Dialog,
    Sheet,
    Keyboard,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackOutcome {
    ClosedModal,
    Popped,
    /// Back at the root with nothing open: the app leaves.
    Exit,
}

#[derive(Debug, Clone)]
pub struct Nav {
    stack: Vec<Route>,
    modal: Option<ModalKind>,
}

impl Nav {
    pub fn new(root: Route) -> Self {
        Nav {
            stack: vec![root],
            modal: None,
        }
    }

    pub fn current(&self) -> &Route {
        // The stack never empties.
        &self.stack[self.stack.len() - 1]
    }

    pub fn root(&self) -> &Route {
        &self.stack[0]
    }

    pub fn depth(&self) -> usize {
        self.stack.len()
    }

    pub fn stack(&self) -> &[Route] {
        &self.stack
    }

    pub fn modal(&self) -> Option<ModalKind> {
        self.modal
    }

    /// Goes to a page and keeps the one it left to come back to. The page
    /// already open is not opened again.
    pub fn push(&mut self, route: Route) {
        self.modal = None;
        if *self.current() != route {
            self.stack.push(route);
        }
    }

    /// Goes to the root's page by unwinding to it, or opens `route` over the
    /// stack: a tab already under the current page is returned to, not
    /// stacked again.
    pub fn go(&mut self, route: Route) {
        if route == *self.root() {
            self.modal = None;
            self.stack.truncate(1);
        } else {
            self.push(route);
        }
    }

    /// Takes the current page's place, as a sign-in does for the page that
    /// asked for it.
    pub fn replace(&mut self, route: Route) {
        self.modal = None;
        let top = self.stack.len() - 1;
        self.stack[top] = route;
    }

    /// Starts over from `root`, as when the account changes.
    pub fn reset(&mut self, root: Route) {
        self.modal = None;
        self.stack.clear();
        self.stack.push(root);
    }

    pub fn open_modal(&mut self, kind: ModalKind) {
        self.modal = Some(kind);
    }

    pub fn close_modal(&mut self) {
        self.modal = None;
    }

    pub fn back(&mut self) -> BackOutcome {
        if self.modal.take().is_some() {
            return BackOutcome::ClosedModal;
        }
        if self.stack.len() > 1 {
            self.stack.pop();
            return BackOutcome::Popped;
        }
        BackOutcome::Exit
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: &str) -> Route {
        Route::Item { id: id.into() }
    }

    #[test]
    fn back_closes_a_modal_then_a_page_then_leaves() {
        let mut nav = Nav::new(Route::Home);
        nav.push(item("a"));
        nav.open_modal(ModalKind::Menu);
        assert_eq!(nav.back(), BackOutcome::ClosedModal);
        assert_eq!(nav.current(), &item("a"));
        assert_eq!(nav.back(), BackOutcome::Popped);
        assert_eq!(nav.current(), &Route::Home);
        assert_eq!(nav.back(), BackOutcome::Exit);
        assert_eq!(nav.depth(), 1);
    }

    #[test]
    fn opening_the_page_already_open_does_nothing() {
        let mut nav = Nav::new(Route::Home);
        nav.push(Route::Sports);
        nav.push(Route::Sports);
        assert_eq!(nav.depth(), 2);
    }

    #[test]
    fn going_to_the_root_unwinds_to_it() {
        let mut nav = Nav::new(Route::Home);
        nav.push(Route::Sports);
        nav.push(item("a"));
        nav.go(Route::Home);
        assert_eq!(nav.stack(), &[Route::Home]);
        nav.go(Route::Search);
        assert_eq!(nav.stack(), &[Route::Home, Route::Search]);
    }

    #[test]
    fn replace_and_reset_close_what_is_open() {
        let mut nav = Nav::new(Route::Servers);
        nav.open_modal(ModalKind::Dialog);
        nav.replace(Route::SignIn);
        assert_eq!(nav.modal(), None);
        assert_eq!(nav.stack(), &[Route::SignIn]);
        nav.push(Route::Pair);
        nav.reset(Route::Home);
        assert_eq!(nav.stack(), &[Route::Home]);
    }
}
