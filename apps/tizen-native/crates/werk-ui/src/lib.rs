//! The interface and the shell that keeps it in step with the app: remote keys
//! go to the page's state, loaded data comes back to it, and the Slint models
//! are updated in place from it.

pub mod languages;
mod page;
mod pages;
mod party;
mod pictures;
mod preview;
mod queue;
mod reminders;
pub mod session;
pub mod settings;

static DEVICE: std::sync::OnceLock<werk_media::Device> = std::sync::OnceLock::new();

/// Which player the host has, told once at the start.
pub fn set_device(device: werk_media::Device) {
    let _ = DEVICE.set(device);
}

pub(crate) fn device() -> werk_media::Device {
    DEVICE.get().copied().unwrap_or(werk_media::Device::Any)
}
mod shell;

/// The interface as Slint compiles it; its own code keeps its own rules.
mod generated {
    #![allow(clippy::all, clippy::unwrap_used, clippy::expect_used, clippy::panic)]
    slint::include_modules!();
}
pub use generated::*;

pub use shell::{Shell, key_from_text};
pub use werk_app::action::Action;
