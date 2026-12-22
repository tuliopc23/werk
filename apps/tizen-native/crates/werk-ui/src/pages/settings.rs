//! Settings: the sections down the left, the chosen one's rows beside them.
//! The keys, choices and defaults are the web app's, as its TV mode shows
//! them.

use serde_json::Value;
use werk_app::action::{Action, TextKind};
use werk_app::diagnose::{self, Server, Speed, State};
use werk_app::load::Loader;
use werk_app::route::Route;
use werk_app::screen::{Block, Button, Line, Screen, Tail};
use werk_core::home::layout::{self, Change};
use werk_core::home::{Prefs, RowSource, RowSpec, ServerInfo, rows as home_rows};
use werk_core::i18n::current::{tr, trn, trp};
use werk_core::jellyfin::Item;
use werk_storage::CacheCategory;

use crate::languages::LANGUAGES;
use crate::pages::block::{Cx, Page};
use crate::settings;

/// Where a row's value is kept.
#[derive(Clone, Copy, PartialEq)]
enum At {
    /// The web app's setting of this key.
    Key(&'static str),
    /// A field of the account's configuration on the server.
    Server(&'static str),
}

enum Row {
    Heading(&'static str),
    Toggle(At, &'static str, &'static str),
    /// One of the options.
    Choice(At, &'static str, &'static str, Options),
    /// Any number of them, in the order chosen.
    Many(At, &'static str, &'static str, Options),
    Action(&'static str, &'static str, String),
    /// A home row, by name and id, and whether it shows.
    Arrange(String, String, &'static str),
    Info(&'static str, String),
}

type Options = Vec<(String, String)>;

/// The languages the app has, the system's first.
fn ui_languages() -> Options {
    let all = werk_core::i18n::current::LANGUAGES;
    options(
        &std::iter::once(("auto", "Automatic"))
            .chain(all)
            .collect::<Vec<_>>(),
    )
}

fn options(all: &[(&str, &str)]) -> Options {
    all.iter()
        .map(|(value, label)| ((*value).to_owned(), (*label).to_owned()))
        .collect()
}

fn languages(first: &[(&str, &str)]) -> Options {
    let mut all = options(first);
    all.extend(
        LANGUAGES
            .iter()
            .map(|(code, _, name)| ((*code).to_owned(), (*name).to_owned())),
    );
    all
}

fn seconds(all: &[u32]) -> Options {
    all.iter()
        .map(|s| {
            let label = match s {
                0..60 => format!("{s} seconds"),
                60 => "1 minute".to_owned(),
                s if s % 60 == 0 => format!("{} minutes", s / 60),
                s => format!("{s} seconds"),
            };
            (s.to_string(), label)
        })
        .collect()
}

const SECTIONS: [(&str, &str); 13] = [
    ("playback", "Playback"),
    ("player", "Player"),
    ("audio", "Audio"),
    ("subtitles", "Subtitles"),
    ("home", "Home"),
    ("live", "Live and sports"),
    ("browsing", "Posters and titles"),
    ("interface", "Interface"),
    ("theme", "Theme"),
    ("account", "Account"),
    ("cache", "Cache"),
    ("diagnostics", "TV diagnostics"),
    ("about", "About"),
];

const COMPETITIONS: [(&str, &str); 30] = [
    ("soccer/eng.1", "Premier League"),
    ("soccer/uefa.champions", "Champions League"),
    ("soccer/esp.1", "La Liga"),
    ("soccer/ita.1", "Serie A"),
    ("soccer/ger.1", "Bundesliga"),
    ("soccer/fra.1", "Ligue 1"),
    ("soccer/bra.1", "Brasileirão"),
    ("soccer/conmebol.libertadores", "Libertadores"),
    ("basketball/nba", "NBA"),
    ("racing/f1", "Formula 1"),
    ("mma/ufc", "UFC"),
    ("soccer/uefa.europa", "Europa League"),
    ("soccer/uefa.europa.conf", "Conference League"),
    ("soccer/eng.fa", "FA Cup"),
    ("soccer/eng.league_cup", "League Cup"),
    ("soccer/esp.copa_del_rey", "Copa del Rey"),
    ("soccer/bra.copa_do_brazil", "Copa do Brasil"),
    ("soccer/por.1", "Liga Portugal"),
    ("soccer/ned.1", "Eredivisie"),
    ("soccer/arg.1", "Liga Argentina"),
    ("soccer/usa.1", "MLS"),
    ("soccer/mex.1", "Liga MX"),
    ("soccer/fifa.world", "World Cup"),
    ("soccer/uefa.euro", "Euro"),
    ("soccer/conmebol.america", "Copa América"),
    ("football/nfl", "NFL"),
    ("hockey/nhl", "NHL"),
    ("baseball/mlb", "MLB"),
    ("tennis/atp", "ATP Tour"),
    ("tennis/wta", "WTA Tour"),
];

/// The web app's colour presets: name, accent, dark background.
pub const PRESETS: [(&str, u32, u32); 9] = [
    ("Werk", 0xe64415, 0x141413),
    ("Midnight", 0x5649bb, 0x000000),
    ("Deep purple", 0x8659c9, 0x0a050d),
    ("Desert", 0xc08b57, 0x090e11),
    ("Pink", 0xbb5889, 0x0f060c),
    ("Sun", 0xc17e21, 0x0b0803),
    ("Crimson", 0x8c1d1d, 0x0c0d10),
    ("Rainforest", 0x1d975a, 0x050d0c),
    ("Ocean", 0x1a72a8, 0x050a0d),
];

/// What a party's reactions can be picked from.
const REACTIONS: [&str; 12] = [
    "👍", "😂", "😮", "😢", "❤️", "🔥", "👏", "🎉", "🤔", "😱", "👎", "🙏",
];

const ON_UNLESS_OFF: [&str; 4] = [
    "PlayDefaultAudioTrack",
    "RememberAudioSelections",
    "RememberSubtitleSelections",
    "ListPreferredSubtitlesOnly",
];

/// Another profile's settings, or everyone's, being changed.
#[derive(Debug, Clone, PartialEq)]
struct Target {
    id: String,
    everyone: bool,
}

pub struct SettingsPage {
    section: &'static str,
    /// Whose settings these are; none for the signed-in profile.
    target: Option<Target>,
    /// Who can be picked, by id and name. Only the owner has any.
    whose: Vec<(String, String)>,
    everyone: String,
    /// The server keeps this account from changing its configuration.
    locked: bool,
    /// What the server says it can do, which decides some home rows.
    server: ServerInfo,
    /// The account's configuration on the server, once it has come.
    configuration: Option<Value>,
    /// Whether the account may have the server convert video.
    converts: bool,
    /// Whether the server has live TV.
    live: bool,
    /// Whether there is someone else to watch as.
    several: bool,
    /// Whether other devices can sign in with a code.
    quick: bool,
    /// The server's libraries, for arranging the home rows.
    views: Vec<Item>,
    /// The row whose choices are listed in place of the section.
    picking: Option<usize>,
    out: Option<Action>,
    /// "Why won't it play?", while it is up: what has been measured so far.
    check: Option<(Server, Speed)>,
}

impl SettingsPage {
    pub fn new(section: Option<&str>) -> Self {
        SettingsPage {
            server: ServerInfo::default(),
            target: None,
            whose: Vec::new(),
            everyone: String::new(),
            locked: false,
            section: SECTIONS
                .iter()
                .find(|(id, _)| Some(*id) == section)
                .map_or(SECTIONS[0].0, |s| s.0),
            configuration: None,
            converts: true,
            live: true,
            several: false,
            quick: true,
            views: Vec::new(),
            picking: None,
            out: None,
            check: None,
        }
    }

    /// A stored setting of whoever is being changed.
    fn kept(&self, loader: &Loader, key: &str) -> String {
        match &self.target {
            Some(t) => settings::get_for(loader.store(), &t.id, t.everyone, key),
            None => settings::get(loader.store(), &loader.client().user(), key),
        }
    }

    /// The profiles that share the owner's history also share its settings.
    fn fetch_profiles(&mut self, cx: &mut Cx<Self>) {
        cx.get(
            "/AIOStreams/Activity",
            Vec::new(),
            |v| {
                let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
                v["users"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|u| u["historyOf"] == u["user"]["Id"])
                    .map(|u| (text(&u["user"]["Id"]), text(&u["user"]["Name"])))
                    .collect::<Vec<_>>()
            },
            |p, cx, found| {
                let me = cx.client().user();
                let mut others = found.unwrap_or_default();
                others.retain(|(id, _)| id != &me);
                if !others.is_empty() {
                    p.whose = [
                        (me, "You".to_owned()),
                        (p.everyone.clone(), "Everyone".into()),
                    ]
                    .into_iter()
                    .chain(others)
                    .collect();
                }
            },
        );
    }

    fn choose(&mut self, cx: &mut Cx<Self>, who: &str) {
        let me = cx.client().user();
        self.target = (who != me).then(|| Target {
            id: who.to_owned(),
            everyone: who == self.everyone,
        });
        self.configuration = None;
        self.picking = None;
        let path = self.target.as_ref().map_or_else(
            || "/Users/Me".to_owned(),
            |t| format!("/Users/{}/Configuration", t.id),
        );
        let own = self.target.is_none();
        let asked = self.target.clone();
        cx.get(
            path,
            Vec::new(),
            move |mut v| {
                if own { v["Configuration"].take() } else { v }
            },
            move |p, _, answer| {
                if p.target == asked {
                    p.configuration = answer.ok();
                }
            },
        );
        if let Some(t) = &self.target {
            let (client, store) = (cx.client().clone(), cx.loader.store().clone());
            cx.load(
                settings::pull_for(client, store, t.id.clone()),
                |_, _, ()| {},
            );
        }
    }

    fn value(&self, loader: &Loader, at: At) -> String {
        match at {
            At::Key(key) => self.kept(loader, key),
            At::Server(field) => match self.configuration.as_ref().map(|c| &c[field]) {
                Some(Value::String(s)) => s.clone(),
                Some(Value::Bool(b)) => b.to_string(),
                Some(Value::Array(all)) => all
                    .iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join(","),
                // These are on unless the account says otherwise.
                _ if ON_UNLESS_OFF.contains(&field) => "true".into(),
                _ => String::new(),
            },
        }
    }

    fn store(&mut self, cx: &mut Cx<Self>, at: At, value: String) {
        match at {
            At::Key(key) => {
                let client = cx.client().clone();
                let store = cx.loader.store().clone();
                if let Some(t) = self.target.clone() {
                    cx.load(
                        settings::save_for(client, store, t.id, t.everyone, key.to_owned(), value),
                        |_, _, ()| {},
                    );
                    return;
                }
                settings::set(&store, &client.user(), key, &value);
                // What is no longer to be kept goes at once.
                if value == "false"
                    && let Some(kept) = key.strip_prefix("aiostreams-web-cache")
                {
                    let _ = match CacheCategory::from_str_name(kept.trim_start_matches('-')) {
                        Some(category) => store.remove_category(category).map(drop),
                        None => store.remove_all_cache(),
                    };
                }
                cx.load(settings::save(client, store, key.to_owned()), |_, _, ()| {});
            }
            At::Server(field) => {
                if self.locked && self.target.is_none() {
                    self.out = Some(Action::Toast("The server did not save that.".into()));
                    return;
                }
                let path = self.target.as_ref().map_or_else(
                    || format!("/Users/Configuration?userId={}", cx.client().user()),
                    |t| format!("/Users/{}/Configuration", t.id),
                );
                let Some(configuration) = &mut self.configuration else {
                    return;
                };
                let list = || -> Vec<&str> { value.split(',').filter(|s| !s.is_empty()).collect() };
                // The single-language field follows the list's first.
                if let Some(one) = field.strip_suffix('s').filter(|f| f.ends_with("Language")) {
                    let first = list().first().copied().unwrap_or_default().to_owned();
                    configuration[format!("{one}Preference")] = first.into();
                }
                configuration[field] = match &configuration[field] {
                    Value::Array(_) => list().into(),
                    Value::Bool(_) => Value::Bool(value == "true"),
                    _ if ON_UNLESS_OFF.contains(&field) => Value::Bool(value == "true"),
                    _ => Value::String(value),
                };
                let body = configuration.clone();
                let client = cx.client().clone();
                cx.load(
                    async move {
                        let url = format!("{}{path}", client.base);
                        client
                            .http()
                            .post(url)
                            .header("Authorization", client.authorization())
                            .json(&body)
                            .send()
                            .await
                            .is_ok_and(|r| r.status().is_success())
                    },
                    |p, _, saved| {
                        if !saved {
                            p.out = Some(Action::Toast("The server did not save that.".into()));
                        }
                    },
                );
            }
        }
    }

    /// Every home row, the hidden ones too, in the user's order.
    fn home(&self, loader: &Loader) -> (Vec<RowSpec>, layout::Layout) {
        let user = loader.client().user();
        let raw = settings::get(loader.store(), &user, "homeRows");
        let prefs = Prefs {
            merge_next_up: settings::on(loader.store(), &user, "mergeNextUp"),
            // With no row marked hidden, all are offered.
            layout: raw.replace(",-", ",").trim_start_matches('-').to_owned(),
            featured: Vec::new(),
            live: crate::shell::live_row(loader.store(), &user),
            hide_scores: false,
        };
        (
            home_rows(&self.views, &self.server, &prefs),
            layout::parse(&raw),
        )
    }

    fn arrange(&mut self, cx: &mut Cx<Self>, id: &str, change: Change) {
        let (rows, now) = self.home(cx.loader);
        let ids: Vec<&str> = rows.iter().map(|r| r.id.as_str()).collect();
        let text = layout::changed(&ids, &now, id, change);
        let user = cx.client().user();
        settings::set(cx.loader.store(), &user, "homeRows", &text);
    }

    /// Whether the server keeps this list in the account's configuration.
    fn has_list(&self, field: &str) -> bool {
        self.configuration
            .as_ref()
            .is_some_and(|c| c[field].is_array())
    }

    /// The section's rows, less what the profile being changed can't hold.
    fn rows(&self, loader: &Loader) -> Vec<Row> {
        let mut rows = self.all_rows(loader);
        if let Some(t) = &self.target {
            rows.retain(|row| match row {
                Row::Toggle(at, ..) | Row::Choice(at, ..) | Row::Many(at, ..) => match at {
                    At::Server(_) => true,
                    At::Key(key) => settings::layered(key, t.everyone),
                },
                Row::Heading(_) => true,
                _ => false,
            });
        }
        rows
    }

    fn all_rows(&self, loader: &Loader) -> Vec<Row> {
        use At::{Key, Server};
        use Row::{Action as Do, Choice, Heading, Info, Many, Toggle};
        let segment = options(&[
            ("ask", "Show a skip button"),
            ("skip", "Skip automatically"),
            ("none", "Do nothing"),
        ]);
        let mut rows = match self.section {
            "playback" => {
                let kept = |key| settings::get(loader.store(), &loader.client().user(), key);
                let first = if kept("autoPlayFirst") == "true" {
                    "Play starts the first version, and resuming goes back to the version you were watching. Hold Play to choose instead."
                } else {
                    "Play lists the versions to choose from, but resuming goes back to the version you were watching. Hold Play to do the other: start the first version, or list them when resuming."
                };
                let prompt = match kept("nextPrompt").as_str() {
                    "credits" => "When the credits start, if they run to the end; otherwise a set time before the end.",
                    "end" => "A set time before the end.",
                    _ => "Episodes end without offering the next one.",
                };
                let marks = |key: &str| -> Value {
                    serde_json::from_str(&settings::get(loader.store(), &loader.client().user(), key))
                        .unwrap_or_default()
                };
                let count = |marks: &Value, list: &str| marks[list].as_array().map_or(0, Vec::len);
                let summary = |key: &str, own: &str, none: &str| {
                    let kept = marks(key);
                    let (mine, linked) = (count(&kept, own), count(&kept, "links"));
                    let mut said = Vec::new();
                    if mine > 0 {
                        said.push(if own == "badges" {
                            trp("# badge of your own", "count", mine as i64)
                        } else {
                            kept[own]
                                .as_array()
                                .into_iter()
                                .flatten()
                                .filter_map(|f| f["name"].as_str())
                                .collect::<Vec<_>>()
                                .join(", ")
                        });
                    }
                    if linked > 0 {
                        said.push(trp("# pack", "count", linked as i64));
                    }
                    let said = if said.is_empty() {
                        tr(none)
                    } else {
                        said.join(", ")
                    };
                    format!("{said} {}", tr("Change these on a phone, a computer or in a browser."))
                };
                vec![
                    Heading("Versions"),
                    Toggle(Key("autoPlayFirst"), "Auto-play the first version", first),
                    Toggle(
                        Key("preloadVersions"),
                        "Find versions when a title opens",
                        "Looks for versions as soon as a title's page opens, so Play and the version list don't wait. Each title you open is looked up, even if you don't play it.",
                    ),
                    Do(
                        "marks",
                        "Quick filters",
                        summary(
                            "quickFilters",
                            "filters",
                            "Pills above the version list that each apply a search you save, such as one for 4K versions.",
                        ),
                    ),
                    Do(
                        "marks",
                        "Badges",
                        summary(
                            "badges",
                            "badges",
                            "Small labels on each version for what it has, from packs you link or badges you make.",
                        ),
                    ),
                    Heading("Next episode"),
                    Toggle(
                        Server("EnableNextEpisodeAutoPlay"),
                        "Play it automatically",
                        "Counts down, then plays the next episode in the same kind of version. Off, the prompt waits for you.",
                    ),
                    Choice(
                        Key("stillWatching"),
                        "Ask if you are still watching",
                        "Pauses and asks before the next episode once this many have played in a row without a key, click or button press.",
                        options(&[
                            ("0", "Never"),
                            ("2", "After 2 episodes"),
                            ("3", "After 3 episodes"),
                            ("4", "After 4 episodes"),
                            ("5", "After 5 episodes"),
                            ("8", "After 8 episodes"),
                        ]),
                    ),
                    Toggle(
                        Key("nextFallbackFirst"),
                        "Play the first version when none matches",
                        "Otherwise the next episode's version list opens when none is like the one you watched.",
                    ),
                    Choice(
                        Key("nextPrompt"),
                        "Show the prompt",
                        prompt,
                        options(&[
                            ("credits", "When the credits start"),
                            ("end", "Before the end"),
                            ("off", "Never"),
                        ]),
                    ),
                    Choice(
                        Key("nextLead"),
                        "Before the end",
                        "Used when an episode has no credits marked.",
                        seconds(&[15, 30, 45, 60, 90, 120]),
                    ),
                    Choice(Key("nextCountdown"), "Countdown", "", seconds(&[5, 10, 15, 30])),
                    Choice(
                        Key("aiostreams-web-subtitle-hdr-brightness"),
                        "Brightness over HDR video",
                        "Many TVs show subtitles over HDR video far brighter than the picture, so TVs dim them by default.",
                        options(&[
                            ("100", "100%"),
                            ("90", "90%"),
                            ("80", "80%"),
                            ("70", "70%"),
                            ("60", "60%"),
                            ("50", "50%"),
                            ("40", "40%"),
                        ]),
                    ),
                    Toggle(
                        Key("subtitleOverrideStyled"),
                        "Apply to styled subtitles too",
                        "Styled subtitles, common in anime, keep their own fonts and colours unless this is on.",
                    ),
                    Choice(
                        Key("artBackground"),
                        "Background from artwork",
                        "The artwork of the title you're on, blurred and darkened, behind these pages.",
                        options(&[
                            ("1", "Every page"),
                            ("item,browse", "Title pages and browsing"),
                            ("item", "Title pages"),
                            ("none", "None"),
                        ]),
                    ),
                    Toggle(
                        Key("aiostreams-web-interface-card-previews"),
                        "Preview the card you rest on",
                        "A poster held on for a moment opens out to its details.",
                    ),
                    Toggle(
                        Key("skipFillers"),
                        "Skip filler episodes",
                        "Playing on and the next and previous buttons pass over episodes marked as filler. You can still play one yourself.",
                    ),
                    Toggle(
                        Key("skipRecaps"),
                        "Skip recap episodes",
                        "The same for episodes marked as a recap.",
                    ),
                    Heading("Skipping"),
                    Choice(Key("segmentIntro"), "Intros", "", segment.clone()),
                    Choice(Key("segmentRecap"), "Recaps", "", segment.clone()),
                    Choice(
                        Key("segmentOutro"),
                        "Credits",
                        "Credits that end an episode are left to the next episode prompt when it shows.",
                        segment.clone(),
                    ),
                    Choice(Key("segmentPreview"), "Previews", "", segment.clone()),
                    Choice(Key("segmentCommercial"), "Ads", "", segment),
                    Heading("Watch parties"),
                    Toggle(
                        Key("partyMessages"),
                        "Show messages over the video",
                        "What the people you watch with say shows for a few seconds. It always stays in the party's chat.",
                    ),
                    Toggle(Key("partyReactions"), "Show reactions over the video", ""),
                    Many(
                        Key("partyReactionSet"),
                        "Reactions",
                        "What you can send from a party's chat.",
                        options(&REACTIONS.map(|r| (r, r))),
                    ),
                    Toggle(
                        Key("partySpeedSync"),
                        "Keep in step by changing speed",
                        "Plays a little faster or slower to catch up with the party. Off, the video jumps instead.",
                    ),
                    Heading("Troubleshooting"),
                    Do(
                        "why",
                        "Why won't it play?",
                        "Checks the server, what this device decodes, the connection and the last video that failed."
                            .into(),
                    ),
                ]
            }
            "player" => vec![
                Heading("Starting playback"),
                Toggle(
                    Key("aiostreams-web-failover"),
                    "Try the next version when one doesn't start",
                    "A version that stops partway or stalls is opened again once. When that fails too, or a version doesn't load at all, the next one in the list plays from the same point.",
                ),
                Heading("Player"),
                Choice(
                    Key("aiostreams-web-player-quality"),
                    "Quality",
                    "The most a version may stream at. Above it, the server converts it down, which helps on a slow connection. Original plays every version as it is. The player's own quality menu changes this too.",
                    options(&[
                        ("0", "Original"),
                        ("20000000", "20 Mbps"),
                        ("12000000", "12 Mbps"),
                        ("8000000", "8 Mbps"),
                        ("4000000", "4 Mbps"),
                        ("2000000", "2 Mbps"),
                    ]),
                ),
                Choice(
                    Key("aiostreams-web-video-fit"),
                    "Picture",
                    "",
                    options(&[("fit", "Fit"), ("crop", "Crop"), ("stretch", "Stretch")]),
                ),
                Heading("Controls"),
                Choice(
                    Key("aiostreams-web-controls-seek-step"),
                    "Skip length",
                    "How far the skip buttons, double taps and the arrow keys jump.",
                    seconds(&[5, 10, 15, 30]),
                ),
                Toggle(
                    Key("aiostreams-web-controls-clock"),
                    "Show the time",
                    "Shows the time of day at the top of the player with the controls.",
                ),
                Toggle(
                    Key("aiostreams-web-controls-time-left"),
                    "Show time left",
                    "",
                ),
                Toggle(
                    Key("aiostreams-web-controls-thumbnails"),
                    "Seek bar previews",
                    "Shows a picture of the video where you point, drag or skip to on the seek bar. Each one loads a little data, so turn them off to save it.",
                ),
                Toggle(
                    Key("chapterSkips"),
                    "Skip by the file's chapters",
                    "Where a file names its intro, credits, recap or preview chapters, skipping uses them instead of the server's times, since they fit that exact file. The rest still come from the server.",
                ),
            ],
            "audio" => vec![
                Heading("Language"),
                if self.has_list("AudioLanguages") {
                    Many(
                        Server("AudioLanguages"),
                        "Audio languages",
                        "A version plays the first of these it has, otherwise its own default. Original language is the one the title was made in.",
                        languages(&[("OriginalLanguage", "Original language")]),
                    )
                } else {
                    Choice(
                        Server("AudioLanguagePreference"),
                        "Audio language",
                        "A version plays this when it has it, otherwise its own default.",
                        languages(&[
                            ("", "The version's default"),
                            ("OriginalLanguage", "Original language"),
                        ]),
                    )
                },
                Many(
                    Server("AudioTypes"),
                    "Audio types",
                    "When a version has more than one kind of audio track, the first of these it has plays.",
                    options(&[
                        ("main", "Main"),
                        (
                            "description",
                            "Audio description, narrating what is on screen",
                        ),
                        ("commentary", "Commentary"),
                    ]),
                ),
                Toggle(
                    Server("PlayDefaultAudioTrack"),
                    "Play the version's default track first",
                    "",
                ),
                Toggle(
                    Server("RememberAudioSelections"),
                    "Remember picks per show",
                    "",
                ),
            ],
            "subtitles" => vec![
                Heading("Language"),
                if self.has_list("SubtitleLanguages") {
                    Many(
                        Server("SubtitleLanguages"),
                        "Subtitle languages",
                        "Tried in order for the subtitles the setting below shows.",
                        languages(&[]),
                    )
                } else {
                    Choice(
                        Server("SubtitleLanguagePreference"),
                        "Subtitle language",
                        "",
                        languages(&[("", "Any")]),
                    )
                },
                Many(
                    Server("SubtitleTypes"),
                    "Subtitle types",
                    "When a version has more than one subtitle in your language, the first of these it has shows. Commentary comes last.",
                    options(&[
                        ("normal", "Full"),
                        ("sdh", "SDH, with sounds described"),
                        ("forced", "Forced, for foreign parts only"),
                        ("signs", "Signs and songs"),
                    ]),
                ),
                Toggle(
                    Server("ListPreferredSubtitlesOnly"),
                    "List only my languages",
                    "The player's subtitle menu lists subtitles in your languages, ones without a language and the one on. The rest wait under More languages.",
                ),
                Choice(
                    Server("SubtitleMode"),
                    "Subtitles",
                    "",
                    options(&[
                        ("Default", "Default"),
                        ("Always", "Always"),
                        ("Smart", "When the audio is not in my language"),
                        ("OnlyForced", "Only forced"),
                        ("None", "Off"),
                    ]),
                ),
                Toggle(
                    Server("RememberSubtitleSelections"),
                    "Remember picks per show",
                    "",
                ),
                Heading("Text"),
                Choice(
                    Key("subtitleFont"),
                    "Font",
                    "",
                    options(&[
                        ("default", "Default"),
                        ("serif", "Serif"),
                        ("monospace", "Monospace"),
                        ("serif-monospace", "Typewriter"),
                        ("casual", "Casual"),
                        ("cursive", "Cursive"),
                    ]),
                ),
                Choice(
                    Key("subtitleSize"),
                    "Size",
                    "",
                    options(&[
                        ("tiny", "Tiny"),
                        ("small", "Small"),
                        ("normal", "Normal"),
                        ("large", "Large"),
                        ("huge", "Huge"),
                    ]),
                ),
                Toggle(Key("subtitleBold"), "Bold", ""),
                Toggle(Key("subtitleShadow"), "Shadow", ""),
                Choice(
                    Key("subtitleColor"),
                    "Colour",
                    "",
                    options(&[
                        ("#ffffff", "White"),
                        ("#ffff00", "Yellow"),
                        ("#00ffff", "Cyan"),
                        ("#00ff00", "Green"),
                        ("#cccccc", "Grey"),
                    ]),
                ),
                Choice(
                    Key("subtitlePosition"),
                    "Height",
                    "How far above the bottom.",
                    options(&[
                        ("-5", "Lower"),
                        ("0", "Usual"),
                        ("5", "Higher"),
                        ("10", "Higher still"),
                        ("20", "Much higher"),
                    ]),
                ),
                Heading("Outline and background"),
                Choice(
                    Key("subtitleOutline"),
                    "Outline",
                    "",
                    options(&[
                        ("none", "None"),
                        ("thin", "Thin"),
                        ("normal", "Normal"),
                        ("thick", "Thick"),
                    ]),
                ),
                Choice(
                    Key("subtitleOutlineColor"),
                    "Outline colour",
                    "",
                    options(&[("#000000", "Black"), ("#ffffff", "White")]),
                ),
                Choice(
                    Key("subtitleBackgroundColor"),
                    "Background colour",
                    "",
                    options(&[("#000000", "Black"), ("#ffffff", "White")]),
                ),
                Choice(
                    Key("subtitleBackgroundOpacity"),
                    "Background",
                    "",
                    options(&[
                        ("0", "None"),
                        ("25", "25%"),
                        ("50", "50%"),
                        ("75", "75%"),
                        ("100", "Solid"),
                    ]),
                ),
            ],
            "home" => vec![
                Choice(
                    Key("heroMode"),
                    "Hero",
                    "",
                    options(&[
                        ("rotate", "Rotates through featured titles"),
                        ("follow", "Follows the selected card"),
                    ]),
                ),
                Choice(
                    Key("heroSeconds"),
                    "Time on each title",
                    "While the hero rotates.",
                    seconds(&[5, 7, 9, 12, 15, 20, 30]),
                ),
                Toggle(
                    Key("mergeNextUp"),
                    "Merge continue watching and next up",
                    "",
                ),
                Choice(Key("language"), "Language", "", ui_languages()),
                Choice(
                    Key("liveTv"),
                    "Live TV",
                    "Hidden, channels also leave search and favourites.",
                    options(&[("home", "Shown"), ("off", "Hidden")]),
                ),
            ],
            "live" => vec![
                Heading("Live TV"),
                Toggle(
                    Key("liveMerge"),
                    "One entry for each channel",
                    "A channel listed more than once shows once.",
                ),
                Toggle(Key("liveFavouritesFirst"), "Favourites first", ""),
                Heading("Spoilers"),
                Toggle(
                    Key("blurSpoilers"),
                    "Hide spoilers",
                    "Episodes you haven't started hide their pictures and descriptions.",
                ),
                Heading("Sports"),
                Choice(
                    Key("sports"),
                    "Sports",
                    "",
                    options(&[("home", "Shown"), ("off", "Hidden")]),
                ),
                Many(Key("sportsLeagues"), "Leagues", "", options(&COMPETITIONS)),
                Many(
                    Key("sportsLanguages"),
                    "Preferred channel languages",
                    "",
                    options(&[
                        ("pt", "Portuguese"),
                        ("en", "English"),
                        ("es", "Spanish"),
                        ("fr", "French"),
                        ("de", "German"),
                        ("it", "Italian"),
                    ]),
                ),
                Toggle(
                    Key("sportsBroadcasters"),
                    "Match by official broadcaster",
                    "Also lists channels that hold the rights.",
                ),
                Many(
                    Key("sportsRegions"),
                    "Broadcaster regions",
                    "",
                    options(&[
                        ("BR", "BR"),
                        ("UK", "UK"),
                        ("US", "US"),
                        ("MENA", "MENA"),
                        ("EU", "EU"),
                    ]),
                ),
                Choice(
                    Key("sportsQuality"),
                    "Least quality for broadcaster channels",
                    "",
                    options(&[
                        ("ANY", "Any"),
                        ("HD", "HD"),
                        ("FHD", "Full HD"),
                        ("4K", "4K"),
                    ]),
                ),
            ],
            "browsing" => vec![
                Heading("Posters and grids"),
                Choice(
                    Key("posterSize"),
                    "Poster size",
                    "",
                    options(&[("small", "Small"), ("medium", "Medium"), ("large", "Large")]),
                ),
                Many(
                    Key("posterText"),
                    "Under posters",
                    "",
                    options(&[("title", "Title"), ("year", "Year")]),
                ),
                Toggle(Key("combineSearch"), "Combine movie and show results", ""),
                Heading("Episodes"),
                Choice(
                    Key("aiostreams-web-interface-episode-layout"),
                    "Episode layout",
                    "",
                    options(&[("auto", "Automatic"), ("row", "Row"), ("list", "List")]),
                ),
                Toggle(Key("markUnaired"), "Mark unaired episodes", ""),
            ],
            "interface" => vec![
                Heading("Navigation"),
                Choice(
                    Key("aiostreams-web-interface-tv-navigation"),
                    "Navigation",
                    "",
                    options(&[("top", "Across the top"), ("rail", "Down the side")]),
                ),
                Choice(
                    Key("aiostreams-web-interface-start-page"),
                    "Start on",
                    "",
                    options(&[
                        ("home", "Home"),
                        ("discover", "Discover"),
                        ("livetv", "Live TV"),
                        ("favourites", "Favourites"),
                    ]),
                ),
                Choice(
                    Key("aiostreams-web-interface-tab-names"),
                    "Tab names",
                    "Whether the tabs name each page beside its icon.",
                    options(&[("shown", "Shown"), ("hidden", "Hidden")]),
                ),
                Choice(
                    Key("aiostreams-web-interface-rail-shape"),
                    "Rail",
                    "Docked keeps it in a column of its own. Floating hovers it over the page, a little in from the edge. Corner button shrinks it to the current page's button in the top corner, which opens into the whole menu.",
                    options(&[
                        ("docked", "Docked"),
                        ("floating", "Floating"),
                        ("corner", "Corner button"),
                    ]),
                ),
                Choice(
                    Key("aiostreams-web-interface-rail-names"),
                    "Page names",
                    "Whether the rail names each page only while you're in it, or all the time.",
                    options(&[("auto", "While you're in it"), ("always", "Always")]),
                ),
                Choice(
                    Key("aiostreams-web-interface-top-bar"),
                    "Top bar",
                    "How the tabs sit over the page: as floating pills, on a bar across the top, or on nothing but a fade down from the top edge.",
                    options(&[("pill", "Floating pills"), ("bar", "Bar"), ("fade", "Fade")]),
                ),
                Heading("Time"),
                Choice(
                    Key("timeFormat"),
                    "Time format",
                    "",
                    options(&[("auto", "Automatic"), ("12", "12-hour"), ("24", "24-hour")]),
                ),
            ],
            "theme" => vec![
                Choice(
                    Key("werk-theme"),
                    "Theme",
                    "",
                    options(&[
                        ("system", "Match my TV"),
                        ("light", "Werk Light"),
                        ("dark", "Werk Dark"),
                    ]),
                ),
                Choice(
                    Key("werk-preset"),
                    "Colours",
                    "Accent and dark background.",
                    options(&PRESETS.map(|p| (p.0, p.0))),
                ),
                Choice(
                    Key("aiostreams-web-theme-glass-surface"),
                    "Glass surface",
                    "Solid is the quickest to draw.",
                    options(&[
                        ("frosted", "Frosted"),
                        ("liquid", "Liquid"),
                        ("solid", "Solid"),
                    ]),
                ),
                Choice(
                    Key("werk-sound"),
                    "Start sound",
                    "Werk's signature sound with the logo, on the day's first start.",
                    options(&[("on", "On"), ("off", "Off")]),
                ),
            ],
            "account" => {
                let mut rows = vec![Do("sign-out", "Sign out", loader.client().base.clone())];
                if self.several {
                    rows.splice(
                        0..0,
                        [
                            Do(
                                "switch-profile",
                                "Switch profile",
                                "Watch as someone else on this configuration. A profile with a PIN needs it again after switching away.".into(),
                            ),
                            Toggle(
                                Key("aiostreams-web-account-ask-who"),
                                "Ask when the app opens",
                                "Also when you come back to it after half an hour. Whoever was watching carries on without their PIN.",
                            ),
                        ],
                    );
                }
                if self.quick {
                    rows.insert(
                        0,
                        Do(
                            "quick-connect",
                            "Quick Connect",
                            "Sign another device in as you, with the code it shows.".into(),
                        ),
                    );
                }
                rows
            }
            "cache" => {
                let usage = loader.store().cache_usage().unwrap_or_default();
                let size = |category| {
                    let bytes = usage.by_category.get(&category).copied().unwrap_or(0);
                    format!("{:.1} MB", bytes as f64 / 1e6)
                };
                let mut rows = vec![
                    Toggle(
                        Key("aiostreams-web-cache"),
                        "Save what you browse",
                        "Pages and artwork open straight away from this device, then refresh. Without a connection, whatever was saved can still be browsed.",
                    ),
                    Choice(
                        Key("aiostreams-web-cache-max-stale"),
                        "Show saved pages for up to",
                        "Older ones wait for the server instead. Without a connection, everything saved is shown.",
                        options(&[
                            ("1", "A day"),
                            ("3", "Three days"),
                            ("7", "A week"),
                            ("14", "Two weeks"),
                            ("30", "A month"),
                            ("0", "No limit"),
                        ]),
                    ),
                    Choice(
                        Key("aiostreams-web-cache-size"),
                        "Space to use",
                        "Past this, what was used longest ago goes first.",
                        options(&[
                            ("50", "50 MB"),
                            ("100", "100 MB"),
                            ("250", "250 MB"),
                            ("500", "500 MB"),
                            ("1000", "1 GB"),
                        ]),
                    ),
                    Heading("What to save"),
                ];
                for (key, label, help) in [
                    (
                        "aiostreams-web-cache-home",
                        "Save home and libraries",
                        "Rows, catalogs and the calendar.",
                    ),
                    (
                        "aiostreams-web-cache-titles",
                        "Save title pages",
                        "Details, seasons and episodes of what you open.",
                    ),
                    (
                        "aiostreams-web-cache-history",
                        "Save activity",
                        "Your watch history and totals.",
                    ),
                    (
                        "aiostreams-web-cache-search",
                        "Save searches",
                        "Results of what you searched for.",
                    ),
                    (
                        "aiostreams-web-cache-artwork",
                        "Save artwork",
                        "Posters, backdrops, logos and photos.",
                    ),
                    (
                        "aiostreams-web-cache-account",
                        "Save account and server",
                        "Who you are signed in as and the server’s details, which opening without a connection needs.",
                    ),
                ] {
                    rows.push(Toggle(Key(key), label, help));
                }
                rows.push(Heading("On this TV"));
                rows.extend(CacheCategory::ALL.into_iter().map(|c| {
                    let name = match c.as_str() {
                        "home" => "Home and libraries",
                        "titles" => "Title pages",
                        "history" => "Activity",
                        "search" => "Searches",
                        "artwork" => "Artwork",
                        _ => "Account and server",
                    };
                    Info(name, size(c))
                }));
                rows.push(Do(
                    "clear-cache",
                    "Clear everything",
                    "Pages load from the server again.".into(),
                ));
                rows
            }
            "diagnostics" => vec![
                Info("Server", loader.client().base.clone()),
                Info(
                    "Player",
                    match crate::device() {
                        werk_media::Device::Tizen(major) => format!("Samsung, Tizen {major}"),
                        werk_media::Device::Any => "This computer".into(),
                    },
                ),
                Info(
                    "Saved on this device",
                    format!(
                        "{:.1} MB",
                        loader
                            .store()
                            .cache_usage()
                            .unwrap_or_default()
                            .total_stored_bytes as f64
                            / 1e6
                    ),
                ),
                Do(
                    "report",
                    "Report a problem",
                    "Sends this device's details and the app's recent log to the server, with a code to give whoever looks into it."
                        .into(),
                ),
            ],
            _ => vec![Info("Werk", env!("CARGO_PKG_VERSION").into())],
        };
        if self.section == "home" {
            let (specs, now) = self.home(loader);
            rows.push(Heading("Rows"));
            rows.extend(specs.into_iter().map(|row| {
                let state = if now.hidden.contains(&row.id) {
                    "Hidden"
                } else if now.pinned.contains(&row.id) {
                    "Pinned"
                } else {
                    "Shown"
                };
                Row::Arrange(row_name(&row), row.id, state)
            }));
        }
        rows.retain(|row| self.applies(loader, row));
        // A heading with nothing left under it goes too.
        let headings: Vec<bool> = rows.iter().map(|r| matches!(r, Heading(_))).collect();
        let mut index = 0;
        rows.retain(|_| {
            let empty = headings[index] && headings.get(index + 1).is_none_or(|next| *next);
            index += 1;
            !empty
        });
        rows
    }

    /// Whether a row does anything here: for this account, and with what is
    /// chosen above it.
    fn applies(&self, loader: &Loader, row: &Row) -> bool {
        let at = match row {
            Row::Toggle(at, ..) | Row::Choice(at, ..) | Row::Many(at, ..) => *at,
            _ => return true,
        };
        let kept = |key| self.kept(loader, key);
        let autoplay = self
            .configuration
            .as_ref()
            .is_none_or(|c| c["EnableNextEpisodeAutoPlay"] != false);
        let key = match at {
            At::Key(key) => key,
            At::Server(field @ ("AudioTypes" | "SubtitleTypes")) => return self.has_list(field),
            At::Server(_) => return true,
        };
        match key {
            "stillWatching" | "nextCountdown" => autoplay && kept("nextPrompt") != "off",
            "nextLead" => kept("nextPrompt") != "off",
            "nextFallbackFirst" => autoplay,
            "heroSeconds" => kept("heroMode") == "rotate",
            "liveTv" | "liveMerge" | "liveFavouritesFirst" => self.live,
            "sportsLeagues" | "sportsLanguages" | "sportsBroadcasters" | "sportsQuality" => {
                kept("sports") != "off"
            }
            "aiostreams-web-interface-rail-shape" => {
                kept("aiostreams-web-interface-tv-navigation") == "rail"
            }
            "aiostreams-web-interface-rail-names" => {
                kept("aiostreams-web-interface-tv-navigation") == "rail"
                    && kept("aiostreams-web-interface-rail-shape") != "corner"
            }
            "aiostreams-web-interface-top-bar" => {
                kept("aiostreams-web-interface-tv-navigation") != "rail"
            }
            "sportsRegions" => kept("sports") != "off" && kept("sportsBroadcasters") == "true",
            "aiostreams-web-player-quality" => self.converts,
            _ => true,
        }
    }

    /// The chosen values of a row that takes several.
    fn chosen(&self, loader: &Loader, at: At) -> Vec<String> {
        match at {
            At::Key(key) if self.target.is_some() => self
                .kept(loader, key)
                .split(',')
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .collect(),
            At::Key(key) => settings::list(loader.store(), &loader.client().user(), key),
            At::Server(_) => self
                .value(loader, at)
                .split(',')
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .collect(),
        }
    }

    fn line(&self, loader: &Loader, index: usize, row: &Row) -> Option<Line> {
        let id = format!("row:{index}");
        let label_of = |options: &Options, value: &str| {
            options
                .iter()
                .find(|(v, _)| v == value)
                .map_or_else(|| value.to_owned(), |o| o.1.clone())
        };
        Some(match row {
            Row::Heading(_) => return None,
            Row::Toggle(at, label, help) => {
                let on = self.value(loader, *at) == "true";
                Line::new(id, *label)
                    .detail(*help)
                    .tail(if on { Tail::On } else { Tail::Off })
            }
            Row::Choice(at, label, help, options) => Line::new(id, *label)
                .detail(*help)
                .value(label_of(options, &self.value(loader, *at)))
                .tail(Tail::Chevron),
            Row::Many(at, label, help, options) => {
                let chosen = self.chosen(loader, *at);
                let value = match chosen.as_slice() {
                    [] => "None".to_owned(),
                    [one] => label_of(options, one),
                    [one, rest @ ..] => format!("{} +{}", label_of(options, one), rest.len()),
                };
                Line::new(id, *label)
                    .detail(*help)
                    .value(value)
                    .tail(Tail::Chevron)
            }
            Row::Action(action, label, help) => Line::new(*action, *label)
                .detail(help.clone())
                .tail(Tail::Chevron),
            Row::Arrange(name, row, state) => Line::new(format!("home-row:{row}"), name.clone())
                .value(*state)
                .tail(Tail::Chevron),
            Row::Info(label, value) => Line::new(id, *label).value(value.clone()),
        })
    }
}

impl SettingsPage {
    /// Asks the server, then measures the speed from it.
    fn run_check(&mut self, cx: &mut Cx<Self>) {
        self.check = Some((Server::Pending, Speed::Pending));
        let client = cx.client().clone();
        cx.load(
            async move {
                let server = diagnose::probe_server(&client).await;
                (server, client)
            },
            |p, cx, (server, client)| {
                if p.check.is_none() {
                    return;
                }
                // Without an answer there's nothing to measure against.
                if !matches!(server, Server::Answered(_)) {
                    p.check = Some((server, Speed::Failed));
                    return;
                }
                p.check = Some((server, Speed::Pending));
                cx.load(
                    async move { diagnose::measure_speed(&client).await },
                    move |p, _, speed| {
                        if p.check.is_some() {
                            p.check = Some((server, speed));
                        }
                    },
                );
            },
        );
    }
}

impl Page for SettingsPage {
    fn open(&mut self, cx: &mut Cx<Self>) {
        cx.get(
            "/AIOStreams/Users",
            Vec::new(),
            |v| v.as_array().map_or(0, Vec::len),
            |p, _, users| p.several = users.is_ok_and(|n| n > 1),
        );
        cx.get(
            "/QuickConnect/Enabled",
            Vec::new(),
            |v| v == true,
            |p, _, on| p.quick = on.unwrap_or(false),
        );
        cx.get(
            "/System/Info/Public",
            Vec::new(),
            |v| ServerInfo::from_public(&v),
            |p, _, server| {
                if let Ok(server) = server {
                    p.server = server;
                }
            },
        );
        let user = cx.client().user();
        cx.get(
            "/UserViews",
            vec![("userId", user)],
            crate::pages::common::items,
            |p, _, answer| {
                if let Ok(views) = answer {
                    p.views = views;
                }
            },
        );
        let account = |mut user: Value| {
            let converts = user["Policy"]["EnableVideoPlaybackTranscoding"] != false;
            let locked = user["Policy"]["EnableUserPreferenceAccess"] == false;
            // Only the owner changes what others have.
            let extension = &user["aiostreams"];
            let owns = !extension["owner"].is_null() && extension["owner"] != false;
            let everyone = extension["everyone"].as_str().filter(|_| owns);
            let everyone = everyone.map(str::to_owned);
            (user["Configuration"].take(), converts, locked, everyone)
        };
        cx.get("/Users/Me", Vec::new(), account, |p, cx, user| {
            if let Ok((configuration, converts, locked, sharing)) = user {
                if p.target.is_none() {
                    p.configuration = Some(configuration);
                }
                p.converts = converts;
                p.locked = locked;
                if let Some(everyone) = sharing {
                    p.everyone = everyone;
                    p.fetch_profiles(cx);
                }
            }
        });
        let has_live = |views: Value| {
            views["Items"]
                .as_array()
                .is_some_and(|v| v.iter().any(|v| v["CollectionType"] == "livetv"))
        };
        cx.get("/UserViews", Vec::new(), has_live, |p, _, live| {
            if let Ok(live) = live {
                p.live = live;
            }
        });
        let client = cx.client().clone();
        let store = cx.loader.store().clone();
        cx.load(settings::pull(client, store), |_, _, ()| {});
    }

    fn screen(&self, loader: &Loader) -> Screen {
        let side = SECTIONS
            .iter()
            .map(|(id, name)| {
                let mut line = Line::new(format!("section:{id}"), *name);
                line.selected = *id == self.section;
                line
            })
            .collect();
        let name = SECTIONS
            .iter()
            .find(|s| s.0 == self.section)
            .map_or("Settings", |s| s.1);
        let rows = self.rows(loader);
        let picking = self.picking.and_then(|i| rows.get(i));
        let blocks = match picking {
            Some(Row::Choice(at, label, help, options) | Row::Many(at, label, help, options)) => {
                let many = matches!(picking, Some(Row::Many(..)));
                let chosen = if many {
                    self.chosen(loader, *at)
                } else {
                    vec![self.value(loader, *at)]
                };
                let lines = options
                    .iter()
                    .map(|(value, text)| {
                        let mut line = Line::new(format!("option:{value}"), text.clone());
                        if chosen.contains(value) {
                            line = line.tail(Tail::Check);
                        }
                        line
                    })
                    .collect();
                let mut blocks = vec![Block::Title((*label).to_owned())];
                if !help.is_empty() {
                    blocks.push(Block::Text((*help).to_owned()));
                }
                blocks.push(Block::Lines(lines));
                blocks
            }
            _ => {
                let mut blocks = vec![Block::Title(name.to_owned())];
                if !self.whose.is_empty() {
                    let me = loader.client().user();
                    let picked = self.target.as_ref().map_or(me.as_str(), |t| t.id.as_str());
                    blocks.push(Block::Text("Settings for".into()));
                    blocks.push(Block::Buttons(
                        self.whose
                            .iter()
                            .map(|(id, name)| {
                                Button::new(format!("whose:{id}"), name.clone())
                                    .selected(id == picked)
                            })
                            .collect(),
                    ));
                }
                let mut lines = Vec::new();
                for (index, row) in rows.iter().enumerate() {
                    if let Row::Heading(text) = row {
                        if !lines.is_empty() {
                            blocks.push(Block::Lines(std::mem::take(&mut lines)));
                        }
                        blocks.push(Block::Heading((*text).to_owned()));
                    }
                    lines.extend(self.line(loader, index, row));
                }
                if !lines.is_empty() {
                    blocks.push(Block::Lines(lines));
                }
                blocks
            }
        };
        let overlay = self.check.map(|(server, speed)| {
            let user = loader.client().user();
            let cap = settings::get(loader.store(), &user, "aiostreams-web-player-quality")
                .parse()
                .unwrap_or(0);
            let last = diagnose::last(loader.store());
            let input = diagnose::Input {
                server,
                speed,
                cap,
                caps: &diagnose::QUALITIES,
                can_convert: self.converts,
                last: last.as_ref(),
                now: jiff::Timestamp::now().as_second(),
            };
            let checks = diagnose::diagnose(&input);
            let heading = diagnose::headline(&checks);
            let mut lines: Vec<Line> = checks
                .into_iter()
                .enumerate()
                .map(|(i, c)| {
                    let state = match c.state {
                        _ if c.checking => "Checking",
                        State::Ok => "Fine",
                        State::Warn => "Worth a look",
                        State::Fail => "Problem",
                        State::Unknown => "Unknown",
                    };
                    Line::new(format!("check:{i}"), c.title)
                        .detail(c.detail)
                        .value(state)
                })
                .collect();
            let suggest = diagnose::suggested(&input);
            if suggest > 0 {
                let label = diagnose::quality_label(suggest);
                lines.push(Line::new(
                    format!("use-quality:{suggest}"),
                    trn("Use {capLabel}", &[("capLabel", &label)]),
                ));
            }
            lines.push(Line::new("check-again", "Check again"));
            lines.push(Line::new("check-close", "Close"));
            (heading, lines)
        });
        Screen {
            side,
            blocks,
            overlay,
            ..Default::default()
        }
    }

    fn activate(&mut self, cx: &mut Cx<Self>, id: &str) -> Option<Action> {
        match id {
            "why" | "check-again" => {
                self.run_check(cx);
                return None;
            }
            "check-close" => {
                self.check = None;
                return None;
            }
            _ => {}
        }
        if let Some(cap) = id.strip_prefix("use-quality:") {
            self.store(cx, At::Key("aiostreams-web-player-quality"), cap.to_owned());
            self.run_check(cx);
            return None;
        }
        if let Some(who) = id.strip_prefix("whose:") {
            self.choose(cx, who);
            return None;
        }
        if id.starts_with("check:") {
            return None;
        }
        if let Some(section) = id.strip_prefix("section:") {
            self.section = SECTIONS.iter().find(|s| s.0 == section)?.0;
            self.picking = None;
            return None;
        }
        let mut rows = self.rows(cx.loader);
        if let Some(value) = id.strip_prefix("option:") {
            let index = self.picking?;
            match rows.get(index)? {
                Row::Choice(at, ..) => {
                    self.store(cx, *at, value.to_owned());
                    self.picking = None;
                    cx.focus(format!("row:{index}"));
                }
                Row::Many(at, ..) => {
                    let mut chosen = self.chosen(cx.loader, *at);
                    match chosen.iter().position(|c| c == value) {
                        Some(i) => {
                            chosen.remove(i);
                        }
                        None => chosen.push(value.to_owned()),
                    }
                    self.store(cx, *at, chosen.join(","));
                }
                _ => {}
            }
            return None;
        }
        if let Some(row) = id.strip_prefix("home-row:") {
            let (specs, now) = self.home(cx.loader);
            let name = specs.iter().find(|r| r.id == row).map(row_name)?;
            let line = |what: &str, title: &str| Line::new(format!("arrange:{what}:{row}"), title);
            let hidden = now.hidden.iter().any(|h| h == row);
            let pinned = now.pinned.iter().any(|p| p == row);
            cx.menu(
                name,
                vec![
                    line("up", "Move up"),
                    line("down", "Move down"),
                    if pinned {
                        line("unpin", "Unpin")
                    } else {
                        line("pin", "Pin to the top")
                    },
                    if hidden {
                        line("show", "Show")
                    } else {
                        line("hide", "Hide")
                    },
                ],
            );
            return None;
        }
        if let Some((what, row)) = id.strip_prefix("arrange:").and_then(|a| a.split_once(':')) {
            let change = match what {
                "up" => Change::Up,
                "down" => Change::Down,
                "pin" => Change::Pin,
                "unpin" => Change::Unpin,
                "show" => Change::Show,
                _ => Change::Hide,
            };
            self.arrange(cx, row, change);
            cx.focus(format!("home-row:{row}"));
            return None;
        }
        match id {
            "switch-profile" => return Some(Action::Open(Route::Who)),
            "report" => return Some(Action::Open(Route::Report)),
            "sign-out" => return Some(Action::SignOut),
            "quick-connect" => {
                cx.edit("quick-connect", "", TextKind::Number);
                return None;
            }
            "clear-cache" => {
                let cleared = cx.loader.store().remove_all_cache().is_ok();
                let said = if cleared {
                    "Cleared"
                } else {
                    "Could not clear"
                };
                return Some(Action::Toast(said.into()));
            }
            _ => {}
        }
        let index: usize = id.strip_prefix("row:")?.parse().ok()?;
        if index >= rows.len() {
            return None;
        }
        match rows.swap_remove(index) {
            Row::Toggle(at, ..) => {
                let on = self.value(cx.loader, at) == "true";
                self.store(cx, at, (!on).to_string());
            }
            Row::Choice(..) | Row::Many(..) => self.picking = Some(index),
            _ => {}
        }
        None
    }

    fn text(&mut self, cx: &mut Cx<Self>, id: &str, value: &str, done: bool) -> Option<Action> {
        if id != "quick-connect" || !done || value.is_empty() {
            return None;
        }
        let client = cx.client().clone();
        let code = value.trim().to_owned();
        cx.load(
            async move {
                let url = client.url(
                    "/QuickConnect/Authorize",
                    &[("code", code), ("userId", client.user())],
                );
                client
                    .http()
                    .post(url)
                    .header("Authorization", client.authorization())
                    .send()
                    .await
                    .is_ok_and(|r| r.status().is_success())
            },
            |p, _, approved| {
                let said = if approved {
                    "The device is signed in"
                } else {
                    "No device is waiting with that code."
                };
                p.out = Some(Action::Toast(said.into()));
            },
        );
        None
    }

    fn back(&mut self, cx: &mut Cx<Self>) -> bool {
        if self.check.take().is_some() {
            return true;
        }
        let Some(index) = self.picking.take() else {
            return false;
        };
        cx.focus(format!("row:{index}"));
        true
    }

    fn action(&mut self) -> Option<Action> {
        self.out.take()
    }
}

fn row_name(row: &RowSpec) -> String {
    match row.source {
        RowSource::Resume => "Continue watching".into(),
        RowSource::NextUp => "Next up".into(),
        RowSource::Upcoming => "Upcoming".into(),
        RowSource::Live { .. } => "Live now".into(),
        RowSource::Library { .. } => row.name.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::block::drive;
    use crate::pages::testing::loader;

    fn line(screen: &Screen, title: &str) -> Line {
        screen
            .blocks
            .iter()
            .filter_map(|b| match b {
                Block::Lines(lines) => Some(lines),
                _ => None,
            })
            .flatten()
            .find(|l| l.title == title)
            .cloned()
            .unwrap_or_else(|| panic!("no row {title}"))
    }

    fn press(loader: &Loader, page: &mut SettingsPage, id: &str) -> Option<Action> {
        drive(loader, page, |p, cx| p.activate(cx, id))
    }

    #[test]
    fn every_section_has_rows() {
        let runtime = tokio::runtime::Runtime::new().expect("runtime");
        let loader = loader(&runtime);
        for (id, name) in SECTIONS {
            let page = SettingsPage::new(Some(id));
            let screen = page.screen(&loader);
            assert_eq!(screen.side.len(), SECTIONS.len());
            assert!(!page.rows(&loader).is_empty(), "{name} is empty");
        }
    }

    #[test]
    fn a_switch_turns_and_is_kept() {
        let runtime = tokio::runtime::Runtime::new().expect("runtime");
        let loader = loader(&runtime);
        let mut page = SettingsPage::new(Some("playback"));
        let row = line(&page.screen(&loader), "Auto-play the first version");
        assert_eq!(row.tail, Tail::Off);
        press(&loader, &mut page, &row.id);
        let row = line(&page.screen(&loader), "Auto-play the first version");
        assert_eq!(row.tail, Tail::On);
        assert!(settings::on(loader.store(), "u", "autoPlayFirst"));
    }

    #[test]
    fn a_choice_lists_its_options_and_takes_one() {
        let runtime = tokio::runtime::Runtime::new().expect("runtime");
        let loader = loader(&runtime);
        let mut page = SettingsPage::new(Some("player"));
        let row = line(&page.screen(&loader), "Skip length");
        press(&loader, &mut page, &row.id);
        let listed = line(&page.screen(&loader), "15 seconds");
        press(&loader, &mut page, &listed.id);
        let row = line(&page.screen(&loader), "Skip length");
        assert_eq!(row.value, "15 seconds");
    }

    #[test]
    fn several_can_be_chosen_and_none_stays_none() {
        let runtime = tokio::runtime::Runtime::new().expect("runtime");
        let loader = loader(&runtime);
        let mut page = SettingsPage::new(Some("browsing"));
        let row = line(&page.screen(&loader), "Under posters");
        press(&loader, &mut page, &row.id);
        press(&loader, &mut page, "option:title");
        press(&loader, &mut page, "option:year");
        assert!(settings::list(loader.store(), "u", "posterText").is_empty());
        press(&loader, &mut page, "option:year");
        assert_eq!(settings::list(loader.store(), "u", "posterText"), ["year"]);
        assert!(drive(&loader, &mut page, |p, cx| p.back(cx)));
        assert_eq!(line(&page.screen(&loader), "Under posters").value, "Year");
    }

    #[test]
    fn sign_out_asks_the_app() {
        let runtime = tokio::runtime::Runtime::new().expect("runtime");
        let loader = loader(&runtime);
        let mut page = SettingsPage::new(Some("account"));
        assert_eq!(press(&loader, &mut page, "sign-out"), Some(Action::SignOut));
    }
}

#[cfg(test)]
mod context_tests {
    use super::*;
    use crate::pages::testing::loader;

    fn shown(page: &SettingsPage, loader: &Loader, key: &str) -> bool {
        page.rows(loader).iter().any(|r| {
            matches!(r, Row::Toggle(At::Key(k), ..) | Row::Choice(At::Key(k), ..)
                | Row::Many(At::Key(k), ..) if *k == key)
        })
    }

    #[test]
    fn a_row_shows_only_where_it_does_something() {
        let runtime = tokio::runtime::Runtime::new().expect("runtime");
        let loader = loader(&runtime);
        let mut page = SettingsPage::new(Some("home"));
        assert!(!shown(&page, &loader, "heroSeconds"));
        settings::set(loader.store(), "u", "heroMode", "rotate");
        assert!(shown(&page, &loader, "heroSeconds"));
        page.live = false;
        assert!(!shown(&page, &loader, "liveTv"));

        let mut page = SettingsPage::new(Some("live"));
        page.live = false;
        assert!(!shown(&page, &loader, "liveMerge"));
        settings::set(loader.store(), "u", "sports", "off");
        assert!(!shown(&page, &loader, "sportsLeagues"));
        assert!(shown(&page, &loader, "sports"));

        let mut page = SettingsPage::new(Some("player"));
        page.converts = false;
        assert!(!shown(&page, &loader, "aiostreams-web-player-quality"));
    }
}
