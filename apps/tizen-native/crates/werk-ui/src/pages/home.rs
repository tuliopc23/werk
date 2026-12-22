//! The home page: the hero, and the rows under it. Its state is
//! `werk_app::home::Home`; this keeps the Slint models in step with it.

use std::any::Any;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

use slint::Model as _;
use slint::{ComponentHandle, ModelRc, VecModel};
use werk_app::action::Action;
use werk_app::home::{Focused, Home, Row};
use werk_app::keys::{Input, Key};
use werk_app::load::{Loader, Msg};
use werk_app::metrics::*;
use werk_app::route::Route;
use werk_core::format;
use werk_core::home::{LibraryKind, Prefs, RowSource};
use werk_core::jellyfin::{Artwork, Item, ItemExt as _};
use werk_storage::images::Fit;

use crate::page::{Chrome, Ctx, TextEvent, View, update};
use crate::pages::held::{self, Held, Request};
use crate::pages::menu::{Chosen, Menu};
use crate::preview::{Frames, Motion, Preview};
use crate::{Blocks, CardData, HeroData, Home as HomeUi, RowData};

type Apply = Box<dyn FnOnce(&Loader) + Send>;

/// Cards' corner radius, in logical pixels.
const RADIUS: f32 = 20.0;
const LOGO_SIZE: (f32, f32) = (384.0, 79.2);

struct Models {
    rows: Rc<VecModel<RowData>>,
    /// One card model per row, kept while the row is.
    cards: HashMap<String, Rc<VecModel<CardData>>>,
}

pub struct HomePage {
    route: Route,
    home: Home,
    prefs: Prefs,
    models: Models,
    /// Titles in full, as they arrive.
    details: HashMap<String, Item>,
    wanted_detail: Option<String>,
    /// The backdrop's address, and which layer holds it.
    backdrop: Option<String>,
    over: bool,
    /// Set when the server can't be reached, so the start motion doesn't wait
    /// on it.
    offline: bool,
    /// When to try the server again, and how often it has been tried.
    retry: Option<(Instant, u32)>,
    said: Option<Action>,
    menu: Option<Menu>,
    /// The page's number, for asking the loader.
    token: u64,
    preview: Preview,
    motion: Motion,
}

impl HomePage {
    pub fn new(prefs: Prefs) -> Self {
        HomePage {
            route: Route::Home,
            home: Home::default(),
            prefs,
            models: Models {
                rows: Rc::default(),
                cards: HashMap::new(),
            },
            details: HashMap::new(),
            wanted_detail: None,
            backdrop: None,
            over: false,
            offline: false,
            retry: None,
            said: None,
            menu: None,
            token: 0,
            preview: Preview::default(),
            motion: Motion::default(),
        }
    }

    /// Sends what the menu asked, then reads the rows again.
    fn send(&self, loader: &Loader, request: Request) {
        let client = loader.client().clone();
        let again = self.prefs.clone();
        loader.spawn(self.token, async move {
            let done = held::send(client, request).await;
            let apply: Apply = Box::new(move |loader| {
                if done {
                    loader.home(again);
                }
            });
            apply
        });
    }

    fn card_fit(cx: &Ctx, wide: bool) -> Fit {
        let (w, h) = if wide {
            (WIDE_WIDTH, WIDE_HEIGHT)
        } else {
            (POSTER_WIDTH, POSTER_HEIGHT)
        };
        Fit::Cover {
            width: cx.px(w),
            height: cx.px(h),
            radius: cx.px(RADIUS),
            top: false,
        }
    }

    fn card(cx: &mut Ctx, row: &Row, index: usize, visible: bool) -> CardData {
        let item = &row.items[index];
        let wide = row.wide();
        let live = item.extras().live.as_ref();
        let text = |key: &str| {
            live.and_then(|l| l[key].as_str())
                .unwrap_or_default()
                .to_owned()
        };
        let crest = |cx: &mut Ctx, side: usize| {
            let url = live
                .and_then(|l| l["crests"][side].as_str())
                .filter(|_| visible)
                .map(str::to_owned);
            let fit = Fit::Within {
                width: cx.px(72.0),
                height: cx.px(72.0),
            };
            let loader = cx.loader;
            cx.pictures
                .get(url, fit, |url, fit| loader.picture(url, fit))
        };
        let score = text("score");
        let (left_crest, right_crest) = if score.is_empty() {
            Default::default()
        } else {
            (crest(cx, 0), crest(cx, 1))
        };
        let image = if visible && score.is_empty() {
            let artwork = Artwork {
                client: cx.loader.client(),
                ratio: cx.ratio,
            };
            let url = if wide {
                artwork.landscape(item, WIDE_WIDTH)
            } else {
                artwork.poster(item, POSTER_WIDTH)
            };
            let fit = Self::card_fit(cx, wide);
            let loader = cx.loader;
            cx.pictures
                .get(url, fit, |url, fit| loader.picture(url, fit))
        } else {
            Default::default()
        };
        let data = item.user_data.as_ref();
        let left = format::remaining_ms(item);
        let meta = match (&row.spec.source, format::progress(item)) {
            (RowSource::Resume, Some(_)) => {
                let left = format::duration(left);
                if left.is_empty() {
                    left
                } else {
                    werk_core::i18n::current::tr1("{left} left", "left", &left)
                }
            }
            _ => String::new(),
        };
        let (info, meta) = if live.is_some() {
            (text("line"), text("state"))
        } else {
            (format::subtitle(item), meta)
        };
        CardData {
            image: if score.is_empty() { image } else { left_crest },
            image2: right_crest,
            score: score.into(),
            title: format::title(item).into(),
            info: info.into(),
            meta: meta.into(),
            rank: if row.spec.ranked && index < werk_core::home::RANKED_SHOWN {
                index as i32 + 1
            } else {
                0
            },
            progress: format::progress(item).unwrap_or(0.0) as f32,
            watched: data.is_some_and(|d| d.played),
            unwatched: data.and_then(|d| d.unplayed_item_count).unwrap_or(0) as i32,
        }
    }

    fn row_data(
        home: &Home,
        models: &mut HashMap<String, Rc<VecModel<CardData>>>,
        cx: &mut Ctx,
        index: usize,
        in_view: bool,
        kept: Option<Rc<VecModel<CardData>>>,
    ) -> RowData {
        let row = &home.rows()[index];
        let (first, last) = home.card_range(index);
        let model = kept.unwrap_or_else(|| {
            let cards: Vec<CardData> = (0..row.items.len())
                .map(|i| Self::card(cx, row, i, in_view && i >= first && i <= last))
                .collect();
            let model = models.entry(row.spec.id.clone()).or_default().clone();
            update(&model, cards);
            model
        });
        let title = match row.spec.source {
            RowSource::Resume => "Continue watching",
            RowSource::NextUp => "Next up",
            RowSource::Upcoming => "Upcoming",
            RowSource::Live { .. } => "Live now",
            RowSource::Library { .. } => &row.spec.name,
        };
        let label = match row.spec.label {
            Some(LibraryKind::Movies) => "Movies",
            Some(LibraryKind::Shows) => "Shows",
            Some(LibraryKind::Collections) => "Collections",
            None => "",
        };
        RowData {
            title: werk_core::i18n::current::tr(title).into(),
            label: werk_core::i18n::current::tr(label).into(),
            wide: row.wide(),
            see_all: row.see_all(),
            top: home.row_top(index),
            scroll: home.row_scroll(index),
            first: first as i32,
            last: last as i32,
            cards: ModelRc::from(model),
        }
    }

    fn sync_rows(&mut self, cx: &mut Ctx, ui: &HomeUi<'_>) {
        // Borrowed out and back, not copied: a sync follows every key.
        let all = self.home.rows();
        // An empty row takes no place, so the models hold only the shown ones.
        let shown: Vec<usize> = (0..all.len()).filter(|i| all[*i].shown()).collect();
        let area = HEIGHT - HERO_HEIGHT;
        let scroll = self.home.scroll();
        let mut data = Vec::with_capacity(shown.len());
        let (mut first, mut last) = (usize::MAX, 0);
        for (position, &i) in shown.iter().enumerate() {
            let top = self.home.row_top(i) - scroll;
            // Rows a screen's height either side are kept drawn.
            let near = top < area * 2.0 && top + all[i].height() > -area;
            let in_view = top < area + 40.0 && top + all[i].height() > 0.0;
            if near {
                first = first.min(position);
                last = last.max(position);
            }
            // A far row keeps the cards it was last drawn with.
            let kept = self
                .models
                .cards
                .get(&all[i].spec.id)
                .filter(|m| !near && m.row_count() == all[i].items.len())
                .cloned();
            data.push(Self::row_data(
                &self.home,
                &mut self.models.cards,
                cx,
                i,
                in_view,
                kept,
            ));
        }
        update(&self.models.rows, data);

        let at = |row: usize| shown.iter().position(|i| *i == row);
        let (row, card, see_all) = match self.home.focused() {
            Focused::Card { row, index } => (at(row), index as i32, false),
            Focused::SeeAll(row) => (at(row), -1, true),
            _ => (None, -1, false),
        };
        ui.set_focus_row(row.map_or(-1, |r| r as i32));
        ui.set_focus_card(card);
        ui.set_focus_see_all(see_all);
        ui.set_first_row(first.min(shown.len()) as i32);
        ui.set_last_row(last as i32);
        ui.set_scroll(scroll);
    }

    fn sync_preview(&mut self, cx: &mut Ctx, ui: &HomeUi<'_>) {
        let user = cx.loader.client().user();
        let rested = match self.home.focused() {
            Focused::Card { row, index } if self.menu.is_none() => self
                .home
                .rows()
                .get(row)
                .filter(|r| !r.wide())
                .and_then(|r| r.items.get(index)),
            _ => None,
        }
        .filter(|_| Preview::enabled(cx.loader.store(), &user));
        self.preview.focus(rested.map(|i| i.id.as_str()));
        let Some(item) = self.preview.open().and_then(|id| self.details.get(id)) else {
            ui.set_preview_open(false);
            return;
        };
        let artwork = Artwork {
            client: cx.loader.client(),
            ratio: cx.ratio,
        };
        let wide = POSTER_HEIGHT * 16.0 / 9.0;
        let fit = Fit::Cover {
            width: cx.px(wide),
            height: cx.px(POSTER_HEIGHT),
            radius: cx.px(RADIUS),
            top: false,
        };
        let url = crate::preview::art(&artwork, item, wide);
        let words = crate::preview::words(item, crate::pages::common::hides_length(item));
        let loader = cx.loader;
        let image = cx
            .pictures
            .get(url, fit, |url, fit| loader.picture(url, fit));
        ui.set_preview_image(image);
        ui.set_preview_title(words.title.into());
        ui.set_preview_meta(words.meta.into());
        ui.set_preview_open(true);
    }

    /// Plays the focused poster where it moves.
    fn sync_motion(&mut self, cx: &mut Ctx) {
        let focused = match self.home.focused() {
            Focused::Card { row, index } => {
                let row = self.home.rows().get(row).filter(|r| !r.wide());
                row.and_then(|r| Some((r.spec.id.clone(), index, r.items.get(index)?)))
            }
            _ => None,
        };
        let url = focused
            .as_ref()
            .and_then(|f| crate::preview::animated(&cx.loader.client().base, f.2));
        if let Some(url) = self.motion.focus(url) {
            let size = (cx.px(POSTER_WIDTH), cx.px(POSTER_HEIGHT), cx.px(RADIUS));
            let http = cx.loader.client().http().clone();
            cx.loader
                .spawn(self.token, crate::preview::moving(http, url, size));
        }
        let (Some((row, index, _)), Some(frame)) = (focused, self.motion.frame()) else {
            return;
        };
        if let Some(model) = self.models.cards.get(&row)
            && let Some(mut card) = model.row_data(index)
        {
            card.image = frame;
            model.set_row_data(index, card);
        }
    }

    /// The hero's art, which doesn't wait behind the cards'.
    fn hero_picture(cx: &mut Ctx, url: Option<String>, fit: Fit) -> slint::Image {
        let loader = cx.loader;
        cx.pictures
            .get(url, fit, |url, fit| loader.hero_picture(url, fit))
    }

    fn sync_hero(&mut self, cx: &mut Ctx, ui: &HomeUi<'_>) {
        let Some(item) = self.home.hero().cloned() else {
            ui.set_hero(HeroData::default());
            return;
        };
        // The list's answer is shown while the full one is on its way.
        let item = match self.details.get(&item.id) {
            Some(full) => full.clone(),
            None => {
                if self.wanted_detail.as_ref() != Some(&item.id) {
                    self.wanted_detail = Some(item.id.clone());
                    cx.loader.detail(item.id.clone());
                }
                item
            }
        };
        let (logo_url, backdrop_url) = {
            let artwork = Artwork {
                client: cx.loader.client(),
                ratio: cx.ratio,
            };
            (
                artwork.logo(&item, LOGO_SIZE.0),
                artwork.backdrop(&item, WIDTH),
            )
        };
        let fit = Fit::Within {
            width: cx.px(LOGO_SIZE.0),
            height: cx.px(LOGO_SIZE.1),
        };
        let logo = Self::hero_picture(cx, logo_url, fit);
        let scores = format::scores(&item);
        let score = scores.first().map(format::Score::text).unwrap_or_default();
        let score_icon = scores.first().map_or("star", format::Score::icon);
        ui.set_hero(HeroData {
            logo,
            title: format::title(&item).into(),
            year: item
                .production_year
                .map(|y| y.to_string())
                .unwrap_or_default()
                .into(),
            score: score.into(),
            score_icon: score_icon.into(),
            genres: item
                .genres
                .iter()
                .take(3)
                .cloned()
                .collect::<Vec<_>>()
                .join(", ")
                .into(),
            overview: item.overview.clone().unwrap_or_default().into(),
        });

        // The art changes over once the new one is here.
        let fit = Fit::Cover {
            width: 1280,
            height: 720,
            radius: 0,
            top: true,
        };
        let image = Self::hero_picture(cx, backdrop_url.clone(), fit);
        if backdrop_url.is_none() || image.size().width == 0 || backdrop_url == self.backdrop {
            return;
        }
        self.backdrop = backdrop_url;
        if self.over {
            ui.set_backdrop_under(image);
        } else {
            ui.set_backdrop_over(image);
        }
        self.over = !self.over;
        ui.set_show_over(self.over);
    }
}

/// How long after a failed load the next is tried, and the ones after.
const RETRY_S: [u64; 3] = [5, 15, 60];

impl View for HomePage {
    fn route(&self) -> &Route {
        &self.route
    }

    fn open(&mut self, cx: &mut Ctx) {
        cx.app
            .global::<HomeUi>()
            .set_rows(ModelRc::from(self.models.rows.clone()));
        let user = cx.loader.client().user();
        let get = |key| crate::settings::get(cx.loader.store(), &user, key);
        let seconds = get("heroSeconds").parse().unwrap_or(9);
        self.home
            .set_rotate((get("heroMode") == "rotate").then(|| Duration::from_secs(seconds)));
        self.token = cx.token;
        cx.loader.home(self.prefs.clone());
    }

    fn input(&mut self, cx: &mut Ctx, input: Input, now: Instant) -> Option<Action> {
        // A held arrow glides faster than one press.
        let quick = matches!(input, Input::Press { repeat: true, .. });
        cx.app
            .global::<HomeUi>()
            .set_glide(if quick { 120 } else { 250 });
        if let Some(menu) = &mut self.menu {
            if let Input::Press { key, .. } = input {
                match menu.key(key) {
                    Chosen::Nothing => {}
                    Chosen::Close => self.menu = None,
                    Chosen::Held(Held::Go(action)) => {
                        self.menu = None;
                        return Some(action);
                    }
                    Chosen::Held(Held::Send(request)) => {
                        self.menu = None;
                        self.send(cx.loader, request);
                    }
                }
            }
            return None;
        }
        match self.home.input(input, now) {
            Some(Action::ItemMenu(item)) => {
                self.menu = Some(Menu::new(&item));
                None
            }
            other => other,
        }
    }

    fn art(&self) -> Option<String> {
        self.backdrop.clone()
    }

    fn holdable(&self, key: Key) -> bool {
        self.home.holdable(key)
    }

    fn tick(&mut self, now: Instant) {
        self.home.tick(now);
    }

    fn deadline(&self) -> Option<Instant> {
        let next = { self.home.deadline() };
        let retry = self.retry.map(|r| r.0).filter(|_| self.offline);
        [next, retry, self.preview.deadline(), self.motion.deadline()]
            .into_iter()
            .flatten()
            .min()
    }

    fn timed(&mut self, cx: &mut Ctx, now: Instant) {
        self.motion.step(now);
        if let Some(id) = self.preview.due(now)
            && !self.details.contains_key(&id)
        {
            cx.loader.detail(id);
        }
        if self.offline && self.retry.is_some_and(|(at, _)| at <= now) {
            self.offline = false;
            cx.loader.home(self.prefs.clone());
        }
    }

    fn take_action(&mut self) -> Option<Action> {
        self.said.take()
    }

    fn data(&mut self, cx: &mut Ctx, data: Box<dyn Any + Send>) {
        let data = match data.downcast::<Frames>() {
            Ok(found) => return self.motion.take(*found),
            Err(data) => data,
        };
        if let Ok(apply) = data.downcast::<Apply>() {
            apply(cx.loader);
        }
    }

    fn message(&mut self, _cx: &mut Ctx, msg: Msg) -> Option<Msg> {
        match msg {
            Msg::Rows(specs) => self.home.set_rows(specs),
            Msg::Items { row, items } => self.home.set_items(&row, items),
            Msg::Hero(items) => self.home.set_hero_items(items),
            Msg::Detail(item) => {
                self.details.insert(item.id.clone(), *item);
            }
            Msg::Offline(error) => {
                self.offline = true;
                eprintln!("server: {error}");
                let tried = self.retry.map_or(0, |r| r.1);
                if tried == 0 {
                    let said = "Can't reach the server. Trying again.";
                    self.said = Some(Action::Toast(said.into()));
                }
                let wait = RETRY_S[(tried as usize).min(RETRY_S.len() - 1)];
                let at = werk_app::clock::now() + Duration::from_secs(wait);
                self.retry = Some((at, tried + 1));
            }
            other => return Some(other),
        }
        None
    }

    fn text(&mut self, _cx: &mut Ctx, _field: werk_app::action::FieldId, _event: TextEvent) {}

    fn sync(&mut self, cx: &mut Ctx) {
        let app = cx.app;
        let ui = app.global::<HomeUi>();
        self.sync_rows(cx, &ui);
        self.sync_preview(cx, &ui);
        self.sync_motion(cx);
        self.sync_hero(cx, &ui);
        let held = self.menu.as_ref().map(Menu::cells).unwrap_or_default();
        cx.app
            .global::<Blocks>()
            .set_overlay(ModelRc::new(VecModel::from(held)));
    }

    fn focus_mark(&self) -> u64 {
        match self.home.focused() {
            Focused::Nothing => 0,
            Focused::Tab(i) => 1 + i as u64,
            Focused::Account => 1 << 8,
            Focused::SeeAll(row) => (2 << 8) + row as u64,
            Focused::Card { row, index } => (3 << 8) + ((row as u64) << 16) + index as u64,
        }
    }

    fn chrome(&self) -> Chrome {
        let (tab, account) = match self.home.focused() {
            Focused::Tab(i) => (Some(i), false),
            Focused::Account => (None, true),
            _ => (None, false),
        };
        Chrome {
            tab,
            account,
            current: Some(0),
            shown: self.home.bar_shown(),
        }
    }

    fn ready(&self) -> bool {
        self.offline || self.home.rows().iter().any(|r| r.loaded)
    }
}
