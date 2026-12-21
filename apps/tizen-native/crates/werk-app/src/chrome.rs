//! The top bar every top-level page shares: its tabs and the account button.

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
    vec![
        Tab::Home,
        Tab::Sports,
        Tab::Discover,
        Tab::Search,
        Tab::Library,
    ]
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
