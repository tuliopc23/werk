//! The interface and the shell that keeps it in step with the app: remote keys
//! go to the page's state, loaded data comes back to it, and the Slint models
//! are updated in place from it.

mod page;
mod pages;
mod pictures;
pub mod session;
pub mod settings;
mod shell;

slint::include_modules!();

pub use shell::{Shell, key_from_text};
pub use werk_app::action::Action;
