//! Watch parties: invites, what the relay and this device say to each other,
//! and keeping a player on the party's timeline.

pub mod codes;
pub mod follow;
pub mod session;

pub use codes::{DEFAULT_RELAY, Invite, Keys};
