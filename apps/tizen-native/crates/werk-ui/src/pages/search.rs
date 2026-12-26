//! Searching: suggestions while typing, what was searched before, results by
//! kind, and a link to play. The web app's `app/search`.

use std::time::Duration;
use werk_app::chrome::Tab;

use serde_json::Value;
use werk_app::action::{Action, TextKind};
use werk_app::load::Loader;
use werk_app::route::Route;
use werk_app::screen::{Block, Button, Line, Screen, Shape, Tail};
use werk_core::i18n::current::{tr, tr1};
use werk_core::jellyfin::Item;
use werk_core::jellyfin::ItemExt as _;
use werk_core::links::{self, Link};

use super::block::{Cx, Page};
use super::common::{item_card, items, open_card, title_menu, toggled};
use crate::settings;

const SUGGESTIONS: usize = 5;
const SEARCH_AFTER: Duration = Duration::from_millis(350);
const MAX_TERMS: usize = 12;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
enum Kind {
    #[default]
    All,
    Movies,
    Shows,
    People,
    Channels,
}

const KINDS: [(Kind, &str, &str); 5] = [
    (Kind::All, "all", "All"),
    (Kind::Movies, "movies", "Movies"),
    (Kind::Shows, "shows", "Shows"),
    (Kind::People, "people", "People"),
    (Kind::Channels, "channels", "Channels"),
];

/// One suggestion: what it is called and its year.
type Hint = (String, Option<i64>);

#[derive(Default)]
pub struct SearchPage {
    typed: String,
    /// The term the results are for.
    searched: String,
    hints: Vec<Hint>,
    /// Relaxed "Did you mean" suggestions when nothing matched.
    did_you_mean: Vec<String>,
    /// Movies, shows, people and channels, each asked for on its own so none
    /// fills another's limit.
    results: Vec<Item>,
    waiting: usize,
    failed: usize,
    asked: usize,
    kind: Kind,
}

fn normalize_text(text: &str) -> String {
    words(text).join(" ")
}

/// Promotes exact title matches, then prefix matches, then substring matches,
/// preserving server order within each tier.
fn rank_exact_first<'a>(mut list: Vec<&'a Item>, query: &str) -> Vec<&'a Item> {
    let q = normalize_text(query);
    if q.is_empty() {
        return list;
    }
    list.sort_by_key(|item| {
        let name = normalize_text(item.name.as_deref().unwrap_or_default());
        if name == q {
            0u8
        } else if name.starts_with(&q) {
            1u8
        } else if name.contains(&q) {
            2u8
        } else {
            3u8
        }
    });
    list
}

/// Builds a shorter fallback query for "Did you mean" when an exact search
/// returns nothing.
fn relaxed_query(term: &str) -> Option<String> {
    let parts: Vec<&str> = term.split_whitespace().collect();
    if parts.len() > 1 {
        let longest = parts.iter().max_by_key(|p| p.chars().count())?;
        if longest.chars().count() >= 3 {
            return Some((*longest).to_owned());
        }
    }
    let chars: Vec<char> = term.trim().chars().collect();
    if chars.len() >= 5 {
        return Some(chars[..chars.len() - 2].iter().collect());
    }
    None
}

/// The words of a name, without case or accents.
fn words(text: &str) -> Vec<String> {
    let plain: String = text
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' | 'ø' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            c => c,
        })
        .collect();
    plain
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_owned)
        .collect()
}

fn history_key(user: &str) -> String {
    format!("werk-search-history:{user}")
}

/// The terms searched on this TV, newest first.
fn history(loader: &Loader) -> Vec<String> {
    let key = history_key(&loader.client().user());
    let kept = loader.store().get_setting("device", &key).ok().flatten();
    kept.and_then(|k| serde_json::from_str(&k).ok())
        .unwrap_or_default()
}

fn keep(loader: &Loader, terms: &[String]) {
    let key = history_key(&loader.client().user());
    if let Ok(kept) = serde_json::to_string(terms) {
        let _ = loader.store().set_setting("device", &key, &kept, 0);
    }
}

/// `terms` with `term` put first, or taken out.
fn with(mut terms: Vec<String>, term: &str, first: bool) -> Vec<String> {
    let term = term.trim();
    terms.retain(|t| t.to_lowercase() != term.to_lowercase());
    if first && !term.is_empty() {
        terms.insert(0, term.to_owned());
    }
    terms.truncate(MAX_TERMS);
    terms
}

impl SearchPage {
    fn link(&self) -> Option<Link> {
        links::parse(&self.typed)
    }

    fn remember(&self, loader: &Loader, term: &str) {
        keep(loader, &with(history(loader), term, true));
    }

    /// Searches what is typed, and suggests titles where the term wasn't picked.
    fn search(&mut self, cx: &mut Cx<Self>, suggest: bool) {
        let term = self.typed.trim().to_owned();
        self.hints.clear();
        self.did_you_mean.clear();
        if self.link().is_some() || term.chars().count() < 2 {
            self.searched.clear();
            self.results.clear();
            self.waiting = 0;
            return;
        }
        if term == self.searched && self.failed == 0 {
            return;
        }
        self.searched.clone_from(&term);
        self.results.clear();
        self.failed = 0;
        let user = cx.client().user();
        let store = cx.loader.store();
        let combine = settings::on(store, &user, "combineSearch");
        let mut kinds = if combine {
            vec!["Movie,Series"]
        } else {
            vec!["Movie", "Series"]
        };
        kinds.push("Person");
        if settings::get(store, &user, "liveTv") != "off" {
            kinds.push("TvChannel");
        }
        self.waiting = kinds.len();
        self.asked = kinds.len();
        for kind in kinds {
            let query = vec![
                ("userId", user.clone()),
                ("searchTerm", term.clone()),
                ("recursive", "true".into()),
                ("includeItemTypes", kind.into()),
                ("limit", "40".into()),
            ];
            let of = term.clone();
            cx.get("/Items", query, items, move |p, cx, answer| {
                if p.searched != of {
                    return;
                }
                p.waiting = p.waiting.saturating_sub(1);
                match answer {
                    Ok(found) => p.results.extend(found),
                    Err(_) => p.failed += 1,
                }
                if p.waiting == 0 && p.results.is_empty() && p.failed < p.asked {
                    p.fetch_did_you_mean(cx, &of);
                }
            });
        }
        if suggest {
            let query = vec![
                ("userId", user),
                ("SearchTerm", term.clone()),
                ("IncludeItemTypes", "Movie,Series".into()),
                ("Limit", SUGGESTIONS.to_string()),
            ];
            let hints = |v: Value| -> Vec<Hint> {
                v["SearchHints"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|h| {
                        Some((h["Name"].as_str()?.to_owned(), h["ProductionYear"].as_i64()))
                    })
                    .collect()
            };
            cx.get("/Search/Hints", query, hints, move |p, _, answer| {
                if p.searched == term && p.typed.trim() == term {
                    p.hints = answer.unwrap_or_default();
                }
            });
        }
    }

    fn fetch_did_you_mean(&mut self, cx: &mut Cx<Self>, term: &str) {
        let Some(relaxed) = relaxed_query(term) else {
            return;
        };
        let user = cx.client().user();
        let of = term.to_owned();
        let query = vec![
            ("userId", user),
            ("SearchTerm", relaxed),
            ("IncludeItemTypes", "Movie,Series".into()),
            ("Limit", SUGGESTIONS.to_string()),
        ];
        let names = |v: Value| -> Vec<String> {
            v["SearchHints"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|h| h["Name"].as_str().map(str::to_owned))
                .collect()
        };
        cx.get("/Search/Hints", query, names, move |p, _, answer| {
            if p.searched == of {
                let mut seen = Vec::new();
                for name in answer.unwrap_or_default() {
                    if !seen.iter().any(|s: &String| s.eq_ignore_ascii_case(&name)) {
                        seen.push(name);
                    }
                }
                p.did_you_mean = seen;
            }
        });
    }

    /// Searches a term picked rather than typed.
    fn choose(&mut self, cx: &mut Cx<Self>, term: &str) {
        self.typed = term.trim().to_owned();
        self.remember(cx.loader, &self.typed);
        self.searched.clear();
        self.search(cx, false);
    }

    fn of(&self, kind: &str) -> Vec<&Item> {
        self.results.iter().filter(|i| i.is(kind)).collect()
    }

    /// Only people the term names; a search also matches aliases and near
    /// spellings. Whether one of them is named exactly comes with them.
    fn people(&self) -> (Vec<&Item>, bool) {
        let asked = words(&self.searched);
        let mut exact = false;
        let named = self
            .of("Person")
            .into_iter()
            .filter(|p| {
                let name = words(p.name.as_deref().unwrap_or_default());
                let found = asked.iter().all(|q| name.iter().any(|w| w.starts_with(q)));
                exact |= found && name == asked;
                found
            })
            .collect();
        (named, exact)
    }

    fn results_of(&self, loader: &Loader, blocks: &mut Vec<Block>) {
        let client = loader.client();
        let user = client.user();
        let combine = settings::on(loader.store(), &user, "combineSearch");
        let (people, people_first) = self.people();
        let movies = rank_exact_first(self.of("Movie"), &self.searched);
        let shows = rank_exact_first(self.of("Series"), &self.searched);
        let channels = rank_exact_first(self.of("TvChannel"), &self.searched);
        let cards = |list: &[&Item], shape| -> Vec<_> {
            list.iter().map(|i| item_card(client, i, shape)).collect()
        };
        let present: Vec<(Kind, usize)> = [
            (Kind::Movies, movies.len()),
            (Kind::Shows, shows.len()),
            (Kind::People, people.len()),
            (Kind::Channels, channels.len()),
        ]
        .into_iter()
        .filter(|k| k.1 > 0)
        .collect();
        let shown = if present.iter().any(|k| k.0 == self.kind) {
            self.kind
        } else {
            Kind::All
        };
        if present.len() > 1 {
            let filters = KINDS
                .iter()
                .filter_map(|(kind, id, label)| {
                    let count = present.iter().find(|k| k.0 == *kind).map(|k| k.1);
                    if *kind != Kind::All && count.is_none() {
                        return None;
                    }
                    let label = count.map_or_else(|| tr(label), |n| format!("{} {n}", tr(label)));
                    let button = Button::new(format!("kind:{id}"), label);
                    Some(if *kind == shown {
                        button.icon("check")
                    } else {
                        button
                    })
                })
                .collect();
            blocks.push(Block::Buttons(filters));
        }
        // One kind reads as a grid, not as a row to scroll.
        let narrowed = match shown {
            Kind::All => None,
            Kind::Movies => Some((&movies, Shape::Poster)),
            Kind::Shows => Some((&shows, Shape::Poster)),
            Kind::People => Some((&people, Shape::Person)),
            Kind::Channels => Some((&channels, Shape::Channel)),
        };
        if let Some((list, shape)) = narrowed {
            blocks.push(Block::Grid {
                shape,
                cards: cards(list, shape),
            });
            return;
        }
        let rail = |key: &str, title: &str, list: &[&Item], shape| Block::Rail {
            key: key.into(),
            title: title.into(),
            shape,
            cards: cards(list, shape),
        };
        let people_row = rail("Person", "People", &people, Shape::Person);
        if people_first {
            blocks.push(people_row.clone());
        }
        if combine {
            let mixed: Vec<&Item> = rank_exact_first(
                self.results
                    .iter()
                    .filter(|i| i.is("Movie") || i.is("Series"))
                    .collect(),
                &self.searched,
            );
            blocks.push(Block::Grid {
                shape: Shape::Poster,
                cards: cards(&mixed, Shape::Poster),
            });
        } else {
            blocks.push(rail("Movie", "Movies", &movies, Shape::Poster));
            blocks.push(rail("Series", "Shows", &shows, Shape::Poster));
        }
        if !people_first {
            blocks.push(people_row);
        }
        blocks.push(rail("TvChannel", "Channels", &channels, Shape::Channel));
    }
}

impl Page for SearchPage {
    fn open(&mut self, cx: &mut Cx<Self>) {
        cx.focus("query");
    }

    fn screen(&self, loader: &Loader) -> Screen {
        let mut blocks = vec![
            Block::Title("Search".into()),
            Block::Field {
                id: "query".into(),
                label: "Movies, shows, people or a link".into(),
                value: self.typed.clone(),
                secret: false,
            },
        ];
        match self.link() {
            Some(Link::Play(url)) => blocks.push(Block::Lines(vec![
                Line::new("link", "Play link").detail(url),
            ])),
            Some(Link::Refused(why)) => blocks.push(Block::Lines(vec![
                Line::new("refused", "Play link").detail(why),
            ])),
            None => {}
        }
        if !self.hints.is_empty() {
            blocks.push(Block::Lines(
                self.hints
                    .iter()
                    .enumerate()
                    .map(|(i, (name, year))| {
                        let line = Line::new(format!("hint:{i}"), name.clone());
                        year.map_or(line.clone(), |y| line.value(y.to_string()))
                    })
                    .collect(),
            ));
        }
        if self.typed.trim().is_empty() {
            let terms = history(loader);
            if !terms.is_empty() {
                blocks.push(Block::Heading("Recent searches".into()));
                blocks.push(Block::Lines(
                    terms
                        .into_iter()
                        .enumerate()
                        .map(|(i, t)| Line::new(format!("recent:{i}"), t).tail(Tail::Chevron))
                        .collect(),
                ));
                blocks.push(Block::Buttons(vec![Button::new("clear", "Clear all")]));
            }
        } else if !self.searched.is_empty() {
            let found = self.results.iter().any(|i| !i.is("Person")) || !self.people().0.is_empty();
            if found {
                self.results_of(loader, &mut blocks);
            }
            if self.waiting > 0 && !found {
                blocks.push(Block::Loading(Shape::Poster));
            } else if !found && self.failed == self.asked {
                blocks.push(Block::Empty {
                    title: "Search didn’t answer".into(),
                    body: "The server couldn’t be reached. Try again in a moment.".into(),
                });
                blocks.push(Block::Buttons(vec![Button::new("retry", "Try again")]));
            } else if !found {
                blocks.push(Block::Empty {
                    title: tr1("Nothing found for “{query}”", "query", &self.searched),
                    body: "Try another spelling, or fewer words.".into(),
                });
                if !self.did_you_mean.is_empty() {
                    blocks.push(Block::Heading("Did you mean".into()));
                    blocks.push(Block::Buttons(
                        self.did_you_mean
                            .iter()
                            .enumerate()
                            .map(|(i, name)| Button::new(format!("dym:{i}"), name.clone()))
                            .collect(),
                    ));
                }
                blocks.push(Block::Buttons(vec![Button::new(
                    "discover",
                    "Browse Discover",
                )]));
            }
        }
        Screen {
            blocks,
            bar: true,
            tab: Some(Tab::Search),
            ..Default::default()
        }
    }

    fn activate(&mut self, cx: &mut Cx<Self>, id: &str) -> Option<Action> {
        match id {
            "query" => cx.edit("query", self.typed.clone(), TextKind::Text),
            "link" => {
                if let Some(Link::Play(url)) = self.link() {
                    return Some(Action::Open(Route::PlayLink { url }));
                }
            }
            "clear" => keep(cx.loader, &[]),
            "retry" => self.search(cx, false),
            "discover" => return Some(Action::Switch(Route::Discover { view_id: None })),
            _ => {
                if let Some(i) = id.strip_prefix("hint:") {
                    let name = self.hints.get(i.parse::<usize>().ok()?)?.0.clone();
                    self.choose(cx, &name);
                } else if let Some(i) = id.strip_prefix("dym:") {
                    let name = self.did_you_mean.get(i.parse::<usize>().ok()?)?.clone();
                    self.choose(cx, &name);
                } else if let Some(i) = id.strip_prefix("recent:") {
                    let term = history(cx.loader).get(i.parse::<usize>().ok()?)?.clone();
                    self.choose(cx, &term);
                } else if let Some(i) = id.strip_prefix("forget:") {
                    let terms = history(cx.loader);
                    let term = terms.get(i.parse::<usize>().ok()?)?.clone();
                    keep(cx.loader, &with(terms, &term, false));
                } else if let Some(kind) = id.strip_prefix("kind:") {
                    self.kind = KINDS.iter().find(|k| k.1 == kind)?.0;
                } else if !toggled(cx, id, |p, cx| p.search(cx, false)) {
                    if id.starts_with("item:") {
                        self.remember(cx.loader, &self.searched);
                    }
                    return open_card(&self.results, id);
                }
            }
        }
        None
    }

    fn hold(&mut self, cx: &mut Cx<Self>, id: &str) {
        if let Some(i) = id.strip_prefix("recent:") {
            let line = Line::new(format!("forget:{i}"), "Remove");
            cx.menu("Recent searches", vec![line]);
        } else {
            title_menu(cx, &self.results, id);
        }
    }

    fn text(&mut self, cx: &mut Cx<Self>, _id: &str, value: &str, done: bool) -> Option<Action> {
        self.typed = value.to_owned();
        if done {
            match self.link() {
                Some(Link::Play(url)) => return Some(Action::Open(Route::PlayLink { url })),
                Some(Link::Refused(_)) => {}
                None => {
                    self.remember(cx.loader, value);
                    self.hints.clear();
                    self.search(cx, false);
                }
            }
            return None;
        }
        // Once the typing rests.
        let typed = self.typed.clone();
        cx.load(
            async move {
                tokio::time::sleep(SEARCH_AFTER).await;
                typed
            },
            |p, cx, typed| {
                if p.typed == typed {
                    p.search(cx, true);
                }
            },
        );
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_term_goes_first_once() {
        let terms = vec!["alien".to_owned(), "Dune".to_owned()];
        assert_eq!(with(terms.clone(), " dune ", true), ["dune", "alien"]);
        assert_eq!(with(terms.clone(), "ALIEN", false), ["Dune"]);
        let many = (0..20).map(|n| n.to_string()).collect();
        assert_eq!(with(many, "new", true).len(), MAX_TERMS);
    }

    #[test]
    fn names_are_compared_without_case_or_accents() {
        assert_eq!(
            words("Penélope CRUZ-Sánchez"),
            ["penelope", "cruz", "sanchez"]
        );
    }
}
