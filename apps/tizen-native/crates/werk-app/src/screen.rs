//! A page as data: blocks of content, laid out into positioned cells on a
//! 1280 x 720 page, and the rule that moves focus between them. One renderer
//! draws the cells, so a page only says what it holds.

use crate::chrome::Tab;
use std::sync::atomic::{AtomicU32, Ordering};

use std::collections::HashMap;

use crate::focus::Direction;

pub const WIDTH: f32 = 1280.0;
pub const HEIGHT: f32 = 720.0;
/// The margin pages keep at their sides.
pub const EDGE: f32 = 40.0;
/// Where a page's content starts under the top bar.
pub const TOP: f32 = 118.0;
const GAP: f32 = 16.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    Poster,
    Wide,
    Person,
    Channel,
    Match,
}

/// How tall a lead match stands.
const LEAD_HEIGHT: f32 = 184.0;

static GRID_PERCENT: AtomicU32 = AtomicU32::new(100);

/// The account's poster size, for grids.
pub fn set_poster_percent(percent: u32) {
    GRID_PERCENT.store(percent, Ordering::Relaxed);
}

impl Shape {
    /// A card's size in a grid.
    fn grid_size(self) -> (f32, f32, f32) {
        let (w, h, caption) = self.size();
        if self != Shape::Poster {
            return (w, h, caption);
        }
        let scale = GRID_PERCENT.load(Ordering::Relaxed) as f32 / 100.0;
        (w * scale, h * scale, caption)
    }

    /// The picture's size, and the height of the caption under it.
    pub fn size(self) -> (f32, f32, f32) {
        match self {
            Shape::Poster => (165.7, 248.6, 62.0),
            Shape::Wide => (304.0, 171.0, 62.0),
            Shape::Person => (132.0, 132.0, 52.0),
            Shape::Channel => (286.0, 161.0, 68.0),
            Shape::Match => (300.0, 156.0, 0.0),
        }
    }
}

/// Stands where a crest would, until it comes or for good: a team's letters
/// on its colour.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Badge {
    pub letters: String,
    pub color: Option<[u8; 3]>,
}

impl Badge {
    /// From a team's abbreviation, else its name's initials, and its colour
    /// as `ff0000` or `#ff0000`.
    pub fn new(abbr: &str, name: &str, color: Option<&str>) -> Self {
        let initials = || name.split_whitespace().filter_map(|w| w.chars().next());
        let letters = if abbr.is_empty() {
            initials().take(3).collect()
        } else {
            abbr.chars().take(3).collect::<String>()
        };
        let color = color.and_then(|text| {
            let hex = text.trim_start_matches('#');
            let all = u32::from_str_radix(hex, 16)
                .ok()
                .filter(|_| hex.len() == 6)?;
            let [_, r, g, b] = all.to_be_bytes();
            Some([r, g, b])
        });
        Badge {
            letters: letters.to_uppercase(),
            color,
        }
    }
}

/// The one match a screen leads with, drawn large.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Lead {
    /// The competition and when or how far along.
    pub heading: String,
    pub home: String,
    pub away: String,
    /// The score, or what stands between the two before there is one.
    pub score: String,
    pub crests: [Option<String>; 2],
    pub badges: [Badge; 2],
    /// Each side's last results, "W", "D" or "L".
    pub form: [Vec<String>; 2],
    /// Who has scored for each side.
    pub goals: [Vec<String>; 2],
    pub buttons: Vec<Button>,
}

/// A match as one row: its state, then the two sides either side of the score.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MatchRow {
    pub id: String,
    pub state: String,
    pub home: String,
    /// Empty for an event without two sides, which `home` then names.
    pub away: String,
    pub score: String,
    pub crests: [Option<String>; 2],
    pub badges: [Badge; 2],
    pub live: bool,
}

/// A team's line of a league table.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Standing {
    pub id: String,
    pub rank: String,
    pub name: String,
    pub crest: Option<String>,
    pub badge: Badge,
    /// The numbers, under the table's columns.
    pub columns: Vec<String>,
    /// The colour of the zone it stands in.
    pub zone: Badge,
    pub current: bool,
}

/// One number of a match, both sides against each other.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Stat {
    pub id: String,
    pub label: String,
    pub home: String,
    pub away: String,
    /// The home side's part of the two, in percent.
    pub share: f32,
    pub colours: [Badge; 2],
}

/// A side set out on the pitch, forwards at the top.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Pitch {
    pub title: String,
    /// Rows of players: their id, shirt number and name.
    pub rows: Vec<Vec<[String; 3]>>,
}

/// A channel's name and picture, at the start of its row in the guide.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Station {
    pub name: String,
    pub number: String,
    pub logo: Option<String>,
    /// Region and feed words, under the name.
    pub tags: String,
}

/// A channel in the list: who it is, what is on and what follows.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Row {
    pub id: String,
    pub station: Station,
    pub now: String,
    pub next: String,
    /// How far what is on has aired, in percent.
    pub progress: f32,
}

/// The channel list, with what is on the focused channel beside it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Channels {
    pub rows: Vec<Row>,
    pub name: String,
    pub title: String,
    pub facts: String,
    pub buttons: Vec<Button>,
    pub upcoming: Vec<Line>,
}

/// One programme's block: `x` and `w` are shares of the time shown.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Span {
    pub id: String,
    pub title: String,
    pub time: String,
    /// The overview, where the block is wide enough for it.
    pub detail: String,
    pub x: f32,
    pub w: f32,
    /// How far what is on has aired, in percent.
    pub progress: f32,
    /// Over, and not kept to be played.
    pub past: bool,
    /// The icon of what sets it apart: a reminder, or kept from the start.
    pub icon: &'static str,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Guide {
    /// What is focused: its picture, channel, name, hours and overview.
    pub art: Option<String>,
    /// The picture is the programme's own, not the channel's logo.
    pub art_fills: bool,
    pub channel: String,
    /// The channel's name, whose letters stand in for a missing picture.
    pub name: String,
    pub title: String,
    pub facts: String,
    pub overview: String,
    pub progress: f32,
    pub buttons: Vec<Button>,
    /// The ruler's times, and where each falls across the time shown.
    pub times: Vec<(f32, String)>,
    /// Where now falls across the time shown, and the time.
    pub now: Option<(f32, String)>,
    pub rows: Vec<(Station, Vec<Span>)>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Card {
    pub id: String,
    pub title: String,
    pub info: String,
    pub meta: String,
    pub image: Option<String>,
    /// A match's second crest, the first being `image`.
    pub image2: Option<String>,
    /// What stands for each crest while there is none.
    pub badges: [Badge; 2],
    /// 0 to 100; 0 draws no bar.
    pub progress: f32,
    pub watched: bool,
    pub unwatched: u32,
    pub badge: String,
    /// A moving picture played over the poster while focus is on it.
    pub motion: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Button {
    pub id: String,
    pub label: String,
    /// The name of an icon the renderer has, or nothing.
    pub icon: &'static str,
    pub primary: bool,
    pub selected: bool,
    /// How far in, in percent; shown along the foot of the button.
    pub progress: f32,
}

impl Button {
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Button {
            id: id.into(),
            label: label.into(),
            ..Default::default()
        }
    }

    pub fn icon(mut self, icon: &'static str) -> Self {
        self.icon = icon;
        self
    }

    pub fn primary(mut self) -> Self {
        self.primary = true;
        self
    }

    pub fn selected(mut self, on: bool) -> Self {
        self.selected = on;
        self
    }

    fn width(&self) -> f32 {
        // The width of the words as they will be drawn.
        let shown = werk_core::i18n::current::tr(&self.label);
        let text = shown.chars().count() as f32 * 8.4;
        match (self.icon.is_empty(), self.label.is_empty()) {
            (false, true) => 48.0,
            (false, false) => text + 68.0,
            _ => text + 44.0,
        }
    }
}

/// What a list row ends in.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Tail {
    #[default]
    None,
    Chevron,
    On,
    Off,
    Check,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Line {
    pub id: String,
    pub title: String,
    pub detail: String,
    pub value: String,
    pub tail: Tail,
    pub image: Option<String>,
    pub selected: bool,
}

impl Line {
    pub fn new(id: impl Into<String>, title: impl Into<String>) -> Self {
        Line {
            id: id.into(),
            title: title.into(),
            ..Default::default()
        }
    }

    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = detail.into();
        self
    }

    pub fn value(mut self, value: impl Into<String>) -> Self {
        self.value = value.into();
        self
    }

    pub fn tail(mut self, tail: Tail) -> Self {
        self.tail = tail;
        self
    }

    pub fn toggle(self, on: bool) -> Self {
        self.tail(if on { Tail::On } else { Tail::Off })
    }

    pub fn image(mut self, url: Option<String>) -> Self {
        self.image = url;
        self
    }

    fn height(&self) -> f32 {
        if self.detail.is_empty() { 56.0 } else { 72.0 }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    /// The page's name.
    Title(String),
    Heading(String),
    Text(String),
    /// A title's logo or name, facts, overview and actions.
    Hero {
        logo: Option<String>,
        title: String,
        facts: String,
        /// Each site's logo, by icon name, and its score.
        scores: Vec<(&'static str, String)>,
        overview: String,
        buttons: Vec<Button>,
    },
    Buttons(Vec<Button>),
    Rail {
        key: String,
        title: String,
        shape: Shape,
        cards: Vec<Card>,
    },
    Grid {
        shape: Shape,
        cards: Vec<Card>,
    },
    Lines(Vec<Line>),
    Lead(Box<Lead>),
    Matches(Vec<MatchRow>),
    Table {
        head: Vec<String>,
        rows: Vec<Standing>,
    },
    Stats(Vec<Stat>),
    /// Two line-ups side by side.
    Pitches(Vec<Pitch>),
    Guide(Box<Guide>),
    Channels(Box<Channels>),
    Field {
        id: String,
        label: String,
        value: String,
        secret: bool,
    },
    /// A QR code's picture, made by the renderer from `data`.
    Qr(String),
    Code(String),
    Empty {
        title: String,
        body: String,
    },
    Loading(Shape),
    Space(f32),
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Screen {
    /// A second column of rows down the left, such as settings' sections.
    pub side: Vec<Line>,
    pub blocks: Vec<Block>,
    /// Art behind the page.
    pub backdrop: Option<String>,
    /// A narrow centred column, for the pages before the app.
    pub narrow: bool,
    /// The top bar's lit tab, when the page has a top bar.
    pub tab: Option<Tab>,
    pub bar: bool,
    /// A menu or dialog over the page: its heading and rows.
    pub overlay: Option<(String, Vec<Line>)>,
}

/// How wide a site's logo is drawn, eighteen high.
fn score_icon_width(icon: &str) -> f32 {
    match icon {
        "score-imdb" | "score-mal" => 36.0,
        "score-letterboxd" => 46.0,
        "score-tmdb" => 42.0,
        _ => 18.0,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Kind {
    #[default]
    Title,
    Heading,
    Text,
    Logo,
    Big,
    Button,
    Poster,
    Wide,
    Person,
    Channel,
    Match,
    Line,
    Field,
    Qr,
    Code,
    EmptyTitle,
    EmptyBody,
    Skeleton,
    Panel,
    Lead,
    Station,
    Programme,
    NowLine,
    Row,
    /// The picture of what the guide is on.
    Art,
    /// How far something has aired.
    Bar,
    /// The time now, over the guide's ruler.
    NowPill,
    /// A match as a row.
    Fixture,
    Standing,
    /// A number or heading in a table's column.
    Column,
    Stat,
    /// The grass a line-up stands on.
    Pitch,
    Player,
    /// One result of a side's form.
    Dot,
    /// A site's logo and the score it gave.
    Score,
}

/// One thing to draw, where it goes on the page before scrolling.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Cell {
    pub kind: Kind,
    pub id: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub title: String,
    pub detail: String,
    pub value: String,
    pub icon: &'static str,
    pub image: Option<String>,
    pub image2: Option<String>,
    pub badges: [Badge; 2],
    /// A lead match's score.
    pub score: String,
    pub tail: Tail,
    pub progress: f32,
    pub watched: bool,
    pub unwatched: u32,
    pub primary: bool,
    pub selected: bool,
    /// The rail this is in, which scrolls sideways on its own.
    pub group: String,
    /// Stays put while the page scrolls.
    pub fixed: bool,
    pub centred: bool,
    pub motion: Option<String>,
}

struct Layout {
    cells: Vec<Cell>,
    x: f32,
    width: f32,
    y: f32,
    centred: bool,
}

impl Layout {
    fn push(&mut self, cell: Cell) {
        self.cells.push(cell);
    }

    fn text(&mut self, kind: Kind, text: &str, height: f32) {
        if text.is_empty() {
            return;
        }
        self.push(Cell {
            kind,
            x: self.x,
            y: self.y,
            w: self.width,
            h: height,
            title: text.to_owned(),
            centred: self.centred,
            ..Default::default()
        });
        self.y += height;
    }

    /// Buttons in a row, wrapping.
    fn buttons(&mut self, buttons: &[Button]) {
        if buttons.is_empty() {
            return;
        }
        let total: f32 = buttons.iter().map(|b| b.width() + 8.0).sum::<f32>() - 8.0;
        let mut x = if self.centred && total < self.width {
            self.x + (self.width - total) / 2.0
        } else {
            self.x
        };
        for button in buttons {
            let w = button.width();
            if x + w > self.x + self.width + 0.5 && x > self.x {
                x = self.x;
                self.y += 56.0;
            }
            self.push(Cell {
                kind: Kind::Button,
                id: button.id.clone(),
                x,
                y: self.y,
                w,
                h: 48.0,
                title: button.label.clone(),
                icon: button.icon,
                primary: button.primary,
                selected: button.selected,
                progress: button.progress,
                ..Default::default()
            });
            x += w + 8.0;
        }
        self.y += 48.0 + GAP;
    }

    fn card(&mut self, card: &Card, shape: Shape, x: f32, group: &str) {
        // A card outside a rail is in a grid.
        let (w, h, caption) = if group.is_empty() {
            shape.grid_size()
        } else {
            shape.size()
        };
        self.push(Cell {
            kind: match shape {
                Shape::Poster => Kind::Poster,
                Shape::Wide => Kind::Wide,
                Shape::Person => Kind::Person,
                Shape::Channel => Kind::Channel,
                Shape::Match => Kind::Match,
            },
            id: card.id.clone(),
            x,
            y: self.y,
            w,
            h: h + caption,
            title: card.title.clone(),
            detail: card.info.clone(),
            value: if card.badge.is_empty() {
                card.meta.clone()
            } else {
                card.badge.clone()
            },
            image: card.image.clone(),
            image2: card.image2.clone(),
            motion: card.motion.clone(),
            badges: card.badges.clone(),
            progress: card.progress,
            watched: card.watched,
            unwatched: card.unwatched,
            group: group.to_owned(),
            ..Default::default()
        });
    }

    fn guide(&mut self, guide: &Guide) {
        const NAMES: f32 = 232.0;
        const ROW: f32 = 64.0;
        const GAP: f32 = 4.0;
        const ART: (f32, f32) = (224.0, 126.0);
        const ACTIONS: f32 = 344.0;
        let (x, width, top) = (self.x, self.width, self.y);
        self.push(Cell {
            kind: Kind::Art,
            x,
            y: top,
            w: ART.0,
            h: ART.1,
            image: guide.art.clone(),
            primary: guide.art_fills,
            badges: [Badge::new("", &guide.name, None), Badge::default()],
            ..Default::default()
        });
        self.x = x + ART.0 + 16.0;
        self.width = width - ART.0 - ACTIONS - 32.0;
        self.text(Kind::Text, &guide.channel, 22.0);
        self.text(Kind::Heading, &guide.title, 32.0);
        self.text(Kind::Text, &guide.facts, 22.0);
        if guide.progress > 0.0 {
            self.push(Cell {
                kind: Kind::Bar,
                x: self.x,
                y: self.y + 3.0,
                w: self.width.min(320.0),
                h: 4.0,
                progress: guide.progress,
                ..Default::default()
            });
            self.y += 12.0;
        }
        self.text(Kind::Text, &guide.overview, 22.0);
        (self.x, self.width, self.y) = (x + width - ACTIONS, ACTIONS, top + 8.0);
        self.buttons(&guide.buttons);
        (self.x, self.width, self.y) = (x, width, top + ART.1 + 12.0);
        let left = x + NAMES + 8.0;
        let across = width - NAMES - 8.0;
        for (at, time) in &guide.times {
            self.push(Cell {
                kind: Kind::Text,
                x: left + across * at,
                y: self.y,
                w: (across * (1.0 - at)).min(96.0),
                h: 24.0,
                title: time.clone(),
                ..Default::default()
            });
        }
        self.y += 28.0;
        let top = self.y;
        for (station, spans) in &guide.rows {
            self.push(Cell {
                kind: Kind::Station,
                x,
                y: self.y,
                w: NAMES,
                h: ROW,
                title: station.name.clone(),
                value: station.number.clone(),
                detail: station.tags.clone(),
                image: station.logo.clone(),
                badges: [Badge::new("", &station.name, None), Badge::default()],
                ..Default::default()
            });
            for span in spans {
                self.push(Cell {
                    kind: Kind::Programme,
                    id: span.id.clone(),
                    x: left + across * span.x,
                    y: self.y,
                    w: (across * span.w - GAP).max(2.0),
                    h: ROW,
                    title: span.title.clone(),
                    value: span.time.clone(),
                    detail: span.detail.clone(),
                    icon: span.icon,
                    progress: span.progress,
                    watched: span.past,
                    ..Default::default()
                });
            }
            self.y += ROW + GAP;
        }
        if let Some((now, time)) = &guide.now {
            let at = left + across * now;
            self.push(Cell {
                kind: Kind::NowLine,
                x: at,
                y: top,
                w: 2.0,
                h: self.y - top - GAP,
                ..Default::default()
            });
            self.push(Cell {
                kind: Kind::NowPill,
                x: at - 28.0,
                y: top - 26.0,
                w: 56.0,
                h: 22.0,
                title: time.clone(),
                ..Default::default()
            });
        }
    }

    fn channels(&mut self, list: &Channels) {
        const ROWS: f32 = 520.0;
        const ROW: f32 = 76.0;
        const GAP: f32 = 4.0;
        const APART: f32 = 24.0;
        let (x, width, top) = (self.x, self.width, self.y);
        for row in &list.rows {
            self.push(Cell {
                kind: Kind::Row,
                id: row.id.clone(),
                x,
                y: self.y,
                w: ROWS,
                h: ROW,
                title: row.now.clone(),
                detail: row.station.name.clone(),
                value: row.station.number.clone(),
                score: row.next.clone(),
                progress: row.progress,
                image: row.station.logo.clone(),
                badges: [Badge::new("", &row.station.name, None), Badge::default()],
                ..Default::default()
            });
            self.y += ROW + GAP;
        }
        let bottom = self.y;
        (self.x, self.width, self.y) = (x + ROWS + APART, width - ROWS - APART, top);
        self.text(Kind::Heading, &list.name, 40.0);
        self.text(Kind::Text, &list.title, 28.0);
        self.text(Kind::Text, &list.facts, 28.0);
        self.y += 8.0;
        self.buttons(&list.buttons);
        self.lines(&list.upcoming, false);
        (self.x, self.width, self.y) = (x, width, self.y.max(bottom));
    }

    fn matches(&mut self, rows: &[MatchRow]) {
        for row in rows {
            self.push(Cell {
                kind: Kind::Fixture,
                id: row.id.clone(),
                x: self.x,
                y: self.y,
                w: self.width,
                h: 56.0,
                title: row.home.clone(),
                detail: row.away.clone(),
                value: row.state.clone(),
                score: row.score.clone(),
                image: row.crests[0].clone(),
                image2: row.crests[1].clone(),
                badges: row.badges.clone(),
                selected: row.live,
                ..Default::default()
            });
            self.y += 60.0;
        }
        self.y += 8.0;
    }

    /// Columns are right-aligned at the row's end, one width each.
    fn table(&mut self, head: &[String], rows: &[Standing]) {
        const COLUMN: f32 = 64.0;
        let columns = |layout: &mut Layout, texts: &[String], h: f32| {
            let left = layout.x + layout.width - COLUMN * texts.len() as f32 - 12.0;
            for (i, text) in texts.iter().enumerate() {
                layout.push(Cell {
                    kind: Kind::Column,
                    x: left + COLUMN * i as f32,
                    y: layout.y,
                    w: COLUMN,
                    h,
                    title: text.clone(),
                    ..Default::default()
                });
            }
        };
        columns(self, head, 24.0);
        self.y += 28.0;
        for row in rows {
            self.push(Cell {
                kind: Kind::Standing,
                id: row.id.clone(),
                x: self.x,
                y: self.y,
                w: self.width,
                h: 44.0,
                title: row.name.clone(),
                value: row.rank.clone(),
                image: row.crest.clone(),
                badges: [row.badge.clone(), row.zone.clone()],
                selected: row.current,
                ..Default::default()
            });
            columns(self, &row.columns, 44.0);
            self.y += 48.0;
        }
        self.y += 12.0;
    }

    fn stats(&mut self, stats: &[Stat]) {
        for stat in stats {
            self.push(Cell {
                kind: Kind::Stat,
                id: stat.id.clone(),
                x: self.x,
                y: self.y,
                w: self.width,
                h: 52.0,
                title: stat.label.clone(),
                value: stat.home.clone(),
                score: stat.away.clone(),
                progress: stat.share,
                badges: stat.colours.clone(),
                ..Default::default()
            });
            self.y += 56.0;
        }
        self.y += 8.0;
    }

    fn pitches(&mut self, pitches: &[Pitch]) {
        const APART: f32 = 24.0;
        const ROW: f32 = 72.0;
        let across = (self.width - APART) / 2.0;
        let deepest = pitches.iter().map(|p| p.rows.len()).max().unwrap_or(0);
        let height = ROW * deepest as f32 + 16.0;
        for (i, pitch) in pitches.iter().take(2).enumerate() {
            let x = self.x + (across + APART) * i as f32;
            self.push(Cell {
                kind: Kind::Text,
                x,
                y: self.y,
                w: across,
                h: 32.0,
                title: pitch.title.clone(),
                ..Default::default()
            });
            self.push(Cell {
                kind: Kind::Pitch,
                x,
                y: self.y + 36.0,
                w: across,
                h: height,
                ..Default::default()
            });
            for (line, row) in pitch.rows.iter().enumerate() {
                let each = across / row.len().max(1) as f32;
                for (place, [id, number, name]) in row.iter().enumerate() {
                    self.push(Cell {
                        kind: Kind::Player,
                        id: id.clone(),
                        x: x + each * place as f32 + 3.0,
                        y: self.y + 44.0 + ROW * line as f32,
                        w: each - 6.0,
                        h: ROW - 8.0,
                        title: name.clone(),
                        value: number.clone(),
                        ..Default::default()
                    });
                }
            }
        }
        self.y += 36.0 + height + 12.0;
    }

    /// The form under each side of a lead match, then who scored.
    fn lead_foot(&mut self, lead: &Lead) {
        let middle = self.x + self.width / 2.0;
        let top = self.y - LEAD_HEIGHT - 12.0;
        for (side, form) in lead.form.iter().enumerate() {
            for (i, result) in form.iter().rev().take(5).enumerate() {
                let out = 232.0 + 14.0 * i as f32;
                self.push(Cell {
                    kind: Kind::Dot,
                    x: if side == 0 {
                        middle - out - 10.0
                    } else {
                        middle + out
                    },
                    y: top + 122.0,
                    w: 10.0,
                    h: 10.0,
                    value: result.clone(),
                    ..Default::default()
                });
            }
        }
        let rows = lead.goals[0].len().max(lead.goals[1].len());
        for (side, goals) in lead.goals.iter().enumerate() {
            for (i, goal) in goals.iter().enumerate() {
                self.push(Cell {
                    kind: Kind::Text,
                    x: self.x + (self.width / 2.0 + 24.0) * side as f32,
                    y: self.y + 24.0 * i as f32,
                    w: self.width / 2.0 - 24.0,
                    h: 24.0,
                    title: goal.clone(),
                    centred: true,
                    ..Default::default()
                });
            }
        }
        if rows > 0 {
            self.y += 24.0 * rows as f32 + 12.0;
        }
    }

    fn lines(&mut self, lines: &[Line], fixed: bool) {
        // The side column can't scroll, so its rows close up to all fit.
        let (most, gap) = if fixed { (44.0, 4.0) } else { (f32::MAX, 6.0) };
        for line in lines {
            let h = line.height().min(most);
            self.push(Cell {
                kind: Kind::Line,
                id: line.id.clone(),
                x: self.x,
                y: self.y,
                w: self.width,
                h,
                title: line.title.clone(),
                detail: line.detail.clone(),
                value: line.value.clone(),
                tail: line.tail,
                image: line.image.clone(),
                selected: line.selected,
                fixed,
                ..Default::default()
            });
            self.y += h + gap;
        }
    }

    fn block(&mut self, block: &Block) {
        match block {
            Block::Lead(lead) => {
                self.push(Cell {
                    kind: Kind::Lead,
                    x: self.x,
                    y: self.y,
                    w: self.width,
                    h: LEAD_HEIGHT,
                    title: lead.home.clone(),
                    detail: lead.away.clone(),
                    value: lead.heading.clone(),
                    score: lead.score.clone(),
                    image: lead.crests[0].clone(),
                    image2: lead.crests[1].clone(),
                    badges: lead.badges.clone(),
                    ..Default::default()
                });
                self.y += LEAD_HEIGHT + 12.0;
                self.lead_foot(lead);
                self.block(&Block::Buttons(lead.buttons.clone()));
            }
            Block::Guide(guide) => self.guide(guide),
            Block::Matches(rows) => self.matches(rows),
            Block::Table { head, rows } => self.table(head, rows),
            Block::Stats(stats) => self.stats(stats),
            Block::Pitches(pitches) => self.pitches(pitches),
            Block::Channels(list) => self.channels(list),
            Block::Title(text) => {
                self.text(Kind::Title, text, 44.0);
                self.y += GAP;
            }
            Block::Heading(text) => {
                self.text(Kind::Heading, text, 40.0);
                self.y += 4.0;
            }
            Block::Text(text) => {
                let per_line = (self.width / 7.6).max(1.0);
                let rows = (text.chars().count() as f32 / per_line).ceil().max(1.0);
                self.text(Kind::Text, text, rows * 24.0);
                self.y += GAP;
            }
            Block::Hero {
                logo,
                title,
                facts,
                scores,
                overview,
                buttons,
            } => {
                let width = self.width;
                self.width = width.min(620.0);
                if let Some(url) = logo {
                    self.push(Cell {
                        kind: Kind::Logo,
                        x: self.x,
                        y: self.y,
                        w: 384.0,
                        h: 96.0,
                        image: Some(url.clone()),
                        ..Default::default()
                    });
                    self.y += 108.0;
                } else {
                    self.text(Kind::Big, title, 62.0);
                }
                self.text(Kind::Text, facts, 30.0);
                if !scores.is_empty() {
                    let mut x = self.x;
                    for (icon, score) in scores {
                        let w = score_icon_width(icon) + 8.0 + score.chars().count() as f32 * 10.0;
                        if x + w > self.x + self.width {
                            break;
                        }
                        self.push(Cell {
                            kind: Kind::Score,
                            x,
                            y: self.y,
                            w,
                            h: 24.0,
                            title: score.clone(),
                            icon,
                            ..Default::default()
                        });
                        x += w + 20.0;
                    }
                    self.y += 30.0;
                }
                if !overview.is_empty() {
                    let shown: String = if overview.chars().count() > 230 {
                        overview.chars().take(227).chain("...".chars()).collect()
                    } else {
                        overview.clone()
                    };
                    self.y += 6.0;
                    self.text(Kind::Text, &shown, 78.0);
                }
                self.y += GAP;
                self.width = width;
                self.buttons(buttons);
                self.y += 8.0;
            }
            Block::Buttons(buttons) => self.buttons(buttons),
            Block::Rail {
                key,
                title,
                shape,
                cards,
            } => {
                if cards.is_empty() {
                    return;
                }
                self.text(Kind::Heading, title, 44.0);
                self.y += 8.0;
                let (w, h, caption) = shape.size();
                let mut x = self.x;
                for card in cards {
                    self.card(card, *shape, x, key);
                    x += w + GAP;
                }
                self.y += h + caption + 16.0;
            }
            Block::Grid { shape, cards } => {
                let (w, h, caption) = shape.grid_size();
                let columns = ((self.width + GAP) / (w + GAP)).floor().max(1.0) as usize;
                let spread = if columns > 1 {
                    (self.width - columns as f32 * w) / (columns as f32 - 1.0)
                } else {
                    GAP
                };
                for row in cards.chunks(columns) {
                    for (i, card) in row.iter().enumerate() {
                        self.card(card, *shape, self.x + i as f32 * (w + spread), "");
                    }
                    self.y += h + caption + 24.0;
                }
            }
            Block::Lines(lines) => {
                self.lines(lines, false);
                self.y += GAP;
            }
            Block::Field {
                id,
                label,
                value,
                secret,
            } => {
                let shown = if *secret {
                    "•".repeat(value.chars().count())
                } else {
                    value.clone()
                };
                self.push(Cell {
                    kind: Kind::Field,
                    id: id.clone(),
                    x: self.x,
                    y: self.y,
                    w: self.width,
                    h: 56.0,
                    title: label.clone(),
                    value: shown,
                    ..Default::default()
                });
                self.y += 68.0;
            }
            Block::Qr(data) => {
                self.push(Cell {
                    kind: Kind::Qr,
                    x: self.x + (self.width - 220.0) / 2.0,
                    y: self.y,
                    w: 220.0,
                    h: 220.0,
                    title: data.clone(),
                    ..Default::default()
                });
                self.y += 220.0 + GAP;
            }
            Block::Code(code) => {
                self.text(Kind::Code, code, 72.0);
                self.y += 8.0;
            }
            Block::Empty { title, body } => {
                let centred = self.centred;
                self.centred = true;
                self.y += 60.0;
                self.text(Kind::EmptyTitle, title, 38.0);
                self.text(Kind::EmptyBody, body, 54.0);
                self.y += GAP;
                self.centred = centred;
            }
            Block::Loading(shape) => {
                let (w, h, caption) = shape.size();
                let columns = ((self.width + GAP) / (w + GAP)).floor().max(1.0) as usize;
                for i in 0..columns {
                    self.push(Cell {
                        kind: Kind::Skeleton,
                        x: self.x + i as f32 * (w + GAP),
                        y: self.y,
                        w,
                        h,
                        ..Default::default()
                    });
                }
                self.y += h + caption + 24.0;
            }
            Block::Space(height) => self.y += height,
        }
    }
}

/// The cells of a screen's page and side column.
pub fn layout(screen: &Screen) -> Vec<Cell> {
    let top = if screen.bar { TOP } else { 48.0 };
    let (x, width) = if screen.narrow {
        ((WIDTH - 480.0) / 2.0, 480.0)
    } else if screen.side.is_empty() {
        (EDGE, WIDTH - 2.0 * EDGE)
    } else {
        (EDGE + 300.0, WIDTH - 2.0 * EDGE - 300.0)
    };
    let mut side = Layout {
        cells: Vec::new(),
        x: EDGE,
        width: 268.0,
        y: top,
        centred: false,
    };
    side.lines(&screen.side, true);
    let mut page = Layout {
        cells: side.cells,
        x,
        width,
        y: top,
        centred: screen.narrow,
    };
    for block in &screen.blocks {
        page.block(block);
    }
    let mut cells = page.cells;
    tell_apart(&mut cells);
    cells
}

/// Marks what a repeated cell's id carries to make it one of its own.
const AGAIN: char = '\u{1}';

/// The same title can stand in two rails; focus must be on one of them.
fn tell_apart(cells: &mut [Cell]) {
    let mut seen: HashMap<String, usize> = HashMap::new();
    for cell in cells.iter_mut().filter(|c| !c.id.is_empty()) {
        let times = seen.entry(cell.id.clone()).or_default();
        if *times > 0 {
            cell.id = format!("{}{AGAIN}{times}", cell.id);
        }
        *times += 1;
    }
}

/// A cell's id as the page gave it.
pub fn given(id: &str) -> &str {
    id.split(AGAIN).next().unwrap_or(id)
}

/// The cells of a menu or dialog, centred over the page.
pub fn overlay_layout(heading: &str, lines: &[Line]) -> Vec<Cell> {
    const W: f32 = 460.0;
    let body: f32 = lines.iter().map(|l| l.height() + 6.0).sum();
    let height = (body + 100.0).min(HEIGHT - 80.0);
    let y = (HEIGHT - height) / 2.0;
    let x = (WIDTH - W) / 2.0;
    let mut layout = Layout {
        cells: Vec::new(),
        x: x + 24.0,
        width: W - 48.0,
        y: y + 24.0,
        centred: false,
    };
    layout.push(Cell {
        kind: Kind::Panel,
        x,
        y,
        w: W,
        h: height,
        fixed: true,
        ..Default::default()
    });
    layout.text(Kind::Heading, heading, 40.0);
    layout.y += 12.0;
    layout.lines(lines, false);
    layout.cells
}

/// Where focus is on a screen and how far it has scrolled to show it.
#[derive(Debug, Clone, Default)]
pub struct Focus {
    pub id: String,
    pub scroll: f32,
    /// Each rail's sideways scroll and the card focus last had in it.
    rails: HashMap<String, (f32, String)>,
}

impl Focus {
    pub fn rail_scroll(&self, group: &str) -> f32 {
        self.rails.get(group).map_or(0.0, |r| r.0)
    }

    fn centre(&self, cell: &Cell) -> (f32, f32) {
        let x = cell.x - self.rail_scroll(&cell.group) + cell.w / 2.0;
        (x, cell.y + cell.h / 2.0)
    }

    /// Keeps focus on something that exists: the first thing when it doesn't.
    pub fn settle(&mut self, cells: &[Cell]) {
        if cells.iter().any(|c| c.id == self.id && !c.id.is_empty()) {
            return self.follow(cells);
        }
        // Content arriving shouldn't leave focus in the side column.
        let first = cells
            .iter()
            .find(|c| !c.id.is_empty() && !c.fixed)
            .or_else(|| cells.iter().find(|c| !c.id.is_empty()));
        self.id = first.map(|c| c.id.clone()).unwrap_or_default();
        self.follow(cells);
    }

    pub fn set(&mut self, cells: &[Cell], id: &str) {
        self.id = id.to_owned();
        self.follow(cells);
    }

    /// Scrolls so the focused thing is in view.
    fn follow(&mut self, cells: &[Cell]) {
        let Some(cell) = cells.iter().find(|c| c.id == self.id) else {
            self.scroll = 0.0;
            return;
        };
        if !cell.fixed {
            let first_row = cells
                .iter()
                .filter(|c| !c.id.is_empty() && !c.fixed)
                .all(|c| c.y >= cell.y - 1.0);
            let (top, bottom) = (cell.y - self.scroll, cell.y + cell.h - self.scroll);
            if first_row && cell.y + cell.h < HEIGHT - 24.0 {
                self.scroll = 0.0;
            } else if bottom > HEIGHT - 32.0 || top < 160.0 {
                // The focused row sits a third of the way down, its heading with it.
                self.scroll = (cell.y - 210.0).max(0.0);
            }
        }
        if !cell.group.is_empty() {
            let start = cells
                .iter()
                .filter(|c| c.group == cell.group)
                .map(|c| c.x)
                .fold(f32::MAX, f32::min);
            let entry = self.rails.entry(cell.group.clone()).or_default();
            entry.1 = cell.id.clone();
            let (left, right) = (cell.x - entry.0, cell.x + cell.w - entry.0);
            if left < start {
                entry.0 = cell.x - start;
            } else if right > WIDTH - EDGE {
                entry.0 = cell.x + cell.w - (WIDTH - EDGE);
            }
        }
    }

    /// Moves focus one step. Nothing that way leaves it, and says so.
    pub fn step(&mut self, cells: &[Cell], direction: Direction) -> bool {
        let Some(from) = cells.iter().find(|c| c.id == self.id) else {
            self.settle(cells);
            return !self.id.is_empty();
        };
        let (fx, fy) = self.centre(from);
        let vertical = matches!(direction, Direction::Up | Direction::Down);
        let best = cells
            .iter()
            .filter(|c| !c.id.is_empty() && c.id != from.id)
            // Sideways stays within a rail.
            .filter(|c| vertical || from.group.is_empty() || c.group == from.group)
            // Up and down stay in the side column, or out of it.
            .filter(|c| !vertical || c.fixed == from.fixed)
            .filter_map(|c| {
                let (x, y) = self.centre(c);
                let (ahead, aside) = match direction {
                    Direction::Up => (from.y - (c.y + c.h), gap(from, c, self, true)),
                    Direction::Down => (c.y - (from.y + from.h), gap(from, c, self, true)),
                    Direction::Left => (fx - x, gap(from, c, self, false)),
                    Direction::Right => (x - fx, gap(from, c, self, false)),
                };
                let beyond = if vertical {
                    ahead > -8.0 && (y - fy).abs() > 4.0
                } else {
                    ahead > 4.0 && aside < 4.0
                };
                beyond.then(|| {
                    let off = if vertical {
                        (x - fx).abs()
                    } else {
                        (y - fy).abs()
                    };
                    (ahead.max(0.0) * 4.0 + aside * 2.0 + off * 0.1, c)
                })
            })
            .min_by(|a, b| a.0.total_cmp(&b.0));
        let Some((_, to)) = best else {
            return false;
        };
        let mut id = to.id.clone();
        // A rail is entered where it was left.
        if vertical && !to.group.is_empty() && to.group != from.group {
            if let Some((_, last)) = self.rails.get(&to.group) {
                if cells.iter().any(|c| &c.id == last && c.group == to.group) {
                    id = last.clone();
                }
            } else if let Some(first) = cells.iter().find(|c| c.group == to.group) {
                id = first.id.clone();
            }
        }
        self.set(cells, &id);
        true
    }
}

/// How far apart two cells are across the direction of travel.
fn gap(a: &Cell, b: &Cell, focus: &Focus, vertical: bool) -> f32 {
    let (a0, a1, b0, b1) = if vertical {
        let (ax, bx) = (
            a.x - focus.rail_scroll(&a.group),
            b.x - focus.rail_scroll(&b.group),
        );
        (ax, ax + a.w, bx, bx + b.w)
    } else {
        (a.y, a.y + a.h, b.y, b.y + b.h)
    };
    (b0 - a1).max(a0 - b1).max(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rail(key: &str, n: usize) -> Block {
        Block::Rail {
            key: key.into(),
            title: key.into(),
            shape: Shape::Poster,
            cards: (0..n)
                .map(|i| Card {
                    id: format!("{key}{i}"),
                    ..Default::default()
                })
                .collect(),
        }
    }

    fn page() -> Vec<Cell> {
        layout(&Screen {
            blocks: vec![
                Block::Buttons(vec![
                    Button::new("play", "Play"),
                    Button::new("fav", "Favourite"),
                ]),
                rail("a", 12),
                rail("b", 3),
            ],
            bar: true,
            ..Default::default()
        })
    }

    #[test]
    fn moves_between_buttons_and_rails_and_remembers_each_rail() {
        let cells = page();
        let mut focus = Focus::default();
        focus.settle(&cells);
        assert_eq!(focus.id, "play");
        assert!(focus.step(&cells, Direction::Right));
        assert_eq!(focus.id, "fav");
        focus.step(&cells, Direction::Down);
        assert_eq!(focus.id, "a0");
        for _ in 0..8 {
            focus.step(&cells, Direction::Right);
        }
        assert_eq!(focus.id, "a8");
        assert!(focus.rail_scroll("a") > 0.0);
        focus.step(&cells, Direction::Down);
        assert_eq!(focus.id, "b0");
        focus.step(&cells, Direction::Up);
        assert_eq!(focus.id, "a8");
    }

    #[test]
    fn stops_at_the_ends_and_scrolls_to_what_is_focused() {
        let cells = page();
        let mut focus = Focus::default();
        focus.set(&cells, "b2");
        assert!(focus.scroll > 0.0);
        assert!(!focus.step(&cells, Direction::Right));
        assert!(!focus.step(&cells, Direction::Down));
    }

    #[test]
    fn the_side_column_is_reached_with_left() {
        let cells = layout(&Screen {
            side: vec![Line::new("s0", "Playback"), Line::new("s1", "Theme")],
            blocks: vec![Block::Lines(vec![Line::new("r", "Row")])],
            ..Default::default()
        });
        let mut focus = Focus::default();
        focus.settle(&cells);
        assert_eq!(focus.id, "r");
        focus.step(&cells, Direction::Left);
        assert_eq!(focus.id, "s0");
        focus.step(&cells, Direction::Right);
        assert_eq!(focus.id, "r");
    }

    #[test]
    fn down_from_the_last_row_stays_out_of_the_side_column() {
        let cell = |id: &str, x: f32, y: f32, fixed: bool| Cell {
            id: id.into(),
            x,
            y,
            w: 100.0,
            h: 40.0,
            fixed,
            ..Default::default()
        };
        let cells = [
            cell("side", 0.0, 0.0, true),
            cell("side-below", 0.0, 100.0, true),
            cell("row", 200.0, 0.0, false),
        ];
        let mut focus = Focus::default();
        focus.set(&cells, "row");
        assert!(!focus.step(&cells, Direction::Down));
        assert!(focus.step(&cells, Direction::Left));
        assert!(focus.step(&cells, Direction::Down));
        assert_eq!(focus.id, "side-below");
    }

    #[test]
    fn a_title_shown_twice_takes_focus_once() {
        let mut cells = vec![Cell::default(), Cell::default()];
        for cell in &mut cells {
            cell.id = "item:a".into();
        }
        tell_apart(&mut cells);
        assert_ne!(cells[0].id, cells[1].id);
        assert!(cells.iter().all(|c| given(&c.id) == "item:a"));
    }
}
