//! Where the app can be: one route per page of the web app's router
//! (`packages/web/src/router.tsx`) plus the entry pages (servers, sign-in,
//! phone setup).

use crate::chrome::Tab;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Route {
    Servers,
    SignIn,
    Pair,
    /// Moving to another profile of this configuration.
    Who,
    /// Watching together; with a title, what starting a party plays.
    Party {
        item_id: Option<String>,
        start_ms: i64,
    },
    /// Sending a report of a problem.
    Report,
    /// Play on another device; with a title, what picking one plays there.
    Cast {
        item_id: Option<String>,
        start_ms: i64,
    },
    Home,
    Sports,
    Sport {
        sport: String,
    },
    Competition {
        sport: String,
        league: String,
    },
    Team {
        sport: String,
        league: String,
        team_id: String,
    },
    Match {
        sport: String,
        league: String,
        event_id: String,
    },
    Live,
    /// Channels against time.
    Guide,
    /// A programme asked about as it starts.
    Reminder {
        channel_id: String,
        title: String,
        channel: String,
    },
    Calendar,
    Search,
    Discover {
        view_id: Option<String>,
    },
    Library {
        view_id: String,
    },
    Favourites,
    History,
    Settings {
        section: Option<String>,
    },
    Item {
        id: String,
    },
    Person {
        id: String,
    },
    Play {
        item_id: String,
        start_ms: Option<i64>,
        version: Option<String>,
    },
    Trailer {
        item_id: String,
    },
    /// A choice about one title: a version, a playlist, a random episode.
    Pick {
        what: String,
        item_id: String,
    },
    /// A pasted address, outside any title.
    PlayLink {
        url: String,
    },
}

/// The route a top-bar tab opens.
pub fn route_for(tab: Tab) -> Route {
    match tab {
        Tab::Home => Route::Home,
        Tab::Sports => Route::Sports,
        Tab::Discover => Route::Discover { view_id: None },
        Tab::Search => Route::Search,
        Tab::Live => Route::Live,
        Tab::Library => Route::Favourites,
    }
}

fn encode(part: &str) -> String {
    let mut out = String::with_capacity(part.len());
    for byte in part.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b':' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

fn decode(part: &str) -> Option<String> {
    let bytes = part.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = part.get(i + 1..i + 3)?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

impl Route {
    /// The web app's path for this page, with an app-only page under its own.
    pub fn path(&self) -> String {
        match self {
            Route::Servers => "/servers".into(),
            Route::SignIn => "/sign-in".into(),
            Route::Pair => "/pair".into(),
            Route::Who => "/who".into(),
            Route::Report => "/report".into(),
            Route::Cast { item_id, start_ms } => item_id
                .as_ref()
                .map_or_else(|| "/cast".into(), |id| format!("/cast/{id}/{start_ms}")),
            Route::Party { item_id, start_ms } => item_id
                .as_ref()
                .map_or_else(|| "/party".into(), |id| format!("/party/{id}/{start_ms}")),
            Route::Home => "/".into(),
            Route::Sports => "/sports".into(),
            Route::Sport { sport } => format!("/sports/{}", encode(sport)),
            Route::Competition { sport, league } => {
                format!("/sports/{}/{}", encode(sport), encode(league))
            }
            Route::Team {
                sport,
                league,
                team_id,
            } => format!(
                "/sports/{}/{}/team/{}",
                encode(sport),
                encode(league),
                encode(team_id)
            ),
            Route::Match {
                sport,
                league,
                event_id,
            } => format!(
                "/sports/{}/{}/match/{}",
                encode(sport),
                encode(league),
                encode(event_id)
            ),
            Route::Live => "/live".into(),
            Route::Guide => "/live/guide".into(),
            Route::Reminder {
                channel_id,
                title,
                channel,
            } => format!(
                "/reminder/{}/{}/{}",
                encode(channel_id),
                encode(title),
                encode(channel)
            ),
            Route::Calendar => "/calendar".into(),
            Route::Search => "/search".into(),
            Route::Discover { view_id: None } => "/discover".into(),
            Route::Discover {
                view_id: Some(view),
            } => format!("/discover/{}", encode(view)),
            Route::Library { view_id } => format!("/library/{}", encode(view_id)),
            Route::Favourites => "/favourites".into(),
            Route::History => "/history".into(),
            Route::Settings { section: None } => "/settings".into(),
            Route::Settings {
                section: Some(section),
            } => format!("/settings#{}", encode(section)),
            Route::Item { id } => format!("/item/{}", encode(id)),
            Route::Person { id } => format!("/person/{}", encode(id)),
            Route::Pick { what, item_id } => {
                format!("/pick/{}/{}", encode(what), encode(item_id))
            }
            Route::Play {
                item_id,
                start_ms,
                version,
            } => {
                let mut path = format!("/play/{}", encode(item_id));
                let mut query = Vec::new();
                if let Some(start) = start_ms {
                    query.push(format!("start={start}"));
                }
                if let Some(version) = version {
                    query.push(format!("version={}", encode(version)));
                }
                if !query.is_empty() {
                    path.push('?');
                    path.push_str(&query.join("&"));
                }
                path
            }
            Route::Trailer { item_id } => format!("/play/trailer/{}", encode(item_id)),
            Route::PlayLink { url } => format!("/play/link/{}", encode(url)),
        }
    }

    /// The route a path names; the inverse of `path`.
    pub fn parse(path: &str) -> Option<Route> {
        let (path, query) = match path.split_once('?') {
            Some((path, query)) => (path, Some(query)),
            None => (path, None),
        };
        let (path, fragment) = match path.split_once('#') {
            Some((path, fragment)) => (path, Some(fragment)),
            None => (path, None),
        };
        let parts: Vec<&str> = path.trim_matches('/').split('/').collect();
        let part = |i: usize| parts.get(i).and_then(|p| decode(p));
        let route = match parts.as_slice() {
            [""] => Route::Home,
            ["servers"] => Route::Servers,
            ["sign-in"] => Route::SignIn,
            ["pair"] => Route::Pair,
            ["who"] => Route::Who,
            ["report"] => Route::Report,
            ["cast"] => Route::Cast {
                item_id: None,
                start_ms: 0,
            },
            ["cast", id, start] => Route::Cast {
                item_id: Some((*id).to_owned()),
                start_ms: start.parse().unwrap_or(0),
            },
            ["party"] => Route::Party {
                item_id: None,
                start_ms: 0,
            },
            ["party", id, start] => Route::Party {
                item_id: Some((*id).to_owned()),
                start_ms: start.parse().unwrap_or(0),
            },
            ["sports"] => Route::Sports,
            ["sports", _] => Route::Sport { sport: part(1)? },
            ["sports", _, _] => Route::Competition {
                sport: part(1)?,
                league: part(2)?,
            },
            ["sports", _, _, "team", _] => Route::Team {
                sport: part(1)?,
                league: part(2)?,
                team_id: part(4)?,
            },
            ["sports", _, _, "match", _] => Route::Match {
                sport: part(1)?,
                league: part(2)?,
                event_id: part(4)?,
            },
            ["live"] => Route::Live,
            ["live", "guide"] => Route::Guide,
            ["reminder", _, _, _] => Route::Reminder {
                channel_id: part(1)?,
                title: part(2)?,
                channel: part(3)?,
            },
            ["calendar"] => Route::Calendar,
            ["search"] => Route::Search,
            ["discover"] => Route::Discover { view_id: None },
            ["discover", _] => Route::Discover {
                view_id: Some(part(1)?),
            },
            ["library", _] => Route::Library { view_id: part(1)? },
            ["favourites"] => Route::Favourites,
            ["history"] => Route::History,
            ["settings"] => Route::Settings {
                section: match fragment {
                    Some(section) => Some(decode(section)?),
                    None => None,
                },
            },
            ["pick", _, _] => Route::Pick {
                what: part(1)?,
                item_id: part(2)?,
            },
            ["item", _] => Route::Item { id: part(1)? },
            ["person", _] => Route::Person { id: part(1)? },
            ["play", "link", _] => Route::PlayLink { url: part(2)? },
            ["play", "trailer", _] => Route::Trailer { item_id: part(2)? },
            ["play", _] => {
                let mut start_ms = None;
                let mut version = None;
                for pair in query
                    .unwrap_or_default()
                    .split('&')
                    .filter(|p| !p.is_empty())
                {
                    match pair.split_once('=')? {
                        ("start", value) => start_ms = Some(value.parse().ok()?),
                        ("version", value) => version = Some(decode(value)?),
                        _ => {}
                    }
                }
                Route::Play {
                    item_id: part(1)?,
                    start_ms,
                    version,
                }
            }
            _ => return None,
        };
        Some(route)
    }

    /// A short name for logs and the stand-in page of a route not built yet.
    pub fn name(&self) -> &'static str {
        match self {
            Route::Servers => "Servers",
            Route::SignIn => "Sign in",
            Route::Pair => "Phone setup",
            Route::Who => "Who's watching?",
            Route::Report => "Send a report",
            Route::Cast { .. } => "Play on another device",
            Route::Party { .. } => "Watch party",
            Route::Home => "Home",
            Route::Sports => "Sports",
            Route::Sport { .. } => "Sport",
            Route::Competition { .. } => "Competition",
            Route::Team { .. } => "Team",
            Route::Match { .. } => "Match",
            Route::Live => "Live TV",
            Route::Guide => "Guide",
            Route::Reminder { .. } => "Reminder",
            Route::Calendar => "Calendar",
            Route::Search => "Search",
            Route::Discover { .. } => "Discover",
            Route::Library { .. } => "Library",
            Route::Favourites => "Favourites",
            Route::History => "History",
            Route::Settings { .. } => "Settings",
            Route::Item { .. } => "Title",
            Route::Pick { .. } => "Choose",
            Route::Person { .. } => "Person",
            Route::Play { .. } => "Player",
            Route::Trailer { .. } => "Trailer",
            Route::PlayLink { .. } => "Play a link",
        }
    }

    /// Whether the page is one the top bar's tabs lead to.
    pub fn tab(&self) -> Option<Tab> {
        match self {
            Route::Home => Some(Tab::Home),
            Route::Sports => Some(Tab::Sports),
            Route::Discover { view_id: None } => Some(Tab::Discover),
            Route::Search => Some(Tab::Search),
            Route::Live | Route::Guide => Some(Tab::Live),
            Route::Favourites => Some(Tab::Library),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn every_route() -> Vec<Route> {
        vec![
            Route::Servers,
            Route::SignIn,
            Route::Pair,
            Route::Who,
            Route::Report,
            Route::Cast {
                item_id: Some("a".into()),
                start_ms: 5000,
            },
            Route::Party {
                item_id: Some("a".into()),
                start_ms: 5000,
            },
            Route::Home,
            Route::Sports,
            Route::Competition {
                sport: "soccer".into(),
                league: "eng.1".into(),
            },
            Route::Team {
                sport: "soccer".into(),
                league: "eng.1".into(),
                team_id: "359".into(),
            },
            Route::Match {
                sport: "soccer".into(),
                league: "eng.1".into(),
                event_id: "7 8/9".into(),
            },
            Route::Live,
            Route::Guide,
            Route::Reminder {
                channel_id: "c1".into(),
                title: "News at ten".into(),
                channel: "One/HD".into(),
            },
            Route::Calendar,
            Route::Search,
            Route::Discover { view_id: None },
            Route::Discover {
                view_id: Some("a1b2c3".into()),
            },
            Route::Library {
                view_id: "a1b2c3".into(),
            },
            Route::Favourites,
            Route::History,
            Route::Settings { section: None },
            Route::Settings {
                section: Some("account".into()),
            },
            Route::Item {
                id: "0123456789abcdef".into(),
            },
            Route::Person { id: "p1".into() },
            Route::Play {
                item_id: "i1".into(),
                start_ms: None,
                version: None,
            },
            Route::Play {
                item_id: "i1".into(),
                start_ms: Some(61_000),
                version: Some("v 2".into()),
            },
            Route::Trailer {
                item_id: "i1".into(),
            },
            Route::PlayLink {
                url: "https://h/a.mkv?x=1&y=2".into(),
            },
        ]
    }

    #[test]
    fn every_route_round_trips_through_its_path() {
        for route in every_route() {
            let path = route.path();
            assert_eq!(Route::parse(&path), Some(route.clone()), "{path}");
        }
    }

    #[test]
    fn paths_are_the_web_apps() {
        assert_eq!(Route::Home.path(), "/");
        assert_eq!(
            Route::Match {
                sport: "soccer".into(),
                league: "eng.1".into(),
                event_id: "9".into()
            }
            .path(),
            "/sports/soccer/eng.1/match/9"
        );
        assert_eq!(
            Route::Trailer {
                item_id: "x".into()
            }
            .path(),
            "/play/trailer/x"
        );
        assert_eq!(Route::parse("/nowhere"), None);
    }

    #[test]
    fn a_tab_leads_to_its_route_and_back() {
        for tab in [
            Tab::Home,
            Tab::Sports,
            Tab::Discover,
            Tab::Search,
            Tab::Live,
            Tab::Library,
        ] {
            assert_eq!(route_for(tab).tab(), Some(tab));
        }
    }
}
