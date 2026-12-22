//! The part of the server's Jellyfin API the app speaks, as `web/src/lib/jellyfin` does.

pub mod artwork;
pub mod client;
pub mod types;

pub use artwork::Artwork;
pub use client::{Client, Device};
pub use types::{Item, ItemExt, ItemList, UserData};
