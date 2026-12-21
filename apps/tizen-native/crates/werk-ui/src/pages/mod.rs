//! One module per page. A page is a `View` over the state in `werk-app`; a
//! route with no page built yet gets a `Placeholder`.

pub mod home;
pub mod placeholder;

use werk_app::route::Route;
use werk_core::home::Prefs;

use crate::page::View;

/// The page for a route.
pub fn build(route: &Route, prefs: &Prefs) -> Box<dyn View> {
    match route {
        Route::Home => Box::new(home::HomePage::new(prefs.clone())),
        other => Box::new(placeholder::Placeholder::new(other.clone())),
    }
}

/// The Slint page a route is drawn by.
pub fn page_of(route: &Route) -> crate::Page {
    use crate::Page;
    match route {
        Route::Servers => Page::Servers,
        Route::SignIn => Page::SignIn,
        Route::Pair => Page::Pair,
        Route::Home => Page::Home,
        Route::Sports => Page::Sports,
        Route::Competition { .. } => Page::Competition,
        Route::Team { .. } => Page::Team,
        Route::Match { .. } => Page::Match,
        Route::Live => Page::Live,
        Route::Calendar => Page::Calendar,
        Route::Search => Page::Search,
        Route::Discover { .. } => Page::Discover,
        Route::Library { .. } => Page::Library,
        Route::Favourites => Page::Favourites,
        Route::History => Page::History,
        Route::Settings { .. } => Page::Settings,
        Route::Item { .. } => Page::Item,
        Route::Person { .. } => Page::Person,
        Route::Play { .. } => Page::Play,
        Route::Trailer { .. } => Page::Trailer,
        Route::PlayLink => Page::PlayLink,
    }
}
