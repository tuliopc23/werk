//! One module per page. A page is a `View` over the state in `werk-app`; a
//! route with no page built yet gets a `Placeholder`.

pub mod block;
pub mod browse;
pub mod common;
pub mod entry;
pub mod home;
pub mod live;
pub mod placeholder;
pub mod play;
pub mod settings;
pub mod sports;
pub mod title;

use werk_app::route::Route;
use werk_core::home::Prefs;

use crate::page::View;

fn view<P: block::Page>(route: &Route, page: P) -> Box<dyn View> {
    Box::new(block::BlockView::new(route.clone(), page))
}

/// The page for a route.
pub fn build(route: &Route, prefs: &Prefs) -> Box<dyn View> {
    match route {
        Route::Home => Box::new(home::HomePage::new(prefs.clone())),
        Route::Servers => view(route, entry::ServersPage::default()),
        Route::SignIn => view(route, entry::SignInPage::new()),
        Route::Pair => view(route, entry::PairPage::new()),
        Route::Item { id } => view(route, title::ItemPage::new(id.clone())),
        Route::Person { id } => view(route, title::PersonPage::new(id.clone())),
        Route::Discover { view_id } => view(route, browse::CatalogPage::new(true, view_id.clone())),
        Route::Library { view_id } => view(
            route,
            browse::CatalogPage::new(false, Some(view_id.clone())),
        ),
        Route::Search => view(route, browse::SearchPage::default()),
        Route::Favourites => view(route, browse::FavouritesPage::default()),
        Route::History => view(route, browse::HistoryPage::default()),
        Route::Calendar => view(route, browse::CalendarPage::default()),
        Route::Live => view(route, live::LivePage::default()),
        Route::Sports => view(route, sports::HubPage::default()),
        Route::Competition { sport, league } => {
            view(route, sports::CompetitionPage::new(sport, league))
        }
        Route::Team {
            sport,
            league,
            team_id,
        } => view(route, sports::TeamPage::new(sport, league, team_id)),
        Route::Match {
            sport,
            league,
            event_id,
        } => view(route, sports::MatchPage::new(sport, league, event_id)),
        Route::Settings { section } => view(route, settings::SettingsPage::new(section.as_deref())),
        Route::Play { .. } | Route::Trailer { .. } => Box::new(play::PlayPage::new(route.clone())),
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
