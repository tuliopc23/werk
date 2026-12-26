//! One module per page. A page is a `View` over the state in `werk-app`.

pub mod block;
pub mod browse;
pub mod cast;
pub mod common;
pub mod entry;
pub(crate) mod groups;
pub mod guide;
pub mod held;
pub mod history;
pub mod home;
pub mod live;
pub mod menu;
pub mod party;
pub mod pick;
pub mod play;
pub mod reminder;
pub mod report;
pub mod search;
pub mod settings;
pub mod sports;
pub mod title;
pub mod trailer;
pub mod who;

use werk_app::route::Route;
use werk_core::home::Prefs;

use crate::page::View;

fn view<P: block::Page>(route: &Route, page: P) -> Box<dyn View> {
    Box::new(block::BlockView::new(route.clone(), page))
}

/// The page for a route.
pub fn build(route: &Route, prefs: &Prefs) -> Box<dyn View> {
    match route {
        Route::PlayLink { url } => Box::new(trailer::TrailerPage::link(route.clone(), url.clone())),
        Route::Home => Box::new(home::HomePage::new(prefs.clone())),
        Route::Servers => view(route, entry::ServersPage::default()),
        Route::SignIn => view(route, entry::SignInPage::new()),
        Route::Pair => view(route, entry::PairPage::new()),
        Route::Who => view(route, who::WhoPage::default()),
        Route::Report => view(route, report::ReportPage::default()),
        Route::Cast { item_id, start_ms } => {
            view(route, cast::CastPage::new(item_id.as_deref(), *start_ms))
        }
        Route::Party { item_id, start_ms } => {
            view(route, party::PartyPage::new(item_id.as_deref(), *start_ms))
        }
        Route::Item { id } => view(route, title::ItemPage::new(id.clone())),
        Route::Person { id } => view(route, title::PersonPage::new(id.clone())),
        Route::Pick { what, item_id } => view(route, pick::PickPage::new(what, item_id)),
        Route::Discover { view_id } => view(route, browse::CatalogPage::new(true, view_id.clone())),
        Route::Library { view_id } => view(
            route,
            browse::CatalogPage::new(false, Some(view_id.clone())),
        ),
        Route::Search => view(route, search::SearchPage::default()),
        Route::Favourites => view(route, browse::FavouritesPage::default()),
        Route::History => view(route, history::HistoryPage::default()),
        Route::Calendar => view(route, browse::CalendarPage::default()),
        Route::Live => view(route, live::LivePage::default()),
        Route::Guide => view(route, guide::GuidePage::new()),
        Route::Reminder {
            channel_id,
            title,
            channel,
        } => view(
            route,
            reminder::ReminderPage {
                channel_id: channel_id.clone(),
                title: title.clone(),
                channel: channel.clone(),
            },
        ),
        Route::Sports => view(route, sports::HubPage::default()),
        Route::Sport { sport } => view(route, sports::SportPage::new(sport)),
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
        Route::Play { .. } => Box::new(play::PlayPage::new(route.clone())),
        Route::Trailer { item_id } => {
            Box::new(trailer::TrailerPage::new(route.clone(), item_id.clone()))
        }
    }
}

/// The Slint page a route is drawn by.
pub fn page_of(route: &Route) -> crate::Page {
    use crate::Page;
    match route {
        Route::Servers => Page::Servers,
        Route::SignIn => Page::SignIn,
        Route::Pair => Page::Pair,
        Route::Who => Page::SignIn,
        Route::Report => Page::Settings,
        Route::Cast { .. } | Route::Party { .. } => Page::Settings,
        Route::Home => Page::Home,
        Route::Sports | Route::Sport { .. } => Page::Sports,
        Route::Competition { .. } => Page::Competition,
        Route::Team { .. } => Page::Team,
        Route::Match { .. } => Page::Match,
        Route::Live | Route::Guide | Route::Reminder { .. } => Page::Live,
        Route::Calendar => Page::Calendar,
        Route::Search => Page::Search,
        Route::Discover { .. } => Page::Discover,
        Route::Library { .. } => Page::Library,
        Route::Favourites => Page::Favourites,
        Route::History => Page::History,
        Route::Settings { .. } => Page::Settings,
        Route::Item { .. } | Route::Pick { .. } => Page::Item,
        Route::Person { .. } => Page::Person,
        Route::Play { .. } => Page::Play,
        Route::Trailer { .. } | Route::PlayLink { .. } => Page::Trailer,
    }
}

/// What the pages' tests stand on.
#[cfg(test)]
pub(crate) mod testing {
    use std::sync::Arc;

    use werk_app::load::Loader;
    use werk_core::jellyfin::{Client, Device};
    use werk_storage::WerkStorage;

    pub(crate) fn loader(runtime: &tokio::runtime::Runtime) -> Loader {
        let device = Device {
            name: "test".into(),
            id: "test".into(),
            version: "0".into(),
        };
        // Nothing listens here: what is saved stays on the device.
        let http = werk_core::build_http_client("test").expect("client");
        let client = Client::new(http, "http://127.0.0.1:9", device).signed_in("t", "u");
        let store = Arc::new(WerkStorage::open_in_memory().expect("store"));
        Loader::new(runtime.handle().clone(), client, store, Arc::new(|_| {}))
    }
}
