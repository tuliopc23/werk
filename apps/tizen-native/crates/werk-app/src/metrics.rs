//! The web app's geometry on a TV, in logical pixels of its 1280 x 720 page.

pub const WIDTH: f32 = 1280.0;
pub const HEIGHT: f32 = 720.0;

/// The pinned hero: 46% of the height and 0.3 of the top bar's.
pub const HERO_HEIGHT: f32 = 0.46 * HEIGHT + 0.3 * (5.75 * 16.0 + 2.0);
/// Where rows and the hero's text start.
pub const ROW_X: f32 = 40.0;
pub const CARD_GAP: f32 = 16.0;
pub const POSTER_WIDTH: f32 = 165.7;
pub const POSTER_HEIGHT: f32 = 248.6;
pub const WIDE_WIDTH: f32 = 304.0;
pub const WIDE_HEIGHT: f32 = 171.0;
/// A row's header and the gap under it, above its cards.
pub const ROW_HEADER: f32 = 52.0;
/// A card's caption and the room below it.
pub const ROW_CAPTION: f32 = 71.0;
/// Room above the first row.
pub const ROWS_TOP: f32 = 32.0;
pub const ROWS_GAP: f32 = 40.0;
/// Where the focused row's top sits under the hero.
pub const ROW_SNAP: f32 = 24.0;

pub const TAB_WIDTH: f32 = 52.0;
pub const TAB_GAP: f32 = 4.0;
/// The account button's left edge.
pub const ACCOUNT_X: f32 = 1185.0;

pub const SEE_ALL_X: f32 = 1169.2;
pub const SEE_ALL_WIDTH: f32 = 94.8;
