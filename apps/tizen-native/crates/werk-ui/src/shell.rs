use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

use slint::{ComponentHandle, Model, ModelRc, SharedString, Timer, TimerMode, VecModel};
use werk_app::home::{Action, Focused, Home, Row};
use werk_app::keys::{Input, Key, KeyTracker};
use werk_app::load::{Loader, Msg};
use werk_app::metrics::*;
use werk_core::format;
use werk_core::home::{LibraryKind, Prefs, RowSource};
use werk_core::jellyfin::{Artwork, Item};
use werk_storage::images::Fit;

use crate::pictures::Pictures;
use crate::{App, CardData, HeroData, Home as HomeUi, Nav, RowData, Start};

/// Cards' corner radius, in logical pixels.
const RADIUS: f32 = 20.0;
const LOGO_SIZE: (f32, f32) = (384.0, 79.2);
/// The top-left corner's logo.
const BRAND_SIZE: (f32, f32) = (174.0, 64.0);
/// The start motion is seen through, unless a key skips it.
const INTRO: Duration = Duration::from_millis(2200);

/// Where the start motion has got to.
enum Intro {
    /// Up until the app is ready and, on the day's first start, has played.
    Playing {
        since: Instant,
        brief: bool,
    },
    /// Fading out until then.
    Leaving {
        until: Instant,
    },
    Gone,
}

/// What a keyboard's key stands for on the remote.
pub fn key_from_text(text: &str) -> Option<Key> {
    use slint::platform::Key as K;
    let is = |key: K| SharedString::from(key).as_str() == text;
    let key = if is(K::UpArrow) {
        Key::Up
    } else if is(K::DownArrow) {
        Key::Down
    } else if is(K::LeftArrow) {
        Key::Left
    } else if is(K::RightArrow) {
        Key::Right
    } else if is(K::Return) {
        Key::Select
    } else if is(K::Escape) || is(K::Backspace) {
        Key::Back
    } else if text == " " {
        Key::PlayPause
    } else {
        let digit = text.chars().next()?.to_digit(10)?;
        Key::Digit(digit as u8)
    };
    Some(key)
}

/// What the host does with the actions the app can't carry out itself.
type HostFn = Rc<dyn Fn(&Action)>;

struct Models {
    rows: Rc<VecModel<RowData>>,
    /// One card model per row, kept while the row is.
    cards: HashMap<String, Rc<VecModel<CardData>>>,
}

struct State {
    app: slint::Weak<App>,
    home: Home,
    keys: KeyTracker,
    loader: Loader,
    prefs: Prefs,
    /// Device pixels to a logical one.
    ratio: f32,
    pictures: Pictures,
    models: Models,
    /// Titles in full, as they arrive.
    details: HashMap<String, Item>,
    wanted_detail: Option<String>,
    /// The backdrop's address, and which layer holds it.
    backdrop: Option<String>,
    over: bool,
    account: String,
    /// A configuration's own logo, shown in place of Werk's.
    server_logo: Option<String>,
    intro: Intro,
    /// Set when the server can't be reached, so the intro doesn't wait on it.
    offline: bool,
    /// What the host does with what the app can't: leaving, playing.
    host: Option<HostFn>,
}

#[derive(Clone)]
pub struct Shell {
    state: Rc<RefCell<State>>,
    timer: Rc<Timer>,
}

/// Sets a model to `next`, telling Slint only about the entries that changed.
fn update<T: Clone + PartialEq + 'static>(model: &VecModel<T>, next: Vec<T>) {
    for (i, value) in next.iter().enumerate() {
        match model.row_data(i) {
            Some(old) if old == *value => {}
            Some(_) => model.set_row_data(i, value.clone()),
            None => model.push(value.clone()),
        }
    }
    while model.row_count() > next.len() {
        model.remove(model.row_count() - 1);
    }
}

impl State {
    fn card_fit(&self, wide: bool) -> Fit {
        let (w, h) = if wide {
            (WIDE_WIDTH, WIDE_HEIGHT)
        } else {
            (POSTER_WIDTH, POSTER_HEIGHT)
        };
        let px = |v: f32| (v * self.ratio).round() as u32;
        Fit::Cover {
            width: px(w),
            height: px(h),
            radius: px(RADIUS),
            top: false,
        }
    }

    fn picture(&mut self, url: Option<String>, fit: Fit) -> slint::Image {
        let loader = &self.loader;
        self.pictures
            .get(url, fit, |url, fit| loader.picture(url, fit))
    }

    /// The hero's art, which doesn't wait behind the cards'.
    fn hero_picture(&mut self, url: Option<String>, fit: Fit) -> slint::Image {
        let loader = &self.loader;
        self.pictures
            .get(url, fit, |url, fit| loader.hero_picture(url, fit))
    }

    fn card(&mut self, row: &Row, index: usize, visible: bool) -> CardData {
        let item = &row.items[index];
        let wide = row.wide();
        let image = if visible {
            let artwork = Artwork {
                client: self.loader.client(),
                ratio: self.ratio,
            };
            let url = if wide {
                artwork.landscape(item, WIDE_WIDTH)
            } else {
                artwork.poster(item, POSTER_WIDTH)
            };
            let fit = self.card_fit(wide);
            self.picture(url, fit)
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
                    format!("{left} left")
                }
            }
            _ => String::new(),
        };
        CardData {
            image,
            title: format::title(item).into(),
            info: format::subtitle(item).into(),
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

    fn row_data(&mut self, index: usize, row: &Row, in_view: bool) -> RowData {
        let (first, last) = self.home.card_range(index);
        let cards: Vec<CardData> = (0..row.items.len())
            .map(|i| self.card(row, i, in_view && i >= first && i <= last))
            .collect();
        let model = self
            .models
            .cards
            .entry(row.spec.id.clone())
            .or_default()
            .clone();
        update(&model, cards);
        let title = match row.spec.source {
            RowSource::Resume => "Continue watching",
            RowSource::NextUp => "Next up",
            RowSource::Upcoming => "Upcoming",
            RowSource::Library { .. } => &row.spec.name,
        };
        let label = match row.spec.label {
            Some(LibraryKind::Movies) => "Movies",
            Some(LibraryKind::Shows) => "Shows",
            Some(LibraryKind::Collections) => "Collections",
            None => "",
        };
        RowData {
            title: title.into(),
            label: label.into(),
            wide: row.wide(),
            see_all: row.see_all(),
            top: self.home.row_top(index),
            scroll: self.home.row_scroll(index),
            first: first as i32,
            last: last as i32,
            cards: ModelRc::from(model),
        }
    }

    fn sync_rows(&mut self, ui: &HomeUi<'_>) {
        let all: Vec<Row> = self.home.rows().to_vec();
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
            data.push(self.row_data(i, &all[i], in_view));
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

    fn sync_hero(&mut self, ui: &HomeUi<'_>) {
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
                    self.loader.detail(item.id.clone());
                }
                item
            }
        };
        let (logo_url, backdrop_url) = {
            let artwork = Artwork {
                client: self.loader.client(),
                ratio: self.ratio,
            };
            (
                artwork.logo(&item, LOGO_SIZE.0),
                artwork.backdrop(&item, WIDTH),
            )
        };
        let px = |v: f32| (v * self.ratio).round() as u32;
        let logo = self.hero_picture(
            logo_url,
            Fit::Within {
                width: px(LOGO_SIZE.0),
                height: px(LOGO_SIZE.1),
            },
        );
        let score = format::scores(&item)
            .first()
            .map(format::Score::text)
            .unwrap_or_default();
        ui.set_hero(HeroData {
            logo,
            title: format::title(&item).into(),
            year: item
                .production_year
                .map(|y| y.to_string())
                .unwrap_or_default()
                .into(),
            score: score.into(),
            genres: item
                .genres
                .iter()
                .flatten()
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
        let image = self.hero_picture(backdrop_url.clone(), fit);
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

    fn sync(&mut self) {
        let Some(app) = self.app.upgrade() else {
            return;
        };
        self.pictures.next_draw();
        let ui = app.global::<HomeUi>();
        self.sync_rows(&ui);
        self.sync_hero(&ui);
        let nav = app.global::<Nav>();
        let (tab, account) = match self.home.focused() {
            Focused::Tab(i) => (i as i32, false),
            Focused::Account => (-1, true),
            _ => (-1, false),
        };
        nav.set_focused(tab);
        nav.set_account_focused(account);
        nav.set_shown(self.home.bar_shown());
        let initial: String = self
            .account
            .chars()
            .take(1)
            .flat_map(char::to_uppercase)
            .collect();
        nav.set_initial(initial.into());
        if self.server_logo.is_some() {
            let px = |v: f32| (v * self.ratio).round() as u32;
            let fit = Fit::Within {
                width: px(BRAND_SIZE.0),
                height: px(BRAND_SIZE.1),
            };
            let logo = self.hero_picture(self.server_logo.clone(), fit);
            app.global::<Nav>().set_logo(logo);
        }
        self.advance_intro(&app, Instant::now());
    }

    fn advance_intro(&mut self, app: &App, now: Instant) {
        let start = app.global::<Start>();
        match self.intro {
            Intro::Playing { since, brief } => {
                let ready = self.offline || self.home.rows().iter().any(|r| r.loaded);
                if ready && (brief || now >= since + INTRO) {
                    self.leave_intro(app, brief, now);
                }
            }
            Intro::Leaving { until } if now >= until => {
                start.set_shown(false);
                self.intro = Intro::Gone;
            }
            _ => {}
        }
    }

    fn leave_intro(&mut self, app: &App, brief: bool, now: Instant) {
        let start = app.global::<Start>();
        start.set_brief(brief);
        start.set_leaving(true);
        let fade = Duration::from_millis(if brief { 200 } else { 500 });
        self.intro = Intro::Leaving { until: now + fade };
    }

    fn act(&mut self, action: Action) {
        if let Some(host) = &self.host {
            host(&action);
        }
    }

    fn input(&mut self, input: Input, now: Instant) {
        // A held arrow glides faster than one press.
        if let Some(app) = self.app.upgrade() {
            let quick = matches!(input, Input::Press { repeat: true, .. });
            app.global::<HomeUi>()
                .set_glide(if quick { 120 } else { 250 });
        }
        if let Some(action) = self.home.input(input, now) {
            self.act(action);
        }
    }

    fn receive(&mut self, msg: Msg) {
        match msg {
            Msg::Server(server) => {
                // The server sends its own logo when the configuration has
                // none; that one is AIOStreams', not Werk's.
                self.server_logo = server.logo.filter(|l| !l.ends_with("/logo.png"));
            }
            Msg::Account(name) => self.account = name,
            Msg::Rows(specs) => self.home.set_rows(specs),
            Msg::Items { row, items } => self.home.set_items(&row, items),
            Msg::Hero(items) => self.home.set_hero_items(items),
            Msg::Detail(item) => {
                self.details.insert(item.id.clone(), *item);
            }
            Msg::Picture { url, picture } => self.pictures.put(url, picture),
            Msg::Offline(error) => {
                self.offline = true;
                eprintln!("server: {error}");
            }
        }
    }

    fn deadline(&self) -> Option<Instant> {
        let intro = match self.intro {
            Intro::Playing {
                since,
                brief: false,
            } if Instant::now() < since + INTRO => Some(since + INTRO),
            Intro::Leaving { until } => Some(until),
            _ => None,
        };
        [self.home.deadline(), self.keys.deadline(), intro]
            .into_iter()
            .flatten()
            .min()
    }
}

impl Shell {
    /// `since` is when the start motion began, and `brief` whether it is only
    /// the still mark.
    pub fn new(
        app: &App,
        loader: Loader,
        prefs: Prefs,
        ratio: f32,
        since: Instant,
        brief: bool,
    ) -> Self {
        app.global::<Start>().set_brief(brief);
        let models = Models {
            rows: Rc::default(),
            cards: HashMap::new(),
        };
        app.global::<HomeUi>()
            .set_rows(ModelRc::from(models.rows.clone()));
        let state = State {
            app: app.as_weak(),
            home: Home::default(),
            keys: KeyTracker::default(),
            loader,
            prefs,
            ratio,
            pictures: Pictures::default(),
            models,
            details: HashMap::new(),
            wanted_detail: None,
            backdrop: None,
            over: false,
            account: String::new(),
            server_logo: None,
            intro: Intro::Playing { since, brief },
            offline: false,
            host: None,
        };
        Shell {
            state: Rc::new(RefCell::new(state)),
            timer: Rc::new(Timer::default()),
        }
    }

    /// `host` is called while the shell is busy: it mustn't call back into it.
    pub fn on_action(&self, host: impl Fn(&Action) + 'static) {
        self.state.borrow_mut().host = Some(Rc::new(host));
    }

    /// Forgets held keys, as when the app leaves the screen.
    pub fn release_keys(&self) {
        self.state.borrow_mut().keys.reset();
    }

    pub fn start(&self) {
        let mut state = self.state.borrow_mut();
        state.loader.home(state.prefs.clone());
        state.sync();
        drop(state);
        self.arm();
    }

    pub fn key_down(&self, key: Key) {
        {
            let mut state = self.state.borrow_mut();
            let now = Instant::now();
            // A key during the start motion only skips it.
            if !matches!(state.intro, Intro::Gone) {
                if let (Intro::Playing { .. }, Some(app)) = (&state.intro, state.app.upgrade()) {
                    state.leave_intro(&app, true, now);
                }
                drop(state);
                self.arm();
                return;
            }
            let holdable = state.home.holdable(key);
            if let Some(input) = state.keys.down(key, holdable, now) {
                state.input(input, now);
                state.sync();
            }
        }
        self.arm();
    }

    pub fn key_up(&self, key: Key) {
        {
            let mut state = self.state.borrow_mut();
            if let Some(input) = state.keys.up(key) {
                state.input(input, Instant::now());
                state.sync();
            }
        }
        self.arm();
    }

    /// A message from the loader.
    pub fn receive(&self, msg: Msg) {
        {
            let mut state = self.state.borrow_mut();
            state.receive(msg);
            state.sync();
        }
        self.arm();
    }

    /// Wakes for the next held key or hero change.
    fn arm(&self) {
        let Some(at) = self.state.borrow().deadline() else {
            return;
        };
        let shell = self.clone();
        let wait = at.saturating_duration_since(Instant::now()) + Duration::from_millis(1);
        self.timer.start(TimerMode::SingleShot, wait, move || {
            {
                let mut state = shell.state.borrow_mut();
                let now = Instant::now();
                if let Some(input) = state.keys.tick(now) {
                    state.input(input, now);
                }
                state.home.tick(now);
                state.sync();
            }
            shell.arm();
        });
    }
}
