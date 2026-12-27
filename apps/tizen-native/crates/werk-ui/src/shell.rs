//! The shell: what is the same on every page. It plays the start motion,
//! turns remote keys into presses and holds, keeps the pages visited and the
//! one on top, carries out what they ask of the app, and makes the sounds.
//! Each page keeps its own Slint models in step (`pages/`).

use crate::queue;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::time::{Duration, Instant};

use slint::{ComponentHandle, SharedString, Timer, TimerMode};
use werk_app::action::{Action, FieldId, Sound};
use werk_app::keys::{Input, Key, KeyTracker};
use werk_app::load::{Loader, Msg};
use werk_app::nav::{BackOutcome, Nav};
use werk_app::perf::{self, Pace, Tier, TierRecord, Verdict};
use werk_app::route::Route;
use werk_core::home::Prefs;
use werk_core::home::live::LiveRow;
use werk_core::remote::Remote;
use werk_storage::images::Fit;

use crate::page::{Ctx, TextEvent, View};
use crate::pages;
use crate::party;
use crate::pictures::Pictures;
use crate::session::{self, Session};
use crate::{App, Nav as NavUi, Perf, Router, Start};

/// The top-left corner's logo.
const BRAND_SIZE: (f32, f32) = (174.0, 64.0);
/// The start motion is seen through, unless a key skips it.
const INTRO: Duration = Duration::from_millis(2200);
/// How long a page waits at nothing before it fades in: one frame.
const FADE_START: Duration = Duration::from_millis(16);
const FRAME: Duration = Duration::from_millis(16);
const TOAST: Duration = Duration::from_secs(4);

/// What the host does with the actions the app can't carry out itself.
type HostFn = Rc<dyn Fn(&Action)>;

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

/// The glass the setting asks for, as `Surface.style` knows it.
fn glass(setting: &str) -> i32 {
    match setting {
        "liquid" => 1,
        "solid" => 2,
        _ => 0,
    }
}

/// A page's own number and its view.
struct Entry {
    token: u64,
    view: Box<dyn View>,
}

/// A field the keyboard is filling.
struct Editing {
    token: u64,
    field: FieldId,
    /// What has been typed, where the app does the editing (no host keyboard).
    buffer: String,
}

struct State {
    app: slint::Weak<App>,
    keys: KeyTracker,
    loader: Loader,
    prefs: Prefs,
    /// Home was built before a setting it reads changed.
    stale_home: bool,
    /// The socket other devices reach this one through.
    remote: Option<tokio::task::AbortHandle>,
    /// A redraw for pictures that have arrived is on its way.
    redrawing: bool,
    /// TV exit confirmation prompt: None closed, Some(false) Cancel, Some(true) Exit.
    exit_prompt: Option<bool>,
    /// What the host has yet to be told, in order.
    outbox: VecDeque<Action>,
    flushing: bool,
    hero: String,
    /// Device pixels to a logical one.
    ratio: f32,
    pictures: Pictures,
    art: Art,
    nav: Nav,
    stack: Vec<Entry>,
    next_token: u64,
    account: String,
    /// A configuration's own logo, shown in place of Werk's.
    server_logo: Option<String>,
    /// Whether the server lists a Live TV view.
    live_tv: bool,
    intro: Intro,
    /// What the host does with what the app can't: leaving, playing.
    host: Option<HostFn>,
    /// The host has a keyboard of its own; without one the app edits text.
    host_keyboard: bool,
    editing: Option<Editing>,
    sounds: bool,
    tier: Tier,
    /// A tier chosen by hand, which measuring doesn't change.
    forced_tier: Option<Tier>,
    pace: Pace,
    /// The clock `pace` reads.
    origin: Instant,
    fade: Rc<Timer>,
    toast: Rc<Timer>,
}

impl State {
    fn ms(&self, at: Instant) -> f64 {
        at.saturating_duration_since(self.origin).as_secs_f64() * 1000.0
    }

    /// Runs `f` on the page at `index` with what it may reach.
    fn with_entry<R>(
        &mut self,
        index: usize,
        f: impl FnOnce(&mut dyn View, &mut Ctx) -> R,
    ) -> Option<R> {
        let app = self.app.upgrade()?;
        let entry = self.stack.get_mut(index)?;
        let mut cx = Ctx {
            app: &app,
            loader: &self.loader,
            pictures: &mut self.pictures,
            ratio: self.ratio,
            token: entry.token,
        };
        Some(f(entry.view.as_mut(), &mut cx))
    }

    fn top(&self) -> usize {
        self.stack.len().saturating_sub(1)
    }

    /// Makes the pages held the ones `nav` names: pages left are dropped, new
    /// ones opened.
    fn reconcile(&mut self) {
        let wanted = self.nav.stack().to_vec();
        match wanted.last() {
            Some(Route::Play { .. } | Route::Trailer { .. } | Route::PlayLink { .. }) => {
                self.pictures.clear();
            }
            None => {}
            Some(Route::Item { id }) => queue::keep_for(Some(id)),
            Some(_) => queue::keep_for(None),
        }
        // What a match could fall back on goes when its player does.
        if !matches!(wanted.last(), Some(Route::Play { .. })) {
            self.loader.set_backups("", &[]);
        }
        let keep = self
            .stack
            .iter()
            .zip(&wanted)
            .take_while(|(entry, route)| entry.view.route() == *route)
            .count();
        let keep = if self.stale_home && wanted == [Route::Home] {
            self.stale_home = false;
            0
        } else {
            keep
        };
        let changed = keep == 0 || keep != self.stack.len() || keep != wanted.len();
        self.drop_entries(keep);
        for route in &wanted[keep..] {
            self.next_token += 1;
            let entry = Entry {
                token: self.next_token,
                view: pages::build(route, &self.prefs),
            };
            self.stack.push(entry);
            let top = self.top();
            self.with_entry(top, |view, cx| view.open(cx));
        }
        if changed && std::env::var_os("WERK_TRACE").is_some() {
            let paths: Vec<String> = wanted.iter().map(Route::path).collect();
            eprintln!("pages: {}", paths.join(" > "));
        }
        if changed && let Some(app) = self.app.upgrade() {
            self.show_page(&app);
        }
    }

    /// Takes the pages above `keep` off, letting each say its last word.
    fn drop_entries(&mut self, keep: usize) {
        for index in (keep..self.stack.len()).rev() {
            let last = self.with_entry(index, |view, cx| view.close(cx));
            for command in last.into_iter().flatten() {
                self.command(command);
            }
            self.stack.truncate(index);
        }
    }

    /// For the host's player. While it plays, the frames are its own and not
    /// ours to judge.
    fn command(&mut self, command: werk_media::Command) {
        match command {
            werk_media::Command::Load { .. } => self.pace.set_suspended(true),
            werk_media::Command::Stop => self.pace.set_suspended(false),
            _ => {}
        }
        self.act(Action::Player(command));
    }

    /// Lets other devices control this one, for the session there is now.
    fn listen(&mut self, signed_in: bool) {
        if let Some(old) = self.remote.take() {
            old.abort();
        }
        self.remote = signed_in.then(|| self.loader.remote());
    }

    /// Brings down the account's settings and what the server offers.
    fn refresh_account(&self) {
        let client = self.loader.client().clone();
        let store = self.loader.store().clone();
        self.loader.message(async move {
            let me = client.get::<serde_json::Value>("/Users/Me", &[]).await;
            if matches!(me, Err(werk_core::CoreError::Api { status: 401, .. })) {
                return Msg::Expired;
            }
            crate::settings::pull(client.clone(), store).await;
            let user = [("userId", client.user())];
            let views = client.get::<serde_json::Value>("/UserViews", &user).await;
            Msg::Synced(views.ok().map(|v| {
                let mut all = v["Items"].as_array().into_iter().flatten();
                all.any(|v| v["CollectionType"] == "livetv")
            }))
        });
    }

    /// The account's look and tabs, as the settings have them.
    fn dress(&mut self) {
        let Some(app) = self.app.upgrade() else {
            return;
        };
        let user = self.loader.client().user();
        let get = |key| crate::settings::get(self.loader.store(), &user, key);
        let theme = app.global::<crate::Theme>();
        let system = std::env::var("LANG").unwrap_or_default();
        let language = werk_core::i18n::current::chosen(&get("language"), &system);
        werk_core::i18n::current::use_language(language);
        werk_core::i18n::current::use_clock(get("timeFormat") == "12");
        let words = app.global::<crate::Words>();
        words.set_paused(werk_core::i18n::current::tr("Paused").into());
        words.set_loading(werk_core::i18n::current::tr("Loading…").into());
        words.set_exit_title(werk_core::i18n::current::tr("Exit Werk?").into());
        words.set_cancel(werk_core::i18n::current::tr("Cancel").into());
        words.set_exit(werk_core::i18n::current::tr("Exit").into());
        words.set_live(werk_core::i18n::current::tr("Live").into());
        words.set_next_in(werk_core::i18n::current::tr("Next in").into());
        words.set_select_to_play(werk_core::i18n::current::tr("Select to play now").into());
        words.set_account(werk_core::i18n::current::tr("Account").into());
        words.set_see_all(werk_core::i18n::current::tr("See all").into());
        theme.set_light(get("werk-theme") == "light");
        let preset = get("werk-preset");
        if let Some((_, accent, base)) = crate::pages::settings::PRESETS
            .iter()
            .find(|p| p.0 == preset)
        {
            let colour = |rgb: u32| slint::Color::from_argb_encoded(0xff00_0000 | rgb);
            theme.set_accent(colour(*accent));
            theme.set_base(colour(*base));
        }
        let rail = get("aiostreams-web-interface-tv-navigation") == "rail";
        app.global::<crate::Nav>().set_rail(rail);
        werk_app::chrome::use_rail(rail);
        let nav = app.global::<crate::Nav>();
        nav.set_rail_shape(get("aiostreams-web-interface-rail-shape").into());
        nav.set_rail_named(get("aiostreams-web-interface-rail-names") == "always");
        nav.set_top_bar(get("aiostreams-web-interface-top-bar").into());
        app.global::<crate::Nav>()
            .set_named(get("aiostreams-web-interface-tab-names") == "shown");
        app.global::<crate::Surface>()
            .set_style(glass(&get("aiostreams-web-theme-glass-surface")));
        werk_app::chrome::hide_sports(get("sports") == "off");
        werk_app::chrome::show_live(self.live_tv && get("liveTv") != "off");
        let tabs = werk_app::chrome::default_tabs();
        let names: Vec<slint::SharedString> = tabs
            .iter()
            .map(|tab| werk_core::i18n::current::tr(&format!("{tab:?}")).into())
            .collect();
        let icons: Vec<i32> = tabs.iter().map(|tab| *tab as i32).collect();
        app.global::<crate::Nav>()
            .set_names(slint::ModelRc::new(slint::VecModel::from(names)));
        app.global::<crate::Nav>()
            .set_tabs(slint::ModelRc::new(slint::VecModel::from(icons)));
        werk_app::screen::set_poster_percent(match get("posterSize").as_str() {
            "small" => 85,
            "large" => 120,
            _ => 100,
        });
        let text = crate::settings::list(self.loader.store(), &user, "posterText");
        crate::pages::common::set_card_look(crate::pages::common::CardLook {
            title: text.iter().any(|t| t == "title"),
            year: text.iter().any(|t| t == "year"),
            blur: get("blurSpoilers") == "true",
            unaired: get("markUnaired") != "false",
        });
        let prefs = Prefs {
            merge_next_up: get("mergeNextUp") != "false",
            featured: crate::settings::list(self.loader.store(), &user, "featured")
                .into_iter()
                .filter(|s| s != "auto")
                .collect(),
            layout: get("homeRows"),
            live: live_row(self.loader.store(), &user),
            hide_scores: get("blurSpoilers") == "true",
        };
        let hero = format!("{}:{}", get("heroMode"), get("heroSeconds"));
        if prefs != self.prefs || hero != self.hero {
            self.hero = hero;
            self.prefs = prefs;
            self.stale_home = true;
        }
    }

    /// Shows the page on top, fading in unless the tier is light.
    fn show_page(&mut self, app: &App) {
        let Some(entry) = self.stack.last() else {
            return;
        };
        let router = app.global::<Router>();
        router.set_page(pages::page_of(entry.view.route()));
        if self.tier.is_light() {
            router.set_entering(false);
            return;
        }
        router.set_entering(true);
        let weak = app.as_weak();
        self.fade.start(TimerMode::SingleShot, FADE_START, move || {
            if let Some(app) = weak.upgrade() {
                app.global::<Router>().set_entering(false);
            }
        });
    }

    fn sync(&mut self) {
        loop {
            let top = self.top();
            let Some(action) = self.stack.get_mut(top).and_then(|e| e.view.take_action()) else {
                break;
            };
            self.perform(action);
        }
        let Some(app) = self.app.upgrade() else {
            return;
        };
        if matches!(
            self.stack.last().map(|e| e.view.route()),
            Some(Route::Settings { .. })
        ) {
            self.dress();
        }
        self.pictures.next_draw();
        let top = self.top();
        // A menu belongs to the page that opened it: the player has none, and
        // one left set would be drawn over the video.
        if matches!(
            self.stack.get(top).map(|e| e.view.route()),
            Some(Route::Play { .. } | Route::Trailer { .. } | Route::PlayLink { .. })
        ) {
            app.global::<crate::Blocks>()
                .set_overlay(Default::default());
        }
        self.with_entry(top, |view, cx| view.sync(cx));
        self.wash(&app);
        let chrome = self
            .stack
            .get(top)
            .map(|e| e.view.chrome())
            .unwrap_or_default();
        let nav = app.global::<NavUi>();
        nav.set_focused(chrome.tab.map_or(-1, |t| t as i32));
        nav.set_account_focused(chrome.account);
        nav.set_current(chrome.current.map_or(-1, |t| t as i32));
        nav.set_shown(chrome.shown);
        app.global::<Router>()
            .set_block(self.stack.get(top).is_some_and(|e| {
                !matches!(
                    e.view.route(),
                    Route::Home
                        | Route::Play { .. }
                        | Route::Trailer { .. }
                        | Route::PlayLink { .. }
                )
            }));
        let initial: String = self
            .account
            .chars()
            .take(1)
            .flat_map(char::to_uppercase)
            .collect();
        nav.set_initial(initial.into());
        nav.set_user_name(self.account.clone().into());
        let clock = jiff::Zoned::now()
            .strftime(werk_core::i18n::current::clock_format())
            .to_string();
        nav.set_clock(clock.into());
        if self.server_logo.is_some() {
            let fit = Fit::Within {
                width: (BRAND_SIZE.0 * self.ratio).round() as u32,
                height: (BRAND_SIZE.1 * self.ratio).round() as u32,
            };
            let loader = &self.loader;
            let logo = self
                .pictures
                .get(self.server_logo.clone(), fit, |url, fit| {
                    loader.hero_picture(url, fit)
                });
            nav.set_logo(logo);
        }
        self.advance_intro(&app, werk_app::clock::now());
    }

    fn advance_intro(&mut self, app: &App, now: Instant) {
        let start = app.global::<Start>();
        match self.intro {
            Intro::Playing { since, brief } => {
                let ready = self.stack.last().is_none_or(|e| e.view.ready());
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

    /// Starts over for a session, or for none.
    fn enter(&mut self, session: Option<Session>) {
        let client = self.loader.client();
        let (client, root) = match &session {
            Some(s) => (
                client.at(s.base.clone()).signed_in(&s.token, &s.user_id),
                Route::Home,
            ),
            None => (client.at(String::new()), Route::Servers),
        };
        self.loader = self.loader.with_client(client);
        self.pictures.abandon();
        self.account = session.map(|s| s.name).unwrap_or_default();
        self.server_logo = None;
        let signed_in = root == Route::Home;
        self.nav.reset(root);
        self.stack.clear();
        self.dress();
        self.listen(signed_in);
        self.live_tv = false;
        if signed_in {
            self.refresh_account();
        }
        self.stale_home = false;
        self.reconcile();
        if signed_in {
            let user = self.loader.client().user();
            let page = "aiostreams-web-interface-start-page";
            let start = match crate::settings::get(self.loader.store(), &user, page).as_str() {
                "discover" => Some(Route::Discover { view_id: None }),
                "livetv" => Some(Route::Live),
                "favourites" => Some(Route::Favourites),
                _ => None,
            };
            if let Some(start) = start {
                self.nav.go(start);
                self.reconcile();
            }
        }
    }

    fn toast(&mut self, text: String) {
        let Some(app) = self.app.upgrade() else {
            return;
        };
        app.global::<Router>()
            .set_toast(werk_core::i18n::current::tr(&text).into());
        let weak = app.as_weak();
        self.toast.start(TimerMode::SingleShot, TOAST, move || {
            if let Some(app) = weak.upgrade() {
                app.global::<Router>().set_toast(Default::default());
            }
        });
    }

    /// What the host does with an action the app can't carry out. It waits
    /// for [`Shell::flush`]: the host may answer at once, back into the shell.
    fn act(&mut self, action: Action) {
        if self.host.is_some() {
            self.outbox.push_back(action);
        }
    }

    fn sound(&mut self, sound: Sound) {
        if self.sounds {
            self.act(Action::Sound(sound));
        }
    }

    /// Carries out what the watch party asks.
    fn party(&mut self, effects: Vec<party::Effect>) {
        for effect in effects {
            match effect {
                party::Effect::Toast(text) => self.toast(text),
                party::Effect::Find {
                    playlist_item_id,
                    item,
                    binge_group,
                } => {
                    let client = self.loader.client().clone();
                    self.loader
                        .message(party::lookup(client, playlist_item_id, item, binge_group));
                }
                party::Effect::Close(item_id) => {
                    let watching = matches!(
                        self.nav.current(),
                        Route::Play { item_id: on, .. } if *on == item_id
                    );
                    if watching {
                        self.perform(Action::Back);
                    }
                }
            }
        }
    }

    /// Plays for everyone, when the TV is in a party, instead of here.
    fn play_for_party(&mut self, item_id: &str, version: Option<String>, start_ms: i64) -> bool {
        if !party::live() || party::bound(item_id).is_some() {
            return false;
        }
        let client = self.loader.client().clone();
        let id = item_id.to_owned();
        self.loader.message(async move {
            let items = party::items_for(client, id, version).await;
            Msg::PartyPlay { items, start_ms }
        });
        true
    }

    /// Carries out what a page asked.
    fn perform(&mut self, action: Action) {
        // Live TV opens as it was left: the list, or the guide.
        let guide = || {
            let user = self.loader.client().user();
            crate::settings::get(self.loader.store(), &user, crate::pages::guide::VIEW_KEY)
                == "guide"
        };
        let action = match action {
            Action::Open(Route::Live) if guide() => Action::Open(Route::Guide),
            Action::Switch(Route::Live) if guide() => Action::Switch(Route::Guide),
            other => other,
        };
        if let Action::Open(Route::Play {
            item_id,
            start_ms,
            version,
        })
        | Action::Replace(Route::Play {
            item_id,
            start_ms,
            version,
        }) = &action
            && self.play_for_party(item_id, version.clone(), start_ms.unwrap_or(0))
        {
            // A picker that asked gives way.
            if matches!(action, Action::Replace(_)) {
                self.perform(Action::Back);
            }
            return;
        }
        match action {
            Action::Open(route) => {
                self.sound(Sound::Confirm);
                self.nav.go(route);
                self.reconcile();
            }
            Action::Switch(route) => {
                self.sound(Sound::Confirm);
                self.nav.reset(Route::Home);
                self.nav.go(route);
                self.reconcile();
            }
            Action::Replace(route) => {
                self.nav.back();
                self.nav.go(route);
                // The same route again still starts over.
                self.drop_entries(self.stack.len().saturating_sub(1));
                self.reconcile();
            }
            Action::SignedIn {
                base,
                token,
                user_id,
                name,
            } => {
                let session = Session {
                    base,
                    token,
                    user_id,
                    name,
                };
                session::keep(self.loader.store(), Some(&session));
                self.enter(Some(session));
            }
            Action::SignOut => {
                party::leave();
                // The server forgets the token too.
                let client = self.loader.client().clone();
                self.loader.runtime().spawn(async move {
                    let path = "/Sessions/Logout";
                    let _ = client
                        .post::<serde_json::Value>(path, &serde_json::Value::Null)
                        .await;
                });
                // Nothing of theirs stays on the TV.
                werk_core::sports::direct::clear_cache();
                let _ = self
                    .loader
                    .store()
                    .remove_scope(&self.loader.client().user());
                session::keep(self.loader.store(), None);
                self.enter(None);
            }
            Action::Toast(text) => self.toast(text),
            Action::Back => match self.nav.back() {
                BackOutcome::ClosedModal => {}
                BackOutcome::Popped => {
                    self.sound(Sound::Back);
                    self.reconcile();
                }
                BackOutcome::Exit => {
                    self.exit_prompt = Some(false);
                    if let Some(app) = self.app.upgrade() {
                        let router = app.global::<Router>();
                        router.set_exit_open(true);
                        router.set_exit_confirm(false);
                    }
                }
            },
            Action::EditText { field, value, kind } => {
                self.sound(Sound::Confirm);
                let token = self.stack.last().map_or(0, |e| e.token);
                self.editing = Some(Editing {
                    token,
                    field,
                    buffer: value.clone(),
                });
                if self.host_keyboard {
                    self.act(Action::EditText { field, value, kind });
                } else {
                    self.text_event(TextEvent::Changed(value));
                }
            }
            Action::Player(command) => self.command(command),
            Action::Play { item, resume } => {
                self.sound(Sound::Confirm);
                let kept = item
                    .user_data
                    .as_ref()
                    .and_then(|d| d.playback_position_ticks);
                let start = if resume {
                    werk_core::format::ticks_to_ms(kept)
                } else {
                    0
                };
                if self.play_for_party(&item.id, None, start) {
                    return;
                }
                self.nav.go(Route::Play {
                    item_id: item.id.clone(),
                    start_ms: (!resume).then_some(0),
                    version: None,
                });
                self.reconcile();
            }
            Action::ItemMenu(_) => {
                self.sound(Sound::Confirm);
                self.act(action);
            }
            other => self.act(other),
        }
    }

    /// Tells the page that asked for the field what became of it.
    fn text_event(&mut self, event: TextEvent) {
        let Some(editing) = &self.editing else {
            return;
        };
        let (token, field) = (editing.token, editing.field);
        if !matches!(event, TextEvent::Changed(_)) {
            self.editing = None;
        }
        if let Some(index) = self.stack.iter().position(|e| e.token == token) {
            self.with_entry(index, |view, cx| view.text(cx, field, event));
        }
    }

    fn input(&mut self, input: Input, now: Instant) {
        let top = self.top();
        let before = self.stack.get(top).map_or(0, |e| e.view.focus_mark());
        let action = self
            .with_entry(top, |view, cx| view.input(cx, input, now))
            .flatten();
        let after = self.stack.get(top).map_or(0, |e| e.view.focus_mark());
        if before != after {
            self.sound(Sound::Focus);
        }
        if let Some(action) = action {
            self.perform(action);
        }
    }

    fn receive(&mut self, msg: Msg) {
        let Some(msg) = self.loader.ours(msg) else {
            return;
        };
        match msg {
            Msg::Picture { url, picture } => self.pictures.put(url, picture),
            Msg::Synced(live) => {
                if let Some(live) = live {
                    self.live_tv = live;
                }
                self.dress();
            }
            Msg::Expired => self.perform(Action::SignOut),
            Msg::Dropped(url) => self.pictures.forget(&url),
            Msg::Server(server) => {
                // The server sends its own logo when the configuration has
                // none; that one is AIOStreams', not Werk's.
                self.server_logo = server.logo.filter(|l| !l.ends_with("/logo.png"));
            }
            Msg::Account(name) => self.account = name,
            Msg::AskWho => self.perform(Action::Open(Route::Who)),
            Msg::Party(wire) => {
                let store = self.loader.store();
                let user = self.loader.client().user();
                let on = |key| crate::settings::get(store, &user, key) != "false";
                let effects = party::wire(wire, on("partyMessages"), on("partyReactions"));
                self.party(effects);
            }
            Msg::PartyFound {
                playlist_item_id,
                found,
            } => {
                let (effects, open) = party::found(&playlist_item_id, found);
                self.party(effects);
                if let Some((item_id, version, start_ms)) = open {
                    let route = Route::Play {
                        item_id,
                        start_ms: Some(start_ms),
                        version: Some(version),
                    };
                    // The party opens over itself and the player alike.
                    let over =
                        matches!(self.nav.current(), Route::Play { .. } | Route::Party { .. });
                    self.perform(if over {
                        Action::Replace(route)
                    } else {
                        Action::Open(route)
                    });
                }
            }
            Msg::Remote(Remote::Show(id)) => self.perform(Action::Open(Route::Item { id })),
            Msg::Remote(Remote::Play {
                item_id,
                start_ms,
                source,
            }) => {
                let route = Route::Play {
                    item_id,
                    start_ms,
                    version: source,
                };
                // One player at a time.
                let playing = matches!(self.nav.current(), Route::Play { .. });
                self.perform(if playing {
                    Action::Replace(route)
                } else {
                    Action::Open(route)
                });
            }
            Msg::PartyPlay { items, start_ms } => party::play(&items, start_ms),
            Msg::Page { token, data } => {
                if let Some(index) = self.stack.iter().position(|e| e.token == token) {
                    self.with_entry(index, |view, cx| view.data(cx, data));
                }
            }
            other => {
                let mut msg = Some(other);
                for index in (0..self.stack.len()).rev() {
                    let Some(held) = msg.take() else {
                        break;
                    };
                    msg = self
                        .with_entry(index, |view, cx| view.message(cx, held))
                        .flatten();
                }
            }
        }
    }

    /// Puts the art of where one is behind the page, once it has been the
    /// same for a moment.
    fn wash(&mut self, app: &App) {
        let view = self.stack.last().map(|e| &e.view);
        let page = view.map(|v| art_page(v.route())).unwrap_or_default();
        let user = self.loader.client().user();
        let wanted = crate::settings::get(self.loader.store(), &user, "artBackground");
        if !washed(&wanted, page) {
            self.art.due = None;
            app.global::<crate::Wash>().set_image(Default::default());
            return;
        }
        // A page without art keeps the last.
        let now = werk_app::clock::now();
        if let Some(url) = view.and_then(|v| v.art())
            && self.art.next.as_ref() != Some(&url)
        {
            self.art.next = Some(url);
            self.art.due = Some(now + ART_REST);
        }
        if self.art.shown.is_none() || self.art.due.is_some_and(|at| at <= now) {
            self.art.due = None;
            self.art.shown.clone_from(&self.art.next);
        }
        // Not the card's own picture: the wash is kept under a name of its own.
        let url = self.art.shown.as_ref().map(|url| format!("{url}#wash"));
        let loader = &self.loader;
        let image = self
            .pictures
            .get(url, Fit::Wash, |url, fit| loader.picture(url, fit));
        // The last wash stays until the next has arrived.
        let Some(pixels) = image.to_rgba8().filter(|p| p.width() > 0) else {
            return;
        };
        let ui = app.global::<crate::Wash>();
        ui.set_tint(foot(&pixels));
        ui.set_image(image);
    }

    fn deadline(&self) -> Option<Instant> {
        let intro = match self.intro {
            Intro::Playing {
                since,
                brief: false,
            } if werk_app::clock::now() < since + INTRO => Some(since + INTRO),
            Intro::Leaving { until } => Some(until),
            _ => None,
        };
        [
            self.stack.last().and_then(|e| e.view.deadline()),
            self.art.due,
            self.keys.deadline(),
            intro,
        ]
        .into_iter()
        .flatten()
        .min()
    }

    fn set_tier(&mut self, tier: Tier) {
        self.tier = tier;
        if let Some(app) = self.app.upgrade() {
            app.global::<Perf>().set_light(tier.is_light());
        }
    }

    /// What measuring the frames found.
    fn judged(&mut self, verdict: Verdict) {
        let store = self.loader.store().clone();
        let now = jiff::Timestamp::now().as_millisecond();
        match verdict {
            Verdict::Slow { lost_ms } => {
                self.set_tier(Tier::Light);
                let previous = store
                    .get_setting("app", TIER_KEY)
                    .ok()
                    .flatten()
                    .and_then(|text| TierRecord::parse(&text));
                let record = perf::record_slow_session(previous.as_ref(), VERSION, lost_ms, now);
                let _ = store.set_setting("app", TIER_KEY, &record.encode(), now / 1000);
            }
            // A run that holds its frame rate clears the record.
            Verdict::Steady => {
                let _ = store.set_setting("app", TIER_KEY, "", now / 1000);
            }
        }
    }
}

/// The art behind the pages: what is up, and what is about to be.
#[derive(Default)]
struct Art {
    shown: Option<String>,
    next: Option<String>,
    due: Option<Instant>,
}

const ART_REST: Duration = Duration::from_millis(500);

/// Which of the web app's three kinds of page this is, for the wash; nothing
/// while something plays.
fn art_page(route: &Route) -> &'static str {
    match route {
        Route::Play { .. } | Route::Trailer { .. } | Route::PlayLink { .. } => "",
        Route::Item { .. } => "item",
        Route::Home
        | Route::Library { .. }
        | Route::Discover { .. }
        | Route::Search
        | Route::Favourites
        | Route::Person { .. }
        | Route::Live => "browse",
        _ => "other",
    }
}

/// Whether the setting, "1" for every page, asks for the wash on this one.
fn washed(setting: &str, page: &str) -> bool {
    !page.is_empty() && (matches!(setting, "" | "1") || setting.split(',').any(|p| p == page))
}

/// The colour along a picture's bottom edge.
fn foot(pixels: &slint::SharedPixelBuffer<slint::Rgba8Pixel>) -> slint::Color {
    let row = pixels.width() as usize;
    let all = pixels.as_slice();
    let edge = all.get(all.len().saturating_sub(row * 4)..).unwrap_or(all);
    let mean = |channel: fn(&slint::Rgba8Pixel) -> u8| {
        let sum: u32 = edge.iter().map(|p| u32::from(channel(p))).sum();
        (sum / edge.len().max(1) as u32) as u8
    };
    slint::Color::from_rgb_u8(mean(|p| p.r), mean(|p| p.g), mean(|p| p.b))
}

/// How often a reminder is looked for.
const REMINDER_CHECK: Duration = Duration::from_secs(15);
/// Where the measured tier is kept.
const TIER_KEY: &str = "tier-record";
const VERSION: &str = env!("CARGO_PKG_VERSION");

/// What home's "Live now" row is made of, by the settings.
pub(crate) fn live_row(store: &werk_storage::WerkStorage, user: &str) -> LiveRow {
    let get = |key| crate::settings::get(store, user, key);
    let list = |key| crate::settings::list(store, user, key);
    let mut recent = get(crate::pages::groups::RECENT_KEY)
        .split(',')
        .filter(|id| !id.is_empty())
        .map(str::to_owned)
        .collect::<Vec<_>>();
    let channels = get("liveTv") == "home";
    let sports = get("sports") == "home";
    recent.truncate(if channels { 12 } else { 0 });
    LiveRow {
        channels,
        sports,
        leagues: list("sportsLeagues").join(","),
        teams: list("sportsTeams"),
        recent,
    }
}

#[derive(Clone)]
pub struct Shell {
    state: Rc<RefCell<State>>,
    timer: Rc<Timer>,
    reminders: Rc<Timer>,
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
        let now = jiff::Timestamp::now().as_millisecond();
        let record = loader
            .store()
            .get_setting("app", TIER_KEY)
            .ok()
            .flatten()
            .and_then(|text| TierRecord::parse(&text));
        let tier = perf::measured_tier(record.as_ref(), VERSION, now);
        app.global::<Perf>().set_light(tier.is_light());
        let origin = werk_app::clock::now();
        let state = State {
            app: app.as_weak(),
            keys: KeyTracker::default(),
            prefs,
            ratio,
            pictures: Pictures::default(),
            art: Art::default(),
            nav: Nav::new(if loader.client().token.is_some() {
                Route::Home
            } else {
                Route::Servers
            }),
            loader,
            stack: Vec::new(),
            next_token: 0,
            account: String::new(),
            server_logo: None,
            live_tv: false,
            intro: Intro::Playing { since, brief },
            host: None,
            host_keyboard: false,
            editing: None,
            sounds: true,
            stale_home: false,
            remote: None,
            redrawing: false,
            exit_prompt: None,
            outbox: VecDeque::new(),
            flushing: false,
            hero: String::new(),
            tier,
            forced_tier: None,
            pace: Pace::new(0.0),
            origin,
            fade: Rc::new(Timer::default()),
            toast: Rc::new(Timer::default()),
        };
        Shell {
            state: Rc::new(RefCell::new(state)),
            timer: Rc::new(Timer::default()),
            reminders: Rc::new(Timer::default()),
        }
    }

    /// What the host's player saw, for the page on top.
    pub fn player_event(&self, event: werk_media::Event) {
        {
            let mut state = self.state.borrow_mut();
            let top = state.top();
            state.with_entry(top, |view, cx| view.player(cx, event));
            state.sync();
        }
        self.arm();
    }

    /// `host` is called once the shell is free, so it may call back into it.
    pub fn on_action(&self, host: impl Fn(&Action) + 'static) {
        self.state.borrow_mut().host = Some(Rc::new(host));
    }

    /// The host has a keyboard of its own, which answers with `text_entered`.
    pub fn set_host_keyboard(&self, present: bool) {
        self.state.borrow_mut().host_keyboard = present;
    }

    /// Whether the sounds of focus, Select and Back are made.
    pub fn set_sounds(&self, on: bool) {
        self.state.borrow_mut().sounds = on;
    }

    /// Chooses the effects tier by hand, or measures again with `None`.
    pub fn force_tier(&self, tier: Option<Tier>) {
        let mut state = self.state.borrow_mut();
        state.forced_tier = tier;
        if let Some(tier) = tier {
            state.pace.stop();
            state.set_tier(tier);
        }
    }

    pub fn tier(&self) -> Tier {
        self.state.borrow().tier
    }

    /// Forgets held keys, as when the app leaves the screen.
    /// Back in front: the account may have changed elsewhere.
    pub fn resumed(&self) {
        let state = self.state.borrow();
        if !state.loader.client().user().is_empty() {
            state.refresh_account();
        }
    }

    pub fn release_keys(&self) {
        self.state.borrow_mut().keys.reset();
    }

    /// Pauses measuring the frames while the TV's own player is working.
    pub fn set_pace_suspended(&self, suspended: bool) {
        self.state.borrow_mut().pace.set_suspended(suspended);
    }

    /// Asks about a programme that is starting. Over the player it only says
    /// so, and the picture goes on.
    pub fn remind(&self, now_ms: i64) {
        {
            let mut state = self.state.borrow_mut();
            let user = state.loader.client().user();
            let Some(due) = crate::reminders::due(state.loader.store(), &user, now_ms) else {
                return;
            };
            let playing = match state.nav.current() {
                Route::Play { item_id, .. } => Some(item_id.clone()),
                _ => None,
            };
            match playing {
                Some(on) if on == due.channel_id => return,
                Some(_) if due.channel.is_empty() => {
                    state.toast(format!("{} is kicking off", due.title));
                }
                Some(_) => state.toast(format!("{} is starting on {}", due.title, due.channel)),
                None => state.perform(Action::Open(Route::Reminder {
                    channel_id: due.channel_id,
                    title: due.title,
                    channel: due.channel,
                })),
            }
            state.sync();
        }
        self.arm();
    }

    pub fn start(&self) {
        let shell = self.clone();
        self.reminders
            .start(TimerMode::Repeated, REMINDER_CHECK, move || {
                shell.remind(jiff::Timestamp::now().as_millisecond());
            });
        {
            let mut state = self.state.borrow_mut();
            let signed_in = state.loader.client().token.is_some();
            // The kept look and settings, before the first page is built.
            state.dress();
            state.stale_home = false;
            state.listen(signed_in);
            let user = state.loader.client().user();
            if signed_in
                && crate::settings::on(
                    state.loader.store(),
                    &user,
                    "aiostreams-web-account-ask-who",
                )
            {
                state.loader.ask_who();
            }
            state.reconcile();
            state.sync();
        }
        self.arm();
    }

    pub fn key_down(&self, key: Key) {
        {
            let mut state = self.state.borrow_mut();
            let now = werk_app::clock::now();
            let at = state.ms(now);
            state.pace.note_key(at);
            // A key during the start motion only skips it.
            if !matches!(state.intro, Intro::Gone) {
                if let (Intro::Playing { .. }, Some(app)) = (&state.intro, state.app.upgrade()) {
                    state.leave_intro(&app, true, now);
                }
                drop(state);
                self.arm();
                return;
            }
            // The exit confirmation dialog intercepts remote keys while open.
            if let Some(confirm) = state.exit_prompt {
                match key {
                    Key::Left => {
                        state.exit_prompt = Some(false);
                        state.sound(Sound::Focus);
                    }
                    Key::Right => {
                        state.exit_prompt = Some(true);
                        state.sound(Sound::Focus);
                    }
                    Key::Back | Key::Exit => {
                        state.exit_prompt = None;
                        state.sound(Sound::Back);
                    }
                    Key::Select => {
                        state.exit_prompt = None;
                        if confirm {
                            state.act(Action::Exit);
                        } else {
                            state.sound(Sound::Back);
                        }
                    }
                    _ => {}
                }
                if let Some(app) = state.app.upgrade() {
                    let router = app.global::<crate::Router>();
                    router.set_exit_open(state.exit_prompt.is_some());
                    router.set_exit_confirm(state.exit_prompt == Some(true));
                }
                drop(state);
                self.arm();
                return;
            }
            if key == Key::Select
                && let Some(app) = state.app.upgrade()
            {
                app.global::<crate::Router>().set_pressed(true);
            }
            // The host's keyboard is up and takes the keys.
            if state.editing.is_some() && state.host_keyboard {
                return;
            }
            // Consistent TV exit confirmation dialog across all screens (including Player).
            if key == Key::Exit {
                state.exit_prompt = Some(false);
                state.sound(Sound::Back);
                if let Some(app) = state.app.upgrade() {
                    let router = app.global::<crate::Router>();
                    router.set_exit_open(true);
                    router.set_exit_confirm(false);
                }
                drop(state);
                self.arm();
                return;
            }
            // Dedicated remote Guide button jumps to the EPG Guide when signed in.
            if key == Key::Guide && state.editing.is_none() && state.loader.client().token.is_some()
            {
                state.perform(Action::Switch(Route::Guide));
                state.sync();
                drop(state);
                self.arm();
                return;
            }
            let top = state.top();
            let holdable = state.stack.get(top).is_some_and(|e| e.view.holdable(key));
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
            if key == Key::Select
                && let Some(app) = state.app.upgrade()
            {
                app.global::<crate::Router>().set_pressed(false);
            }
            if let Some(input) = state.keys.up(key) {
                state.input(input, werk_app::clock::now());
                state.sync();
            }
        }
        self.arm();
    }

    /// A key as a keyboard types it: while the app is editing a field the
    /// characters go into it, and otherwise it is a remote key.
    pub fn raw_key(&self, text: &str, down: bool) {
        use slint::platform::Key as K;
        let editing = {
            let state = self.state.borrow();
            state.editing.is_some() && !state.host_keyboard
        };
        if !editing {
            if let Some(key) = key_from_text(text) {
                if down {
                    self.key_down(key);
                } else {
                    self.key_up(key);
                }
            }
            return;
        }
        if !down {
            return;
        }
        let is = |key: K| SharedString::from(key).as_str() == text;
        let mut state = self.state.borrow_mut();
        if is(K::Return) {
            let buffer = state.editing.as_ref().map(|e| e.buffer.clone());
            if let Some(buffer) = buffer {
                state.text_event(TextEvent::Entered(buffer));
            }
        } else if is(K::Escape) {
            state.text_event(TextEvent::Cancelled);
        } else {
            let Some(editing) = state.editing.as_mut() else {
                return;
            };
            if is(K::Backspace) {
                editing.buffer.pop();
            } else if text.chars().all(|c| !c.is_control()) && !text.is_empty() {
                editing.buffer.push_str(text);
            } else {
                return;
            }
            let buffer = editing.buffer.clone();
            state.text_event(TextEvent::Changed(buffer));
        }
        state.sync();
        drop(state);
        self.arm();
    }

    /// The host's keyboard closed with this text, or the preview's script
    /// types it.
    pub fn text_entered(&self, text: String) {
        {
            let mut state = self.state.borrow_mut();
            state.text_event(TextEvent::Entered(text));
            state.sync();
        }
        self.arm();
    }

    /// A message from the loader.
    pub fn receive(&self, msg: Msg) {
        {
            let mut state = self.state.borrow_mut();
            let picture = matches!(&msg, Msg::Of(_, m) if matches!(**m, Msg::Picture { .. }));
            state.receive(msg);
            // Pictures come in bursts: one redraw for all that land in a frame.
            if picture {
                if !std::mem::replace(&mut state.redrawing, true) {
                    let shell = self.clone();
                    Timer::single_shot(FRAME, move || {
                        let mut state = shell.state.borrow_mut();
                        state.redrawing = false;
                        state.sync();
                        drop(state);
                        shell.arm();
                    });
                }
                return;
            }
            state.sync();
        }
        self.arm();
    }

    /// A frame was drawn. A TV that loses too much of its frames after key
    /// presses is moved to the light tier.
    pub fn frame_drawn(&self, now: Instant) {
        let Ok(mut state) = self.state.try_borrow_mut() else {
            return;
        };
        let at = state.ms(now);
        if let Some(verdict) = state.pace.frame(at) {
            state.judged(verdict);
        }
    }

    #[cfg(test)]
    pub(crate) fn loader(&self) -> Loader {
        self.state.borrow().loader.clone()
    }

    /// The kind of page on top, for the log: never which title or channel.
    pub fn screen_name(&self) -> String {
        let Ok(state) = self.state.try_borrow() else {
            return String::new();
        };
        state.stack.last().map_or_else(String::new, |e| {
            let route = format!("{:?}", e.view.route());
            let kind = route.split(|c: char| !c.is_alphanumeric()).next();
            kind.unwrap_or_default().to_owned()
        })
    }

    /// Drawing stopped because nothing moves.
    pub fn drawing_idle(&self) {
        let Ok(mut state) = self.state.try_borrow_mut() else {
            return;
        };
        if let Some(verdict) = state.pace.idle() {
            state.judged(verdict);
        }
    }

    /// Tells the host what was asked of it, with the shell not borrowed. A
    /// call made from inside the host leaves its own for this loop.
    fn flush(&self) {
        if std::mem::replace(&mut self.state.borrow_mut().flushing, true) {
            return;
        }
        loop {
            let (host, action) = {
                let mut state = self.state.borrow_mut();
                (state.host.clone(), state.outbox.pop_front())
            };
            let (Some(host), Some(action)) = (host, action) else {
                break;
            };
            host(&action);
        }
        self.state.borrow_mut().flushing = false;
    }

    /// Hands the host its work and wakes for the next held key or hero change.
    fn arm(&self) {
        self.flush();
        let Some(at) = self.state.borrow().deadline() else {
            return;
        };
        let shell = self.clone();
        let wait = at.saturating_duration_since(werk_app::clock::now()) + Duration::from_millis(1);
        self.timer.start(TimerMode::SingleShot, wait, move || {
            {
                let mut state = shell.state.borrow_mut();
                let now = werk_app::clock::now();
                if let Some(input) = state.keys.tick(now) {
                    state.input(input, now);
                }
                let top = state.top();
                if let Some(entry) = state.stack.get_mut(top) {
                    entry.view.tick(now);
                }
                state.with_entry(top, |view, cx| view.timed(cx, now));
                state.sync();
            }
            shell.arm();
        });
    }
}

#[cfg(test)]
mod tests;
