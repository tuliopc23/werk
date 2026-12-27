//! Every page but Home and the player: the page says what it holds (`Screen`),
//! and this keeps focus on it, scrolls, opens menus and draws it.

use std::any::Any;
use std::marker::PhantomData;
use std::rc::Rc;
use std::time::{Duration, Instant};
use werk_app::chrome::place;

use crate::pages::held::{self, Held};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use werk_app::action::{Action, FieldId, TextKind};
use werk_app::chrome::default_tabs;
use werk_app::focus::Direction;
use werk_core::jellyfin::{Artwork, Item};

use crate::preview::{Frames, Motion, Preview};
use werk_app::keys::{Input, Key};
use werk_app::load::{Loader, Msg};
use werk_app::metrics::{HEIGHT, WIDTH};
use werk_app::route::{Route, route_for};
use werk_app::screen::{
    Badge, Cell, Focus, Kind, Line, Screen, Tail, given, layout, overlay_layout,
};
use werk_core::i18n::current;
use werk_core::jellyfin::Client;
use werk_storage::images::Fit;

use crate::page::{Chrome, Ctx, TextEvent, View, update};
use crate::{BlockCell, Blocks};

/// What a page asked for while it handled something, carried out after.
#[derive(Default)]
struct Asked {
    menu: Option<(String, Vec<Line>)>,
    edit: Option<(String, String, TextKind)>,
    focus: Option<String>,
}

/// The server's names for what someone did, the only words of a person's card
/// that are the app's to translate.
const ROLES: [&str; 5] = ["Actor", "Composer", "Director", "Producer", "Writer"];

/// The first letters of a name's first and last words.
fn initials(name: &str) -> String {
    let mut words = name.split_whitespace();
    let first = words.next();
    let letters = first.into_iter().chain(words.next_back());
    letters.filter_map(|w| w.chars().next()).collect()
}

/// What a page may reach.
pub struct Cx<'a, P> {
    pub loader: &'a Loader,
    token: u64,
    asked: &'a mut Asked,
    page: PhantomData<P>,
}

/// The title a preview asked for.
struct Previewed(Option<Item>);

type Apply<P> = Box<dyn FnOnce(&mut P, &mut Cx<P>) + Send>;

impl<P: 'static> Cx<'_, P> {
    pub fn client(&self) -> &Client {
        self.loader.client()
    }

    /// Runs `work` off the UI thread and gives the page what it returns.
    pub fn load<T, F>(&self, work: F, apply: impl FnOnce(&mut P, &mut Cx<P>, T) + Send + 'static)
    where
        T: Send + 'static,
        F: Future<Output = T> + Send + 'static,
    {
        self.loader.spawn(self.token, async move {
            let value = work.await;
            let apply: Apply<P> = Box::new(move |page, cx| apply(page, cx, value));
            apply
        });
    }

    /// Gets `path` for the signed-in user, giving the page the last answer at
    /// once and the server's when it comes. `Err` carries the message.
    ///
    /// `parse` turns the answer into what the page keeps, off the UI thread:
    /// a list of hundreds is too much to convert between two frames.
    pub fn get<T: Send + 'static>(
        &self,
        path: impl Into<String>,
        query: Vec<(&'static str, String)>,
        parse: impl Fn(serde_json::Value) -> T + Send + Sync + 'static,
        apply: impl Fn(&mut P, &mut Cx<P>, Result<T, String>) + Send + Sync + 'static,
    ) {
        let path = path.into();
        let client = self.client().clone();
        let apply = std::sync::Arc::new(apply);
        let parse = std::sync::Arc::new(parse);
        let done = move |answer: Result<serde_json::Value, String>| {
            let answer = answer.map(|v| parse(v));
            let apply = apply.clone();
            let run: Apply<P> = Box::new(move |page, cx| apply(page, cx, answer));
            run
        };
        let loader = self.loader.clone();
        let (reader, at, asked) = (client.clone(), path.clone(), query.clone());
        let kept = done.clone();
        self.loader.spawn_kept(
            self.token,
            move || reader.cached(&at, &asked).map(|v| kept(Ok(v))),
            async move {
                let answer = client.get(&path, &query).await;
                if matches!(answer, Err(werk_core::CoreError::Api { status: 401, .. })) {
                    loader.message(async { werk_app::load::Msg::Expired });
                }
                done(answer.map_err(|e| e.to_string()))
            },
        );
    }

    /// Opens a menu over the page; choosing a row activates its id.
    pub fn menu(&mut self, heading: impl Into<String>, lines: Vec<Line>) {
        self.asked.menu = Some((heading.into(), lines));
    }

    /// Asks the keyboard to fill the field `id`.
    pub fn edit(&mut self, id: impl Into<String>, value: impl Into<String>, kind: TextKind) {
        self.asked.edit = Some((id.into(), value.into(), kind));
    }

    pub fn focus(&mut self, id: impl Into<String>) {
        self.asked.focus = Some(id.into());
    }
}

pub trait Page: Sized + 'static {
    /// The page has opened: start what it shows loading.
    fn open(&mut self, _cx: &mut Cx<Self>) {}

    /// What the page holds now.
    fn screen(&self, loader: &Loader) -> Screen;

    /// Select, on the thing with this id.
    fn activate(&mut self, cx: &mut Cx<Self>, id: &str) -> Option<Action>;

    /// Select held: a menu for the thing, or nothing.
    fn hold(&mut self, _cx: &mut Cx<Self>, _id: &str) {}

    /// The field `id` holds `value`; `done` once the keyboard is closed.
    fn text(&mut self, _cx: &mut Cx<Self>, _id: &str, _value: &str, _done: bool) -> Option<Action> {
        None
    }

    /// Back, when the page has something of its own to close first.
    fn back(&mut self, _cx: &mut Cx<Self>) -> bool {
        false
    }

    /// How often `tick` runs while the page is up.
    fn every(&self) -> Option<Duration> {
        None
    }

    fn tick(&mut self, _cx: &mut Cx<Self>) {}

    /// An arrow, when the page moves its own focus. False leaves it to the
    /// engine.
    fn steer(&mut self, _cx: &mut Cx<Self>, _direction: Direction, _on: &str) -> bool {
        false
    }

    /// A number key, when the page uses them.
    fn digit(&mut self, _digit: u8) -> bool {
        false
    }

    /// An action the page's own work has arrived at, such as a sign-in.
    fn action(&mut self) -> Option<Action> {
        None
    }
}

pub struct BlockView<P: Page> {
    route: Route,
    page: P,
    screen: Screen,
    cells: Vec<Cell>,
    focus: Focus,
    preview: Preview,
    /// The title the preview is on, once it has arrived.
    previewed: Option<Item>,
    motion: Motion,
    /// The top bar's focused tab; past the tabs is the account button.
    bar: Option<usize>,
    menu: Option<(String, Vec<Line>)>,
    menu_focus: Focus,
    menu_cells: Vec<Cell>,
    /// The field the keyboard is filling.
    editing: Option<String>,
    asked: Asked,
    model: Rc<VecModel<BlockCell>>,
    overlay: Rc<VecModel<BlockCell>>,
    next_tick: Option<Instant>,
    token: u64,
    moves: u64,
    /// An action a page's work asked for, taken on the next input or sync.
    pending: Option<Action>,
}

/// Whether a cell is on the screen or about to be: a long list has thousands,
/// and only these are built and have their pictures fetched.
fn near(cell: &Cell, focus: &Focus) -> bool {
    let x = cell.x - focus.rail_scroll(&cell.group);
    let y = if cell.fixed {
        cell.y
    } else {
        cell.y - focus.scroll
    };
    y < HEIGHT + 240.0 && y + cell.h > -240.0 && x < WIDTH + 280.0 && x + cell.w > -320.0
}

/// Run a page's method with its context.
macro_rules! with {
    ($self:ident, $loader:expr, $p:ident, $cx:ident => $body:expr) => {{
        let mut $cx = Cx {
            loader: $loader,
            token: $self.token,
            asked: &mut $self.asked,
            page: PhantomData,
        };
        let $p = &mut $self.page;
        $body
    }};
}

impl<P: Page> BlockView<P> {
    pub fn new(route: Route, page: P) -> Self {
        BlockView {
            route,
            page,
            screen: Screen::default(),
            cells: Vec::new(),
            focus: Focus::default(),
            preview: Preview::default(),
            previewed: None,
            motion: Motion::default(),
            bar: None,
            menu: None,
            menu_focus: Focus::default(),
            menu_cells: Vec::new(),
            editing: None,
            asked: Asked::default(),
            model: Rc::default(),
            overlay: Rc::default(),
            next_tick: None,
            token: 0,
            moves: 0,
            pending: None,
        }
    }

    fn rebuild(&mut self, loader: &Loader) {
        self.screen = self.page.screen(loader);
        self.cells = layout(&self.screen);
        self.focus.settle(&self.cells);
        // Until the remote has moved, focus is on the page's main button, even
        // when that one arrives after the others.
        if self.moves == 0
            && let Some(main) = self.cells.iter().find(|c| c.primary && !c.id.is_empty())
        {
            let id = main.id.clone();
            self.focus.set(&self.cells, &id);
        }
    }

    /// Carries out what the page asked through its context.
    fn settle(&mut self, loader: &Loader) -> Option<Action> {
        self.rebuild(loader);
        if let Some(id) = self.asked.focus.take() {
            self.focus.set(&self.cells, &id);
        }
        if let Some((heading, lines)) = self.asked.menu.take() {
            self.menu_cells = overlay_layout(&heading, &lines);
            self.menu_focus = Focus::default();
            if let Some(chosen) = lines.iter().find(|l| l.selected || l.tail == Tail::Check) {
                self.menu_focus.set(&self.menu_cells, &chosen.id);
            }
            self.menu_focus.settle(&self.menu_cells);
            self.menu = Some((heading, lines));
        }
        if let Some(action) = self.page.action() {
            return Some(action);
        }
        let (id, value, kind) = self.asked.edit.take()?;
        self.editing = Some(id);
        Some(Action::EditText {
            field: FieldId(1),
            value,
            kind,
        })
    }

    fn close_menu(&mut self) {
        self.menu = None;
        self.menu_cells.clear();
    }

    fn select(&mut self, loader: &Loader) -> Option<Action> {
        if self.menu.is_some() {
            let id = given(&self.menu_focus.id).to_owned();
            self.close_menu();
            match held::choose(&id) {
                Some(Held::Go(action)) => return Some(action),
                Some(Held::Send(request)) => {
                    let client = loader.client().clone();
                    // What the page shows is read again once the server has it.
                    let cx: Cx<P> = Cx {
                        loader,
                        token: self.token,
                        asked: &mut self.asked,
                        page: PhantomData,
                    };
                    cx.load(held::send(client, request), |p, cx, _| p.open(cx));
                    return self.settle(loader);
                }
                None => {}
            }
            let action = with!(self, loader, p, cx => p.activate(&mut cx, &id));
            return action.or_else(|| self.settle(loader));
        }
        if let Some(bar) = self.bar {
            let tabs = default_tabs();
            return Some(match tabs.get(bar) {
                Some(tab) => Action::Switch(route_for(*tab)),
                None => Action::Open(Route::Settings { section: None }),
            });
        }
        let id = given(&self.focus.id).to_owned();
        let action = with!(self, loader, p, cx => p.activate(&mut cx, &id));
        action.or_else(|| self.settle(loader))
    }

    fn step(&mut self, direction: Direction) {
        self.moves += 1;
        if self.menu.is_some() {
            self.menu_focus.step(&self.menu_cells, direction);
            return;
        }
        let tabs = default_tabs().len();
        let rail = werk_app::chrome::rail() && self.screen.bar;
        if let Some(bar) = self.bar {
            if rail {
                // Visual order in Rail: Account (`tabs`) at top, then tabs `0..tabs-1`.
                let last = tabs.saturating_sub(1);
                match direction {
                    Direction::Up => {
                        self.bar = Some(if bar == tabs || bar == 0 {
                            tabs
                        } else {
                            bar - 1
                        });
                    }
                    Direction::Down => {
                        self.bar = Some(if bar == tabs { 0 } else { (bar + 1).min(last) });
                    }
                    Direction::Right => self.bar = None,
                    Direction::Left => {}
                }
            } else {
                match direction {
                    Direction::Left => self.bar = Some(bar.saturating_sub(1)),
                    Direction::Right => self.bar = Some((bar + 1).min(tabs)),
                    Direction::Down => self.bar = None,
                    Direction::Up => {}
                }
            }
            return;
        }
        if !self.focus.step(&self.cells, direction) {
            let into = if rail { Direction::Left } else { Direction::Up };
            if direction == into && self.screen.bar {
                self.bar = Some(self.screen.tab.and_then(place).unwrap_or(0));
            } else {
                self.moves -= 1;
            }
        }
    }

    /// Plays the focused poster where it moves.
    fn animate(&mut self, cx: &mut Ctx, cells: &mut [BlockCell]) {
        let focused = self
            .cells
            .iter()
            .find(|c| c.id == self.focus.id && c.kind == Kind::Poster)
            .filter(|_| self.menu.is_none() && self.bar.is_none());
        let url = focused.and_then(|c| c.motion.clone());
        if let Some((url, cell)) = self.motion.focus(url).zip(focused) {
            let size = (cx.px(cell.w), cx.px(cell.w * 1.5), cx.px(20.0));
            let http = cx.loader.client().http().clone();
            cx.loader
                .spawn(self.token, crate::preview::moving(http, url, size));
        }
        if let Some(frame) = self.motion.frame()
            && let Some(cell) = cells.iter_mut().find(|c| c.focused)
        {
            cell.image = frame;
        }
    }

    /// Opens the rested poster to 16:9, pushing those after it in its line.
    fn widen(&self, cx: &mut Ctx, cells: &mut [BlockCell]) {
        let (Some(id), Some(item)) = (self.preview.open(), self.previewed.as_ref()) else {
            return;
        };
        if id.strip_prefix("item:") != Some(item.id.as_str()) {
            return;
        }
        let Some(at) = cells.iter().position(|c| c.focused) else {
            return;
        };
        let (x, y, narrow) = (cells[at].x, cells[at].y, cells[at].w);
        let wide = narrow * 1.5 * 16.0 / 9.0;
        for cell in cells.iter_mut().filter(|c| c.y == y && c.x > x) {
            cell.x += wide - narrow;
        }
        let artwork = Artwork {
            client: cx.loader.client(),
            ratio: cx.ratio,
        };
        let fit = Fit::Cover {
            width: cx.px(wide),
            height: cx.px(narrow * 1.5),
            radius: cx.px(20.0),
            top: false,
        };
        let loader = cx.loader;
        let url = crate::preview::art(&artwork, item, wide);
        let image = cx
            .pictures
            .get(url, fit, |url, fit| loader.picture(url, fit));
        let words = crate::preview::words(item, super::common::hides_length(item));
        let cell = &mut cells[at];
        cell.opened = true;
        cell.w = wide;
        cell.x = x.min(werk_app::metrics::WIDTH - 40.0 - wide);
        cell.title = words.title.into();
        cell.detail = words.meta.into();
        cell.image = image;
    }

    fn cell(&self, cx: &mut Ctx, cell: &Cell, focus: &Focus, focused: bool) -> BlockCell {
        let x = cell.x - focus.rail_scroll(&cell.group);
        let y = if cell.fixed {
            cell.y
        } else {
            cell.y - focus.scroll
        };
        let image = match &cell.image {
            Some(url) => {
                let height = match cell.kind {
                    Kind::Poster => cell.w * 1.5,
                    Kind::Wide => 171.0,
                    Kind::Person => 132.0,
                    Kind::Channel => 161.0,
                    _ => cell.h,
                };
                let radius = match cell.kind {
                    Kind::Person => cell.w / 2.0,
                    Kind::Logo => 0.0,
                    Kind::Line => 10.0,
                    _ => 20.0,
                };
                let fit = if cell.kind == Kind::Lead {
                    Fit::Within {
                        width: cx.px(88.0),
                        height: cx.px(88.0),
                    }
                } else if matches!(cell.kind, Kind::Fixture | Kind::Standing) {
                    Fit::Within {
                        width: cx.px(28.0),
                        height: cx.px(28.0),
                    }
                } else if matches!(cell.kind, Kind::Station | Kind::Row) {
                    Fit::Within {
                        width: cx.px(40.0),
                        height: cx.px(40.0),
                    }
                } else if cell.kind == Kind::Match {
                    Fit::Within {
                        width: cx.px(28.0),
                        height: cx.px(28.0),
                    }
                } else if cell.kind == Kind::Logo {
                    Fit::Within {
                        width: cx.px(cell.w),
                        height: cx.px(cell.h),
                    }
                } else {
                    let (w, h) = match cell.kind {
                        Kind::Line => (64.0, 40.0),
                        // Channel logos sit whole inside their card.
                        Kind::Channel => (0.0, 0.0),
                        _ => (cell.w, height),
                    };
                    if cell.kind == Kind::Channel {
                        Fit::Within {
                            width: cx.px(cell.w * 0.6),
                            height: cx.px(height * 0.6),
                        }
                    } else {
                        Fit::Cover {
                            width: cx.px(w),
                            height: cx.px(h),
                            radius: cx.px(radius),
                            top: false,
                        }
                    }
                };
                let loader = cx.loader;
                cx.pictures
                    .get(Some(url.clone()), fit, |url, fit| loader.picture(url, fit))
            }
            _ if cell.kind == Kind::Qr => qr(&cell.title),
            _ => Default::default(),
        };
        let image2 = match &cell.image2 {
            Some(url) => {
                let side = cx.px(if cell.kind == Kind::Lead { 88.0 } else { 28.0 });
                let fit = Fit::Within {
                    width: side,
                    height: side,
                };
                let loader = cx.loader;
                cx.pictures
                    .get(Some(url.clone()), fit, |url, fit| loader.picture(url, fit))
            }
            _ => Default::default(),
        };
        let tail = match cell.tail {
            Tail::None => 0,
            Tail::Chevron => 1,
            Tail::On => 2,
            Tail::Off => 3,
            Tail::Check => 4,
        };
        let editing = self.editing.as_deref() == Some(cell.id.as_str()) && !cell.id.is_empty();
        // The app's own words; names and titles of things are left alone.
        let named = matches!(
            cell.kind,
            Kind::Poster
                | Kind::Wide
                | Kind::Person
                | Kind::Channel
                | Kind::Station
                | Kind::Programme
                | Kind::Fixture
                | Kind::Standing
                | Kind::Player
        );
        let say = |text: &str| -> SharedString {
            if named || text.is_empty() {
                text.into()
            } else {
                current::tr(text).into()
            }
        };
        BlockCell {
            kind: cell.kind as i32,
            x,
            y,
            w: cell.w,
            h: cell.h,
            title: say(&cell.title),
            detail: match cell.kind {
                Kind::Person if ROLES.contains(&cell.detail.as_str()) => {
                    current::tr(&cell.detail).into()
                }
                _ => say(&cell.detail),
            },
            value: say(&cell.value),
            // A person card draws no icon; it carries their initials there.
            icon: match cell.kind {
                Kind::Person => initials(&cell.title).into(),
                _ => SharedString::from(cell.icon),
            },
            image,
            image2,
            tail,
            progress: cell.progress,
            watched: cell.watched,
            unwatched: cell.unwatched as i32,
            primary: cell.primary,
            selected: cell.selected || editing,
            focused,
            centred: cell.centred,
            visible: true,
            opened: false,
            score: cell.score.as_str().into(),
            mark: cell.badges[0].letters.as_str().into(),
            mark2: cell.badges[1].letters.as_str().into(),
            tint: tint(&cell.badges[0]),
            tint2: tint(&cell.badges[1]),
        }
    }
}

/// A badge's colour; clear when the team has none.
fn tint(badge: &Badge) -> slint::Color {
    badge.color.map_or_else(Default::default, |[r, g, b]| {
        slint::Color::from_rgb_u8(r, g, b)
    })
}

fn qr(data: &str) -> slint::Image {
    let Ok(code) = qrcode::QrCode::new(data.as_bytes()) else {
        return Default::default();
    };
    let side = code.width() + 4;
    let mut pixels = slint::SharedPixelBuffer::<slint::Rgb8Pixel>::new(side as u32, side as u32);
    let colors = code.to_colors();
    for (i, pixel) in pixels.make_mut_slice().iter_mut().enumerate() {
        let (x, y) = (i % side, i / side);
        let dark = x >= 2
            && y >= 2
            && x < side - 2
            && y < side - 2
            && colors[(y - 2) * code.width() + x - 2] == qrcode::Color::Dark;
        let v = if dark { 20 } else { 243 };
        *pixel = slint::Rgb8Pixel::new(v, v, v);
    }
    slint::Image::from_rgb8(pixels)
}

impl<P: Page> View for BlockView<P> {
    #[cfg(test)]
    fn focus_nth(&mut self, at: usize) -> bool {
        let menu = self.menu.is_some();
        let cells = if menu { &self.menu_cells } else { &self.cells };
        let Some(id) = cells.iter().filter(|c| !c.id.is_empty()).nth(at) else {
            return false;
        };
        let id = id.id.clone();
        self.bar = None;
        self.moves += 1;
        if menu {
            self.menu_focus.set(&self.menu_cells, &id);
        } else {
            self.focus.set(&self.cells, &id);
        }
        true
    }

    fn route(&self) -> &Route {
        &self.route
    }

    fn open(&mut self, cx: &mut Ctx) {
        self.token = cx.token;
        let loader = cx.loader;
        with!(self, loader, p, pcx => p.open(&mut pcx));
        self.next_tick = self.page.every().map(|d| werk_app::clock::now() + d);
        self.pending = self.settle(loader);
    }

    fn input(&mut self, cx: &mut Ctx, input: Input, _now: Instant) -> Option<Action> {
        let loader = cx.loader;
        match input {
            Input::Hold(Key::Select) => {
                if self.menu.is_none() && self.bar.is_none() {
                    let id = given(&self.focus.id).to_owned();
                    with!(self, loader, p, pcx => p.hold(&mut pcx, &id));
                    self.pending = self.settle(loader);
                }
                None
            }
            Input::Press { key, repeat } => {
                if let Some(direction) = key.direction() {
                    let on = given(&self.focus.id).to_owned();
                    let steered = self.menu.is_none()
                        && self.bar.is_none()
                        && with!(self, loader, p, pcx => p.steer(&mut pcx, direction, &on));
                    if steered {
                        self.moves += 1;
                        return self.settle(loader);
                    }
                    self.step(direction);
                    return None;
                }
                match key {
                    Key::Digit(digit) => {
                        if self.page.digit(digit) {
                            self.pending = self.settle(loader);
                        }
                        None
                    }
                    Key::Select if !repeat => self.select(loader),
                    Key::Exit => Some(Action::Exit),
                    Key::Back => {
                        if self.menu.is_some() {
                            self.close_menu();
                            return None;
                        }
                        if self.bar.is_some() {
                            self.bar = None;
                            return None;
                        }
                        if with!(self, loader, p, pcx => p.back(&mut pcx)) {
                            return self.settle(loader);
                        }
                        Some(Action::Back)
                    }
                    _ => None,
                }
            }
            _ => None,
        }
    }

    fn holdable(&self, key: Key) -> bool {
        key == Key::Select
            && self.menu.is_none()
            && self.bar.is_none()
            && self.cells.iter().any(|c| {
                c.id == self.focus.id
                    && matches!(
                        c.kind,
                        Kind::Poster
                            | Kind::Wide
                            | Kind::Channel
                            | Kind::Line
                            | Kind::Person
                            | Kind::Row
                    )
            })
    }

    fn tick(&mut self, _now: Instant) {}

    fn deadline(&self) -> Option<Instant> {
        [
            self.next_tick,
            self.preview.deadline(),
            self.motion.deadline(),
        ]
        .into_iter()
        .flatten()
        .min()
    }

    fn message(&mut self, _cx: &mut Ctx, msg: Msg) -> Option<Msg> {
        Some(msg)
    }

    fn data(&mut self, cx: &mut Ctx, data: Box<dyn Any + Send>) {
        let data = match data.downcast::<Frames>() {
            Ok(found) => return self.motion.take(*found),
            Err(data) => data,
        };
        let data = match data.downcast::<Previewed>() {
            Ok(found) => {
                self.previewed = found.0;
                return;
            }
            Err(data) => data,
        };
        let Ok(apply) = data.downcast::<Apply<P>>() else {
            return;
        };
        let loader = cx.loader;
        with!(self, loader, p, pcx => apply(p, &mut pcx));
        if let Some(action) = self.settle(loader) {
            self.pending = Some(action);
        }
    }

    fn text(&mut self, cx: &mut Ctx, _field: FieldId, event: TextEvent) {
        let Some(id) = self.editing.clone() else {
            return;
        };
        let loader = cx.loader;
        let (value, done) = match event {
            TextEvent::Changed(value) => (value, false),
            TextEvent::Entered(value) => (value, true),
            TextEvent::Cancelled => {
                self.editing = None;
                return;
            }
        };
        if done {
            self.editing = None;
        }
        let action = with!(self, loader, p, pcx => p.text(&mut pcx, &id, &value, done));
        self.pending = action.or_else(|| self.settle(loader));
        self.rebuild(loader);
    }

    fn take_action(&mut self) -> Option<Action> {
        self.pending.take()
    }

    fn timed(&mut self, cx: &mut Ctx, now: Instant) {
        self.motion.step(now);
        if let Some(id) = self.preview.due(now)
            && let Some(id) = id.strip_prefix("item:").map(str::to_owned)
        {
            let client = cx.loader.client().clone();
            cx.loader.spawn(self.token, async move {
                Previewed(client.title(&id).await.ok())
            });
        }
        if self.next_tick.is_none_or(|at| now < at) {
            return;
        }
        let loader = cx.loader;
        self.next_tick = self.page.every().map(|d| now + d);
        with!(self, loader, p, pcx => p.tick(&mut pcx));
        self.pending = self.settle(loader);
    }

    fn sync(&mut self, cx: &mut Ctx) {
        let in_menu = self.menu.is_some();
        let user = cx.loader.client().user();
        let rested = self
            .cells
            .iter()
            .find(|c| c.id == self.focus.id && c.kind == Kind::Poster)
            .filter(|_| !in_menu && self.bar.is_none())
            .filter(|_| Preview::enabled(cx.loader.store(), &user));
        self.preview.focus(rested.map(|c| c.id.as_str()));
        let mut cells: Vec<BlockCell> = self
            .cells
            .iter()
            .filter(|c| near(c, &self.focus))
            .map(|c| {
                let focused =
                    !in_menu && self.bar.is_none() && !c.id.is_empty() && c.id == self.focus.id;
                self.cell(cx, c, &self.focus, focused)
            })
            .collect();
        self.animate(cx, &mut cells);
        self.widen(cx, &mut cells);
        let overlay: Vec<BlockCell> = self
            .menu_cells
            .iter()
            .filter(|c| near(c, &self.menu_focus))
            .map(|c| {
                let focused = !c.id.is_empty() && c.id == self.menu_focus.id;
                self.cell(cx, c, &self.menu_focus, focused)
            })
            .collect();
        update(&self.model, cells);
        update(&self.overlay, overlay);
        let ui = cx.app.global::<Blocks>();
        ui.set_cells(ModelRc::from(self.model.clone()));
        ui.set_overlay(ModelRc::from(self.overlay.clone()));
        ui.set_bar(self.screen.bar);
        ui.set_scrolled(self.focus.scroll > 1.0);
        let (empty_variant, empty_meta, empty_loading) = {
            use werk_app::chrome::Tab;
            use werk_app::screen::Block;
            let has_empty = self
                .screen
                .blocks
                .iter()
                .any(|b| matches!(b, Block::Empty { .. }));
            let has_loading = self
                .screen
                .blocks
                .iter()
                .any(|b| matches!(b, Block::Loading(_)));
            let card_count: usize = self
                .screen
                .blocks
                .iter()
                .map(|b| match b {
                    Block::Grid { cards, .. } | Block::Rail { cards, .. } => cards.len(),
                    Block::Matches(rows) => rows.len(),
                    _ => 0,
                })
                .sum();
            if has_empty {
                let variant = match self.screen.tab {
                    Some(Tab::Sports | Tab::Live | Tab::Library | Tab::Discover) => "schematic",
                    _ => "aperture",
                };
                (variant, "", has_loading)
            } else if (1..=3).contains(&card_count) {
                ("ulm-corner", "", has_loading)
            } else {
                ("", "", has_loading)
            }
        };
        ui.set_empty_variant(empty_variant.into());
        ui.set_empty_meta(empty_meta.into());
        ui.set_empty_loading(empty_loading);
        let backdrop = match &self.screen.backdrop {
            Some(url) => {
                let fit = Fit::Cover {
                    width: 1280,
                    height: 720,
                    radius: 0,
                    top: true,
                };
                let loader = cx.loader;
                cx.pictures.get(Some(url.clone()), fit, |url, fit| {
                    loader.hero_picture(url, fit)
                })
            }
            None => Default::default(),
        };
        ui.set_backdrop(backdrop);
    }

    fn art(&self) -> Option<String> {
        let focused = || {
            let cell = self.cells.iter().find(|c| c.id == self.focus.id)?;
            matches!(cell.kind, Kind::Poster | Kind::Wide)
                .then(|| cell.image.clone())
                .flatten()
        };
        self.screen.backdrop.clone().or_else(focused)
    }

    fn focus_mark(&self) -> u64 {
        self.moves
    }

    fn chrome(&self) -> Chrome {
        let tabs = default_tabs().len();
        Chrome {
            tab: self.bar.filter(|b| *b < tabs),
            account: self.bar == Some(tabs),
            current: self.screen.tab.and_then(place),
            shown: self.screen.bar
                && (werk_app::chrome::rail() || self.bar.is_some() || self.focus.scroll <= 1.0),
        }
    }
}

/// Runs a page's method as the shell would, for the pages' tests.
#[cfg(test)]
pub(crate) fn drive<P: Page, T>(
    loader: &Loader,
    page: &mut P,
    f: impl FnOnce(&mut P, &mut Cx<P>) -> T,
) -> T {
    let mut asked = Asked::default();
    let mut cx = Cx {
        loader,
        token: 0,
        asked: &mut asked,
        page: PhantomData,
    };
    f(page, &mut cx)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thousand_channels_build_only_those_near_the_screen() {
        let screen = Screen {
            blocks: vec![werk_app::screen::Block::Grid {
                shape: werk_app::screen::Shape::Channel,
                cards: (0..1000)
                    .map(|i| werk_app::screen::Card {
                        id: format!("channel:{i}"),
                        ..Default::default()
                    })
                    .collect(),
            }],
            ..Default::default()
        };
        let cells = layout(&screen);
        let mut focus = Focus::default();
        focus.settle(&cells);
        for _ in 0..3 {
            let built = cells.iter().filter(|c| near(c, &focus)).count();
            assert!(built > 0 && built < 80, "{built}");
            let id = cells[cells.len() / 2].id.clone();
            focus.set(&cells, &id);
        }
    }

    struct Plain;

    impl Page for Plain {
        fn screen(&self, _loader: &Loader) -> Screen {
            Screen::default()
        }

        fn activate(&mut self, _cx: &mut Cx<Self>, _id: &str) -> Option<Action> {
            None
        }
    }

    #[test]
    fn an_answer_is_converted_away_from_the_screen_thread() {
        use std::io::{Read, Write};

        let server = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        let base = format!("http://{}", server.local_addr().expect("address"));
        std::thread::spawn(move || {
            let (mut stream, _) = server.accept().expect("accept");
            let _ = stream.read(&mut [0; 4096]);
            let reply = "HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\
                         Content-Type: application/json\r\nConnection: close\r\n\r\n{}";
            stream.write_all(reply.as_bytes()).expect("reply");
        });
        let runtime = tokio::runtime::Runtime::new().expect("runtime");
        let device = werk_core::jellyfin::Device {
            name: "t".into(),
            id: "t".into(),
            version: "0".into(),
        };
        let http = werk_core::build_http_client("test").expect("client");
        let client = werk_core::jellyfin::Client::new(http, &base, device);
        let store =
            std::sync::Arc::new(werk_storage::WerkStorage::open_in_memory().expect("store"));
        let loader = Loader::new(
            runtime.handle().clone(),
            client,
            store,
            std::sync::Arc::new(|_| {}),
        );
        let (send, got) = std::sync::mpsc::channel();
        let here = std::thread::current().id();
        drive(&loader, &mut Plain, |_, cx| {
            cx.get(
                "/anything",
                Vec::new(),
                move |_| {
                    let _ = send.send(std::thread::current().id());
                },
                |_, _, _| {},
            );
        });
        let there = got.recv_timeout(Duration::from_secs(10)).expect("parsed");
        assert_ne!(here, there);
    }
}

#[cfg(test)]
mod initials_tests {
    #[test]
    fn a_name_gives_its_first_and_last_letters() {
        assert_eq!(super::initials("Ana Maria Braga"), "AB");
        assert_eq!(super::initials("Cher"), "C");
        assert_eq!(super::initials(""), "");
    }
}
