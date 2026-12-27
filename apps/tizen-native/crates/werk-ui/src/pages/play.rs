//! The player: the picture is the host's, under a window left clear; this
//! draws the controls, sheets, subtitles and prompts over it and drives the
//! `Playback` engine.

use super::common::{hides_length, items};
use std::any::Any;
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};
use werk_core::format;

use crate::queue;
use serde_json::{Value, json};
use slint::{ComponentHandle, ModelRc, VecModel};
use std::sync::{Arc, Mutex};
use werk_app::action::Action;
use werk_app::diagnose;
use werk_app::inside;
use werk_app::keys::{Input, Key};
use werk_app::load::{Loader, Msg};
use werk_app::route::Route;
use werk_ass::{Overlay, Styled};
use werk_core::jellyfin::Item;
use werk_core::jellyfin::ItemExt as _;
use werk_core::jellyfin::artwork::Artwork;
use werk_core::party::follow::{Act, Player as Following};
use werk_core::remote::{Remote, Transport};

use crate::party;
use werk_core::subtitles::{SubtitleFormat, SubtitleTrack};
use werk_media::Track;
use werk_media::align::{self, Alignment, Candidate, Span};
use werk_media::{
    Command, Event, Fit, Out, Playback, Prefs, Segment, Sheets, Version, chapter_segments,
    guessed_segments, open_subtitles, parse_segments, profile, shown_segments, versions,
};
use werk_storage::images::Fit as ArtFit;

use crate::languages;
use crate::page::{Chrome, Ctx, View, update};
use crate::settings;
use crate::{Player, PlayerButton, PlayerChip, PlayerRow};

/// The controls leave after this long untouched.
/// One press of the subtitle delay, and as far as it goes.
const DELAY_STEP: i32 = 250;
const DELAY_LIMIT: i32 = 60_000;

/// The most room the pause screen gives a title's logo.
const LOGO: (f32, f32) = (384.0, 160.0);
const OSD: Duration = Duration::from_secs(4);
/// A held seek is sent this long after its last step.
const SEEK_SETTLE: Duration = Duration::from_millis(400);
const FRAME: Duration = Duration::from_millis(100);
const PICKS: &str = "aiostreams-web-tracks";
const CREDITS_TAIL_MS: i64 = 30_000;
/// How long before the end the next episode's versions are pre-warmed.
const PREWARM_LEAD_MS: i64 = 2 * 60_000;
/// Sheet rows on screen at once.
const ROWS: usize = 9;
const SPEEDS: [f32; 6] = [0.75, 1.0, 1.25, 1.5, 1.75, 2.0];
const SLEEPS: [u64; 5] = [15, 30, 45, 60, 90];

use super::guide::clock_time;
use werk_app::guide::Slot;
use werk_core::badges::{Badge, Mark, QuickFilter};
use werk_core::i18n::current::{self, tr};

type Apply = Box<dyn FnOnce(&mut PlayPage, &Loader) + Send>;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Sheet {
    Versions,
    Audio,
    Subtitles,
    Speed,
    Fit,
    Sleep,
    Stats,
    Failed,
    Still,
    Channels,
    Chapters,
    Episodes,
    Quality,
    Lines,
    ByEar,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Button {
    Previous,
    Toggle,
    Next,
    Versions,
    Audio,
    Subtitles,
    Speed,
    Fit,
    Sleep,
    Stats,
    LastChannel,
    Channels,
    GoLive,
    FromStart,
    Chapters,
    Episodes,
    Quality,
}

impl Button {
    fn icon(self, paused: bool) -> &'static str {
        match self {
            Button::Previous => "skip-back",
            Button::Toggle if paused => "play",
            Button::Toggle => "pause",
            Button::Next => "skip-forward",
            Button::Versions => "layers",
            Button::Audio => "speaker",
            Button::Subtitles => "captions",
            Button::Speed => "speed",
            Button::Quality => "layers",
            Button::Fit => "fit",
            Button::Sleep => "moon",
            Button::Stats => "info",
            Button::LastChannel => "rotate-ccw",
            Button::Channels | Button::Chapters | Button::Episodes => "list",
            Button::GoLive => "skip-forward",
            Button::FromStart => "retry",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Button::Previous => "Previous",
            Button::Toggle => "Play or pause",
            Button::Next => "Next",
            Button::Versions => "Versions",
            Button::Audio => "Audio",
            Button::Subtitles => "Subtitles",
            Button::Speed => "Speed",
            Button::Fit => "Picture",
            Button::Sleep => "Sleep timer",
            Button::Stats => "Statistics",
            Button::LastChannel => "Last channel",
            Button::Channels => "Channels",
            Button::Chapters => "Chapters",
            Button::Episodes => "Episodes",
            Button::Quality => "Quality",
            Button::GoLive => "Go live",
            Button::FromStart => "From the start",
        }
    }
}

/// One of the show's episodes, for the sheet.
struct Listed {
    id: String,
    season: i64,
    season_name: String,
    title: String,
}

impl Listed {
    fn read(item: &Value) -> Self {
        let season = item["ParentIndexNumber"].as_i64().unwrap_or(1);
        let name = item["Name"].as_str().unwrap_or_default();
        Listed {
            id: item["Id"].as_str().unwrap_or_default().to_owned(),
            season,
            season_name: item["SeasonName"]
                .as_str()
                .map_or_else(|| format!("Season {season}"), str::to_owned),
            title: match item["IndexNumber"].as_i64() {
                Some(n) => format!("{n}. {name}"),
                None => name.to_owned(),
            },
        }
    }
}

/// The most a converted stream may take; nothing is the file itself.
const QUALITIES: [u64; 7] = [
    0, 20_000_000, 10_000_000, 8_000_000, 4_000_000, 2_000_000, 1_000_000,
];
const SIZES: [&str; 5] = ["tiny", "small", "normal", "large", "huge"];

fn quality_label(bitrate: u64) -> String {
    let height = match bitrate {
        0 => return "Original".into(),
        10_000_000.. => "1080p",
        4_000_000.. => "720p",
        2_000_000.. => "480p",
        _ => "360p",
    };
    format!("{height}, {} Mbps", bitrate / 1_000_000)
}

/// What the rows under the subtitle tracks change.
#[derive(Clone, Copy)]
enum Extra {
    Earlier,
    Later,
    Size(isize),
    Height(i32),
    ByEar,
    ToLine,
    AutoSync,
}

/// A later automatic correction smaller than this isn't worth a jump.
const NUDGE_MS: i64 = 150;
/// How often the lines around the playhead are matched again.
const SYNC_EVERY_MS: i64 = 60_000;
const SYNC_LIMIT_MS: i64 = DELAY_LIMIT as i64;

/// What an added subtitle is matched against, and how that has gone.
#[derive(Default)]
struct Sync {
    /// The file's own lines, once read.
    reference: Arc<Vec<Span>>,
    /// The position last matched at; none before the first try.
    at: Option<i64>,
    /// Set by hand, which an unasked match leaves alone.
    fixed: bool,
    status: &'static str,
}

/// `+1.5s`, or `+1:02.5` past a minute.
fn delay_amount(ms: i64) -> String {
    let tenths = (ms.unsigned_abs() + 50) / 100;
    let (minutes, rest) = (tenths / 600, tenths % 600);
    let seconds = if minutes > 0 {
        format!("{minutes}:{:02}.{}", rest / 10, rest % 10)
    } else {
        format!("{}.{}", rest / 10, rest % 10)
    };
    let shown = if ms > 0 {
        "+{seconds}s"
    } else {
        "−{seconds}s"
    };
    current::tr1(shown, "seconds", &seconds)
}

/// The account's track settings. With no subtitle language set, the app's own.
fn preferences(configuration: &Value, app: &str) -> Prefs {
    let list = |many: &str, one: &str| -> Vec<String> {
        let all = configuration[many].as_array().into_iter().flatten();
        let mut all: Vec<String> = all.filter_map(Value::as_str).map(str::to_owned).collect();
        if all.is_empty() {
            all.extend(configuration[one].as_str().map(str::to_owned));
        }
        all.retain(|l| !l.is_empty());
        all
    };
    let mut subtitles = list("SubtitleLanguages", "SubtitleLanguagePreference");
    if subtitles.is_empty() {
        subtitles.push(werk_media::languages::code(app));
    }
    Prefs {
        audio: list("AudioLanguages", "AudioLanguagePreference"),
        audio_types: list("AudioTypes", ""),
        subtitles,
        mode: configuration["SubtitleMode"]
            .as_str()
            .unwrap_or_default()
            .to_owned(),
        types: list("SubtitleTypes", ""),
    }
}

/// Whether Play lists the versions first: always for a film or an episode,
/// unless one was already picked or the last episode's release carries on.
fn asks(live: bool, picked: bool, versions: usize) -> bool {
    !live && !picked && versions > 0
}

/// OpenSubtitles' files for a title, in the languages wanted.
async fn open_subtitle_files(
    client: &werk_core::jellyfin::Client,
    item: &Item,
    wanted: &[String],
) -> Vec<Track> {
    let episode = item.is("Episode");
    // An episode is asked for by its series' id and its numbers.
    let titled = match (&item.series_id, episode) {
        (Some(series), true) => client.title(series).await.ok(),
        _ => Some(item.clone()),
    };
    let Some(imdb) = titled.and_then(|t| {
        t.provider_ids
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case("imdb"))
            .map(|(_, v)| v.clone())
    }) else {
        return Vec::new();
    };
    let video = match (episode, item.parent_index_number, item.index_number) {
        (true, Some(season), Some(number)) => format!("series/{imdb}:{season}:{number}"),
        (false, ..) => format!("movie/{imdb}"),
        _ => return Vec::new(),
    };
    let url = format!("https://opensubtitles-v3.strem.io/subtitles/{video}.json");
    let Ok(answer) = client.http().get(url).send().await else {
        return Vec::new();
    };
    let answer = answer.json::<Value>().await.unwrap_or_default();
    open_subtitles(&answer, wanted)
}

/// A subtitle file's text: UTF-8, else Windows-1252, which older Portuguese
/// files are.
fn decode(bytes: &[u8]) -> String {
    const HIGH: &str = "€\u{81}‚ƒ„…†‡ˆ‰Š‹Œ\u{8d}Ž\u{8f}\u{90}‘’“”•–—˜™š›œ\u{9d}žŸ";
    match std::str::from_utf8(bytes) {
        Ok(text) => text.trim_start_matches('\u{feff}').to_owned(),
        Err(_) => bytes
            .iter()
            .map(|b| match b {
                0x80..=0x9f => HIGH
                    .chars()
                    .nth(usize::from(b - 0x80))
                    .unwrap_or('\u{fffd}'),
                _ => char::from(*b),
            })
            .collect(),
    }
}

/// The file's own full subtitle to match `target` against, from each of its
/// tracks' lines.
async fn reference_lines(
    client: reqwest::Client,
    url: String,
    headers: Vec<(String, String)>,
    own: Vec<Track>,
    language: String,
) -> Vec<Span> {
    let spans = inside::spans(client, url, headers).await;
    let mut lines = Vec::new();
    let candidates: Vec<Candidate> = own
        .iter()
        .zip(spans)
        .filter_map(|(track, spans)| {
            let label = track.label.to_lowercase();
            let partial = track.forced
                || ["forced", "sign", "song", "commentary"]
                    .iter()
                    .any(|w| label.contains(w));
            (!partial).then(|| {
                lines.push(spans.clone());
                Candidate {
                    lines: spans,
                    same_language: languages::same(&track.language, &language),
                    pictures: track.codec.contains("pgs"),
                    described: track.hearing_impaired
                        || label.contains("sdh")
                        || label.contains("hearing"),
                }
            })
        })
        .collect();
    align::reference(&candidates).map_or_else(Vec::new, |i| lines.swap_remove(i))
}

/// Pressing on hearing a line comes this late, on average.
const REACTION_MS: i64 = 300;
/// Taps further apart than this were two different lines.
const MAX_TAP_GAP_MS: i64 = 30_000;

struct Row {
    title: String,
    detail: String,
    checked: bool,
    marks: Vec<Mark>,
}

/// Episodes that played on by themselves since a key was last pressed.
static UNATTENDED: AtomicU32 = AtomicU32::new(0);

/// Whether the settings pass over an episode the server marks.
fn passed_over(episode: &Value, fillers: bool, recaps: bool) -> bool {
    let marks = &episode["aiostreams"];
    (fillers && marks["filler"] == true) || (recaps && marks["recap"] == true)
}

/// An ARGB colour with its light turned down to `percent`.
fn dimmed(argb: u32, percent: u32) -> u32 {
    let channel = |at: u32| ((argb >> at) & 0xff) * percent / 100;
    (argb & 0xff00_0000) | channel(16) << 16 | channel(8) << 8 | channel(0)
}

/// The family and file behind each choice of subtitle font.
fn subtitle_font(choice: &str) -> (&'static str, &'static [u8]) {
    macro_rules! file {
        ($name:literal) => {
            include_bytes!(concat!("../../../../assets/fonts/", $name, ".ttf"))
        };
    }
    match choice {
        "serif" => ("PT Serif", file!("subtitle-serif")),
        "serif-monospace" => ("Courier Prime", file!("subtitle-serif-mono")),
        "monospace" => ("ABC Diatype Mono Trial", file!("diatype-mono-400")),
        "casual" => ("Comic Neue", file!("subtitle-casual")),
        "cursive" => ("Sacramento", file!("subtitle-cursive")),
        _ => ("ABC Diatype Trial", file!("diatype-400")),
    }
}

/// What the settings ask of the player's screen.
#[derive(Clone, Default)]
struct Look {
    /// The family subtitles are set in, and its file for libass.
    font: (&'static str, &'static [u8]),
    /// Percent, for subtitles over HDR video.
    hdr_brightness: u32,
    size: f32,
    /// Where the size is among those offered.
    step: usize,
    color: u32,
    bold: bool,
    outline: f32,
    back: u32,
    lift: f32,
    shadow: bool,
    clock: &'static str,
    edge: u32,
    /// The time shown beside the bar: what is left, or the whole length.
    time_left: bool,
    thumbnails: bool,
}

impl Look {
    fn read(get: impl Fn(&str) -> String) -> Self {
        let named = get("subtitleSize");
        let step = SIZES.iter().position(|s| *s == named).unwrap_or(2);
        let size = [0.6, 0.8, 1.0, 1.4, 1.8][step];
        let color = get("subtitleColor");
        let color = u32::from_str_radix(color.trim_start_matches('#'), 16).unwrap_or(0xffffff);
        let outline = match get("subtitleOutline").as_str() {
            "none" => 0.0,
            "thin" => 1.0,
            "thick" => 4.0,
            _ => 2.0,
        };
        let opacity: u32 = get("subtitleBackgroundOpacity").parse().unwrap_or(0);
        let clock = match (
            get("aiostreams-web-controls-clock").as_str(),
            get("timeFormat").as_str(),
        ) {
            ("false", _) => "",
            (_, "12") => "%-I:%M %p",
            _ => "%H:%M",
        };
        let rgb = |key| {
            let text = get(key);
            u32::from_str_radix(text.trim_start_matches('#'), 16).unwrap_or(0)
        };
        Look {
            font: subtitle_font(&get("subtitleFont")),
            edge: 0xff00_0000 | rgb("subtitleOutlineColor"),
            time_left: get("aiostreams-web-controls-time-left") == "true",
            thumbnails: get("aiostreams-web-controls-thumbnails") != "false",
            size: 28.0 * size,
            step,
            color: 0xff00_0000 | color,
            bold: get("subtitleBold") == "true",
            // TVs draw subtitles over HDR video well above the picture's white.
            hdr_brightness: get("aiostreams-web-subtitle-hdr-brightness")
                .parse()
                .unwrap_or(80)
                .clamp(40, 100),
            outline,
            back: (opacity.min(100) * 255 / 100) << 24 | rgb("subtitleBackgroundColor"),
            lift: get("subtitlePosition").parse::<f32>().unwrap_or(0.0) / 100.0,
            shadow: get("subtitleShadow") == "true",
            clock,
        }
    }
}

/// The sleep timer lives outside the page, so it carries across episodes.
static SLEEP: std::sync::Mutex<Option<Instant>> = std::sync::Mutex::new(None);

fn kept_sleep() -> Option<Instant> {
    SLEEP.lock().ok().and_then(|s| *s)
}

pub struct PlayPage {
    look: Look,
    /// Where to start once a version is chosen; set while the list asks.
    ask: Option<i64>,
    /// Whether the account plays the next episode by itself.
    autoplay: bool,
    route: Route,
    item_id: String,
    start_ms: Option<i64>,
    version: Option<String>,
    token: u64,
    item: Option<Item>,
    playback: Option<Playback>,
    info: Option<Value>,
    youtube_asked: bool,
    /// The versions whose addon subtitles have been asked for.
    subtitled: std::collections::HashSet<String>,
    /// The audio and subtitle languages kept per show.
    picks: Value,
    picks_read: bool,
    /// Each version's badges, once matched.
    marked: std::cell::RefCell<std::collections::HashMap<String, Vec<Mark>>>,
    segments: Option<Value>,
    /// The episodes or channels either side of this one.
    previous: Option<String>,
    next: Option<String>,
    next_title: String,
    next_playlist: String,
    prewarmed_next: Option<String>,
    /// The show's episodes, and the season the sheet shows.
    episodes: Vec<Listed>,
    season: i64,
    /// Whether the account may have the server convert, and the most it asks.
    may_convert: bool,
    quality: u64,
    /// The subtitle languages the list keeps to, and whether it is showing
    /// the rest too.
    /// Each set of badges drawn, by what it shows.
    chips: std::collections::HashMap<String, ModelRc<PlayerChip>>,
    /// What the settings pick tracks by.
    prefs: Prefs,
    every_language: bool,
    /// The versions whose added subtitles are still being looked for.
    looking: std::collections::HashSet<String>,
    live: bool,
    /// The same channel's next feed, for when this one fails.
    fallback: Option<String>,
    /// Channel numbers and who holds them, for tuning by number.
    numbers: Vec<(String, String)>,
    typed: Option<(String, Instant)>,
    /// What a channel shows now and after.
    airing: Vec<Slot>,
    /// Whether another channel was on before this one.
    has_last: bool,
    /// The user's badges and quick filters, with those of linked packs.
    badges: Vec<Badge>,
    filters: Vec<QuickFilter>,
    /// The quick filter narrowing the version sheet.
    filter: Option<usize>,
    /// The list's channels, for the sheet: id and name, and what each shows.
    lineup: Vec<[String; 3]>,
    /// How far pauses have left a channel behind its edge.
    behind: Duration,
    paused_at: Option<Instant>,
    out: VecDeque<Action>,
    osd_until: Option<Instant>,
    /// The focused button, or the seek bar.
    button: Option<usize>,
    sheet: Option<Sheet>,
    row: usize,
    /// Where a held seek has got to, and when it is sent.
    seeking: Option<(i64, Instant)>,
    cues: Option<SubtitleTrack>,
    sync: Sync,
    /// libass, while the chosen track keeps its own styling.
    styled: Option<Arc<Mutex<Styled>>>,
    /// Lines read and not yet given to libass.
    pending: Vec<(Vec<u8>, i64, i64)>,
    /// A frame is being drawn.
    drawing: bool,
    /// What libass last painted, until the screen has it.
    painted: Option<Option<Overlay>>,
    /// When a line was heard, and when its subtitle showed.
    line_heard: Option<i64>,
    line_saw: Option<i64>,
    /// What the last tap or pick came to.
    synced: String,
    /// When an arrow last stepped, and how many times running.
    stepped: (Option<Instant>, u32),
    /// How much later than written the subtitles show, in milliseconds.
    delay: i32,
    /// Framerate retime ratio from auto-sync (1.0 when rates match).
    sync_ratio: f64,
    cue_index: Option<i64>,
    /// The version those subtitles belong to.
    cue_version: String,
    /// When the player last said where it is, for subtitles between reports.
    heard: Instant,
    ticked: Instant,
    speed: f32,
    fit: Fit,
    sleep: Option<Instant>,
    sleep_at_end: bool,
    /// Seconds until the next episode plays, once it is offered.
    countdown: Option<(Instant, bool)>,
    error: String,
    loaded: bool,
}

fn one_line(text: &str) -> String {
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    lines.join(" · ")
}

/// A version's name and what it says about itself, as the server's formatter
/// wrote them.
pub(super) fn version_words(version: &Version) -> (String, String) {
    let said = |key: &str| version.about[key].as_str().filter(|s| !s.trim().is_empty());
    (
        one_line(said("name").unwrap_or(&version.name)),
        two_lines(said("description").unwrap_or(&version.detail)),
    )
}

/// A version's description, packed into the two lines a row has.
fn two_lines(text: &str) -> String {
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    let half = lines.len().div_ceil(2).max(1);
    let joined: Vec<String> = lines.chunks(half).map(|c| c.join(" · ")).collect();
    joined.join("\n")
}

fn clock(ms: i64) -> String {
    let s = ms.max(0) / 1000;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

impl PlayPage {
    pub fn new(route: Route) -> Self {
        let (item_id, start_ms, version) = match &route {
            Route::Play {
                item_id,
                start_ms,
                version,
            } => (item_id.clone(), *start_ms, version.clone()),
            _ => (String::new(), None, None),
        };
        let now = werk_app::clock::now();
        PlayPage {
            fallback: None,
            numbers: Vec::new(),
            typed: None,
            airing: Vec::new(),
            has_last: false,
            badges: Vec::new(),
            filters: Vec::new(),
            filter: None,
            lineup: Vec::new(),
            behind: Duration::ZERO,
            paused_at: None,
            look: Look::default(),
            styled: None,
            pending: Vec::new(),
            drawing: false,
            painted: None,
            ask: None,
            autoplay: true,
            route,
            item_id,
            start_ms,
            version,
            token: 0,
            item: None,
            playback: None,
            info: None,
            youtube_asked: false,
            subtitled: Default::default(),
            picks: Value::Null,
            picks_read: false,
            marked: Default::default(),
            segments: None,
            previous: None,
            next: None,
            next_title: String::new(),
            next_playlist: String::new(),
            prewarmed_next: None,
            episodes: Vec::new(),
            season: 1,
            may_convert: false,
            quality: 0,
            chips: Default::default(),
            prefs: Prefs::default(),
            every_language: false,
            looking: Default::default(),
            live: false,
            out: VecDeque::new(),
            osd_until: None,
            button: None,
            sheet: None,
            row: 0,
            seeking: None,
            cues: None,
            sync: Sync::default(),
            line_heard: None,
            line_saw: None,
            synced: String::new(),
            stepped: (None, 0),
            delay: 0,
            sync_ratio: 1.0,
            cue_index: None,
            cue_version: String::new(),
            heard: now,
            ticked: now,
            speed: 1.0,
            fit: Fit::Fit,
            // A timer set on the last episode runs on; one that has passed
            // does not pause the next title.
            sleep: kept_sleep().filter(|t| *t > werk_app::clock::now()),
            sleep_at_end: false,
            countdown: None,
            error: String::new(),
            loaded: false,
        }
    }

    fn spawn<T: Send + 'static>(
        &self,
        loader: &Loader,
        work: impl Future<Output = T> + Send + 'static,
        apply: impl FnOnce(&mut PlayPage, &Loader, T) + Send + 'static,
    ) {
        loader.spawn(self.token, async move {
            let value = work.await;
            let apply: Apply = Box::new(move |page, loader| apply(page, loader, value));
            apply
        });
    }

    /// Carries out what the engine asked.
    fn perform(&mut self, loader: &Loader, outs: Vec<Out>) {
        for out in outs {
            match out {
                Out::Do(command) => {
                    let load = matches!(command, Command::Load { .. });
                    self.out.push_back(Action::Player(command));
                    if load {
                        self.out.push_back(Action::Player(Command::Fit(self.fit)));
                        self.out
                            .push_back(Action::Player(Command::Speed(self.speed)));
                        self.remember(loader);
                    }
                }
                Out::Report { path, body } => {
                    let client = loader.client().clone();
                    self.spawn(
                        loader,
                        async move {
                            let _ = client.post::<Value>(path, &body).await;
                        },
                        |_, _, ()| {},
                    );
                }
                // The server stops converting what nobody watches.
                Out::Converted(session) => {
                    let client = loader.client().clone();
                    self.spawn(
                        loader,
                        async move {
                            let query = [
                                ("deviceId", client.device_id().to_owned()),
                                ("playSessionId", session),
                            ];
                            let _ = client.delete("/Videos/ActiveEncodings", &query).await;
                        },
                        |_, _, ()| {},
                    );
                }
                Out::Notice(said) => self.out.push_back(Action::Toast(said.into())),
                Out::Failed(error) => {
                    self.note_failure(loader, &error);
                    self.error = error;
                    self.sheet = Some(Sheet::Failed);
                    self.row = 0;
                    self.fall_back();
                }
                Out::Finished => self.finished(loader),
            }
        }
    }

    fn engine(&mut self, loader: &Loader, f: impl FnOnce(&mut Playback) -> Vec<Out>) {
        let Some(playback) = &mut self.playback else {
            return;
        };
        let outs = f(playback);
        self.perform(loader, outs);
        self.note_pause(werk_app::clock::now());
    }

    fn remember(&self, loader: &Loader) {
        if let Some(version) = self.playback.as_ref().and_then(Playback::version) {
            let user = loader.client().user();
            let key = format!("last-version:{user}:{}", self.item_id);
            let _ = loader.store().set_setting(
                "device",
                &key,
                &version.id,
                jiff::Timestamp::now().as_second(),
            );
        }
    }

    fn fetch(&mut self, loader: &Loader) {
        let client = loader.client().clone();
        let user = client.user();
        let id = self.item_id.clone();
        self.packs(loader);
        let device = crate::device();
        let quality: Option<u64> =
            settings::get(loader.store(), &user, "aiostreams-web-player-quality")
                .parse()
                .ok()
                .filter(|n| *n > 0);
        {
            let (client, id) = (client.clone(), id.clone());
            self.spawn(
                loader,
                async move {
                    let c = client.clone();
                    let kid = id.clone();
                    if let Ok(Some(kept)) =
                        tokio::task::spawn_blocking(move || c.kept_title(&kid)).await
                    {
                        return Ok(kept);
                    }
                    client.title(&id).await
                },
                |p, loader, item| {
                    if item.is_err() {
                        p.error = "The server didn't answer.".into();
                        p.sheet = Some(Sheet::Failed);
                        p.row = 0;
                    }
                    if let Ok(item) = item {
                        if item.is("Series") {
                            p.next_up(loader);
                            return;
                        }
                        p.live = item.is("TvChannel") || item.is("LiveTvChannel");
                        p.item = Some(item);
                        if p.live {
                            loader.tune(&p.item_id);
                            super::groups::note_played(loader, &p.item_id);
                            p.has_last = loader.tuned_before().is_some();
                            p.airing(loader);
                            p.show_osd();
                        }
                        p.neighbours(loader);
                        p.start(loader);
                    }
                },
            );
        }
        {
            let (client, id) = (client.clone(), id.clone());
            let user = user.clone();
            let version = self.version.clone();
            self.spawn(
                loader,
                async move {
                    let mut body = json!({
                        "UserId": user,
                        "DeviceProfile": profile(device, quality),
                        "SkipSubtitles": true,
                        "AllVersions": true,
                        "EnableRequiredHttpHeaders": true,
                        "EnableYouTube": true,
                    });
                    if let Some(source_id) = version {
                        body["MediaSourceId"] = source_id.into();
                    }
                    if let Some(bitrate) = quality {
                        body["MaxStreamingBitrate"] = bitrate.into();
                    }
                    let query = [("userId", user.clone())];
                    let prefs = format!("/DisplayPreferences/{PICKS}");
                    let prefs_query = [("client", PICKS.to_owned()), ("userId", user)];
                    let cached_me = {
                        let c = client.clone();
                        tokio::task::spawn_blocking(move || c.cached::<Value>("/Users/Me", &[]))
                            .await
                            .ok()
                            .flatten()
                    };
                    let (info, picks, me) = tokio::join!(
                        client.playback_info(&id, &query, &body, false),
                        client.get::<Value>(&prefs, &prefs_query),
                        async {
                            match cached_me {
                                Some(me) => Ok(me),
                                None => client.get::<Value>("/Users/Me", &[]).await,
                            }
                        }
                    );
                    (
                        info.map_err(|e| e.to_string()),
                        // Nothing read is nothing to write back over.
                        picks.ok().map(|mut p| p["CustomPrefs"].take()),
                        me.unwrap_or_default(),
                    )
                },
                |p, loader, (info, picks, me)| {
                    p.configure(&me);
                    p.picks_read = picks.is_some();
                    p.picks = picks.unwrap_or_default();
                    match info {
                        Ok(info) => {
                            p.info = Some(info);
                            p.start(loader);
                        }
                        Err(error) => {
                            p.error = error;
                            p.sheet = Some(Sheet::Failed);
                        }
                    }
                },
            );
        }
        self.spawn(
            loader,
            async move {
                client
                    .get::<Value>(&format!("/MediaSegments/{id}"), &[])
                    .await
                    .unwrap_or_default()
            },
            |p, loader, segments| {
                let found = parse_segments(&segments);
                if let Some(duration) = p.playback.as_ref().map(|p| p.duration_ms)
                    && !found.is_empty()
                {
                    let user = loader.client().user();
                    let prefer = settings::on(loader.store(), &user, "chapterSkips");
                    let blended = p.blend(found, duration, prefer);
                    if let Some(playback) = &mut p.playback {
                        playback.segments = blended;
                    }
                }
                p.segments = Some(segments);
            },
        );
    }

    /// Takes the account's settings, which pick tracks and what is listed.
    fn configure(&mut self, me: &Value) {
        self.autoplay = me["Configuration"]["EnableNextEpisodeAutoPlay"] != false;
        self.may_convert = me["Policy"]["EnableVideoPlaybackTranscoding"] != false;
        self.every_language = me["Configuration"]["ListPreferredSubtitlesOnly"] == false;
        self.prefs = preferences(&me["Configuration"], &current::tag());
    }

    /// A series has no video of its own: plays the episode that is next.
    /// Reads the badges and quick filters, then each linked pack's.
    fn packs(&mut self, loader: &Loader) {
        let user = loader.client().user();
        let kept = |key| {
            let text = settings::get(loader.store(), &user, key);
            serde_json::from_str::<Value>(&text).unwrap_or_default()
        };
        let (marks, narrow) = (kept("versionBadges"), kept("versionFilters"));
        self.badges = werk_core::badges::badges(&marks);
        self.marked.borrow_mut().clear();
        self.chips.clear();
        self.filters = werk_core::badges::quick_filters(&narrow);
        for (links, marking) in [
            (werk_core::badges::links(&marks), true),
            (werk_core::badges::links(&narrow), false),
        ] {
            for link in links {
                let http = loader.client().http().clone();
                self.spawn(
                    loader,
                    async move { http.get(link).send().await.ok()?.json::<Value>().await.ok() },
                    move |p, _, pack| match pack {
                        Some(pack) if marking => {
                            p.marked.borrow_mut().clear();
                            p.badges.extend(werk_core::badges::badges(&pack));
                        }
                        Some(pack) => p.filters.extend(werk_core::badges::quick_filters(&pack)),
                        None => {}
                    },
                );
            }
        }
    }

    /// The server's segments with those the chapters name or suggest.
    fn blend(&self, server: Vec<Segment>, duration_ms: i64, prefer_chapters: bool) -> Vec<Segment> {
        let chapters = self.chapters();
        let episode = self.item.as_ref().is_some_and(|i| i.is("Episode"));
        let guessed = if episode {
            guessed_segments(&chapters, duration_ms)
        } else {
            Vec::new()
        };
        let named = chapter_segments(&chapters, duration_ms);
        shown_segments(server, named, guessed, prefer_chapters)
    }

    /// The file's chapters: name and start.
    fn chapters(&self) -> Vec<(String, i64)> {
        let all = self.item.iter().flat_map(|i| &i.chapters);
        all.enumerate()
            .filter_map(|(n, c)| {
                let name = c.name.as_deref().filter(|s| !s.is_empty());
                Some((
                    name.map_or_else(|| format!("Chapter {}", n + 1), str::to_owned),
                    c.start_position_ticks? / 10_000,
                ))
            })
            .collect()
    }

    /// The versions the sheet lists, as places in the playback's own.
    fn listed(&self) -> Vec<usize> {
        let Some(playback) = &self.playback else {
            return Vec::new();
        };
        let filter = self.filter.and_then(|i| self.filters.get(i));
        (0..playback.versions.len())
            .filter(|i| filter.is_none_or(|f| f.takes(&playback.versions[*i].about)))
            .collect()
    }

    fn next_up(&mut self, loader: &Loader) {
        let client = loader.client().clone();
        let user = client.user();
        let series = self.item_id.clone();
        self.spawn(
            loader,
            async move {
                let mut found = client
                    .get::<Value>(
                        "/Shows/NextUp",
                        &[("userId", user.clone()), ("seriesId", series.clone())],
                    )
                    .await
                    .unwrap_or_default();
                if found["Items"][0].is_null() {
                    found = client
                        .get::<Value>(&format!("/Shows/{series}/Episodes"), &[("userId", user)])
                        .await
                        .unwrap_or_default();
                }
                found["Items"][0]["Id"].as_str().map(str::to_owned)
            },
            |p, _, id| match id {
                Some(id) => p.go(id),
                None => p.leave(),
            },
        );
    }

    /// What a pick is kept under: an episode's series, a channel, or the movie itself.
    fn show(&self) -> Option<&str> {
        if self.live {
            return Some(&self.item_id);
        }
        self.item
            .as_ref()?
            .series_id
            .as_deref()
            .or(Some(&self.item_id))
    }

    /// Keeps the language just picked as the show's, on the server.
    fn keep_pick(&mut self, loader: &Loader, audio: bool) {
        let (Some(show), Some(playback)) = (self.show().map(str::to_owned), &self.playback) else {
            return;
        };
        let (spoken, written) = playback.languages();
        let Some(lang) = (if audio { spoken } else { written }).filter(|l| !l.is_empty()) else {
            return;
        };
        let old = self.picks[&show].as_str().unwrap_or("|");
        let (mut was_audio, mut was_subtitle) = old.split_once('|').unwrap_or_default();
        if audio {
            was_audio = lang;
        } else {
            was_subtitle = lang;
        }
        let entry = format!("{was_audio}|{was_subtitle}");
        if !self.picks.is_object() {
            self.picks = json!({});
        }
        self.picks[&show] = entry.into();
        if !self.picks_read {
            return;
        }
        let (client, picks) = (loader.client().clone(), self.picks.clone());
        self.spawn(
            loader,
            async move {
                let query = [("client", PICKS.to_owned()), ("userId", client.user())];
                let body = json!({ "Id": PICKS, "Client": PICKS, "CustomPrefs": picks });
                let _ = client
                    .post_query::<Value>(&format!("/DisplayPreferences/{PICKS}"), &query, &body)
                    .await;
            },
            |_, _, ()| {},
        );
    }

    /// Addons' subtitles are slow to gather, so they are asked for after the
    /// versions are on screen. Where none is in the viewer's languages,
    /// OpenSubtitles is asked directly.
    fn later_subtitles(&mut self, loader: &Loader) {
        let Some(version) = self
            .playback
            .as_ref()
            .filter(|_| !self.live)
            .and_then(Playback::version)
        else {
            return;
        };
        if self.subtitled.contains(&version.id) {
            return;
        }
        let (version_id, source_id) = (version.id.clone(), version.source_id.clone());
        let have = version.subtitles.clone();
        self.subtitled.insert(version_id.clone());
        self.looking.insert(version_id.clone());
        let client = loader.client().clone();
        let id = self.item_id.clone();
        let user = client.user();
        let device = crate::device();
        let quality: Option<u64> =
            settings::get(loader.store(), &user, "aiostreams-web-player-quality")
                .parse()
                .ok()
                .filter(|n| *n > 0);
        let wanted = self.prefs.subtitles.clone();
        let item = self.item.clone();
        self.spawn(
            loader,
            async move {
                let body = json!({
                    "UserId": user,
                    "DeviceProfile": profile(device, quality),
                    "MediaSourceId": source_id,
                    "EnableRequiredHttpHeaders": true,
                });
                let query = [("userId", user)];
                let info = client
                    .playback_info(&id, &query, &body, true)
                    .await
                    .unwrap_or_default();
                let listed = versions(&info, false)
                    .into_iter()
                    .find(|v| v.source_id == source_id)
                    .map(|v| v.subtitles)
                    .unwrap_or_default();
                let held = listed.iter().chain(&have).any(|t| {
                    t.external
                        && t.url.is_some()
                        && wanted.iter().any(|w| languages::same(w, &t.language))
                });
                let found = match item {
                    Some(item) if !held => open_subtitle_files(&client, &item, &wanted).await,
                    _ => Vec::new(),
                };
                (listed, found)
            },
            move |p, _, (listed, found)| {
                p.looking.remove(&version_id);
                if let Some(playback) = &mut p.playback {
                    playback.add_subtitles(&version_id, listed);
                    playback.add_found(&version_id, found);
                }
            },
        );
    }

    /// Writes a YouTube version's address into the listing, then starts.
    fn find_youtube(&mut self, loader: &Loader, id: String) {
        let http = loader.client().http().clone();
        let video = id.clone();
        self.spawn(
            loader,
            async move { super::trailer::resolve(http, video).await },
            move |p, loader, found| {
                let sources = p
                    .info
                    .as_mut()
                    .and_then(|i| i["MediaSources"].as_array_mut());
                if let (Some((url, agent)), Some(sources)) = (found, sources) {
                    for source in sources {
                        if source["aiostreams"]["ytId"] == id.as_str() {
                            source["Path"] = url.clone().into();
                            source["RequiredHttpHeaders"] = json!({ "User-Agent": agent });
                        }
                    }
                }
                p.start(loader);
            },
        );
    }

    /// Puts what another device queued into the playlist this plays from:
    /// after this title, or at the end. Nothing is kept without a playlist.
    fn enqueue(&mut self, loader: &Loader, ids: Vec<String>, soon: bool) {
        let Some((playlist, repeat)) = crate::queue::playlist() else {
            return;
        };
        let client = loader.client().clone();
        let current = self.item_id.clone();
        let list = playlist.clone();
        self.spawn(
            loader,
            async move {
                let user = client.user();
                let path = format!("/Playlists/{list}/Items");
                let asked = [("userId", user.clone())];
                let held = items(client.get::<Value>(&path, &asked).await.ok()?);
                // A title is kept twice if it is added again.
                let fresh: Vec<&str> = ids
                    .iter()
                    .map(String::as_str)
                    .filter(|id| held.iter().all(|h| h.id != *id))
                    .collect();
                if fresh.is_empty() {
                    return None;
                }
                let at = held.iter().position(|h| h.id == current);
                let position = at
                    .filter(|_| soon)
                    .map_or_else(String::new, |at| format!("&position={}", at + 1));
                let add = format!("{path}?ids={}&userId={user}{position}", fresh.join(","));
                client.post::<Value>(&add, &Value::Null).await.ok()?;
                Some(items(client.get::<Value>(&path, &asked).await.ok()?))
            },
            move |_, _, held| {
                if let Some(held) = held {
                    let name = crate::queue::playlist_name().unwrap_or_default();
                    let titles = held.iter().map(|m| (m.id.clone(), format::title(m)));
                    crate::queue::set(&playlist, &name, repeat, titles.collect());
                }
            },
        );
    }

    /// Starts playing once the title and its versions have both arrived.
    fn start(&mut self, loader: &Loader) {
        if self.playback.is_some() {
            return;
        }
        let (Some(item), Some(info)) = (&self.item, &self.info) else {
            return;
        };
        let device = crate::device();
        let list = versions(info, device != werk_media::Device::Any);
        let user = loader.client().user();
        let named = self.version.clone().filter(|v| v != "?");
        // The next episode carries on in the release the last one played.
        let binge = named.as_deref().and_then(|v| v.strip_prefix("binge:"));
        let named = named.clone().filter(|_| binge.is_none());
        let carried = binge.and_then(|group| {
            let same = list.iter().find(|v| v.binge == group);
            let fallback = settings::get(loader.store(), &user, "nextFallbackFirst") == "true";
            same.or_else(|| list.first().filter(|_| fallback))
                .map(|v| v.id.clone())
        });
        // The version last watched is where the list opens.
        let wanted = named.clone().or(carried.clone()).or_else(|| {
            loader
                .store()
                .get_setting("device", &format!("last-version:{user}:{}", self.item_id))
                .ok()
                .flatten()
        });
        let ask = asks(self.live, named.is_some() || carried.is_some(), list.len());
        let current = wanted
            .and_then(|id| list.iter().position(|v| v.is(&id)))
            .unwrap_or(0);
        let resume = item
            .user_data
            .as_ref()
            .and_then(|d| d.playback_position_ticks)
            .unwrap_or(0)
            / 10_000;
        let start = self.start_ms.unwrap_or(if self.live { 0 } else { resume });
        // A YouTube version has no address until asked, and then only for a while.
        if let Some(id) = list.get(current).and_then(|v| v.youtube.clone())
            && !self.youtube_asked
        {
            self.youtube_asked = true;
            self.find_youtube(loader, id);
            return;
        }
        let client = loader.client();
        let mut playback = Playback::new(
            self.item_id.clone(),
            client.base.clone(),
            client.token.clone().unwrap_or_default(),
            list,
            current,
            info["PlaySessionId"].as_str().map(str::to_owned),
            self.live,
        );
        playback.converts = device != werk_media::Device::Any;
        playback.failover =
            settings::get(loader.store(), &user, "aiostreams-web-failover") != "false";
        playback.set_prefs(self.prefs.clone());
        if let Some(segments) = &self.segments {
            playback.segments = parse_segments(segments);
        }
        if let Some((audio, subtitle)) = self
            .show()
            .and_then(|show| self.picks[show].as_str()?.split_once('|'))
        {
            let kept = |v: &'_ str| (!v.is_empty()).then(|| v.to_owned());
            playback.prefer(kept(audio).as_deref(), kept(subtitle).as_deref());
        }
        // The file's own chapters may name them too.
        let server = std::mem::take(&mut playback.segments);
        let prefer = settings::on(loader.store(), &user, "chapterSkips");
        playback.segments = self.blend(server, playback.duration_ms, prefer);
        for (kind, key) in [
            ("Intro", "segmentIntro"),
            ("Recap", "segmentRecap"),
            ("Outro", "segmentOutro"),
            ("Preview", "segmentPreview"),
            ("Commercial", "segmentCommercial"),
        ] {
            playback
                .actions
                .insert(kind.into(), settings::get(loader.store(), &user, key));
        }
        self.look = Look::read(|key| settings::get(loader.store(), &user, key));
        self.quality = settings::get(loader.store(), &user, "aiostreams-web-player-quality")
            .parse()
            .unwrap_or(0);
        self.fit = Fit::parse(&settings::get(
            loader.store(),
            &user,
            "aiostreams-web-video-fit",
        ));
        if ask {
            self.ask = Some(start);
            self.playback = Some(playback);
            self.open_sheet(Sheet::Versions);
            return;
        }
        let outs = playback.open(start);
        self.playback = Some(playback);
        self.perform(loader, outs);
        self.show_osd();
    }

    /// Finds what is either side: the series' episodes, or the channel list.
    fn neighbours(&mut self, loader: &Loader) {
        let Some(item) = &self.item else {
            return;
        };
        let user = loader.client().user();
        let (path, query) = if self.live {
            let query = vec![("userId", user), ("addCurrentProgram", "false".into())];
            ("/LiveTv/Channels".to_owned(), query)
        } else if let Some(series) = &item.series_id {
            (format!("/Shows/{series}/Episodes"), vec![("userId", user)])
        } else {
            return;
        };
        let client = loader.client().clone();
        let id = self.item_id.clone();
        let wrap = self.live;
        let user = loader.client().user();
        let on = |key| settings::on(loader.store(), &user, key);
        let (fillers, recaps) = (on("skipFillers"), on("skipRecaps"));
        let merged = self.live && settings::get(loader.store(), &user, "liveMerge") != "false";
        // Another channel showing the same match comes before another feed.
        let backup = loader.backup_after(&self.item_id);
        self.spawn(
            loader,
            async move {
                let mut list = client.get::<Value>(&path, &query).await.unwrap_or_default();
                // What is on, for those near the one playing.
                if wrap && let Some(all) = list["Items"].as_array_mut() {
                    let here = all.iter().position(|v| v["Id"] == id.as_str()).unwrap_or(0);
                    let from = here.saturating_sub(20);
                    let to = (here + 40).min(all.len());
                    werk_core::home::live::on_now(&client, &mut all[from..to]).await;
                }
                (list, id)
            },
            move |p, _, (list, id)| {
                if !p.live {
                    let all = list["Items"].as_array().into_iter().flatten();
                    p.episodes = all.map(Listed::read).collect();
                }
                let items: Vec<&Value> = list["Items"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|v| v["Id"] == id.as_str() || !passed_over(v, fillers, recaps))
                    .collect();
                // The channels as the screen lists them: one for all its feeds.
                let items = if merged {
                    let names = items.iter().map(|v| v["Name"].as_str().unwrap_or_default());
                    let groups = werk_core::live::feeds(names);
                    groups
                        .iter()
                        .filter_map(|feeds| {
                            let here = feeds.iter().position(|i| items[*i]["Id"] == id.as_str());
                            if let Some(here) = here {
                                p.fallback = feeds
                                    .get(here + 1)
                                    .and_then(|i| items[*i]["Id"].as_str())
                                    .map(str::to_owned);
                            }
                            here.map(|h| feeds[h]).or(feeds.first().copied())
                        })
                        .map(|i| items[i])
                        .collect()
                } else {
                    items
                };
                if backup.is_some() {
                    p.fallback = backup.clone();
                }
                if wrap {
                    let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
                    p.lineup = items
                        .iter()
                        .map(|v| {
                            [
                                text(&v["Id"]),
                                text(&v["Name"]),
                                text(&v["CurrentProgram"]["Name"]),
                            ]
                        })
                        .collect();
                }
                p.numbers = items
                    .iter()
                    .filter_map(|v| {
                        let number = v["ChannelNumber"].as_str().or(v["Number"].as_str())?;
                        Some((number.to_owned(), v["Id"].as_str()?.to_owned()))
                    })
                    .collect();
                let Some(at) = items.iter().position(|v| v["Id"] == id.as_str()) else {
                    return;
                };
                let n = items.len();
                let pick = |i: usize| items[i]["Id"].as_str().map(str::to_owned);
                p.previous = match at {
                    0 if wrap => pick(n - 1),
                    0 => None,
                    _ => pick(at - 1),
                };
                p.next = if at + 1 < n {
                    pick(at + 1)
                } else if wrap {
                    pick(0)
                } else {
                    None
                };
                if let Some(next) = items.get((at + 1) % n) {
                    p.next_title = match (next["IndexNumber"].as_i64(), next["Name"].as_str()) {
                        (Some(n), Some(name)) => format!("{n}. {name}"),
                        (_, name) => name.unwrap_or_default().to_owned(),
                    };
                    p.next_playlist.clear();
                }
                if p.sheet == Some(Sheet::Failed) {
                    p.fall_back();
                }
            },
        );
    }

    /// Asks what the channel shows now and next.
    fn airing(&mut self, loader: &Loader) {
        let client = loader.client().clone();
        let id = self.item_id.clone();
        let user = loader.client().user();
        let now = jiff::Timestamp::now().to_string();
        let query = vec![
            ("userId", user),
            ("channelIds", id.clone()),
            ("minEndDate", now),
            ("sortBy", "StartDate".into()),
        ];
        self.spawn(
            loader,
            async move {
                let answer = client.get::<Value>("/LiveTv/Programs", &query).await;
                super::guide::programmes(answer.unwrap_or_default())
            },
            move |p, _, mut found| p.airing = found.remove(&id).unwrap_or_default(),
        );
    }

    /// What is on the channel at this moment.
    fn on_now(&self) -> Option<&Slot> {
        let now = jiff::Timestamp::now().as_millisecond();
        self.airing.iter().find(|s| s.start <= now && now < s.end)
    }

    /// Goes to the channel whose number was typed.
    fn tune_typed(&mut self) {
        let Some((typed, _)) = self.typed.take() else {
            return;
        };
        match self.numbers.iter().find(|(number, _)| *number == typed) {
            Some((_, id)) if *id != self.item_id => self.go(id.clone()),
            Some(_) => {}
            None => self
                .out
                .push_back(Action::Toast(format!("No channel {typed}"))),
        }
    }

    fn show_osd(&mut self) {
        self.osd_until = Some(werk_app::clock::now() + OSD);
    }

    fn osd(&self) -> bool {
        self.sheet.is_none() && self.osd_until.is_some()
    }

    fn buttons(&self) -> Vec<Button> {
        let mut all = Vec::new();
        if self.previous.is_some() {
            all.push(Button::Previous);
        }
        all.push(Button::Toggle);
        if self.next.is_some() {
            all.push(Button::Next);
        }
        if self.playback.as_ref().is_some_and(|p| p.versions.len() > 1) {
            all.push(Button::Versions);
        }
        if self
            .playback
            .as_ref()
            .is_some_and(|p| p.audio_tracks().0.len() > 1)
        {
            all.push(Button::Audio);
        }
        if self.playback.is_some() && !self.live
            || self
                .playback
                .as_ref()
                .is_some_and(|p| !p.subtitle_tracks().0.is_empty())
        {
            all.push(Button::Subtitles);
        }
        let convertible = self
            .playback
            .as_ref()
            .and_then(Playback::version)
            .is_some_and(|v| v.convertible);
        if self.may_convert && convertible {
            all.push(Button::Quality);
        }
        if !self.episodes.is_empty() {
            all.push(Button::Episodes);
        }
        if !self.live && self.chapters().len() > 1 {
            all.push(Button::Chapters);
        }
        // The TV's player has no dependable speed control, as the web finds.
        if !self.live && crate::device() == werk_media::Device::Any {
            all.push(Button::Speed);
        }
        all.extend([Button::Fit, Button::Sleep, Button::Stats]);
        if self.live {
            if self.lineup.len() > 1 {
                all.push(Button::Channels);
            }
            if self.has_last {
                all.push(Button::LastChannel);
            }
            if self.behind_by(werk_app::clock::now()) >= Duration::from_secs(1) {
                all.push(Button::GoLive);
            }
            if self.on_now().is_some_and(|s| s.catchup) {
                all.push(Button::FromStart);
            }
        }
        all
    }

    /// How far a channel is behind, a pause still running counted.
    fn behind_by(&self, now: Instant) -> Duration {
        let pausing = self
            .paused_at
            .map_or(Duration::ZERO, |at| now.saturating_duration_since(at));
        self.behind + pausing
    }

    /// Keeps count of the time a channel spends paused.
    fn note_pause(&mut self, now: Instant) {
        let paused = self.live && self.playback.as_ref().is_some_and(|p| p.paused);
        match self.paused_at {
            None if paused => self.paused_at = Some(now),
            Some(at) if !paused => {
                self.behind += now.saturating_duration_since(at);
                self.paused_at = None;
            }
            _ => {}
        }
    }

    /// Another feed of a channel that would not play.
    fn fall_back(&mut self) {
        if let Some(feed) = self.fallback.take() {
            self.sheet = None;
            self.out
                .push_back(Action::Toast("Trying another feed".into()));
            self.go(feed);
        }
    }

    /// Plays another title in this one's place.
    /// Does what the watch party has the player do.
    fn keep_in_step(&mut self, loader: &Loader) {
        let Some(playback) = &self.playback else {
            return;
        };
        let now = Following {
            position_ms: playback.position_ms as f64,
            paused: playback.paused,
            waiting: playback.buffering,
            loaded: self.loaded,
        };
        let speed = party::speed_sync(loader.store(), &loader.client().user());
        for act in party::drive(&self.item_id, now, speed) {
            match act {
                Act::SetPaused(paused) => self.engine(loader, |p| p.set_paused(paused)),
                Act::Seek(ms) => self.engine(loader, |p| p.seek(ms)),
                Act::Rate(rate) => {
                    let speed = self.speed * rate;
                    self.out.push_back(Action::Player(Command::Speed(speed)));
                }
                _ => {}
            }
        }
    }

    /// Seeks, or in a party asks the group to.
    fn seek_to(&mut self, loader: &Loader, ms: i64) {
        if party::bound(&self.item_id).is_some() && party::live() {
            party::request(json!({"type": "Seek", "positionMs": ms.max(0)}));
        } else {
            self.engine(loader, |p| p.seek(ms));
        }
    }

    /// Pauses or plays, or in a party asks the group to.
    fn pause(&mut self, loader: &Loader, paused: bool) {
        if party::bound(&self.item_id).is_some() && party::live() {
            party::request(json!({"type": if paused { "Pause" } else { "Unpause" }}));
        } else {
            self.engine(loader, |p| p.set_paused(paused));
        }
    }

    fn toggle(&mut self, loader: &Loader) {
        let group = party::state().and_then(|s| s.timeline).map(|t| t.playing);
        match group.filter(|_| party::bound(&self.item_id).is_some() && party::live()) {
            Some(playing) => {
                party::request(json!({"type": if playing { "Pause" } else { "Unpause" }}));
            }
            None => self.engine(loader, Playback::toggle),
        }
    }

    fn go(&mut self, id: String) {
        // In a party the group moves to its own neighbours.
        if let Some(entry) = party::bound(&self.item_id)
            && party::live()
        {
            let kind = if self.previous.as_ref() == Some(&id) {
                "PreviousItem"
            } else {
                "NextItem"
            };
            party::request(json!({"type": kind, "playlistItemId": entry}));
            return;
        }
        self.out.push_back(Action::Replace(Route::Play {
            item_id: id,
            start_ms: None,
            version: None,
        }));
    }

    fn leave(&mut self) {
        self.out.push_back(Action::Back);
    }

    fn finished(&mut self, loader: &Loader) {
        if self.next.is_some() && !self.sleep_at_end && self.autoplay && !self.live {
            self.advance(loader);
        } else {
            self.out.push_back(Action::Back);
        }
    }

    /// Plays on to the next episode by itself, unless nobody has touched the
    /// remote for as many as the settings allow.
    fn advance(&mut self, loader: &Loader) {
        let Some(next) = self.next.clone() else {
            return;
        };
        let user = loader.client().user();
        let get = |key| settings::get(loader.store(), &user, key);
        let most: u32 = get("stillWatching").parse().unwrap_or(0);
        if most > 0 && UNATTENDED.load(Ordering::Relaxed) >= most {
            self.countdown = None;
            self.engine(loader, |p| p.set_paused(true));
            self.open_sheet(Sheet::Still);
            return;
        }
        UNATTENDED.fetch_add(1, Ordering::Relaxed);
        // Neither names a version: "?" may ask which, "" never does.
        let binge = self.playback.as_ref().and_then(|p| p.version());
        let version = match binge.map(|v| v.binge.as_str()) {
            Some(group) if !group.is_empty() => format!("binge:{group}"),
            _ if get("nextFallbackFirst") == "true" => String::new(),
            _ => "?".into(),
        };
        self.out.push_back(Action::Replace(Route::Play {
            item_id: next,
            start_ms: Some(0),
            version: Some(version),
        }));
    }

    fn seek_by(&mut self, ms: i64) {
        let Some(playback) = &self.playback else {
            return;
        };
        if self.live {
            return;
        }
        let from = self.seeking.map_or(playback.position_ms, |s| s.0);
        let end = (playback.duration_ms - 500).max(0);
        self.seeking = Some((
            (from + ms).clamp(0, end),
            werk_app::clock::now() + SEEK_SETTLE,
        ));
        self.show_osd();
    }

    /// A held arrow steps further the longer it is down.
    fn held_steps(&mut self) -> i64 {
        let now = werk_app::clock::now();
        let (at, repeats) = self.stepped;
        let running = at.is_some_and(|at| now.duration_since(at) < Duration::from_millis(250));
        let repeats = if running { repeats + 1 } else { 0 };
        self.stepped = (Some(now), repeats);
        i64::from((1 + repeats / 10).min(4))
    }

    fn commit_seek(&mut self, loader: &Loader) {
        if let Some((at, _)) = self.seeking.take() {
            self.seek_to(loader, at);
        }
    }

    fn open_sheet(&mut self, sheet: Sheet) {
        self.sheet = Some(sheet);
        if sheet == Sheet::Episodes
            && let Some(on) = self.episodes.iter().find(|e| e.id == self.item_id)
        {
            self.season = on.season;
        }
        let rows = self.rows(sheet);
        self.row = rows.iter().position(|r| r.checked).unwrap_or(0);
    }

    /// The subtitle rows shown, by their place with "Off" first: the viewer's
    /// languages in their order, and the one on.
    fn listed_subtitles(&self) -> Vec<usize> {
        let Some(playback) = &self.playback else {
            return Vec::new();
        };
        let on = playback.subtitle_tracks().1;
        let mine = &self.prefs.subtitles;
        let mut shown: Vec<(usize, usize)> = playback
            .files()
            .enumerate()
            .filter(|(i, t)| {
                self.every_language || i + 1 == on || languages::listed(&t.language, mine)
            })
            .map(|(i, t)| {
                let place = mine.iter().position(|m| languages::same(m, &t.language));
                (place.unwrap_or(mine.len()), i + 1)
            })
            .collect();
        shown.sort_by_key(|(place, _)| *place);
        std::iter::once(0)
            .chain(shown.into_iter().map(|(_, i)| i))
            .collect()
    }

    /// The audio rows shown: the original, the viewer's languages, English and
    /// the one on.
    fn listed_audio(&self) -> Vec<usize> {
        let Some(playback) = &self.playback else {
            return Vec::new();
        };
        let (tracks, on) = playback.audio_tracks();
        let version = playback.version();
        let mut mine = self.prefs.audio.clone();
        mine.retain(|l| l != werk_media::picks::ORIGINAL);
        mine.push("eng".into());
        mine.extend(
            version
                .map(|v| v.original_language.clone())
                .filter(|l| !l.is_empty()),
        );
        (0..tracks.len())
            .filter(|i| {
                // The player's own names are its language codes.
                let server = version.and_then(|v| v.audio.get(*i));
                let language = server.map_or(tracks[*i].0.as_str(), |t| t.language.as_str());
                self.every_language
                    || *i == on
                    || server.is_some_and(|t| t.original)
                    || languages::listed(language, &mine)
            })
            .collect()
    }

    /// What the subtitle list says under the files: whether more are on the way.
    fn subtitle_status(&self) -> Option<Row> {
        let playback = self.playback.as_ref()?;
        let version = playback.version()?;
        let wanted = &self.prefs.subtitles;
        let held = playback
            .files()
            .any(|t| wanted.iter().any(|w| languages::same(w, &t.language)));
        let title = if self.looking.contains(&version.id) {
            "Looking for subtitles…".to_owned()
        } else if held || self.live {
            return None;
        } else {
            let name = wanted.first().map(|w| languages::name(w))?;
            format!("None found in {name}")
        };
        Some(Row {
            title,
            detail: String::new(),
            checked: false,
            marks: Vec::new(),
        })
    }

    /// Where this subtitle's delay is kept: per version and track.
    fn delay_key(&self) -> Option<String> {
        let version = self.playback.as_ref().and_then(Playback::version)?;
        Some(format!(
            "werk-subtitle-delay:{}|{}",
            version.id, self.cue_index?
        ))
    }

    /// Moves the subtitle by hand, which is then left as set.
    fn set_delay(&mut self, loader: &Loader, ms: i64) {
        self.sync.fixed = true;
        self.sync.status = "Set by hand";
        self.keep_delay(loader, ms);
    }

    fn keep_delay(&mut self, loader: &Loader, ms: i64) {
        self.delay = ms.clamp((-DELAY_LIMIT).into(), DELAY_LIMIT.into()) as i32;
        if let Some(key) = self.delay_key() {
            let by_hand = if self.sync.fixed { "!" } else { "" };
            let kept = format!("{}{by_hand}", self.delay);
            let _ = loader.store().set_setting("device", &key, &kept, 0);
        }
    }

    /// Reads the file's own lines and matches the added subtitle to them.
    fn start_sync(&mut self, loader: &Loader) {
        let Some(version) = self.playback.as_ref().and_then(Playback::version) else {
            return;
        };
        let Some(shown) = version
            .subtitles
            .iter()
            .find(|t| Some(t.index) == self.cue_index && t.external)
        else {
            return;
        };
        let language = shown.language.clone();
        let own = version.subtitles.iter().filter(|t| !t.external);
        let own: Vec<Track> = own.cloned().collect();
        if own.is_empty() {
            return;
        }
        let client = loader.client();
        let token = client.token.clone().unwrap_or_default();
        let url = version.url(&client.base, &token, &self.item_id);
        let read = reference_lines(
            client.http().clone(),
            url,
            version.headers.clone(),
            own,
            language,
        );
        let of = self.cue_index;
        self.spawn(loader, read, move |p, loader, lines| {
            if p.cue_index == of && !lines.is_empty() {
                p.sync.reference = Arc::new(lines);
                p.match_lines(loader, false);
            }
        });
    }

    /// Matches the lines around the playhead, off the UI thread.
    fn match_lines(&mut self, loader: &Loader, asked: bool) {
        let Some(cues) = &self.cues else {
            return;
        };
        if self.sync.reference.is_empty() {
            return;
        }
        let target: Vec<Span> = cues
            .cues()
            .iter()
            .map(|c| Span::new(c.start_ms, c.end_ms))
            .collect();
        let at = self.playback.as_ref().map_or(0, |p| p.position_ms);
        let first = self.sync.at.is_none();
        self.sync.at = Some(at);
        let reference = self.sync.reference.clone();
        let work = async move {
            let found = align::align_at(&reference, &target, SYNC_LIMIT_MS, at)?;
            if !found.confident || found.ratio == 1.0 {
                return Some((found, found.delay_ms));
            }
            // Retimed to the video's speed, then lined up again.
            let stretched: Vec<Span> = target
                .iter()
                .map(|s| Span {
                    start_ms: s.start_ms * found.ratio,
                    end_ms: s.end_ms * found.ratio,
                })
                .collect();
            let again = align::align_at(&reference, &stretched, SYNC_LIMIT_MS, at)?;
            Some((found, again.delay_ms))
        };
        let of = self.cue_index;
        self.spawn(loader, work, move |p, loader, found| {
            if p.cue_index == of {
                p.matched(loader, found, asked, first);
            }
        });
    }

    fn matched(
        &mut self,
        loader: &Loader,
        found: Option<(Alignment, i64)>,
        asked: bool,
        first: bool,
    ) {
        let Some((found, delay)) = found.filter(|f| f.0.confident) else {
            if asked || first {
                self.sync.status = "Doesn't match the video's own subtitles";
            }
            if asked {
                let said = tr("These subtitles don't match the video's own");
                self.out.push_back(Action::Toast(said));
            }
            return;
        };
        if self.sync.fixed && !asked {
            return;
        }
        let moved = delay - i64::from(self.delay);
        let retimed = (found.ratio - 1.0).abs() > f64::EPSILON && found.ratio > 0.0;
        if retimed {
            self.sync_ratio = found.ratio;
            if let Some(cues) = &mut self.cues {
                cues.stretch(found.ratio);
            }
        }
        if !retimed && !asked && !first && moved.abs() < NUDGE_MS {
            return;
        }
        self.sync.fixed = false;
        self.sync.status = if retimed {
            "Retimed and synced automatically"
        } else {
            "Synced automatically"
        };
        self.keep_delay(loader, delay);
        if !asked && !retimed && moved.abs() < if first { 200 } else { 1000 } {
            return;
        }
        let said = if delay == 0 {
            tr("Subtitles in sync")
        } else {
            current::tr1("Subtitles synced: {amount}", "amount", &delay_amount(delay))
        };
        self.out.push_back(Action::Toast(said));
    }

    /// The lines around the moment one was heard, by their start.
    fn lines(&self) -> Vec<(i64, String)> {
        let Some(cues) = self.cues.as_ref().map(SubtitleTrack::cues) else {
            return Vec::new();
        };
        let at = self.line_heard.unwrap_or(0) - i64::from(self.delay);
        let next = cues.partition_point(|c| c.start_ms < at);
        cues.iter()
            .skip(next.saturating_sub(40))
            .take(80)
            .map(|c| (c.start_ms, c.text.replace('\n', " ")))
            .collect()
    }

    /// "Heard" or "Saw", and with both, the move that makes them one.
    fn tap(&mut self, loader: &Loader, row: usize) {
        if row == 2 {
            return;
        }
        let at = self.playback.as_ref().map_or(0, |p| p.position_ms);
        *(if row == 0 {
            &mut self.line_heard
        } else {
            &mut self.line_saw
        }) = Some(at);
        self.synced = match (self.line_heard, self.line_saw) {
            (Some(heard), Some(saw)) if (heard - saw).abs() > MAX_TAP_GAP_MS => {
                tr("Those were too far apart to be one line. Try another line.")
            }
            (Some(heard), Some(saw)) => {
                self.set_delay(loader, i64::from(self.delay) + heard - saw);
                tr("Done")
            }
            (Some(_), None) => tr("Now tap Saw when that line shows."),
            _ => tr("Now tap Heard when that line is spoken."),
        };
        if self.line_heard.is_some() && self.line_saw.is_some() {
            (self.line_heard, self.line_saw) = (None, None);
        }
        // The sheet stays up for the second tap.
        self.sheet = Some(Sheet::ByEar);
        self.row = 1 - row;
    }

    fn extras(&self, on: usize) -> Vec<Extra> {
        let mut out = Vec::new();
        // Lines the app draws itself can be moved in time.
        if self.cues.is_some() {
            out.extend([Extra::Earlier, Extra::Later]);
        }
        if self.cues.is_some() {
            if !self.sync.reference.is_empty() {
                out.push(Extra::AutoSync);
            }
            out.extend([Extra::ByEar, Extra::ToLine]);
        }
        {}
        if on > 0 {
            out.extend([
                Extra::Size(-1),
                Extra::Size(1),
                Extra::Height(-1),
                Extra::Height(1),
            ]);
        }
        out
    }

    fn adjust(&mut self, loader: &Loader, extra: Extra) {
        let (key, value) = match extra {
            Extra::AutoSync => return self.match_lines(loader, true),
            Extra::ByEar => {
                (self.line_heard, self.line_saw) = (None, None);
                self.synced =
                    tr("Tap when you hear a line and when its subtitle shows, in either order.");
                return self.open_sheet(Sheet::ByEar);
            }
            Extra::ToLine => {
                self.line_heard = self.playback.as_ref().map(|p| p.position_ms);
                return self.open_sheet(Sheet::Lines);
            }
            Extra::Earlier | Extra::Later => {
                let by = match extra {
                    Extra::Earlier => -DELAY_STEP,
                    _ => DELAY_STEP,
                };
                self.set_delay(loader, i64::from(self.delay + by));
                return;
            }
            Extra::Size(by) => {
                let next = self
                    .look
                    .step
                    .saturating_add_signed(by)
                    .min(SIZES.len() - 1);
                ("subtitleSize", SIZES[next].to_owned())
            }
            Extra::Height(by) => {
                let percent = (self.look.lift * 100.0).round() as i32;
                ("subtitlePosition", (percent + by).clamp(-3, 30).to_string())
            }
        };
        let client = loader.client().clone();
        let store = loader.store().clone();
        let user = client.user();
        settings::set(&store, &user, key, &value);
        self.look = Look::read(|key| settings::get(&store, &user, key));
        self.spawn(
            loader,
            settings::save(client, store, key.to_owned()),
            |_, _, ()| {},
        );
    }

    /// Keeps a quality and opens the version again where it was.
    fn restart_at(&mut self, loader: &Loader, quality: u64) {
        let user = loader.client().user();
        settings::set(
            loader.store(),
            &user,
            "aiostreams-web-player-quality",
            &quality.to_string(),
        );
        let playback = self.playback.as_ref();
        self.out.push_back(Action::Replace(Route::Play {
            item_id: self.item_id.clone(),
            start_ms: playback.map(|p| p.position_ms),
            version: playback.and_then(Playback::version).map(|v| v.id.clone()),
        }));
    }

    /// Keeps what failed, for "Why won't it play?".
    fn note_failure(&self, loader: &Loader, message: &str) {
        let version = self.playback.as_ref().and_then(Playback::version);
        let format = version.map_or_else(String::new, |v| {
            let file = v.path.rsplit('.').next().unwrap_or_default();
            let file = (file.len() <= 4).then(|| file.to_uppercase());
            let audio = v.audio.first().map(|t| t.codec.to_uppercase());
            [file, audio]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(", ")
        });
        diagnose::note(
            loader.store(),
            &diagnose::Failure {
                message: message.to_owned(),
                at: jiff::Timestamp::now().as_second(),
                title: self
                    .item
                    .as_ref()
                    .map_or_else(String::new, |i| i.name.clone().unwrap_or_default()),
                partway: self.playback.as_ref().is_some_and(|p| p.position_ms > 0),
                format,
                converted: version.is_some_and(|v| !v.direct),
            },
        );
    }

    fn shown_season(&self) -> impl Iterator<Item = &Listed> {
        self.episodes.iter().filter(|e| e.season == self.season)
    }

    /// Shows the season `by` places along; false at the end of the run.
    fn turn_season(&mut self, by: isize) -> bool {
        let mut seasons: Vec<i64> = self.episodes.iter().map(|e| e.season).collect();
        seasons.dedup();
        let turned = seasons
            .iter()
            .position(|s| *s == self.season)
            .and_then(|at| at.checked_add_signed(by))
            .and_then(|at| seasons.get(at));
        if let Some(season) = turned {
            self.season = *season;
            self.row = 0;
        }
        turned.is_some()
    }

    fn rows(&self, sheet: Sheet) -> Vec<Row> {
        let row = |title: &str, detail: &str, checked: bool| Row {
            title: title.to_owned(),
            detail: detail.to_owned(),
            checked,
            marks: Vec::new(),
        };
        if sheet == Sheet::Episodes {
            return self
                .shown_season()
                .map(|e| {
                    let on = e.id == self.item_id;
                    row(&e.title, if on { "Playing" } else { "" }, on)
                })
                .collect();
        }
        if sheet == Sheet::Chapters {
            let at = self.playback.as_ref().map_or(0, |p| p.position_ms);
            let chapters = self.chapters();
            let on = chapters.iter().rposition(|c| c.1 <= at);
            return chapters
                .iter()
                .enumerate()
                .map(|(i, (name, start))| row(name, &clock(*start), on == Some(i)))
                .collect();
        }
        if sheet == Sheet::Channels {
            return self
                .lineup
                .iter()
                .map(|[id, name, now]| {
                    let (name, _) = werk_core::live::channel_meta(name);
                    row(&name, now, *id == self.item_id)
                })
                .collect();
        }
        let Some(playback) = &self.playback else {
            return if sheet == Sheet::Failed {
                vec![row("Try again", "", false), row("Back", "", false)]
            } else {
                Vec::new()
            };
        };
        let version = playback.version();
        match sheet {
            Sheet::Versions => self
                .listed()
                .into_iter()
                .map(|i| {
                    let v = &playback.versions[i];
                    // Matching every badge's pattern is dear, and this is asked
                    // for on every tick while the sheet is open.
                    let marks = self
                        .marked
                        .borrow_mut()
                        .entry(v.id.clone())
                        .or_insert_with(|| {
                            if self.badges.is_empty() {
                                werk_core::badges::plain(&v.about)
                            } else {
                                werk_core::badges::matched(&v.about, &self.badges)
                            }
                        })
                        .clone();
                    let (title, detail) = version_words(v);
                    Row {
                        marks,
                        ..row(&title, &detail, i == playback.current)
                    }
                })
                .collect(),
            Sheet::Audio => {
                let (tracks, on) = playback.audio_tracks();
                let shown = self.listed_audio();
                let mut rows: Vec<_> = shown
                    .iter()
                    .filter_map(|i| Some((*i, tracks.get(*i)?)))
                    .map(|(i, (name, detail))| row(&languages::name(name), detail, i == on))
                    .collect();
                if rows.len() < tracks.len() {
                    rows.push(row("More languages", "", false));
                }
                rows
            }
            Sheet::Subtitles => {
                let (tracks, on) = playback.subtitle_tracks();
                let all: Vec<_> = std::iter::once(("Off".to_owned(), String::new()))
                    .chain(tracks)
                    .collect();
                let mut rows: Vec<_> = self
                    .listed_subtitles()
                    .into_iter()
                    .filter_map(|i| Some((i, all.get(i)?)))
                    .map(|(i, (name, detail))| row(&languages::name(name), detail, i == on))
                    .collect();
                if rows.len() < all.len() {
                    rows.push(row("More languages", "", false));
                }
                for extra in self.extras(on) {
                    let delay = format!("Now {:+.2} s", f64::from(self.delay) / 1000.0);
                    let size = SIZES[self.look.step];
                    let size = format!("{}{}", size[..1].to_uppercase(), &size[1..]);
                    let height = format!("{:.0}%", self.look.lift * 100.0);
                    let (title, now) = match extra {
                        Extra::Earlier => ("Show earlier", delay),
                        Extra::Later => ("Show later", delay),
                        Extra::Size(-1) => ("Smaller subtitles", size),
                        Extra::Size(_) => ("Bigger subtitles", size),
                        Extra::Height(-1) => ("Lower subtitles", height),
                        Extra::Height(_) => ("Raise subtitles", height),
                        Extra::ByEar => ("Sync by ear…", delay),
                        Extra::ToLine => ("Sync to a line…", delay),
                        Extra::AutoSync if self.sync.status.is_empty() => {
                            ("Sync automatically", delay)
                        }
                        Extra::AutoSync => ("Sync automatically", tr(self.sync.status)),
                    };
                    rows.push(row(title, &now, false));
                }
                rows.extend(self.subtitle_status());
                rows
            }
            Sheet::Lines => self
                .lines()
                .iter()
                .map(|(start, text)| row(text, &clock(*start), false))
                .collect(),
            Sheet::ByEar => vec![
                row(
                    "Heard",
                    &self.line_heard.map_or_else(String::new, clock),
                    false,
                ),
                row("Saw", &self.line_saw.map_or_else(String::new, clock), false),
                row("Done", &self.synced, false),
            ],
            Sheet::Quality => QUALITIES
                .iter()
                .map(|q| row(&quality_label(*q), "", *q == self.quality))
                .collect(),
            Sheet::Speed => SPEEDS
                .iter()
                .map(|s| row(&format!("{s}×"), "", *s == self.speed))
                .collect(),
            Sheet::Fit => [
                ("Fit", Fit::Fit),
                ("Crop", Fit::Crop),
                ("Stretch", Fit::Stretch),
            ]
            .iter()
            .map(|(name, f)| row(name, "", *f == self.fit))
            .collect(),
            Sheet::Sleep => {
                std::iter::once(row("Off", "", self.sleep.is_none() && !self.sleep_at_end))
                    .chain(
                        SLEEPS
                            .iter()
                            .map(|m| row(&format!("{m} minutes"), "", false)),
                    )
                    .chain(std::iter::once(row(
                        "At the end of this",
                        "",
                        self.sleep_at_end,
                    )))
                    .collect()
            }
            Sheet::Stats => {
                let Some(v) = version else {
                    return Vec::new();
                };
                let (tracks, on) = playback.audio_tracks();
                let audio = tracks.get(on).map_or("Unknown", |t| &t.0);
                vec![
                    row("Version", &one_line(&v.name), false),
                    row(
                        "Playing",
                        if v.direct {
                            "Directly"
                        } else {
                            "Converted by the server"
                        },
                        false,
                    ),
                    row(
                        "Bitrate",
                        &v.bitrate
                            .map_or("Unknown".into(), |b| format!("{:.1} Mbps", b as f64 / 1e6)),
                        false,
                    ),
                    row("Audio", &languages::name(audio), false),
                    row(
                        "Dynamic range",
                        v.range.as_deref().unwrap_or("Standard"),
                        false,
                    ),
                    row(
                        "Position",
                        &format!(
                            "{} of {}",
                            clock(playback.position_ms),
                            if self.item.as_ref().is_some_and(hides_length) {
                                "–".to_owned()
                            } else {
                                clock(playback.duration_ms)
                            }
                        ),
                        false,
                    ),
                ]
            }
            Sheet::Channels | Sheet::Chapters | Sheet::Episodes => Vec::new(),
            Sheet::Still => vec![row("Continue watching", "", false), row("Stop", "", false)],
            Sheet::Failed => std::iter::once(row("Try again", &self.error, false))
                .chain(
                    playback
                        .versions
                        .iter()
                        .map(|v| row(&one_line(&v.name), &two_lines(&v.detail), false)),
                )
                .chain(std::iter::once(row("Back", "", false)))
                .collect(),
        }
    }

    fn choose(&mut self, loader: &Loader, sheet: Sheet, row: usize) {
        self.sheet = None;
        // The sheet's rows are the filtered ones.
        let row = match sheet {
            Sheet::Versions => match self.listed().get(row) {
                Some(version) => *version,
                // A filter that takes nothing leaves nothing to pick.
                None => {
                    self.sheet = Some(sheet);
                    return;
                }
            },
            _ => row,
        };
        match sheet {
            Sheet::Still => match (row, self.next.clone()) {
                (0, Some(next)) => self.go(next),
                _ => self.leave(),
            },
            Sheet::Versions => match self.ask.take() {
                Some(start) => self.engine(loader, |p| {
                    p.current = row;
                    p.open(start)
                }),
                None => self.engine(loader, |p| p.choose_version(row)),
            },
            Sheet::Audio => {
                let listed = self.listed_audio();
                let Some(row) = listed.get(row).copied() else {
                    self.every_language = true;
                    self.sheet = Some(sheet);
                    return;
                };
                self.engine(loader, |p| p.choose_audio(row));
                self.keep_pick(loader, true);
            }
            Sheet::Subtitles => {
                let listed = self.listed_subtitles();
                let all = self
                    .playback
                    .as_ref()
                    .map_or(0, |p| p.subtitle_tracks().0.len())
                    + 1;
                let more = usize::from(listed.len() < all);
                if more == 1 && row == listed.len() {
                    self.every_language = true;
                    self.sheet = Some(sheet);
                    return;
                }
                let on = self.playback.as_ref().map_or(0, |p| p.subtitle_tracks().1);
                let extra = row
                    .checked_sub(listed.len() + more)
                    .and_then(|i| self.extras(on).get(i).copied());
                match extra {
                    // Stays open, to be pressed again.
                    Some(extra) => {
                        self.adjust(loader, extra);
                        self.sheet = Some(sheet);
                    }
                    // The line about what is being looked for: asked again.
                    None if row >= listed.len() => {
                        if let Some(version) = self.playback.as_ref().and_then(Playback::version) {
                            self.subtitled.remove(&version.id);
                        }
                        self.sheet = Some(sheet);
                    }
                    None => {
                        let row = listed.get(row).copied().unwrap_or(0);
                        self.engine(loader, |p| p.choose_subtitle(row));
                        self.keep_pick(loader, false);
                    }
                }
            }
            Sheet::Quality => {
                if let Some(quality) = QUALITIES.get(row).copied()
                    && quality != self.quality
                {
                    self.restart_at(loader, quality);
                }
            }
            Sheet::Speed => {
                self.speed = SPEEDS.get(row).copied().unwrap_or(1.0);
                self.out
                    .push_back(Action::Player(Command::Speed(self.speed)));
            }
            Sheet::Fit => {
                self.fit = [Fit::Fit, Fit::Crop, Fit::Stretch][row.min(2)];
                self.out.push_back(Action::Player(Command::Fit(self.fit)));
            }
            Sheet::Sleep => {
                self.sleep_at_end = row == SLEEPS.len() + 1;
                self.set_sleep(
                    row.checked_sub(1)
                        .and_then(|i| SLEEPS.get(i))
                        .map(|m| werk_app::clock::now() + Duration::from_secs(m * 60)),
                );
            }
            Sheet::Stats => {}
            Sheet::Lines => {
                let start = self.lines().get(row).map(|l| l.0);
                if let (Some(start), Some(heard)) = (start, self.line_heard.take()) {
                    self.set_delay(loader, heard - start - REACTION_MS);
                }
            }
            Sheet::ByEar => self.tap(loader, row),
            Sheet::Channels => {
                if let Some([id, ..]) = self.lineup.get(row)
                    && *id != self.item_id
                {
                    let id = id.clone();
                    self.go(id);
                }
            }
            Sheet::Episodes => {
                let picked = self.shown_season().nth(row).map(|e| e.id.clone());
                if let Some(id) = picked.filter(|id| *id != self.item_id) {
                    self.go(id);
                }
            }
            Sheet::Chapters => {
                if let Some((_, start)) = self.chapters().get(row) {
                    let start = *start;
                    self.seek_to(loader, start);
                }
            }
            Sheet::Failed => {
                let count = self.playback.as_ref().map_or(0, |p| p.versions.len());
                if row == 0 {
                    if self.playback.is_some() {
                        self.engine(loader, |p| p.choose_version(p.current));
                    } else {
                        self.fetch(loader);
                    }
                } else if row <= count {
                    self.engine(loader, |p| p.choose_version(row - 1));
                } else {
                    self.leave();
                }
            }
        }
        self.show_osd();
    }

    /// How bright subtitles are drawn, in percent: less over HDR video.
    fn brightness(&self) -> u32 {
        let version = self.playback.as_ref().and_then(|p| p.version());
        if version.is_some_and(|v| v.range.is_some()) {
            self.look.hdr_brightness
        } else {
            100
        }
    }

    /// Hands the track to libass, unless the viewer's own look is to apply.
    fn style(&mut self, loader: &Loader, feed: impl FnOnce(&mut Styled)) {
        let user = loader.client().user();
        if settings::on(loader.store(), &user, "subtitleOverrideStyled") {
            return;
        }
        let (family, font) = subtitle_font(&settings::get(loader.store(), &user, "subtitleFont"));
        if let Some(mut styled) = Styled::new(1280, 720, family, font) {
            feed(&mut styled);
            self.styled = Some(Arc::new(Mutex::new(styled)));
        }
    }

    /// Draws the frame due at `ms`, away from the screen thread, one at a time.
    fn draw_styled(&mut self, loader: &Loader, ms: i64) {
        let Some(styled) = self.styled.clone().filter(|_| !self.drawing) else {
            return;
        };
        self.drawing = true;
        let of = styled.clone();
        let lines = std::mem::take(&mut self.pending);
        self.spawn(
            loader,
            async move {
                tokio::task::spawn_blocking(move || {
                    let mut styled = styled.lock().ok()?;
                    for (event, start, duration) in lines {
                        styled.line(&event, start, duration);
                    }
                    styled.render(ms)
                })
                .await
                .ok()
                .flatten()
            },
            move |p, _, painted| {
                if p.styled.as_ref().is_some_and(|s| Arc::ptr_eq(s, &of)) {
                    p.drawing = false;
                    if painted.is_some() {
                        p.painted = painted;
                    }
                }
            },
        );
    }

    /// Fetches the chosen subtitles when the choice changes.
    fn subtitles(&mut self, loader: &Loader) {
        let Some(playback) = &self.playback else {
            return;
        };
        let version = playback.version().map(|v| v.id.clone()).unwrap_or_default();
        if playback.subtitle == self.cue_index && version == self.cue_version {
            return;
        }
        self.cue_index = playback.subtitle;
        self.cue_version.clone_from(&version);
        self.cues = None;
        if self.styled.take().is_some() {
            self.painted = Some(None);
        }
        self.drawing = false;
        self.sync = Sync::default();
        self.sync_ratio = 1.0;
        let kept = self
            .delay_key()
            .and_then(|k| loader.store().get_setting("device", &k).ok()?)
            .unwrap_or_default();
        self.sync.fixed = kept.ends_with('!');
        self.delay = kept.trim_end_matches('!').parse().unwrap_or(0);
        let Some(track) = playback.version().and_then(|v| {
            v.subtitles
                .iter()
                .find(|t| Some(t.index) == playback.subtitle)
        }) else {
            return;
        };
        let Some(url) = &track.url else {
            return;
        };
        let client = loader.client().clone();
        let relative = !url.starts_with("http");
        let same_host = !relative
            && reqwest::Url::parse(url)
                .ok()
                .zip(reqwest::Url::parse(&client.base).ok())
                .is_some_and(|(a, b)| a.host_str() == b.host_str());
        let url = if relative {
            format!("{}{url}", client.base.clone())
        } else {
            url.clone()
        };
        let codec_lower = track.codec.to_ascii_lowercase();
        let format_hint = if codec_lower == "ass"
            || codec_lower == "ssa"
            || url.contains(".ass")
            || url.contains(".ssa")
        {
            Some(SubtitleFormat::Ass)
        } else if codec_lower == "srt" || url.contains(".srt") {
            Some(SubtitleFormat::Srt)
        } else if codec_lower == "vtt" || codec_lower == "webvtt" || url.contains(".vtt") {
            Some(SubtitleFormat::Vtt)
        } else {
            None
        };
        let index = self.cue_index;
        let auth = (relative || same_host).then(|| client.authorization());
        self.spawn(
            loader,
            async move {
                const MAX_SUB_BYTES: usize = 8 * 1024 * 1024;
                let mut req = client.http().get(url);
                if let Some(auth) = auth {
                    req = req.header("Authorization", auth);
                }
                let mut response = req.send().await.ok()?;
                if !response.status().is_success() {
                    return None;
                }
                if response
                    .content_length()
                    .is_some_and(|n| n > MAX_SUB_BYTES as u64)
                {
                    return None;
                }
                let mut raw = Vec::new();
                while let Ok(Some(chunk)) = response.chunk().await {
                    if raw.len().saturating_add(chunk.len()) > MAX_SUB_BYTES {
                        return None;
                    }
                    raw.extend_from_slice(&chunk);
                }
                let text = decode(&raw);
                let trimmed = text.trim_start_matches('\u{feff}').trim_start();
                let format = if trimmed.starts_with("[Script Info]")
                    || trimmed.starts_with("[script info]")
                {
                    SubtitleFormat::Ass
                } else if trimmed.starts_with("WEBVTT") {
                    SubtitleFormat::Vtt
                } else {
                    format_hint.unwrap_or(SubtitleFormat::Srt)
                };
                let cues = SubtitleTrack::parse(&text, format).ok();
                Some((cues?, (format == SubtitleFormat::Ass).then_some(text)))
            },
            move |p, loader, found| {
                if p.cue_index == index && p.cue_version == version {
                    let (cues, script) = match found {
                        Some((cues, script)) => (Some(cues), script),
                        None => (None, None),
                    };
                    p.cues = cues;
                    if let Some(script) = script {
                        p.style(loader, |s| s.script(script.as_bytes()));
                    }
                    p.start_sync(loader);
                }
            },
        );
    }

    /// What another device asks of what is playing.
    fn transport(&mut self, loader: &Loader, asked: Transport) {
        let key = match asked {
            Transport::Pause => Key::Pause,
            Transport::Unpause => Key::Play,
            Transport::Toggle => Key::PlayPause,
            Transport::Stop => Key::Stop,
            Transport::Next => Key::Next,
            Transport::Previous => Key::Previous,
            Transport::Rewind => Key::Rewind,
            Transport::FastForward => Key::FastForward,
            Transport::Seek(ms) => return self.seek_to(loader, ms),
        };
        self.key(loader, key, false);
    }

    fn key(&mut self, loader: &Loader, key: Key, repeat: bool) {
        UNATTENDED.store(0, Ordering::Relaxed);
        let step = 1000
            * settings::get(
                loader.store(),
                &loader.client().user(),
                "aiostreams-web-controls-seek-step",
            )
            .parse::<i64>()
            .unwrap_or(10)
            * if repeat { 3 } else { 1 };
        if let Some(sheet) = self.sheet {
            let count = self.rows(sheet).len();
            match key {
                Key::Up => self.row = self.row.saturating_sub(1),
                Key::Down => self.row = (self.row + 1).min(count.saturating_sub(1)),
                Key::Select if !repeat => self.choose(loader, sheet, self.row),
                // Right steps through the quick filters, and back to all.
                Key::Right if sheet == Sheet::Versions && !self.filters.is_empty() => {
                    let next = self.filter.map_or(0, |f| f + 1);
                    self.filter = Some(next).filter(|f| *f < self.filters.len());
                    self.row = 0;
                }
                Key::Right if sheet == Sheet::Episodes => {
                    self.turn_season(1);
                }
                Key::Left if sheet == Sheet::Episodes && self.turn_season(-1) => {}
                Key::Back | Key::Left if self.ask.is_some() => self.leave(),
                Key::Back | Key::Left if sheet == Sheet::Still => self.leave(),
                Key::Back | Key::Left if sheet != Sheet::Failed => {
                    self.sheet = None;
                    self.show_osd();
                }
                Key::Back | Key::Stop => self.leave(),
                _ => {}
            }
            return;
        }
        if self.live {
            match key {
                Key::Digit(digit) => {
                    let mut typed = self.typed.take().map(|t| t.0).unwrap_or_default();
                    typed.push(char::from(b'0' + digit));
                    // Four digits at most, the newest kept.
                    if typed.len() > 4 {
                        typed.remove(0);
                    }
                    self.typed = Some((typed, werk_app::clock::now()));
                    return self.show_osd();
                }
                Key::PreviousChannel => {
                    if let Some(before) = loader.tuned_before() {
                        self.go(before);
                    }
                    return;
                }
                Key::Select if self.typed.is_some() => return self.tune_typed(),
                _ => {}
            }
        }
        match key {
            Key::Play => self.pause(loader, false),
            Key::Pause => self.pause(loader, true),
            Key::PlayPause => {
                self.toggle(loader);
                self.show_osd();
            }
            Key::Stop => self.leave(),
            Key::FastForward => self.seek_by(step.max(30_000)),
            Key::Rewind => self.seek_by(-step.max(30_000)),
            Key::Next | Key::ChannelUp => {
                if let Some(next) = self.next.clone() {
                    self.go(next);
                }
            }
            Key::Previous | Key::ChannelDown => {
                if let Some(previous) = self.previous.clone() {
                    self.go(previous);
                }
            }
            Key::Info => self.open_sheet(Sheet::Stats),
            // With the controls away, up and down change channel.
            Key::Up if self.live && !self.osd() => {
                if let Some(previous) = self.previous.clone() {
                    self.go(previous);
                }
            }
            Key::Down if self.live && !self.osd() => {
                if let Some(next) = self.next.clone() {
                    self.go(next);
                }
            }
            Key::Back => {
                if self.seeking.take().is_some() {
                    self.show_osd();
                } else if self.countdown.is_some_and(|c| !c.1) {
                    self.countdown = self.countdown.map(|c| (c.0, true));
                } else if self.osd() {
                    self.osd_until = None;
                    self.button = None;
                } else {
                    self.leave();
                }
            }
            Key::Left if self.button.is_none() || !self.osd() => {
                self.button = None;
                let steps = self.held_steps();
                self.seek_by(-step * steps);
            }
            Key::Right if self.button.is_none() || !self.osd() => {
                self.button = None;
                let steps = self.held_steps();
                self.seek_by(step * steps);
            }
            Key::Left => {
                self.button = self.button.map(|b| b.saturating_sub(1));
                self.show_osd();
            }
            Key::Right => {
                let last = self.buttons().len() - 1;
                self.button = self.button.map(|b| (b + 1).min(last));
                self.show_osd();
            }
            Key::Down => {
                if self.osd() && self.button.is_none() {
                    let buttons = self.buttons();
                    self.button = buttons.iter().position(|b| *b == Button::Toggle);
                }
                self.show_osd();
            }
            Key::Up => {
                self.button = None;
                self.show_osd();
            }
            Key::Select if !repeat => self.select(loader),
            _ => {}
        }
    }

    fn select(&mut self, loader: &Loader) {
        let osd = self.osd();
        if !osd {
            if self.countdown.is_some_and(|c| !c.1)
                && let Some(next) = self.next.clone()
            {
                return self.go(next);
            }
            let skip = self
                .playback
                .as_ref()
                .and_then(|p| p.offered().map(|s| s.end_ms));
            if let Some(end) = skip {
                return self.seek_to(loader, end);
            }
        }
        match self.button.filter(|_| osd) {
            None => {
                if self.seeking.is_some() {
                    self.commit_seek(loader);
                } else {
                    self.toggle(loader);
                }
            }
            Some(i) => match self.buttons().get(i) {
                Some(Button::Toggle) => self.toggle(loader),
                Some(Button::Next) => {
                    if let Some(next) = self.next.clone() {
                        self.go(next);
                    }
                }
                Some(Button::Previous) => {
                    if let Some(previous) = self.previous.clone() {
                        self.go(previous);
                    }
                }
                Some(Button::Versions) => self.open_sheet(Sheet::Versions),
                Some(Button::Audio) => self.open_sheet(Sheet::Audio),
                Some(Button::Subtitles) => self.open_sheet(Sheet::Subtitles),
                Some(Button::Speed) => self.open_sheet(Sheet::Speed),
                Some(Button::Fit) => self.open_sheet(Sheet::Fit),
                Some(Button::Sleep) => self.open_sheet(Sheet::Sleep),
                Some(Button::Stats) => self.open_sheet(Sheet::Stats),
                Some(Button::LastChannel) => {
                    if let Some(before) = loader.tuned_before() {
                        self.go(before);
                    }
                }
                Some(Button::Channels) => self.open_sheet(Sheet::Channels),
                Some(Button::Chapters) => self.open_sheet(Sheet::Chapters),
                Some(Button::Episodes) => self.open_sheet(Sheet::Episodes),
                Some(Button::Quality) => self.open_sheet(Sheet::Quality),
                Some(Button::GoLive) => {
                    // Opened again, a channel joins at its edge.
                    (self.behind, self.paused_at) = (Duration::ZERO, None);
                    self.engine(loader, |p| {
                        let mut out = p.set_paused(false);
                        out.extend(p.choose_version(p.current));
                        out
                    });
                }
                Some(Button::FromStart) => {
                    if let Some(programme) = self.on_now().map(|s| s.id.clone()) {
                        self.out.push_back(Action::Replace(Route::Play {
                            item_id: programme,
                            start_ms: Some(0),
                            version: None,
                        }));
                    }
                }
                None => {}
            },
        }
        self.show_osd();
    }

    /// Whether the next item is due for a background `PlaybackInfo` pre-warm.
    fn should_prewarm(
        live: bool,
        sleep_at_end: bool,
        started: bool,
        duration_ms: i64,
        position_ms: i64,
        next_id: Option<&str>,
        prewarmed_next: Option<&str>,
    ) -> bool {
        if live || sleep_at_end || !started || duration_ms <= 0 {
            return false;
        }
        if duration_ms.saturating_sub(position_ms) > PREWARM_LEAD_MS {
            return false;
        }
        let Some(next_id) = next_id else {
            return false;
        };
        prewarmed_next != Some(next_id)
    }

    /// Warms `Client::playback_cache` for the next episode/item two minutes
    /// before the end so advancing skips waiting on addon scrapes.
    fn prewarm_next(&mut self, loader: &Loader) {
        let Some(playback) = &self.playback else {
            return;
        };
        let due = Self::should_prewarm(
            self.live,
            self.sleep_at_end,
            playback.started,
            playback.duration_ms,
            playback.position_ms,
            self.next.as_deref(),
            self.prewarmed_next.as_deref(),
        );
        if !due {
            return;
        }
        let Some(next_id) = self.next.clone() else {
            return;
        };
        self.prewarmed_next = Some(next_id.clone());
        let client = loader.client().clone();
        let user = client.user();
        let device = crate::device();
        let quality = Some(self.quality).filter(|q| *q > 0);
        self.spawn(
            loader,
            async move {
                let mut body = json!({
                    "UserId": user,
                    "DeviceProfile": profile(device, quality),
                    "SkipSubtitles": true,
                    "AllVersions": true,
                    "EnableRequiredHttpHeaders": true,
                    "EnableYouTube": true,
                });
                if let Some(bitrate) = quality {
                    body["MaxStreamingBitrate"] = bitrate.into();
                }
                let query = [("userId", user)];
                let _ = client.playback_info(&next_id, &query, &body, false).await;
            },
            |_, _, ()| {},
        );
    }

    /// Offers the next episode near the end, and plays it when the count ends.
    fn offer_next(&mut self, loader: &Loader, now: Instant) {
        self.prewarm_next(loader);
        // The question waits; a fresh countdown would answer it.
        if self.sheet == Some(Sheet::Still) {
            return;
        }
        let Some(playback) = &self.playback else {
            return;
        };
        if self.live || self.next.is_none() || self.sleep_at_end || !playback.started {
            return;
        }
        let user = loader.client().user();
        let number = |key: &str| {
            settings::get(loader.store(), &user, key)
                .parse::<i64>()
                .unwrap_or(30)
        };
        let prompt = settings::get(loader.store(), &user, "nextPrompt");
        let credits = playback
            .segments
            .iter()
            // Credits in the middle of an episode don't end it.
            .find(|s| {
                s.kind == "Outro"
                    && s.end_ms * 10 >= playback.duration_ms * 9
                    && playback.duration_ms - s.end_ms <= CREDITS_TAIL_MS
            })
            .map(|s| s.start_ms)
            .filter(|_| prompt == "credits");
        let at = credits.unwrap_or(playback.duration_ms - number("nextLead") * 1000);
        let due = prompt != "off" && playback.duration_ms > 0 && playback.position_ms >= at;
        match (due, self.countdown) {
            (true, None) => {
                let wait = Duration::from_secs(number("nextCountdown") as u64);
                self.countdown = Some((now + wait, false));
            }
            (false, Some(_)) => self.countdown = None,
            (true, Some((until, false))) if now >= until && self.autoplay => {
                self.advance(loader);
            }
            _ => {}
        }
    }

    fn set_sleep(&mut self, until: Option<Instant>) {
        self.sleep = until;
        if let Ok(mut kept) = SLEEP.lock() {
            *kept = until;
        }
    }

    fn position(&self, now: Instant) -> i64 {
        let Some(playback) = &self.playback else {
            return 0;
        };
        if playback.paused || playback.buffering {
            return playback.position_ms;
        }
        let since = now.saturating_duration_since(self.heard).as_millis() as i64;
        playback.position_ms + since.min(1000)
    }
}

impl View for PlayPage {
    fn message(&mut self, cx: &mut Ctx, msg: Msg) -> Option<Msg> {
        match msg {
            Msg::Remote(Remote::Transport(asked)) => {
                self.transport(cx.loader, asked);
                None
            }
            Msg::Remote(Remote::Queue { ids, soon }) => {
                self.enqueue(cx.loader, ids, soon);
                None
            }
            other => Some(other),
        }
    }

    fn route(&self) -> &Route {
        &self.route
    }

    fn open(&mut self, cx: &mut Ctx) {
        self.token = cx.token;
        self.fetch(cx.loader);
    }

    fn input(&mut self, cx: &mut Ctx, input: Input, _now: Instant) -> Option<Action> {
        if let Input::Press { key, repeat } = input {
            self.key(cx.loader, key, repeat);
        }
        None
    }

    fn data(&mut self, cx: &mut Ctx, data: Box<dyn Any + Send>) {
        if let Ok(apply) = data.downcast::<Apply>() {
            apply(self, cx.loader);
        }
    }

    fn close(&mut self, cx: &mut Ctx) -> Vec<Command> {
        party::left_player(&self.item_id);
        self.engine(cx.loader, Playback::stop);
        self.out
            .drain(..)
            .filter_map(|action| match action {
                Action::Player(command) => Some(command),
                _ => None,
            })
            .collect()
    }

    fn player(&mut self, cx: &mut Ctx, event: Event) {
        if matches!(event, Event::Position { .. } | Event::Loaded { .. }) {
            self.heard = werk_app::clock::now();
        }
        if matches!(event, Event::Loaded { .. }) {
            self.loaded = true;
        }
        self.engine(cx.loader, |p| p.event(event));
    }

    fn take_action(&mut self) -> Option<Action> {
        self.out.pop_front()
    }

    fn deadline(&self) -> Option<Instant> {
        Some(self.ticked + FRAME)
    }

    fn timed(&mut self, cx: &mut Ctx, now: Instant) {
        if now < self.ticked + FRAME {
            return;
        }
        let step = now.duration_since(self.ticked).as_millis() as u64;
        self.ticked = now;
        // Nothing is open while the versions are being asked about, so nothing
        // may stall and move on by itself.
        if self.ask.is_none() {
            self.engine(cx.loader, |p| p.tick(step));
        }
        if self
            .typed
            .as_ref()
            .is_some_and(|(_, at)| now >= *at + Duration::from_millis(1500))
        {
            self.tune_typed();
        }
        if self.seeking.is_some_and(|s| now >= s.1) {
            self.commit_seek(cx.loader);
        }
        // Also while paused: the pause screen takes over from the controls.
        if self.osd_until.is_some_and(|t| now >= t) {
            self.osd_until = None;
            self.button = None;
        }
        if let Some(until) = self.sleep {
            let left = until.saturating_duration_since(now);
            if left.is_zero() {
                self.set_sleep(None);
                self.engine(cx.loader, |p| p.set_paused(true));
                self.out.push_back(Action::Player(Command::Volume(1.0)));
            } else if left < Duration::from_secs(10) {
                let volume = left.as_secs_f32() / 10.0;
                self.out.push_back(Action::Player(Command::Volume(volume)));
            }
        }
        // A scene one release cut moves what follows it.
        let drifted = self.sync.at.is_some_and(|at| {
            self.playback
                .as_ref()
                .is_some_and(|p| (p.position_ms - at).abs() > SYNC_EVERY_MS)
        });
        if drifted {
            self.match_lines(cx.loader, false);
        }
        if let Some(around) = queue::around(&self.item_id) {
            self.previous = around.previous;
            let (next, title) = around.next.unzip();
            self.next = next;
            self.next_title = title.unwrap_or_default();
            self.next_playlist = around.playlist_name;
        }
        self.offer_next(cx.loader, now);
        self.keep_in_step(cx.loader);
    }

    fn sync(&mut self, cx: &mut Ctx) {
        self.later_subtitles(cx.loader);
        self.subtitles(cx.loader);
        let ui = cx.app.global::<Player>();
        let now = werk_app::clock::now();
        let item = self.item.as_ref();
        let series = item.and_then(|i| i.series_name.clone());
        let name = item.and_then(|i| i.name.clone()).unwrap_or_default();
        let (title, subtitle) = match (series, item) {
            (Some(series), Some(i)) => {
                let code = werk_core::format::episode_code(i.parent_index_number, i.index_number)
                    .unwrap_or_default();
                (series, format!("{code}  {name}"))
            }
            _ => (
                name,
                item.and_then(|i| i.production_year)
                    .map(|y| y.to_string())
                    .unwrap_or_default(),
            ),
        };
        let (title, subtitle) = match &self.typed {
            Some((typed, _)) => (typed.clone(), "Channel".to_owned()),
            None if self.live => {
                let programme = self.on_now().map(|s| s.title.clone()).unwrap_or_default();
                let behind = self.behind_by(now).as_secs();
                if behind == 0 {
                    (title, programme)
                } else {
                    let behind = clock(behind as i64 * 1000);
                    (title, format!("{behind} behind  {programme}"))
                }
            }
            None => (title, subtitle),
        };
        ui.set_title(title.into());
        ui.set_subtitle(subtitle.trim().into());
        let logo = item.and_then(|i| {
            let artwork = Artwork {
                client: cx.loader.client(),
                ratio: cx.ratio,
            };
            artwork.logo(i, LOGO.0)
        });
        let fit = ArtFit::Within {
            width: cx.px(LOGO.0),
            height: cx.px(LOGO.1),
        };
        let loader = cx.loader;
        ui.set_logo(
            cx.pictures
                .get(logo, fit, |url, fit| loader.picture(url, fit)),
        );
        ui.set_overview(
            item.and_then(|i| i.overview.clone())
                .unwrap_or_default()
                .into(),
        );
        let p = self.playback.as_ref();
        let duration = p.map_or(0, |p| p.duration_ms);
        let position = self.seeking.map_or_else(|| self.position(now), |s| s.0);
        ui.set_live(self.live);
        let preview = self
            .seeking
            .filter(|_| self.look.thumbnails)
            .and_then(|(at, _)| {
                let item = self.item.as_ref()?;
                let version = &self.playback.as_ref()?.version()?.id;
                let sheets = Sheets::read(&item.trickplay, version)?;
                Some((sheets, sheets.tile(at), item.id.clone()))
            });
        if let Some((sheets, tile, id)) = preview {
            let client = cx.loader.client();
            let key = client.token.clone().unwrap_or_default();
            let url = client.url(
                &format!("/Videos/{id}/Trickplay/{}/{}.jpg", sheets.width, tile.sheet),
                &[("api_key", key)],
            );
            let (width, height) = sheets.sheet_size();
            let fit = ArtFit::Within {
                width: width as u32,
                height: height as u32,
            };
            let loader = cx.loader;
            ui.set_sheet_picture(
                cx.pictures
                    .get(Some(url), fit, |url, fit| loader.picture(url, fit)),
            );
            ui.set_tile_x(tile.x as i32);
            ui.set_tile_y(tile.y as i32);
            ui.set_tile_width(sheets.width as i32);
            ui.set_tile_height(sheets.height as i32);
        } else {
            ui.set_tile_width(0);
        }
        let paused = p.is_some_and(|p| p.paused);
        let osd = self.osd();
        let hud_visible = osd || paused || self.sheet.is_some();
        // A replay keeps its length, end and progress to itself.
        let hidden = self.item.as_ref().is_some_and(hides_length);
        if hud_visible {
            let aired = self.on_now().filter(|_| self.live).map(|s| {
                let share = (jiff::Timestamp::now().as_millisecond() - s.start) as f32
                    / (s.end - s.start).max(1) as f32;
                (
                    clock_time(s.start),
                    clock_time(s.end),
                    share.clamp(0.0, 1.0),
                )
            });
            ui.set_elapsed(clock(position).into());
            ui.set_remaining(if duration > 0 && self.look.time_left {
                format!("-{}", clock(duration - position)).into()
            } else if duration > 0 {
                clock(duration).into()
            } else {
                Default::default()
            });
            ui.set_progress(if duration > 0 {
                (position as f32 / duration as f32).clamp(0.0, 1.0)
            } else {
                0.0
            });
            if let Some((from, to, share)) = aired {
                ui.set_elapsed(from.into());
                ui.set_remaining(to.into());
                ui.set_progress(share);
            }
            if hidden {
                ui.set_remaining(Default::default());
                ui.set_progress(0.0);
            }
        }
        if hud_visible {
            let ends = jiff::Zoned::now()
                .checked_add(jiff::Span::new().milliseconds((duration - position).max(0)))
                .map(|t| t.strftime(current::clock_format()).to_string())
                .ok()
                .filter(|_| !hidden)
                .unwrap_or_default();
            let clock = match self.look.clock {
                "" => String::new(),
                format => jiff::Zoned::now().strftime(format).to_string(),
            };
            ui.set_clock(clock.into());
            ui.set_ends(if duration > 0 && !self.live {
                current::tr1("Ends at {endsAt}", "endsAt", &ends).into()
            } else {
                Default::default()
            });
        }
        ui.set_buffering(
            self.ask.is_none()
                && self.sheet != Some(Sheet::Failed)
                && p.is_none_or(|p| p.buffering),
        );
        ui.set_covering(!self.loaded);
        ui.set_osd(osd);
        ui.set_paused(paused && !osd && self.sheet.is_none() && self.loaded);
        if hud_visible {
            let buttons: Vec<PlayerButton> = self
                .buttons()
                .into_iter()
                .enumerate()
                .map(|(i, b)| PlayerButton {
                    icon: b.icon(paused).into(),
                    label: tr(b.label()).into(),
                    // An open sheet holds focus, not the button under it.
                    focused: self.sheet.is_none() && self.button == Some(i),
                })
                .collect();
            model(&ui.get_buttons(), |m| ui.set_buttons(m), buttons);
        }
        ui.set_seek_focused(self.sheet.is_none() && self.button.is_none());
        let offered = p.and_then(|p| p.offered());
        ui.set_skip(offered.map_or_else(String::new, |s| tr(s.label())).into());
        let next = self.countdown.filter(|c| !c.1);
        let secs = next.filter(|_| self.autoplay).map_or(0, |c| {
            c.0.saturating_duration_since(now).as_secs() as i32 + 1
        });
        ui.set_next(if next.is_some() {
            self.next_title.as_str().into()
        } else {
            Default::default()
        });
        let next_heading = if next.is_some() {
            if !self.next_playlist.is_empty() {
                let label = current::tr1(
                    "Next in {playlistName}",
                    "playlistName",
                    &self.next_playlist,
                );
                if secs > 0 {
                    format!("{label} · {secs}")
                } else {
                    label
                }
            } else if secs > 0 {
                format!("{} {secs}", tr("Next in"))
            } else {
                tr("Next episode")
            }
        } else {
            String::new()
        };
        ui.set_next_heading(next_heading.into());
        ui.set_countdown(secs);
        let at = self.position(now);
        // libass renders its own styled overlay; skip plain cue lookup while active.
        let (styled, cue) = if self.styled.is_some() {
            let ratio = if self.sync_ratio > 0.0 {
                self.sync_ratio
            } else {
                1.0
            };
            let scaled_ms = ((at - i64::from(self.delay)) as f64 / ratio) as i64;
            self.draw_styled(cx.loader, scaled_ms);
            (werk_core::subtitles::CueStyle::default(), String::new())
        } else {
            let styled = self
                .cues
                .as_ref()
                .map(|c| c.active_style(at, -self.delay))
                .unwrap_or_default();
            let cue = self
                .cues
                .as_ref()
                .and_then(|c| c.active_text(at, -self.delay))
                .unwrap_or_default();
            (styled, cue)
        };
        match self.painted.take() {
            Some(Some(mut overlay)) => {
                let brightness = self.brightness();
                if brightness < 100 {
                    for pixel in overlay.pixels.chunks_mut(4) {
                        for channel in pixel.iter_mut().take(3) {
                            *channel = (u32::from(*channel) * brightness / 100) as u8;
                        }
                    }
                }
                let buffer = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(
                    &overlay.pixels,
                    overlay.width,
                    overlay.height,
                );
                ui.set_styled(slint::Image::from_rgba8(buffer));
                ui.set_styled_x(overlay.x as f32);
                ui.set_styled_y(overlay.y as f32);
                ui.set_styled_width(overlay.width as f32);
                ui.set_styled_height(overlay.height as f32);
            }
            Some(None) => ui.set_styled_width(0.0),
            None => {}
        }
        ui.set_cue(cue.into());
        if !self.look.font.0.is_empty() {
            ui.set_cue_font(self.look.font.0.into());
        }
        ui.set_cue_size(self.look.size);
        ui.set_cue_color(slint::Color::from_argb_encoded(dimmed(
            styled.color.unwrap_or(self.look.color),
            self.brightness(),
        )));
        ui.set_cue_italic(styled.italic);
        ui.set_cue_top(styled.top);
        ui.set_cue_bold(self.look.bold || styled.bold);
        ui.set_cue_outline(self.look.outline);
        ui.set_cue_edge(slint::Color::from_argb_encoded(self.look.edge));
        ui.set_cue_back(slint::Color::from_argb_encoded(self.look.back));
        ui.set_cue_lift(self.look.lift);
        ui.set_cue_shadow(self.look.shadow);
        let heading = match self.sheet {
            None => "",
            Some(Sheet::Versions) => match self.filter.and_then(|i| self.filters.get(i)) {
                Some(filter) => &filter.name,
                None => "Versions",
            },
            Some(Sheet::Audio) => "Audio",
            Some(Sheet::Subtitles) => "Subtitles",
            Some(Sheet::Speed) => "Speed",
            Some(Sheet::Quality) => "Quality",
            Some(Sheet::Lines) => "Sync to a line",
            Some(Sheet::ByEar) => "Sync by ear",
            Some(Sheet::Fit) => "Picture",
            Some(Sheet::Sleep) => "Sleep timer",
            Some(Sheet::Stats) => "Statistics",
            Some(Sheet::Still) => "Are you still watching?",
            Some(Sheet::Channels) => "Channels",
            Some(Sheet::Chapters) => "Chapters",
            Some(Sheet::Episodes) => self
                .shown_season()
                .next()
                .map_or("Episodes", |e| &e.season_name),
            Some(Sheet::Failed) => "Playback failed",
        };
        ui.set_sheet(tr(heading).into());
        let rows = self.sheet.map(|s| self.rows(s)).unwrap_or_default();
        // Versions say more about themselves, so fewer fit.
        let tall = matches!(
            self.sheet,
            Some(Sheet::Versions | Sheet::Failed | Sheet::Channels)
        );
        let fit = if tall { ROWS * 2 / 3 } else { ROWS };
        ui.set_tall(tall);
        let badged = matches!(self.sheet, Some(Sheet::Versions));
        ui.set_badged(badged);
        let fit = if badged { ROWS / 2 } else { fit };
        let first = self
            .row
            .saturating_sub(fit / 2)
            .min(rows.len().saturating_sub(fit));
        let shown: Vec<PlayerRow> = rows
            .into_iter()
            .enumerate()
            .skip(first)
            .take(fit)
            .map(|(i, r)| PlayerRow {
                title: tr(&r.title).into(),
                detail: r.detail.into(),
                chips: {
                    let drawn: Vec<PlayerChip> = r
                        .marks
                        .iter()
                        .map(|mark| {
                            let image = mark.image.clone().map(|url| {
                                let fit = ArtFit::Within {
                                    width: cx.px(88.0),
                                    height: cx.px(18.0),
                                };
                                let loader = cx.loader;
                                cx.pictures
                                    .get(Some(url), fit, |url, fit| loader.picture(url, fit))
                            });
                            let image = image.filter(|i| i.size().width > 0);
                            PlayerChip {
                                label: mark.label.as_str().into(),
                                pictured: image.is_some(),
                                image: image.unwrap_or_default(),
                            }
                        })
                        .collect();
                    // The same model for the same chips, so an unchanged row
                    // isn't drawn again.
                    let key = drawn
                        .iter()
                        .map(|c| format!("{}{}|", c.label, c.pictured))
                        .collect::<String>();
                    self.chips
                        .entry(key)
                        .or_insert_with(|| ModelRc::from(Rc::new(VecModel::from(drawn))))
                        .clone()
                },
                checked: r.checked,
                focused: i == self.row,
            })
            .collect();
        model(&ui.get_rows(), |m| ui.set_rows(m), shown);
    }

    fn chrome(&self) -> Chrome {
        Chrome {
            shown: false,
            ..Default::default()
        }
    }
}

/// Keeps the model Slint has, telling it only what changed.
fn model<T: Clone + PartialEq + 'static>(
    held: &ModelRc<T>,
    set: impl FnOnce(ModelRc<T>),
    next: Vec<T>,
) {
    use slint::Model;
    match held.as_any().downcast_ref::<VecModel<T>>() {
        Some(model) => update(model, next),
        None => set(ModelRc::from(Rc::new(VecModel::from(next)))),
    }
}

#[cfg(test)]
mod look_tests {
    use std::time::{Duration, Instant};

    use werk_app::route::Route;

    use super::{PlayPage, Sheet};

    use super::Look;

    #[test]
    fn subtitles_follow_the_settings() {
        let look = Look::read(|key| {
            match key {
                "subtitleSize" => "large",
                "subtitleColor" => "#ffff00",
                "subtitleBold" => "true",
                "subtitleOutline" => "none",
                "subtitleBackgroundOpacity" => "100",
                "subtitlePosition" => "10",
                "timeFormat" => "12",
                _ => "",
            }
            .into()
        });
        assert_eq!(look.color, 0xffff_ff00);
        assert!(look.bold && look.size > 28.0);
        assert_eq!((look.outline, look.back >> 24), (0.0, 255));
        assert!((look.lift - 0.1).abs() < 1e-6);
        assert_eq!(look.clock, "%-I:%M %p");
    }

    #[test]
    fn the_clock_can_be_turned_off() {
        let look = Look::read(|key| match key {
            "aiostreams-web-controls-clock" => "false".into(),
            _ => String::new(),
        });
        assert_eq!(look.clock, "");
    }

    #[test]
    fn the_episode_sheet_shows_one_season_and_turns_to_the_others() {
        let mut page = PlayPage::new(Route::Play {
            item_id: "b".into(),
            start_ms: None,
            version: None,
        });
        page.episodes = [("a", 1, 1), ("b", 2, 1), ("c", 2, 2)]
            .map(|(id, season, n)| {
                super::Listed::read(&serde_json::json!({
                    "Id": id, "ParentIndexNumber": season, "IndexNumber": n, "Name": id,
                }))
            })
            .into();
        page.open_sheet(Sheet::Episodes);
        let rows = page.rows(Sheet::Episodes);
        assert_eq!((rows.len(), rows[0].title.as_str()), (2, "1. b"));
        assert!(rows[0].checked && !page.turn_season(1));
        assert!(page.turn_season(-1));
        assert_eq!(page.rows(Sheet::Episodes)[0].title, "1. a");
    }

    #[test]
    fn a_quality_is_named_by_what_fits_in_it() {
        assert_eq!(super::quality_label(0), "Original");
        assert_eq!(super::quality_label(8_000_000), "720p, 8 Mbps");
        assert_eq!(super::quality_label(1_000_000), "360p, 1 Mbps");
    }

    #[test]
    fn a_paused_channel_falls_behind_and_stays_there_on_resume() {
        let mut page = PlayPage::new(Route::Play {
            item_id: "c1".into(),
            start_ms: None,
            version: None,
        });
        page.live = true;
        let start = Instant::now();
        page.paused_at = Some(start);
        let later = start + Duration::from_secs(12);
        assert_eq!(page.behind_by(later), Duration::from_secs(12));
        page.note_pause(later);
        assert_eq!(page.behind_by(later + Duration::from_secs(5)).as_secs(), 12);
        page.lineup = vec![
            ["c1".into(), "UK: One FHD".into(), "News".into()],
            ["c2".into(), "Two".into(), String::new()],
        ];
        let rows = page.rows(Sheet::Channels);
        assert_eq!(
            (rows[0].title.as_str(), rows[0].checked, rows[1].checked),
            ("One", true, false)
        );
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn play_lists_the_versions_unless_one_was_picked() {
        assert!(super::asks(false, false, 1));
        assert!(!super::asks(false, true, 5) && !super::asks(true, false, 5));
    }

    #[test]
    fn portuguese_files_keep_their_accents() {
        assert_eq!(super::decode(b"n\xe3o \x93sim\x94"), "não “sim”");
        assert_eq!(super::decode("não".as_bytes()), "não");
    }

    use super::*;

    #[test]
    fn each_choice_of_subtitle_font_has_its_own_family() {
        let choices = [
            "default",
            "serif",
            "serif-monospace",
            "monospace",
            "casual",
            "cursive",
        ];
        let mut families: Vec<&str> = choices.iter().map(|c| subtitle_font(c).0).collect();
        families.sort_unstable();
        families.dedup();
        assert_eq!(families.len(), choices.len());
        assert!(choices.iter().all(|c| !subtitle_font(c).1.is_empty()));
    }

    #[test]
    fn dimming_keeps_the_alpha() {
        assert_eq!(dimmed(0x80ff_8040, 50), 0x807f_4020);
        assert_eq!(dimmed(0xffff_ffff, 100), 0xffff_ffff);
    }

    #[test]
    fn next_episode_prewarm_fires_once_within_two_minutes() {
        let dur = 10 * 60_000;
        // More than 2 minutes left: do not pre-warm.
        assert!(!PlayPage::should_prewarm(
            false,
            false,
            true,
            dur,
            dur - PREWARM_LEAD_MS - 1,
            Some("ep2"),
            None,
        ));
        // Exactly 2 minutes left: pre-warm.
        assert!(PlayPage::should_prewarm(
            false,
            false,
            true,
            dur,
            dur - PREWARM_LEAD_MS,
            Some("ep2"),
            None,
        ));
        // Already pre-warmed for this next_id: do not re-fire.
        assert!(!PlayPage::should_prewarm(
            false,
            false,
            true,
            dur,
            dur - 30_000,
            Some("ep2"),
            Some("ep2"),
        ));
        // Different next_id: pre-warm again.
        assert!(PlayPage::should_prewarm(
            false,
            false,
            true,
            dur,
            dur - 30_000,
            Some("ep3"),
            Some("ep2"),
        ));
        // Live or sleep-at-end or not started: never pre-warm.
        assert!(!PlayPage::should_prewarm(
            true,
            false,
            true,
            dur,
            dur - 10_000,
            Some("ep2"),
            None,
        ));
        assert!(!PlayPage::should_prewarm(
            false,
            true,
            true,
            dur,
            dur - 10_000,
            Some("ep2"),
            None,
        ));
        assert!(!PlayPage::should_prewarm(
            false,
            false,
            false,
            dur,
            dur - 10_000,
            Some("ep2"),
            None,
        ));
    }
}
