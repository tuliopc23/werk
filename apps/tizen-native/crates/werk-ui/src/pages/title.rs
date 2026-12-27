//! A title's page and a person's.

use crate::queue;
use serde_json::{Value, json};
use werk_app::action::Action;
use werk_app::action::TextKind;
use werk_app::load::Loader;
use werk_app::route::Route;
use werk_app::screen::{Block, Button, Card, Line, Screen, Shape, Tail};
use werk_core::format;
use werk_core::jellyfin::Item;
use werk_core::jellyfin::ItemExt as _;

use werk_api::CollectionExtension;

use super::block::{Cx, Page};
use super::common::*;

/// Titles a playlist suggests at most.
const SUGGESTED: usize = 6;

pub struct ItemPage {
    id: String,
    item: Option<Item>,
    cast: Vec<Card>,
    trailer: bool,
    /// Whether the server lets a show be dropped from what's next.
    can_drop: bool,
    /// Whether the server lists a title's versions afresh when asked.
    can_refresh: bool,
    /// The next listing is to be made afresh.
    refresh: bool,
    /// Whether another device is signed in and can be given this to play.
    others: bool,
    seasons: Vec<Item>,
    season: Option<String>,
    episodes: Vec<Item>,
    next_up: Option<Item>,
    similar: Vec<Item>,
    /// What a collection or playlist holds.
    members: Vec<Item>,
    /// The sections of a collection made from several lists.
    sections: Option<CollectionExtension>,
    /// The section whose tab is picked; none is all of them.
    part: Option<String>,
    /// What each section holds, when they are shown as rows.
    rows: Vec<(String, Vec<Item>)>,
    /// A playlist's entries in its own order, before any shuffle.
    listed: Vec<Item>,
    /// What is part watched or next, to add to a playlist.
    suggested: Vec<Item>,
    gone: Option<Action>,
    /// The streams on offer: their ids and names.
    versions: Vec<(String, String)>,
    version: Option<String>,
    error: String,
}

impl ItemPage {
    pub fn new(id: String) -> Self {
        ItemPage {
            id,
            item: None,
            cast: Vec::new(),
            trailer: false,
            can_drop: false,
            can_refresh: false,
            refresh: false,
            others: false,
            seasons: Vec::new(),
            season: None,
            episodes: Vec::new(),
            next_up: None,
            similar: Vec::new(),
            members: Vec::new(),
            sections: None,
            part: None,
            rows: Vec::new(),
            listed: Vec::new(),
            suggested: Vec::new(),
            gone: None,
            versions: Vec::new(),
            version: None,
            error: String::new(),
        }
    }

    fn fetch(&mut self, cx: &mut Cx<Self>) {
        let client = cx.client().clone();
        cx.get(
            "/Items",
            client.title_query(&self.id),
            {
                let client = client.clone();
                move |mut answer: Value| details(answer["Items"][0].take(), &client)
            },
            |p, cx, answer| match answer {
                Ok((item, cast, trailer, sections)) => {
                    p.sections = sections;
                    // An episode has no page of its own: its show opens at its season.
                    if let Some(episode) = item.as_ref().filter(|i| i.is("Episode"))
                        && let Some(series) = episode.series_id.clone()
                    {
                        p.season = episode.season_id.clone();
                        cx.focus(format!("episode:{}", episode.id));
                        p.id = series;
                        p.fetch(cx);
                        return;
                    }
                    let first = p.item.is_none();
                    if item.is_none() {
                        p.error = "This item was not found".into();
                        return;
                    }
                    p.item = item;
                    p.cast = cast;
                    p.trailer = trailer;
                    let kind = p.item.as_ref().and_then(|i| i.kind.clone());
                    if kind.as_deref() == Some("Series") {
                        p.fetch_show(cx);
                    } else if matches!(kind.as_deref(), Some("BoxSet" | "Playlist")) {
                        p.fetch_members(cx, kind.as_deref() == Some("Playlist"));
                    } else if first {
                        p.fetch_versions(cx, p.id.clone(), false);
                        cx.focus("play");
                    }
                }
                Err(error) => p.error = error,
            },
        );
        let user = cx.client().user();
        cx.get(
            format!("/Items/{}/Similar", self.id),
            vec![("userId", user), ("limit", "12".into())],
            items,
            |p, _, answer| {
                if let Ok(found) = answer {
                    p.similar = found;
                }
            },
        );
    }

    /// The sections as rows, each asked for on its own.
    fn fetch_rows(&mut self, cx: &mut Cx<Self>) {
        let Some(sections) = &self.sections else {
            return;
        };
        for part in sections.sources.clone() {
            let Some(id) = part.id else { continue };
            let mut query = vec![
                ("userId", cx.client().user()),
                ("parentId", id.clone()),
                ("limit", "40".into()),
            ];
            query.extend(part.genre.map(|g| ("genres", g)));
            cx.get("/Items", query, items, move |p, _, answer| {
                p.rows.retain(|(at, _)| at != &id);
                p.rows.push((id.clone(), answer.unwrap_or_default()));
            });
        }
    }

    fn as_rows(&self) -> bool {
        let layout = self.sections.as_ref().and_then(|s| s.layout.as_deref());
        layout == Some("rows")
    }

    fn fetch_members(&mut self, cx: &mut Cx<Self>, playlist: bool) {
        if !playlist && self.as_rows() {
            self.fetch_rows(cx);
            return;
        }
        // Without an "All" tab, the first section is what opens.
        let sections = self.sections.as_ref();
        if self.part.is_none() && sections.is_some_and(|s| s.show_all == Some(false)) {
            self.part = sections.and_then(|s| s.sources.first()?.id.clone());
        }
        let part = sections.and_then(|s| {
            s.sources
                .iter()
                .find(|p| p.id.is_some() && p.id == self.part)
                .cloned()
        });
        if playlist {
            for path in ["/UserItems/Resume", "/Shows/NextUp"] {
                let query = vec![("userId", cx.client().user())];
                cx.get(path, query, items, |p, _, answer| {
                    for item in answer.unwrap_or_default() {
                        if !p.suggested.iter().any(|s| s.id == item.id) {
                            p.suggested.push(item);
                        }
                    }
                });
            }
        }
        let mut query = vec![("userId", cx.client().user())];
        let path = if playlist {
            format!("/Playlists/{}/Items", self.id)
        } else {
            match part {
                Some(part) => {
                    query.extend(part.id.map(|id| ("parentId", id)));
                    query.extend(part.genre.map(|g| ("genres", g)));
                }
                None => query.push(("parentId", self.id.clone())),
            }
            "/Items".into()
        };
        cx.get(path, query, items, move |p, cx, answer| {
            if let Ok(found) = answer {
                if playlist {
                    p.listed = found;
                    p.arrange(cx.loader);
                } else {
                    p.members = found;
                }
                cx.focus("play");
            }
        });
    }

    /// How this playlist is played: the shuffle's seed, and whether it goes
    /// round.
    fn order(&self, loader: &Loader) -> (Option<u64>, bool) {
        let user = loader.client().user();
        let key = format!("werk-playlist-order:{user}:{}", self.id);
        let kept = loader.store().get_setting("device", &key).ok().flatten();
        let kept: Value = kept
            .and_then(|k| serde_json::from_str(&k).ok())
            .unwrap_or_default();
        (kept["seed"].as_u64(), kept["repeat"] == true)
    }

    /// Puts the entries in the order they play in.
    fn arrange(&mut self, loader: &Loader) {
        self.members = self.listed.clone();
        if let (Some(seed), _) = self.order(loader) {
            self.members.sort_by_key(|m| queue::rank(seed, &m.id));
        }
    }

    fn fetch_show(&mut self, cx: &mut Cx<Self>) {
        let user = cx.client().user();
        cx.get(
            format!("/Shows/{}/Seasons", self.id),
            vec![("userId", user)],
            items,
            |p, cx, answer| {
                let Ok(seasons) = answer else { return };
                p.seasons = seasons;
                if let Some(season) = p.season.clone().filter(|_| p.episodes.is_empty()) {
                    p.open_season(cx, season);
                } else if p.season.is_none() {
                    // The first season still to be watched, past the specials.
                    let pick = p
                        .seasons
                        .iter()
                        .find(|s| {
                            s.index_number != Some(0)
                                && s.user_data.as_ref().is_none_or(|d| !d.played)
                        })
                        .or(p.seasons.first())
                        .map(|s| s.id.clone());
                    if let Some(season) = pick {
                        p.open_season(cx, season);
                    }
                }
            },
        );
        let user = cx.client().user();
        cx.get(
            "/Shows/NextUp",
            vec![("userId", user), ("seriesId", self.id.clone())],
            items,
            |p, _, answer| {
                if let Ok(found) = answer {
                    p.next_up = found.into_iter().next();
                }
            },
        );
    }

    fn open_season(&mut self, cx: &mut Cx<Self>, season: String) {
        self.season = Some(season.clone());
        let asked = season.clone();
        let user = cx.client().user();
        cx.get(
            format!("/Shows/{}/Episodes", self.id),
            vec![
                ("userId", user),
                ("seasonId", season),
                ("fields", FIELDS.into()),
            ],
            items,
            move |p, _, answer| {
                // Another season has been opened since.
                if p.season.as_deref() == Some(asked.as_str())
                    && let Ok(found) = answer
                {
                    p.episodes = found;
                }
            },
        );
    }

    /// Reads the versions ahead of time where the settings say so, or now
    /// when they were `asked` for.
    fn fetch_versions(&mut self, cx: &mut Cx<Self>, id: String, asked: bool) {
        let user = cx.client().user();
        if !asked && !crate::settings::on(cx.loader.store(), &user, "preloadVersions") {
            return;
        }
        let client = cx.client().clone();
        let refresh = std::mem::take(&mut self.refresh);
        let device = crate::device();
        let quality: Option<u64> =
            crate::settings::get(cx.loader.store(), &user, "aiostreams-web-player-quality")
                .parse()
                .ok()
                .filter(|n| *n > 0);
        cx.load(
            async move {
                let user = client.user();
                let mut body = json!({
                    "UserId": user,
                    "DeviceProfile": werk_media::profile(device, quality),
                    "SkipSubtitles": true,
                    "AllVersions": true,
                    "EnableRequiredHttpHeaders": true,
                    "EnableYouTube": true,
                });
                if refresh {
                    body["Refresh"] = true.into();
                    body["Fresh"] = true.into();
                }
                let query = [("userId", user)];
                client.playback_info(&id, &query, &body, refresh).await
            },
            move |p, cx, answer| {
                let info = match answer {
                    Ok(info) => info,
                    Err(error) => {
                        if asked {
                            p.gone = Some(Action::Toast(error.to_string()));
                        }
                        return;
                    }
                };
                // Named and described as the player's list shows them.
                p.versions = werk_media::versions(&info, true)
                    .iter()
                    .map(|v| {
                        let (name, about) = super::play::version_words(v);
                        (v.id.clone(), format!("{name}\n{about}"))
                    })
                    .collect();
                if asked {
                    p.version_menu(cx);
                }
            },
        );
    }

    fn version_menu(&self, cx: &mut Cx<Self>) {
        let listed = self.versions.iter().map(|(id, name)| {
            let (title, detail) = name.split_once('\n').unwrap_or((name, ""));
            Line::new(format!("version:{id}"), title)
                .detail(detail.replace('\n', " "))
                .tail(if self.version.as_deref() == Some(id) {
                    Tail::Check
                } else {
                    Tail::None
                })
        });
        let again = self
            .can_refresh
            .then(|| Line::new("refresh-versions", "Refresh"));
        cx.menu("Versions", listed.chain(again).collect());
    }

    /// The episode or film Play starts, and the button that names it.
    fn target(&self) -> Option<(&Item, String)> {
        let item = self.item.as_ref()?;
        let target = if item.is("Series") {
            self.next_up
                .as_ref()
                .or_else(|| self.episodes.iter().find(|e| pickable(e)))
                .or(self.episodes.first())?
        } else if item.is("BoxSet") || item.is("Playlist") {
            // The first still to be watched.
            self.members
                .iter()
                .find(|m| !m.user_data.as_ref().is_some_and(|d| d.played))
                .or(self.members.first())?
        } else {
            item
        };
        let position = format::ticks_to_ms(
            target
                .user_data
                .as_ref()
                .and_then(|d| d.playback_position_ticks),
        );
        let code = format::episode_code(target.parent_index_number, target.index_number);
        let label = match (position > 0, code.filter(|_| target.is("Episode"))) {
            (true, _) if hides_length(target) => "Resume".into(),
            (true, _) => format!("Resume {}", clock(position)),
            (false, Some(code)) => format!("Play {code}"),
            (false, None) => "Play".into(),
        };
        Some((target, label))
    }

    fn play(&self, target: &Item, from_start: bool) -> Action {
        let position = resume_ms(target);
        Action::Open(Route::Play {
            item_id: target.id.clone(),
            start_ms: (!from_start && position > 0).then_some(position),
            version: self.version.clone(),
        })
    }

    fn known(&self) -> Vec<Item> {
        self.item
            .iter()
            .chain(&self.episodes)
            .chain(&self.similar)
            .chain(&self.members)
            .chain(self.rows.iter().flat_map(|(_, held)| held))
            .cloned()
            .collect()
    }
}

/// Such as `41:20` or `1:02:05`.
pub fn clock(ms: i64) -> String {
    let s = ms.max(0) / 1000;
    let (h, m, s) = (s / 3600, s / 60 % 60, s % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

type Details = (Option<Item>, Vec<Card>, bool, Option<CollectionExtension>);

/// A title's page: the item, its cast, and whether it has a trailer.
fn details(value: Value, client: &werk_core::jellyfin::Client) -> Details {
    let sections = serde_json::from_value::<CollectionExtension>(value["aiostreams"].clone())
        .ok()
        .filter(|c| c.sources.len() > 1);
    let item: Option<Item> = serde_json::from_value(value).ok();
    let cast = item.as_ref().map(|i| people(i, client)).unwrap_or_default();
    let trailer = item.as_ref().is_some_and(|i| !i.remote_trailers.is_empty());
    (item, cast, trailer, sections)
}

/// A person's name, life and picture.
fn person(value: Value, client: &werk_core::jellyfin::Client) -> (String, String, Option<String>) {
    let text = |key: &str| value[key].as_str().unwrap_or_default().to_owned();
    let (name, about) = (text("Name"), text("Overview"));
    let image = serde_json::from_value::<Item>(value)
        .ok()
        .and_then(|item| art(client).poster(&item, 165.7));
    (name, about, image)
}

/// Wide where most of them were given wide art of their own.
fn shape_of(members: &[Item]) -> Shape {
    let wide = |m: &&Item| m.primary_image_aspect_ratio.is_some_and(|r| r > 1.2);
    if members.iter().filter(wide).count() * 2 > members.len() {
        Shape::Wide
    } else {
        Shape::Poster
    }
}

fn people(item: &Item, client: &werk_core::jellyfin::Client) -> Vec<Card> {
    let mut seen = std::collections::HashSet::new();
    item.people
        .iter()
        // One who directs and writes is listed once.
        .filter(|p| seen.insert(p.id.as_deref()))
        .take(20)
        .filter_map(|p| {
            // The picture is asked for by id; one without answers nothing.
            let id = p.id.as_deref()?;
            let image = client.url(
                &format!("/Items/{id}/Images/Primary"),
                &[("maxWidth", "240".into())],
            );
            Some(Card {
                id: format!("person:{id}"),
                title: p.name.clone()?,
                info: p.role.clone().or(p.kind.clone()).unwrap_or_default(),
                image: Some(image),
                ..Default::default()
            })
        })
        .collect()
}

/// Studios, release, air times and country, as the page ends with them.
fn about(item: &Item) -> Vec<Line> {
    use werk_core::i18n::current::{tr, trn};
    let studios = item
        .studios
        .iter()
        .filter_map(|s| s.name.as_deref())
        .collect::<Vec<_>>()
        .join(", ");
    let released = item.premiere_date.as_deref().and_then(|d| {
        d.parse::<jiff::Timestamp>()
            .ok()
            .map(|t| t.strftime("%-d %B %Y").to_string())
            .or_else(|| {
                d.get(..10)
                    .and_then(|s| s.parse::<jiff::civil::Date>().ok())
                    .map(|date| date.strftime("%-d %B %Y").to_string())
            })
    });
    let airing = item.is("Series") && item.status.as_deref() == Some("Continuing");
    let airs = (airing && !item.air_days.is_empty()).then(|| {
        let days = item
            .air_days
            .iter()
            .map(|d| tr(d))
            .collect::<Vec<_>>()
            .join(", ");
        match item.air_time.as_deref() {
            Some(time) => trn("Every {list} at {time}", &[("list", &days), ("time", time)]),
            None => trn("Every {list}", &[("list", &days)]),
        }
    });
    let released_label = if item.is("Series") {
        "First aired"
    } else {
        "Released"
    };
    [
        ("studios", "Studios", Some(studios)),
        ("released", released_label, released),
        ("airs", "Airs", airs),
        (
            "country",
            "Country",
            Some(item.production_locations.join(", ")),
        ),
    ]
    .into_iter()
    .filter_map(|(id, label, value)| {
        let value = value.filter(|v| !v.is_empty())?;
        Some(Line::new(format!("about:{id}"), label).value(value))
    })
    .collect()
}

impl Page for ItemPage {
    fn open(&mut self, cx: &mut Cx<Self>) {
        self.fetch(cx);
        let client = cx.client().clone();
        cx.load(
            async move {
                let asked = [("ControllableByUserId", client.user())];
                let sessions = client.get::<Value>("/Sessions", &asked).await;
                super::cast::any_other(&sessions.unwrap_or_default(), client.device_id())
            },
            |p, _, others| p.others = others,
        );
        let client = cx.client().clone();
        cx.load(
            async move { client.call(&werk_api::get_system_info_public()).await.ok() },
            |p, _, info| {
                let features = info.and_then(|i| i.aiostreams?.features);
                p.can_drop = features.as_ref().is_some_and(|f| f.dropped.is_some());
                p.can_refresh = features.is_some_and(|f| f.refresh_versions.is_some());
            },
        );
    }

    fn screen(&self, loader: &Loader) -> Screen {
        let client = loader.client();
        let Some(item) = &self.item else {
            let blocks = if self.error.is_empty() {
                vec![Block::Space(300.0), Block::Loading(Shape::Poster)]
            } else {
                vec![
                    Block::Empty {
                        title: "This title couldn't be loaded".into(),
                        body: self.error.clone(),
                    },
                    Block::Buttons(vec![Button::new("retry", "Try again").icon("retry")]),
                ]
            };
            return Screen {
                blocks,
                ..Default::default()
            };
        };
        if item.extras().no_meta == Some(true) {
            let name = item.name.clone().unwrap_or_default();
            let mut buttons = Vec::new();
            if item.is("Movie") {
                buttons.push(Button::new("play", "Play").icon("play").primary());
            }
            buttons.push(Button::new("retry", "Refresh").icon("retry"));
            return Screen {
                blocks: vec![
                    Block::Empty {
                        title: "No details for this title".into(),
                        body: werk_core::i18n::current::tr1(
                            "This server has no details for {id}.",
                            "id",
                            &name,
                        ),
                    },
                    Block::Buttons(buttons),
                ],
                ..Default::default()
            };
        }
        let data = item.user_data.clone().unwrap_or_default();
        let mut facts: Vec<String> = Vec::new();
        facts.extend(item.production_year.map(|y| y.to_string()));
        let runtime = format::duration(format::ticks_to_ms(item.run_time_ticks));
        if !runtime.is_empty() && !hides_length(item) {
            facts.push(runtime);
        }
        facts.extend(item.official_rating.clone());
        if !item.genres.is_empty() {
            let genres = &item.genres;
            facts.push(
                genres
                    .iter()
                    .take(3)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(", "),
            );
        }
        let scores = format::scores(item);
        let scores = scores.iter().map(|s| (s.icon(), s.text())).collect();
        let mut buttons = Vec::new();
        if let Some((target, label)) = self.target() {
            let mut play = Button::new("play", label).icon("play").primary();
            play.progress = format::progress(target).unwrap_or(0.0) as f32;
            buttons.push(play);
            if format::ticks_to_ms(
                target
                    .user_data
                    .as_ref()
                    .and_then(|d| d.playback_position_ticks),
            ) > 0
            {
                buttons.push(Button::new("restart", "From the start"));
            }
        }
        let versions = werk_core::i18n::current::tr("Versions");
        if self.versions.len() > 1 {
            let count = self.versions.len();
            buttons.push(Button::new("versions", format!("{versions} · {count}")));
        } else if self.versions.is_empty() && self.target().is_some() {
            buttons.push(Button::new("versions", versions));
        }
        if self.trailer {
            buttons.push(Button::new("trailer", "Trailer"));
        }
        buttons.push(
            Button::new("watched", "")
                .icon(if data.played { "check" } else { "eye" })
                .selected(data.played),
        );
        buttons.push(
            Button::new("favourite", "")
                .icon(if data.is_favorite {
                    "heart-fill"
                } else {
                    "heart"
                })
                .selected(data.is_favorite),
        );
        buttons.push(Button::new("playlist", "").icon("list-plus"));
        if self.others && self.target().is_some() {
            buttons.push(Button::new("cast", "Play on another device"));
        }
        if item.is("Movie") || item.is("Series") {
            buttons.push(Button::new(
                "rate",
                data.rating.map_or_else(
                    || "Rate".to_owned(),
                    |r| format!("{} · {r}", werk_core::i18n::current::tr("Your rating")),
                ),
            ));
        }
        if self.can_drop && item.is("Series") {
            let dropped = data.likes == Some(false);
            buttons.push(
                Button::new("drop", if dropped { "Undrop show" } else { "Drop show" })
                    .selected(dropped),
            );
        }
        if self.target().is_some() {
            buttons.push(Button::new("party", party_label()));
        }

        let art = art(client);
        let mut blocks = vec![
            Block::Space(24.0),
            Block::Hero {
                logo: art.logo(item, 384.0),
                title: format::title(item),
                facts: facts.join("  ·  "),
                scores,
                overview: item.overview.clone().unwrap_or_default(),
                buttons,
            },
        ];
        if !self.seasons.is_empty() {
            blocks.push(Block::Buttons(
                self.seasons
                    .iter()
                    .map(|s| {
                        Button::new(
                            format!("season:{}", s.id),
                            s.name.clone().unwrap_or_default(),
                        )
                        .selected(self.season.as_deref() == Some(&s.id))
                    })
                    .collect(),
            ));
            let episodes: Vec<Card> = self
                .episodes
                .iter()
                .map(|e| {
                    let mut card = item_card(client, e, Shape::Wide);
                    card.id = format!("episode:{}", e.id);
                    let name = e.name.clone().unwrap_or_default();
                    card.title = match e.index_number {
                        Some(from) => {
                            let number = match e.index_number_end.map(|n| n as i64) {
                                Some(to) if to > from => format!("{from}–{to}"),
                                _ => from.to_string(),
                            };
                            format!("{number}. {name}")
                        }
                        None => name,
                    };
                    card.info = format::duration(format::ticks_to_ms(e.run_time_ticks));
                    card
                })
                .collect();
            let user = client.user();
            let layout = crate::settings::get(
                loader.store(),
                &user,
                "aiostreams-web-interface-episode-layout",
            );
            if layout == "list" {
                blocks.push(Block::Heading("Episodes".into()));
                blocks.push(Block::Lines(
                    episodes
                        .into_iter()
                        .map(|c| Line::new(c.id, c.title).value(c.info))
                        .collect(),
                ));
            } else {
                blocks.push(Block::Rail {
                    key: "episodes".into(),
                    title: "Episodes".into(),
                    shape: Shape::Wide,
                    cards: episodes,
                });
            }
        }
        if item.is("Playlist") {
            let (shuffled, repeat) = self.order(loader);
            let tick = |label: &str, on| {
                let mut button = Button::new(label.to_lowercase(), label);
                if on {
                    button = button.icon("check");
                }
                button
            };
            blocks.push(Block::Buttons(vec![
                tick("Shuffle", shuffled.is_some()),
                tick("Repeat", repeat),
                Button::new("rename", "Rename"),
                Button::new("delete", "Delete playlist"),
            ]));
        }
        if item.is("Playlist") {
            let held = |id: &str| self.listed.iter().any(|e| e.id == id);
            let lines: Vec<Line> = self
                .suggested
                .iter()
                .filter(|s| !held(&s.id))
                .take(SUGGESTED)
                .map(|s| {
                    let show = s.series_name.clone();
                    let name = s.name.clone().unwrap_or_default();
                    let name = show.map_or(name.clone(), |show| format!("{show}: {name}"));
                    Line::new(format!("suggest:{}", s.id), name)
                })
                .collect();
            if !lines.is_empty() {
                blocks.push(Block::Heading("Add from Continue watching".into()));
                blocks.push(Block::Lines(lines));
            }
        }
        if let Some(sections) = &self.sections {
            if self.as_rows() {
                for part in &sections.sources {
                    let held = self
                        .rows
                        .iter()
                        .find(|(id, _)| Some(id) == part.id.as_ref());
                    if let Some((id, held)) = held {
                        blocks.push(Block::Rail {
                            key: format!("part:{id}"),
                            title: part.name.clone().unwrap_or_default(),
                            shape: Shape::Poster,
                            cards: cards(client, held, Shape::Poster),
                        });
                    }
                }
            } else {
                let all = (sections.show_all != Some(false))
                    .then(|| Button::new("part:", "All").selected(self.part.is_none()));
                let tabs = sections.sources.iter().filter_map(|part| {
                    let id = part.id.as_deref()?;
                    let name = part.name.clone().unwrap_or_default();
                    let picked = self.part.as_deref() == Some(id);
                    Some(Button::new(format!("part:{id}"), name).selected(picked))
                });
                blocks.push(Block::Buttons(all.into_iter().chain(tabs).collect()));
            }
        }
        blocks.push(Block::Rail {
            key: "members".into(),
            title: "In this collection".into(),
            shape: shape_of(&self.members),
            cards: cards(client, &self.members, shape_of(&self.members)),
        });
        blocks.push(Block::Rail {
            key: "cast".into(),
            title: "Cast".into(),
            shape: Shape::Person,
            cards: self.cast.clone(),
        });
        blocks.push(Block::Rail {
            key: "similar".into(),
            title: "More like this".into(),
            shape: Shape::Poster,
            cards: cards(client, &self.similar, Shape::Poster),
        });
        let about = about(item);
        if !about.is_empty() {
            blocks.push(Block::Heading("Details".into()));
            blocks.push(Block::Lines(about));
        }
        Screen {
            blocks,
            backdrop: art.backdrop(item, 1280.0),
            ..Default::default()
        }
    }

    fn activate(&mut self, cx: &mut Cx<Self>, id: &str) -> Option<Action> {
        if let Some(season) = id.strip_prefix("season:") {
            self.episodes.clear();
            self.open_season(cx, season.to_owned());
            return None;
        }
        if let Some(episode) = id.strip_prefix("episode:") {
            let episode = self.episodes.iter().find(|e| e.id == episode)?;
            return Some(self.play(episode, false));
        }
        if let Some(person) = id.strip_prefix("person:") {
            return Some(Action::Open(Route::Person { id: person.into() }));
        }
        if let Some(version) = id.strip_prefix("version:") {
            self.version = Some(version.to_owned());
            let (target, _) = self.target()?;
            return Some(self.play(target, false));
        }
        if let Some(stars) = id.strip_prefix("rate:") {
            let client = cx.client().clone();
            let item = self.id.clone();
            let user = Some(client.user());
            match stars.parse::<f64>() {
                Ok(rating) => {
                    let request = werk_api::post_user_items_by_item_id_user_data(
                        &item,
                        &werk_api::PostUserItemsByItemIdUserDataQuery { user_id: user },
                        &werk_api::PostUserItemsByItemIdUserDataBody {
                            rating: Some(rating),
                            ..Default::default()
                        },
                    );
                    cx.load(
                        async move { client.call(&request).await.is_ok() },
                        |p, cx, _| p.fetch(cx),
                    );
                }
                Err(_) => {
                    let request = werk_api::delete_user_items_by_item_id_rating(
                        &item,
                        &werk_api::DeleteUserItemsByItemIdRatingQuery { user_id: user },
                    );
                    cx.load(
                        async move { client.call(&request).await.is_ok() },
                        |p, cx, _| p.fetch(cx),
                    );
                }
            }
            return None;
        }
        if let Some(list) = id.strip_prefix("addto:") {
            let client = cx.client().clone();
            let path = format!(
                "/Playlists/{list}/Items?ids={}&userId={}",
                self.id,
                client.user()
            );
            cx.load(
                async move { client.post::<Value>(&path, &Value::Null).await.is_ok() },
                |_, _, _| {},
            );
            return Some(Action::Toast("Added to the playlist".into()));
        }
        if let Some(item) = id.strip_prefix("suggest:") {
            let client = cx.client().clone();
            let path = format!(
                "/Playlists/{}/Items?ids={item}&userId={}",
                self.id,
                client.user()
            );
            cx.load(
                async move { client.post::<Value>(&path, &Value::Null).await.is_ok() },
                |p, cx, _| p.fetch(cx),
            );
            return Some(Action::Toast("Added to the playlist".into()));
        }
        if let Some(entry) = id.strip_prefix("entry:") {
            let mut parts = entry.splitn(3, ':');
            let (what, entry, to) = (parts.next()?, parts.next()?, parts.next()?);
            let client = cx.client().clone();
            let list = format!("/Playlists/{}/Items", self.id);
            let (path, removing) = if what == "move" {
                (
                    format!("/Playlists/{}/Items/{entry}/Move/{to}", self.id),
                    false,
                )
            } else {
                (list, true)
            };
            let entry = entry.to_owned();
            cx.load(
                async move {
                    if removing {
                        client.delete(&path, &[("entryIds", entry)]).await.is_ok()
                    } else {
                        client.post::<Value>(&path, &Value::Null).await.is_ok()
                    }
                },
                |p, cx, _| p.fetch(cx),
            );
            return None;
        }
        if let Some(part) = id.strip_prefix("part:") {
            self.part = (!part.is_empty()).then(|| part.to_owned());
            self.members.clear();
            self.fetch_members(cx, false);
            return None;
        }
        if toggled(cx, id, Self::fetch) {
            return None;
        }
        let item = self.item.clone()?;
        let data = item.user_data.clone().unwrap_or_default();
        match id {
            "retry" => {
                self.error.clear();
                self.fetch(cx);
            }
            "shuffle" | "repeat" => {
                let user = cx.client().user();
                let key = format!("werk-playlist-order:{user}:{}", item.id);
                let (mut shuffled, mut repeat) = self.order(cx.loader);
                if id == "shuffle" {
                    let now = jiff::Timestamp::now().as_millisecond().unsigned_abs();
                    shuffled = shuffled.is_none().then_some(now);
                } else {
                    repeat = !repeat;
                }
                let kept = json!({ "seed": shuffled, "repeat": repeat }).to_string();
                let _ = cx.loader.store().set_setting("device", &key, &kept, 0);
                self.arrange(cx.loader);
            }
            "rename" => {
                let name = item.name.clone().unwrap_or_default();
                cx.edit("rename", name, TextKind::Text);
            }
            "delete" => cx.menu(
                "The playlist goes; the titles in it stay.",
                vec![
                    Line::new("delete-yes", "Delete playlist"),
                    Line::new("delete-no", "Cancel"),
                ],
            ),
            "delete-yes" => {
                let client = cx.client().clone();
                let path = format!("/Items/{}", item.id);
                cx.load(
                    async move { client.delete(&path, &[]).await.is_ok() },
                    |p, _, gone| p.gone = gone.then_some(Action::Back),
                );
            }
            "delete-no" => {}
            "rate" => {
                let mut lines: Vec<Line> = (1..=20)
                    .rev()
                    .map(|half| {
                        let stars = f64::from(half) / 2.0;
                        let tail = if data.rating == Some(stars) {
                            Tail::Check
                        } else {
                            Tail::None
                        };
                        Line::new(format!("rate:{stars}"), format!("★ {stars}")).tail(tail)
                    })
                    .collect();
                if data.rating.is_some() {
                    lines.push(Line::new("rate:clear", "Clear rating"));
                }
                cx.menu("Rate", lines);
            }
            "drop" => {
                let client = cx.client().clone();
                let request = werk_api::post_user_items_by_item_id_rating(
                    &item.id,
                    &werk_api::PostUserItemsByItemIdRatingQuery {
                        user_id: Some(client.user()),
                        // A like undrops, where clearing would clear a numeric rating too.
                        likes: Some(data.likes == Some(false)),
                    },
                );
                cx.load(
                    async move { client.call(&request).await.is_ok() },
                    |p, cx, _| p.fetch(cx),
                );
            }
            "play" | "restart" => {
                let (target, _) = self.target()?;
                if item.is("Playlist") {
                    let titles = self
                        .members
                        .iter()
                        .map(|m| (m.id.clone(), format::title(m)));
                    queue::set(
                        &item.id,
                        &format::title(&item),
                        self.order(cx.loader).1,
                        titles.collect(),
                    );
                }
                return Some(self.play(target, id == "restart"));
            }
            "trailer" => {
                return Some(Action::Open(Route::Trailer { item_id: item.id }));
            }
            "party" => {
                // In one already, it opens as it is.
                let target = self.target().filter(|_| !crate::party::live());
                return Some(Action::Open(Route::Party {
                    start_ms: target.as_ref().map_or(0, |(t, _)| resume_ms(t)),
                    item_id: target.map(|(t, _)| t.id.clone()),
                }));
            }
            "watched" => {
                toggled(
                    cx,
                    &format!("watched:{}:{}", !data.played, item.id),
                    Self::fetch,
                );
            }
            "favourite" => {
                toggled(
                    cx,
                    &format!("favourite:{}:{}", !data.is_favorite, item.id),
                    Self::fetch,
                );
            }
            "versions" if !self.versions.is_empty() => self.version_menu(cx),
            "refresh-versions" => {
                self.refresh = true;
                let id = self.target()?.0.id.clone();
                self.fetch_versions(cx, id, true);
            }
            "versions" => {
                let id = self.target()?.0.id.clone();
                self.fetch_versions(cx, id, true);
            }
            "cast" => {
                let (target, _) = self.target()?;
                return Some(Action::Open(Route::Cast {
                    item_id: Some(target.id.clone()),
                    start_ms: resume_ms(target),
                }));
            }
            "playlist" => {
                let user = cx.client().user();
                cx.get(
                    "/Items",
                    vec![
                        ("userId", user),
                        ("includeItemTypes", "Playlist".into()),
                        ("recursive", "true".into()),
                    ],
                    items,
                    |_, cx, answer| {
                        let lines: Vec<Line> = answer
                            .unwrap_or_default()
                            .iter()
                            .take(8)
                            .map(|p| {
                                let count = p.child_count.unwrap_or(0).to_string();
                                Line::new(format!("addto:{}", p.id), format::title(p)).value(count)
                            })
                            .collect();
                        if !lines.is_empty() {
                            cx.menu("Add to playlist", lines);
                        }
                    },
                );
            }
            _ => {
                return open_card(&self.similar, id)
                    .or_else(|| open_card(&self.members, id))
                    .or_else(|| self.rows.iter().find_map(|(_, held)| open_card(held, id)));
            }
        }
        None
    }

    fn hold(&mut self, cx: &mut Cx<Self>, id: &str) {
        let id = id.replace("episode:", "item:");
        let entry = id.strip_prefix("item:").and_then(|id| {
            let at = self.listed.iter().position(|m| m.id == id)?;
            Some((at, self.listed[at].playlist_item_id.clone()?))
        });
        let Some((at, entry)) = entry else {
            title_menu(cx, &self.known(), &id);
            return;
        };
        let mut lines = vec![Line::new(
            format!("entry:remove:{entry}:0"),
            "Remove from playlist",
        )];
        if at > 0 {
            lines.push(Line::new(
                format!("entry:move:{entry}:{}", at - 1),
                "Move earlier",
            ));
        }
        if at + 1 < self.listed.len() {
            lines.push(Line::new(
                format!("entry:move:{entry}:{}", at + 1),
                "Move later",
            ));
        }
        cx.menu(format::title(&self.listed[at]), lines);
    }

    fn text(&mut self, cx: &mut Cx<Self>, _id: &str, value: &str, done: bool) -> Option<Action> {
        let name = value.trim().to_owned();
        if done && !name.is_empty() {
            let client = cx.client().clone();
            let path = format!("/Playlists/{}", self.id);
            cx.load(
                async move {
                    client
                        .post::<Value>(&path, &json!({ "Name": name }))
                        .await
                        .is_ok()
                },
                |p, cx, _| p.fetch(cx),
            );
        }
        None
    }

    fn action(&mut self) -> Option<Action> {
        self.gone.take()
    }
}

pub struct PersonPage {
    id: String,
    name: String,
    about: String,
    image: Option<String>,
    titles: Vec<Item>,
    loaded: bool,
}

impl PersonPage {
    pub fn new(id: String) -> Self {
        PersonPage {
            id,
            name: String::new(),
            about: String::new(),
            image: None,
            titles: Vec::new(),
            loaded: false,
        }
    }

    fn fetch(&mut self, cx: &mut Cx<Self>) {
        let client = cx.client().clone();
        cx.get(
            "/Items",
            client.title_query(&self.id),
            {
                let client = client.clone();
                move |mut answer: Value| person(answer["Items"][0].take(), &client)
            },
            |p, _, answer| {
                let Ok((name, about, image)) = answer else {
                    return;
                };
                p.name = name;
                p.about = about;
                p.image = image;
            },
        );
        let user = cx.client().user();
        cx.get(
            "/Items",
            vec![
                ("userId", user),
                ("personIds", self.id.clone()),
                ("recursive", "true".into()),
                ("includeItemTypes", "Movie,Series".into()),
                ("sortBy", "PremiereDate".into()),
                ("sortOrder", "Descending".into()),
                ("limit", "60".into()),
            ],
            items,
            |p, _, answer| {
                p.loaded = true;
                if let Ok(found) = answer {
                    p.titles = found;
                }
            },
        );
    }
}

impl Page for PersonPage {
    fn open(&mut self, cx: &mut Cx<Self>) {
        self.fetch(cx);
    }

    fn screen(&self, loader: &Loader) -> Screen {
        let mut blocks = vec![Block::Space(24.0), Block::Title(self.name.clone())];
        if !self.about.is_empty() {
            blocks.push(Block::Text(self.about.chars().take(320).collect()));
        }
        if !self.loaded {
            blocks.push(Block::Loading(Shape::Poster));
        } else if self.titles.is_empty() {
            blocks.push(Block::Empty {
                title: "Nothing here yet".into(),
                body: "None of your catalogs list a title with them.".into(),
            });
        }
        blocks.push(Block::Grid {
            shape: Shape::Poster,
            cards: cards(loader.client(), &self.titles, Shape::Poster),
        });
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

fn resume_ms(item: &Item) -> i64 {
    format::ticks_to_ms(
        item.user_data
            .as_ref()
            .and_then(|d| d.playback_position_ticks),
    )
}

fn party_label() -> &'static str {
    if crate::party::live() {
        "Watch party"
    } else {
        "Watch together"
    }
}

#[cfg(test)]
mod details_tests {
    use super::*;

    #[test]
    fn a_show_ends_with_who_made_it_and_when_it_airs() {
        let show: Item = serde_json::from_value(json!({
            "Id": "s", "Type": "Series", "Status": "Continuing",
            "Studios": [{ "Name": "A24" }, { "Name": "HBO" }],
            "PremiereDate": "2024-03-03T21:00:00Z",
            "AirDays": ["Sunday"], "AirTime": "21:00",
            "ProductionLocations": ["Brazil"],
        }))
        .unwrap_or_default();
        let said: Vec<(String, String)> = about(&show)
            .into_iter()
            .map(|line| (line.title, line.value))
            .collect();
        assert_eq!(
            said,
            [
                ("Studios".into(), "A24, HBO".into()),
                ("First aired".into(), "3 March 2024".into()),
                ("Airs".into(), "Every Sunday at 21:00".into()),
                ("Country".into(), "Brazil".into()),
            ]
        );
        assert!(about(&Item::default()).is_empty());
    }
}
