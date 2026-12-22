//! The top bar every top-level page shares: its tabs and the account button.

use std::sync::atomic::{AtomicBool, Ordering};

use crate::focus::{Entry, Zone, ZoneId};
use crate::metrics::*;

pub const TABS: ZoneId = ZoneId(0);
pub const ACCOUNT: ZoneId = ZoneId(1);
/// The first zone id a page may use for its own zones.
pub const FIRST_PAGE_ZONE: u32 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Home,
    Sports,
    Discover,
    Search,
    Live,
    Library,
}

/// The tabs the bar shows now.
pub fn default_tabs() -> Vec<Tab> {
    let mut tabs = vec![
        Tab::Home,
        Tab::Sports,
        Tab::Discover,
        Tab::Search,
        Tab::Live,
        Tab::Library,
    ];
    if SPORTS_HIDDEN.load(Ordering::Relaxed) {
        tabs.retain(|t| *t != Tab::Sports);
    }
    if !LIVE_SHOWN.load(Ordering::Relaxed) {
        tabs.retain(|t| *t != Tab::Live);
    }
    tabs
}

/// Where `tab` stands on the bar.
pub fn place(tab: Tab) -> Option<usize> {
    default_tabs().iter().position(|t| *t == tab)
}

static SPORTS_HIDDEN: AtomicBool = AtomicBool::new(false);
static LIVE_SHOWN: AtomicBool = AtomicBool::new(false);

/// The account's "Sports: Hidden".
pub fn hide_sports(hidden: bool) {
    SPORTS_HIDDEN.store(hidden, Ordering::Relaxed);
}

/// Whether the server has Live TV and the account shows it.
pub fn show_live(shown: bool) {
    LIVE_SHOWN.store(shown, Ordering::Relaxed);
}

/// The bar's band: its tabs, centred, entered on `current`, and the account
/// button at the right.
pub fn band(tabs: &[Tab], current: usize) -> Vec<Zone> {
    let tabs_width = tabs.len() as f32 * (TAB_WIDTH + TAB_GAP) - TAB_GAP;
    vec![
        Zone::row(
            TABS,
            tabs.len(),
            (WIDTH - tabs_width) / 2.0,
            TAB_WIDTH,
            TAB_GAP,
            tabs_width,
        )
        .entry(Entry::At(current)),
        Zone::row(ACCOUNT, 1, ACCOUNT_X, 48.0, 0.0, 48.0),
    ]
}

static RAIL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Stands the navigation down the side, or across the top.
pub fn use_rail(on: bool) {
    RAIL.store(on, std::sync::atomic::Ordering::Relaxed);
}

pub fn rail() -> bool {
    RAIL.load(std::sync::atomic::Ordering::Relaxed)
}
