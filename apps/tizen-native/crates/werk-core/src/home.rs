//! What the home screen shows and in which order, as `web/src/app/home` does.

use std::collections::HashSet;

use serde_json::Value;

use crate::CoreError;
use crate::jellyfin::{Client, Item, ItemExt, ItemList};

/// Titles a row asks for at a time, and at first.
pub const ROW_PAGE: usize = 20;
/// Cards of a chart that carry their place.
pub const RANKED_SHOWN: usize = 10;
const HERO_PER_SOURCE: usize = 8;
const HERO_MAX: usize = 10;
/// Libraries listed before what's coming up.
const LEADING_LIBRARIES: usize = 2;
/// Libraries of movies and shows; music, books, photos and the like are left out.
const SHOWN_LIBRARIES: [&str; 4] = ["movies", "tvshows", "boxsets", "mixed"];
const NEWEST: &str = "DateCreated,SortName";

/// What the server says about itself.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ServerInfo {
    pub id: String,
    pub name: String,
    pub logo: Option<String>,
    /// A Jellyfin that isn't AIOStreams.
    pub stock: bool,
    /// Libraries that only answer with a genre are flagged.
    pub genre_required: bool,
}

impl ServerInfo {
    pub fn from_public(info: &Value) -> Self {
        let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
        let extension = info.get("aiostreams");
        ServerInfo {
            id: text(&info["Id"]),
            name: text(&info["ServerName"]),
            logo: extension
                .and_then(|e| e.get("logo"))
                .and_then(Value::as_str)
                .map(str::to_owned),
            stock: extension.is_none(),
            genre_required: extension.is_some_and(|e| e["features"]["genreRequired"].is_number()),
        }
    }
}

pub mod live;

/// The settings that arrange the home screen.
#[derive(Debug, Clone, PartialEq)]
pub struct Prefs {
    pub merge_next_up: bool,
    /// The `homeRows` setting: `id,+pinned,-hidden`.
    pub layout: String,
    /// Sources the hero is filled from; empty is automatic.
    pub featured: Vec<String>,
    /// The "Live now" row, where live TV or sports sit on home.
    pub live: live::LiveRow,
    /// Keeps scores back on it.
    pub hide_scores: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        Prefs {
            merge_next_up: true,
            layout: String::new(),
            featured: Vec::new(),
            live: live::LiveRow::default(),
            hide_scores: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LibraryKind {
    Movies,
    Shows,
    Collections,
}

#[derive(Debug, Clone, PartialEq)]
pub enum RowSource {
    Resume,
    NextUp,
    Upcoming,
    Live {
        row: live::LiveRow,
        hide_scores: bool,
    },
    Library {
        view_id: String,
        types: &'static str,
        /// A server's own files show newest first; a catalog keeps its order.
        newest: bool,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct RowSpec {
    /// `resume`, `next-up`, `upcoming` or `view:<library id>`.
    pub id: String,
    pub source: RowSource,
    /// A library's own name; the others are named by the app, in its language.
    pub name: String,
    pub label: Option<LibraryKind>,
    pub ranked: bool,
}

impl RowSpec {
    pub fn next_up() -> Self {
        Self::built_in("next-up", RowSource::NextUp)
    }

    fn built_in(id: &str, source: RowSource) -> Self {
        RowSpec {
            id: id.to_owned(),
            source,
            name: String::new(),
            label: None,
            ranked: false,
        }
    }

    fn library(view: &Item, stock: bool) -> Self {
        let name = crate::format::strip_emojis(view.name.as_deref().unwrap_or_default());
        let (types, label) = match view.collection_type.as_deref() {
            Some("movies") => ("Movie", Some(LibraryKind::Movies)),
            Some("tvshows") => ("Series", Some(LibraryKind::Shows)),
            Some("boxsets") => ("BoxSet", Some(LibraryKind::Collections)),
            _ => ("Movie,Series", None),
        };
        RowSpec {
            id: format!("view:{}", view.id),
            source: RowSource::Library {
                view_id: view.id.clone(),
                types,
                newest: stock,
            },
            ranked: is_ranked(&name),
            name,
            label,
        }
    }

    fn request(&self, user: &str) -> (&'static str, Vec<(&'static str, String)>) {
        let user = ("userId", user.to_owned());
        match &self.source {
            RowSource::Resume => (
                "/UserItems/Resume",
                vec![user, ("Limit", "24".into()), ("MediaTypes", "Video".into())],
            ),
            RowSource::NextUp => (
                "/Shows/NextUp",
                vec![
                    user,
                    ("Limit", "24".into()),
                    ("EnableResumable", "false".into()),
                ],
            ),
            RowSource::Upcoming => ("/Shows/Upcoming", vec![user, ("Limit", "24".into())]),
            // Made of several answers; never read from here.
            RowSource::Live { .. } => ("/LiveTv/Channels", vec![user]),
            RowSource::Library {
                view_id,
                types,
                newest,
            } => {
                let mut query = vec![
                    user,
                    ("ParentId", view_id.clone()),
                    ("StartIndex", "0".into()),
                    ("Limit", ROW_PAGE.to_string()),
                    ("IncludeItemTypes", (*types).to_owned()),
                    ("Recursive", "true".into()),
                    ("EnableTotalRecordCount", "true".into()),
                ];
                if *newest {
                    query.push(("SortBy", NEWEST.into()));
                    query.push(("SortOrder", "Descending".into()));
                }
                ("/Items", query)
            }
        }
    }

    /// The row's items from the last run.
    pub fn cached(&self, client: &Client) -> Option<Vec<Item>> {
        if matches!(self.source, RowSource::Live { .. }) {
            return None;
        }
        let (path, query) = self.request(client.user_id.as_deref()?);
        client.cached::<ItemList>(path, &query).map(|l| l.items)
    }

    pub async fn fetch(&self, client: &Client) -> Result<Vec<Item>, CoreError> {
        if let RowSource::Live { row, hide_scores } = &self.source {
            return row.fetch(client, *hide_scores).await;
        }
        let (path, query) = self.request(client.user_id.as_deref().unwrap_or_default());
        Ok(client.get::<ItemList>(path, &query).await?.items)
    }
}

fn views_query(client: &Client) -> Vec<(&'static str, String)> {
    vec![("userId", client.user_id.clone().unwrap_or_default())]
}

fn shown(views: ItemList) -> Vec<Item> {
    views
        .items
        .into_iter()
        .filter(|v| {
            v.collection_type
                .as_deref()
                .is_none_or(|t| SHOWN_LIBRARIES.contains(&t))
        })
        .collect()
}

pub fn cached_views(client: &Client) -> Option<Vec<Item>> {
    client
        .cached::<ItemList>("/UserViews", &views_query(client))
        .map(shown)
}

pub async fn fetch_views(client: &Client) -> Result<Vec<Item>, CoreError> {
    client
        .get::<ItemList>("/UserViews", &views_query(client))
        .await
        .map(shown)
}

fn offered_libraries<'a>(
    views: &'a [Item],
    server: &'a ServerInfo,
) -> impl Iterator<Item = &'a Item> {
    views
        .iter()
        .filter(|v| !server.genre_required || !v.needs_genre())
}

/// The rows the screen has, in the user's order.
pub fn rows(views: &[Item], server: &ServerInfo, prefs: &Prefs) -> Vec<RowSpec> {
    let mut libraries = offered_libraries(views, server).map(|v| RowSpec::library(v, server.stock));
    let mut offered = vec![RowSpec::built_in("resume", RowSource::Resume)];
    if !prefs.merge_next_up {
        offered.push(RowSpec::next_up());
    }
    offered.extend(libraries.by_ref().take(LEADING_LIBRARIES));
    if prefs.live.channels || prefs.live.sports {
        let source = RowSource::Live {
            row: prefs.live.clone(),
            hide_scores: prefs.hide_scores,
        };
        offered.push(RowSpec::built_in("live", source));
    }
    offered.push(RowSpec::built_in("upcoming", RowSource::Upcoming));
    offered.extend(libraries);

    let ids: Vec<&str> = offered.iter().map(|r| r.id.as_str()).collect();
    let order = layout::shown_rows(&ids, &layout::parse(&prefs.layout));
    order
        .into_iter()
        .filter_map(|id| offered.iter().find(|r| r.id == id).cloned())
        .collect()
}

/// Where the hero takes its titles from: `resume`, `next-up` or `view:<id>`.
pub fn hero_sources(views: &[Item], server: &ServerInfo, prefs: &Prefs) -> Vec<String> {
    let live: Vec<String> = prefs
        .featured
        .iter()
        .filter(|s| {
            !s.starts_with("view:") || views.iter().any(|v| format!("view:{}", v.id) == **s)
        })
        .cloned()
        .collect();
    if !live.is_empty() {
        return live;
    }
    let offered: Vec<&Item> = offered_libraries(views, server).collect();
    let first = |kind: &str| {
        offered
            .iter()
            .find(|v| v.collection_type.as_deref() == Some(kind))
            .map(|v| format!("view:{}", v.id))
    };
    let mut ids: Vec<String> = ["movies", "tvshows"]
        .into_iter()
        .filter_map(first)
        .collect();
    if ids.is_empty() {
        ids.extend(offered.first().map(|v| format!("view:{}", v.id)));
    }
    ids
}

/// One from each source in turn, without repeats.
pub fn hero_items(lists: &[&[Item]]) -> Vec<Item> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    let longest = lists
        .iter()
        .map(|l| l.len().min(HERO_PER_SOURCE))
        .max()
        .unwrap_or(0);
    for i in 0..longest {
        for list in lists {
            let Some(item) = list.get(i) else {
                continue;
            };
            if out.len() < HERO_MAX && seen.insert(item.id.clone()) {
                out.push(item.clone());
            }
        }
    }
    out
}

fn millis(date: Option<&str>) -> i64 {
    date.and_then(|d| d.parse::<jiff::Timestamp>().ok())
        .map_or(0, |t| t.as_millisecond())
}

fn up_next_at(item: &Item, now: i64) -> i64 {
    let watched = millis(
        item.extras()
            .show_watched_at
            .as_ref()
            .and_then(Value::as_str)
            .or_else(|| item.user_data.as_ref()?.last_played_date.as_deref()),
    );
    if watched == 0 {
        return 0;
    }
    watched.max(millis(item.premiere_date.as_deref()).min(now))
}

/// Continue watching: resume points and next episodes, most recent first, one
/// per show.
pub fn merge_rows(resume: &[Item], next_up: &[Item], now_ms: i64) -> Vec<Item> {
    let mut seen: HashSet<&str> = HashSet::new();
    let mut out: Vec<Item> = resume
        .iter()
        .chain(next_up)
        .filter(|item| {
            let keys = [Some(item.id.as_str()), item.series_id.as_deref()];
            if keys.iter().flatten().any(|k| seen.contains(k)) {
                return false;
            }
            seen.extend(keys.into_iter().flatten());
            true
        })
        .cloned()
        .collect();
    out.sort_by_key(|item| std::cmp::Reverse(up_next_at(item, now_ms)));
    out
}

/// Whether a row's order is a ranking, going by its catalog's name.
pub fn is_ranked(name: &str) -> bool {
    let lower = name.to_lowercase();
    let words: Vec<&str> = lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    let number = |w: &str| !w.is_empty() && w.bytes().all(|b| b.is_ascii_digit());
    let single = |w: &str| {
        matches!(
            w,
            "top"
                | "popular"
                | "popularity"
                | "trending"
                | "chart"
                | "charts"
                | "ranked"
                | "ranking"
        ) || w.strip_prefix("top").is_some_and(number)
            || w.strip_suffix("best").is_some_and(number)
    };
    words.iter().any(|w| single(w))
        || words.windows(2).any(|pair| {
            matches!(
                (pair[0], pair[1]),
                ("most", "watched" | "viewed" | "popular") | ("best", "rated" | "of")
            ) || (number(pair[0]) && pair[1] == "best")
        })
}

pub mod layout {
    //! How the user arranged their home rows: an order, rows pinned to the top
    //! and rows hidden (`web/src/lib/home/layout.ts`).

    #[derive(Debug, Clone, Default, PartialEq)]
    pub struct Layout {
        pub order: Vec<String>,
        pub pinned: Vec<String>,
        pub hidden: Vec<String>,
    }

    /// The sports row of older layouts is now part of `live`.
    fn merged(id: &str) -> &str {
        if id == "sports" { "live" } else { id }
    }

    pub fn parse(raw: &str) -> Layout {
        let mut layout = Layout::default();
        for entry in raw.split(',') {
            let (mark, named) = match entry.chars().next() {
                Some(mark @ ('+' | '-')) => (Some(mark), &entry[1..]),
                _ => (None, entry),
            };
            let id = merged(named).to_owned();
            if id.is_empty() || layout.order.contains(&id) {
                continue;
            }
            layout.order.push(id.clone());
            match mark {
                Some('+') => layout.pinned.push(id),
                Some('-') => layout.hidden.push(id),
                _ => {}
            }
        }
        layout
    }

    /// A change to one row, as its menu offers them.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Change {
        Up,
        Down,
        Show,
        Hide,
        Pin,
        Unpin,
    }

    /// The setting's text after `change` to the row `id`, out of the rows
    /// `offered`.
    pub fn changed(offered: &[&str], layout: &Layout, id: &str, change: Change) -> String {
        let mut next = layout.clone();
        next.hidden.clear();
        let mut order: Vec<String> = shown_rows(offered, &next)
            .into_iter()
            .map(str::to_owned)
            .collect();
        next.hidden.clone_from(&layout.hidden);
        let Some(at) = order.iter().position(|o| o == id) else {
            return String::new();
        };
        let drop = |list: &mut Vec<String>| list.retain(|i| i != id);
        match change {
            Change::Up => order.swap(at, at.saturating_sub(1)),
            Change::Down => {
                let below = (at + 1).min(order.len() - 1);
                order.swap(at, below);
            }
            Change::Show => drop(&mut next.hidden),
            Change::Hide => {
                drop(&mut next.hidden);
                drop(&mut next.pinned);
                next.hidden.push(id.to_owned());
            }
            Change::Pin => {
                drop(&mut next.hidden);
                drop(&mut next.pinned);
                next.pinned.push(id.to_owned());
            }
            Change::Unpin => drop(&mut next.pinned),
        }
        order
            .into_iter()
            .map(|id| {
                if next.hidden.contains(&id) {
                    format!("-{id}")
                } else if next.pinned.contains(&id) {
                    format!("+{id}")
                } else {
                    id
                }
            })
            .collect::<Vec<_>>()
            .join(",")
    }

    /// The offered rows in the user's order, pinned first, hidden left out. A
    /// row the layout doesn't know takes its place after the row above it.
    pub fn shown_rows<'a>(offered: &[&'a str], layout: &Layout) -> Vec<&'a str> {
        let mut ids: Vec<&str> = layout
            .order
            .iter()
            .filter_map(|id| offered.iter().copied().find(|o| o == id))
            .collect();
        for (index, id) in offered.iter().enumerate() {
            if ids.contains(id) {
                continue;
            }
            let above = offered[..index].iter().rev().find(|o| ids.contains(o));
            let at = above.map_or(0, |a| ids.iter().position(|i| i == a).map_or(0, |p| p + 1));
            ids.insert(at, id);
        }
        ids.retain(|id| !layout.hidden.iter().any(|h| h == id));
        let pinned = |id: &&str| layout.pinned.iter().any(|p| p == *id);
        let (first, rest): (Vec<_>, Vec<_>) = ids.into_iter().partition(pinned);
        first.into_iter().chain(rest).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view(id: &str, name: &str, kind: &str) -> Item {
        Item {
            id: id.into(),
            name: Some(name.into()),
            collection_type: Some(kind.into()),
            ..Item::default()
        }
    }

    fn views() -> Vec<Item> {
        vec![
            view("a", "Popular", "movies"),
            view("b", "Popular", "tvshows"),
            view("c", "New", "movies"),
        ]
    }

    #[test]
    fn a_rows_menu_rewrites_the_layout() {
        use layout::{Change, changed, parse};
        let offered = ["resume", "view:a", "view:b"];
        let after = |raw: &str, id: &str, change| changed(&offered, &parse(raw), id, change);
        assert_eq!(after("", "view:a", Change::Up), "view:a,resume,view:b");
        assert_eq!(after("", "resume", Change::Up), "resume,view:a,view:b");
        assert_eq!(after("", "view:b", Change::Down), "resume,view:a,view:b");
        let hidden = after("", "view:a", Change::Hide);
        assert_eq!(hidden, "resume,-view:a,view:b");
        assert_eq!(
            after(&hidden, "view:a", Change::Show),
            "resume,view:a,view:b"
        );
        let pinned = after("", "view:b", Change::Pin);
        assert_eq!(pinned, "resume,view:a,+view:b");
        assert_eq!(
            after(&pinned, "view:b", Change::Unpin),
            "view:b,resume,view:a"
        );
        assert_eq!(after("", "nothing", Change::Up), "");
    }

    #[test]
    fn coming_up_sits_after_two_libraries() {
        let rows = rows(&views(), &ServerInfo::default(), &Prefs::default());
        let ids: Vec<_> = rows.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(ids, ["resume", "view:a", "view:b", "upcoming", "view:c"]);
        assert!(rows[1].ranked);
        assert_eq!(rows[2].label, Some(LibraryKind::Shows));
    }

    #[test]
    fn a_layout_pins_hides_and_keeps_new_rows_in_place() {
        let prefs = Prefs {
            layout: "resume,view:b,-view:a,+view:c".into(),
            ..Prefs::default()
        };
        let ids: Vec<_> = rows(&views(), &ServerInfo::default(), &prefs)
            .into_iter()
            .map(|r| r.id)
            .collect();
        // `upcoming` is unknown to the layout, so it follows the row above it.
        assert_eq!(ids, ["view:c", "resume", "view:b", "upcoming"]);
    }

    #[test]
    fn the_hero_takes_movies_and_shows_in_turn() {
        assert_eq!(
            hero_sources(&views(), &ServerInfo::default(), &Prefs::default()),
            ["view:a", "view:b"]
        );
        let item = |id: &str| Item {
            id: id.into(),
            ..Item::default()
        };
        let movies = [item("1"), item("2")];
        let shows = [item("3"), item("1"), item("4")];
        let ids: Vec<_> = hero_items(&[&movies, &shows])
            .into_iter()
            .map(|i| i.id)
            .collect();
        assert_eq!(ids, ["1", "3", "2", "4"]);
    }

    #[test]
    fn continue_watching_keeps_one_per_show_newest_first() {
        let item = |id: &str, series: Option<&str>, played: &str| Item {
            id: id.into(),
            series_id: series.map(str::to_owned),
            user_data: Some(crate::jellyfin::UserData {
                last_played_date: Some(played.into()),
                ..Default::default()
            }),
            ..Item::default()
        };
        let resume = [item("e1", Some("s"), "2026-01-02T00:00:00Z")];
        let next = [
            item("e2", Some("s"), "2026-05-01T00:00:00Z"),
            item("m", None, "2026-03-01T00:00:00Z"),
        ];
        let ids: Vec<_> = merge_rows(&resume, &next, i64::MAX)
            .into_iter()
            .map(|i| i.id)
            .collect();
        assert_eq!(ids, ["m", "e1"]);
    }

    #[test]
    fn only_charts_are_ranked() {
        for name in [
            "Popular",
            "Top 10",
            "top250",
            "Trending Now",
            "Most-Watched",
            "Best of 2025",
            "100 Best",
        ] {
            assert!(is_ranked(name), "{name}");
        }
        for name in ["New", "Featured", "Topics", "Best Picture", "Laptop"] {
            assert!(!is_ranked(name), "{name}");
        }
    }
}
