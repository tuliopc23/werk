//! Discover, a library, search, the library tab, history and the calendar.

use serde_json::Value;
use werk_app::action::{Action, TextKind};
use werk_app::load::Loader;
use werk_app::route::Route;
use werk_app::screen::{Block, Button, Line, Screen, Shape, Tail};
use werk_core::format;
use werk_core::jellyfin::Item;
use werk_core::links::{self, Link};

use super::block::{Cx, Page};
use super::common::*;
use crate::settings;

const PAGE_SIZE: usize = 60;

const SORTS: [(&str, &str, &str); 5] = [
    ("", "Catalog order", ""),
    ("SortName", "Name", "Ascending"),
    ("PremiereDate", "Release date", "Descending"),
    ("CommunityRating", "Rating", "Descending"),
    ("Random", "Random", "Ascending"),
];

/// Discover and a library: a catalog's titles under filter pills.
fn names(answer: Value) -> Vec<String> {
    items(answer).into_iter().filter_map(|i| i.name).collect()
}

/// One page of a catalog, and how many titles it has in all.
fn page_of(answer: Value) -> (usize, Vec<Item>) {
    let total = answer["TotalRecordCount"].as_u64().unwrap_or(0) as usize;
    (total, items(answer))
}

pub struct CatalogPage {
    discover: bool,
    views: Vec<Item>,
    view: Option<String>,
    genres: Vec<String>,
    genre: String,
    sort: usize,
    titles: Vec<Item>,
    total: usize,
    /// The latest request for titles; answers to older ones are dropped.
    asked: u64,
    loading: bool,
    error: String,
}

impl CatalogPage {
    pub fn new(discover: bool, view: Option<String>) -> Self {
        CatalogPage {
            discover,
            views: Vec::new(),
            view,
            genres: Vec::new(),
            genre: String::new(),
            sort: 0,
            titles: Vec::new(),
            total: 0,
            asked: 0,
            loading: true,
            error: String::new(),
        }
    }

    fn current(&self) -> Option<&Item> {
        self.views
            .iter()
            .find(|v| Some(&v.id) == self.view.as_ref())
    }

    fn reload(&mut self, cx: &mut Cx<Self>) {
        self.titles.clear();
        self.total = 0;
        self.asked += 1;
        if let Some(view) = self.view.clone() {
            let user = cx.client().user();
            cx.get(
                "/Genres",
                vec![("userId", user), ("parentId", view)],
                names,
                |p, _, answer| {
                    if let Ok(genres) = answer {
                        p.genres = genres;
                    }
                },
            );
        }
        // Some catalogs only answer with a genre chosen.
        if !(self.genre.is_empty() && self.current().is_some_and(Item::needs_genre)) {
            self.more(cx);
        } else {
            self.loading = false;
        }
    }

    fn more(&mut self, cx: &mut Cx<Self>) {
        let Some(view) = self.view.clone() else {
            return;
        };
        self.loading = true;
        let (sort, _, order) = SORTS[self.sort];
        let query = vec![
            ("userId", cx.client().user()),
            ("parentId", view.clone()),
            ("genres", self.genre.clone()),
            ("sortBy", sort.into()),
            ("sortOrder", order.into()),
            ("startIndex", self.titles.len().to_string()),
            ("limit", PAGE_SIZE.to_string()),
            ("fields", FIELDS.into()),
        ];
        let start = self.titles.len();
        self.asked += 1;
        let asked = self.asked;
        cx.get("/Items", query, page_of, move |p, _, answer| {
            // Another catalog, genre or order has been chosen since.
            if p.asked != asked {
                return;
            }
            p.loading = false;
            match answer {
                Ok((total, titles)) => {
                    p.total = total;
                    p.titles.truncate(start);
                    p.titles.extend(titles);
                    p.error.clear();
                }
                Err(error) => p.error = error,
            }
        });
    }
}

impl Page for CatalogPage {
    fn open(&mut self, cx: &mut Cx<Self>) {
        if self.discover && self.view.is_none() {
            self.view = cx
                .loader
                .store()
                .get_setting("app", "discover-view")
                .ok()
                .flatten();
        }
        let user = cx.client().user();
        cx.get(
            "/UserViews",
            vec![("userId", user)],
            items,
            |p, cx, answer| match answer {
                Ok(views) => {
                    let first = p.views.is_empty();
                    p.views = views;
                    if p.current().is_none() {
                        p.view = p.views.first().map(|v| v.id.clone());
                    }
                    if first {
                        p.reload(cx);
                    }
                }
                Err(error) => {
                    p.loading = false;
                    p.error = error;
                }
            },
        );
    }

    fn screen(&self, loader: &Loader) -> Screen {
        let name = self
            .current()
            .and_then(|v| v.name.clone())
            .unwrap_or_default();
        let mut filters = Vec::new();
        if self.discover {
            filters.push(Button::new(
                "catalog",
                if name.is_empty() {
                    "Catalog".into()
                } else {
                    name.clone()
                },
            ));
        }
        if !self.genres.is_empty() {
            filters.push(
                Button::new(
                    "genre",
                    if self.genre.is_empty() {
                        "Genre"
                    } else {
                        &self.genre
                    },
                )
                .selected(!self.genre.is_empty()),
            );
        }
        filters.push(
            Button::new(
                "sort",
                if self.sort == 0 {
                    "Sort"
                } else {
                    SORTS[self.sort].1
                },
            )
            .selected(self.sort != 0),
        );
        let mut blocks = vec![
            Block::Title(if self.discover {
                "Discover".into()
            } else {
                name
            }),
            Block::Buttons(filters),
        ];
        if self.titles.is_empty() {
            if self.loading {
                blocks.push(Block::Loading(Shape::Poster));
            } else if !self.error.is_empty() {
                blocks.push(Block::Empty {
                    title: "Couldn't load this".into(),
                    body: self.error.clone(),
                });
                blocks.push(Block::Buttons(vec![
                    Button::new("retry", "Try again").icon("retry"),
                ]));
            } else {
                blocks.push(Block::Empty {
                    title: "Nothing here".into(),
                    body: if self.current().is_some_and(Item::needs_genre) && self.genre.is_empty()
                    {
                        "Choose a genre to browse this catalog.".into()
                    } else {
                        "No titles match these filters.".into()
                    },
                });
            }
        }
        blocks.push(Block::Grid {
            shape: Shape::Poster,
            cards: cards(loader.client(), &self.titles, Shape::Poster),
        });
        if self.titles.len() < self.total && !self.titles.is_empty() {
            blocks.push(Block::Buttons(vec![Button::new("more", "Show more")]));
        }
        Screen {
            blocks,
            bar: true,
            tab: Some(if self.discover { 2 } else { 4 }),
            ..Default::default()
        }
    }

    fn activate(&mut self, cx: &mut Cx<Self>, id: &str) -> Option<Action> {
        let tick = |on| if on { Tail::Check } else { Tail::None };
        match id.split_once(':') {
            Some(("view", view)) => {
                self.view = Some(view.to_owned());
                self.genre.clear();
                self.genres.clear();
                let _ = cx
                    .loader
                    .store()
                    .set_setting("app", "discover-view", view, 0);
                self.reload(cx);
                return None;
            }
            Some(("genreis", genre)) => {
                self.genre = genre.to_owned();
                self.reload(cx);
                return None;
            }
            Some(("sortis", sort)) => {
                self.sort = sort.parse().unwrap_or(0).min(SORTS.len() - 1);
                self.reload(cx);
                return None;
            }
            _ => {}
        }
        match id {
            "catalog" => cx.menu(
                "Catalog",
                self.views
                    .iter()
                    .take(9)
                    .map(|v| {
                        Line::new(format!("view:{}", v.id), v.name.clone().unwrap_or_default())
                            .tail(tick(Some(&v.id) == self.view.as_ref()))
                    })
                    .collect(),
            ),
            "genre" => {
                let mut lines =
                    vec![Line::new("genreis:", "All genres").tail(tick(self.genre.is_empty()))];
                lines.extend(
                    self.genres
                        .iter()
                        .take(8)
                        .map(|g| Line::new(format!("genreis:{g}"), g).tail(tick(*g == self.genre))),
                );
                cx.menu("Genre", lines);
            }
            "sort" => cx.menu(
                "Sort by",
                SORTS
                    .iter()
                    .enumerate()
                    .map(|(i, s)| Line::new(format!("sortis:{i}"), s.1).tail(tick(i == self.sort)))
                    .collect(),
            ),
            "more" => self.more(cx),
            "retry" => self.reload(cx),
            _ => {
                if !toggled(cx, id, Self::reload) {
                    return open_card(&self.titles, id);
                }
            }
        }
        None
    }

    fn hold(&mut self, cx: &mut Cx<Self>, id: &str) {
        title_menu(cx, &self.titles, id);
    }
}

#[derive(Default)]
pub struct SearchPage {
    query: String,
    results: Vec<Item>,
    searching: bool,
}

impl SearchPage {
    fn search(&mut self, cx: &mut Cx<Self>) {
        let term = self.query.trim().to_owned();
        self.results.clear();
        if term.is_empty() {
            return;
        }
        self.searching = true;
        let query = vec![
            ("userId", cx.client().user()),
            ("searchTerm", term.clone()),
            ("recursive", "true".into()),
            (
                "includeItemTypes",
                "Movie,Series,Person,TvChannel,BoxSet".into(),
            ),
            ("limit", "60".into()),
        ];
        cx.get("/Items", query, items, move |p, _, answer| {
            if p.query.trim() == term {
                p.searching = false;
                p.results = answer.unwrap_or_default();
            }
        });
    }
}

impl Page for SearchPage {
    fn open(&mut self, cx: &mut Cx<Self>) {
        cx.focus("query");
    }

    fn screen(&self, loader: &Loader) -> Screen {
        let client = loader.client();
        let mut blocks = vec![
            Block::Title("Search".into()),
            Block::Field {
                id: "query".into(),
                label: "Films, shows, people, channels".into(),
                value: self.query.clone(),
                secret: false,
            },
        ];
        if let Some(Link::Refused(why)) = links::parse(&self.query) {
            blocks.push(Block::Empty {
                title: "That link won't play here".into(),
                body: why.into(),
            });
        } else if self.searching {
            blocks.push(Block::Loading(Shape::Poster));
        } else if self.results.is_empty() && !self.query.is_empty() {
            blocks.push(Block::Empty {
                title: "No results".into(),
                body: format!("Nothing matches “{}”.", self.query),
            });
        }
        let user = client.user();
        let combine = settings::on(loader.store(), &user, "combineSearch");
        let live_hidden = settings::get(loader.store(), &user, "liveTv") == "off";
        if combine {
            blocks.push(Block::Grid {
                shape: Shape::Poster,
                cards: self
                    .results
                    .iter()
                    .filter(|i| i.is("Movie") || i.is("Series"))
                    .map(|i| item_card(client, i, Shape::Poster))
                    .collect(),
            });
        }
        for (kind, title, shape) in [
            ("Movie", "Movies", Shape::Poster),
            ("Series", "Shows", Shape::Poster),
            ("BoxSet", "Collections", Shape::Poster),
            ("TvChannel", "Channels", Shape::Channel),
            ("Person", "People", Shape::Person),
        ] {
            let grouped = combine && matches!(kind, "Movie" | "Series");
            if grouped || (live_hidden && kind == "TvChannel") {
                continue;
            }
            blocks.push(Block::Rail {
                key: kind.into(),
                title: title.into(),
                shape,
                cards: self
                    .results
                    .iter()
                    .filter(|i| i.is(kind))
                    .map(|i| item_card(client, i, shape))
                    .collect(),
            });
        }
        Screen {
            blocks,
            bar: true,
            tab: Some(3),
            ..Default::default()
        }
    }

    fn activate(&mut self, cx: &mut Cx<Self>, id: &str) -> Option<Action> {
        if id == "query" {
            cx.edit("query", self.query.clone(), TextKind::Text);
            return None;
        }
        if toggled(cx, id, Self::search) {
            return None;
        }
        open_card(&self.results, id)
    }

    fn hold(&mut self, cx: &mut Cx<Self>, id: &str) {
        title_menu(cx, &self.results, id);
    }

    fn text(&mut self, cx: &mut Cx<Self>, _id: &str, value: &str, done: bool) -> Option<Action> {
        self.query = value.to_owned();
        if done {
            match links::parse(value) {
                Some(Link::Play(url)) => return Some(Action::Open(Route::PlayLink { url })),
                Some(Link::Refused(_)) => {}
                None => self.search(cx),
            }
        }
        None
    }
}

/// The library tab: what was marked, the libraries, and the ways to history,
/// the calendar and Live TV.
#[derive(Default)]
pub struct FavouritesPage {
    titles: Vec<Item>,
    views: Vec<Item>,
    playlists: Vec<Item>,
    loaded: bool,
}

impl FavouritesPage {
    fn fetch(&mut self, cx: &mut Cx<Self>) {
        let user = cx.client().user();
        cx.get(
            "/Items",
            vec![
                ("userId", user.clone()),
                ("filters", "IsFavorite".into()),
                ("recursive", "true".into()),
                ("limit", "80".into()),
                ("fields", FIELDS.into()),
            ],
            items,
            |p, _, answer| {
                p.loaded = true;
                p.titles = answer.unwrap_or_default();
            },
        );
        cx.get(
            "/UserViews",
            vec![("userId", user.clone())],
            items,
            |p, _, answer| {
                if let Ok(found) = answer {
                    p.views = found;
                }
            },
        );
        cx.get(
            "/Items",
            vec![
                ("userId", user),
                ("includeItemTypes", "Playlist".into()),
                ("recursive", "true".into()),
            ],
            items,
            |p, _, answer| {
                if let Ok(found) = answer {
                    p.playlists = found;
                }
            },
        );
    }
}

impl Page for FavouritesPage {
    fn open(&mut self, cx: &mut Cx<Self>) {
        self.fetch(cx);
    }

    fn screen(&self, loader: &Loader) -> Screen {
        let client = loader.client();
        let mut blocks = vec![
            Block::Title("Library".into()),
            Block::Buttons(vec![
                Button::new("live", "Live TV"),
                Button::new("history", "History"),
                Button::new("calendar", "Calendar").icon("calendar"),
            ]),
        ];
        if !self.loaded {
            blocks.push(Block::Loading(Shape::Poster));
        } else if self.titles.is_empty() {
            blocks.push(Block::Text(
                "Titles you mark as favourites show here. Hold Select on any title to add one."
                    .into(),
            ));
        }
        for (kind, title, shape) in [
            ("Movie", "Favourite movies", Shape::Poster),
            ("Series", "Favourite shows", Shape::Poster),
            ("Episode", "Favourite episodes", Shape::Wide),
            ("TvChannel", "Favourite channels", Shape::Channel),
        ] {
            let user = loader.client().user();
            if kind == "TvChannel" && settings::get(loader.store(), &user, "liveTv") == "off" {
                continue;
            }
            blocks.push(Block::Rail {
                key: kind.into(),
                title: title.into(),
                shape,
                cards: self
                    .titles
                    .iter()
                    .filter(|i| i.is(kind))
                    .map(|i| item_card(client, i, shape))
                    .collect(),
            });
        }
        blocks.push(Block::Rail {
            key: "playlists".into(),
            title: "Playlists".into(),
            shape: Shape::Poster,
            cards: cards(client, &self.playlists, Shape::Poster),
        });
        if !self.views.is_empty() {
            blocks.push(Block::Heading("Your libraries".into()));
            blocks.push(Block::Buttons(
                self.views
                    .iter()
                    .map(|v| {
                        // Two libraries may share a name; say which is which.
                        let mut name = v.name.clone().unwrap_or_default();
                        if self.views.iter().filter(|o| o.name == v.name).count() > 1 {
                            match v.collection_type.as_deref() {
                                Some("movies") => name.push_str(" · Movies"),
                                Some("tvshows") => name.push_str(" · Series"),
                                _ => {}
                            }
                        }
                        Button::new(format!("view:{}", v.id), name)
                    })
                    .collect(),
            ));
        }
        Screen {
            blocks,
            bar: true,
            tab: Some(4),
            ..Default::default()
        }
    }

    fn activate(&mut self, cx: &mut Cx<Self>, id: &str) -> Option<Action> {
        if let Some(view) = id.strip_prefix("view:") {
            return Some(Action::Open(Route::Library {
                view_id: view.into(),
            }));
        }
        match id {
            "live" => Some(Action::Open(Route::Live)),
            "history" => Some(Action::Open(Route::History)),
            "calendar" => Some(Action::Open(Route::Calendar)),
            _ if toggled(cx, id, Self::fetch) => None,
            _ => open_card(&self.titles, id).or_else(|| open_card(&self.playlists, id)),
        }
    }

    fn hold(&mut self, cx: &mut Cx<Self>, id: &str) {
        title_menu(cx, &self.titles, id);
    }
}

#[derive(Default)]
pub struct HistoryPage {
    titles: Vec<Item>,
    loaded: bool,
}

impl HistoryPage {
    fn fetch(&mut self, cx: &mut Cx<Self>) {
        let user = cx.client().user();
        cx.get(
            "/Items",
            vec![
                ("userId", user),
                ("filters", "IsPlayed".into()),
                ("sortBy", "DatePlayed".into()),
                ("sortOrder", "Descending".into()),
                ("includeItemTypes", "Movie,Episode".into()),
                ("recursive", "true".into()),
                ("limit", "50".into()),
            ],
            items,
            |p, _, answer| {
                p.loaded = true;
                p.titles = answer.unwrap_or_default();
            },
        );
    }
}

impl Page for HistoryPage {
    fn open(&mut self, cx: &mut Cx<Self>) {
        self.fetch(cx);
    }

    fn screen(&self, loader: &Loader) -> Screen {
        let art = art(loader.client());
        let mut blocks = vec![Block::Title("History".into())];
        if !self.loaded {
            blocks.push(Block::Loading(Shape::Wide));
        } else if self.titles.is_empty() {
            blocks.push(Block::Empty {
                title: "Nothing watched yet".into(),
                body: "What you finish is listed here.".into(),
            });
        }
        blocks.push(Block::Lines(
            self.titles
                .iter()
                .map(|i| {
                    let played = i
                        .user_data
                        .as_ref()
                        .and_then(|d| d.last_played_date.as_deref())
                        .map(day)
                        .unwrap_or_default();
                    Line::new(format!("item:{}", i.id), format::title(i))
                        .detail(format::subtitle(i))
                        .value(played)
                        .image(art.landscape(i, 120.0))
                        .tail(Tail::Chevron)
                })
                .collect(),
        ));
        Screen {
            blocks,
            ..Default::default()
        }
    }

    fn activate(&mut self, cx: &mut Cx<Self>, id: &str) -> Option<Action> {
        if toggled(cx, id, Self::fetch) {
            return None;
        }
        open_card(&self.titles, id)
    }

    fn hold(&mut self, cx: &mut Cx<Self>, id: &str) {
        title_menu(cx, &self.titles, id);
    }
}

/// An ISO time as `Mon 21 Dec`, in the TV's own zone.
pub fn day(iso: &str) -> String {
    iso.parse::<jiff::Timestamp>()
        .map(|t| {
            t.to_zoned(jiff::tz::TimeZone::system())
                .strftime("%a %-d %b")
                .to_string()
        })
        .unwrap_or_default()
}

#[derive(Default)]
pub struct CalendarPage {
    titles: Vec<Item>,
    loaded: bool,
}

impl Page for CalendarPage {
    fn open(&mut self, cx: &mut Cx<Self>) {
        let user = cx.client().user();
        cx.get(
            "/Shows/Upcoming",
            vec![("userId", user), ("limit", "60".into())],
            items,
            |p, _, answer| {
                p.loaded = true;
                p.titles = answer.unwrap_or_default();
            },
        );
    }

    fn screen(&self, loader: &Loader) -> Screen {
        let art = art(loader.client());
        let mut blocks = vec![Block::Title("Calendar".into())];
        if !self.loaded {
            blocks.push(Block::Loading(Shape::Wide));
        } else if self.titles.is_empty() {
            blocks.push(Block::Empty {
                title: "Nothing coming up".into(),
                body: "New episodes of shows you follow appear here.".into(),
            });
        }
        let mut heading = String::new();
        let mut lines: Vec<Line> = Vec::new();
        for item in &self.titles {
            let date = item.premiere_date.as_deref().map(day).unwrap_or_default();
            if date != heading {
                if !lines.is_empty() {
                    blocks.push(Block::Lines(std::mem::take(&mut lines)));
                }
                heading = date;
                blocks.push(Block::Heading(heading.clone()));
            }
            lines.push(
                Line::new(format!("item:{}", item.id), format::title(item))
                    .detail(format::subtitle(item))
                    .image(art.landscape(item, 120.0))
                    .tail(Tail::Chevron),
            );
        }
        blocks.push(Block::Lines(lines));
        Screen {
            blocks,
            ..Default::default()
        }
    }

    fn activate(&mut self, _cx: &mut Cx<Self>, id: &str) -> Option<Action> {
        open_card(&self.titles, id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::testing::loader;

    fn runtime() -> tokio::runtime::Runtime {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()
            .expect("runtime")
    }

    #[test]
    fn a_new_filter_makes_the_last_request_stale() {
        let runtime = runtime();
        let loader = loader(&runtime);
        let mut page = CatalogPage::new(false, Some("v".into()));
        crate::pages::block::drive(&loader, &mut page, |p, cx| p.more(cx));
        let first = page.asked;
        crate::pages::block::drive(&loader, &mut page, |p, cx| p.reload(cx));
        assert!(page.asked > first);
    }
}
