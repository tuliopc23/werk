//! Subtitles read out of the file being played, by its own index, as the web
//! app's `lib/subtitles/embedded` does: only the blocks near the playhead are
//! asked for.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use werk_media::align::{self, Span};
use werk_media::mkv::{self, Cluster, Cue, Kind, Layout, Track};
use werk_media::pgs::{self, DisplaySet, Frame};

const HEAD_BYTES: u64 = 256 * 1024;
/// Enough for a block of text; a picture's asks for the rest.
const BLOCK_BYTES: u64 = 4096;
const MOST: u64 = 16 << 20;
const BEHIND_MS: i64 = 10_000;
const AHEAD_MS: i64 = 60_000;
/// How often a block is asked for before it is given up.
const TRIES: u8 = 3;
/// Blocks asked for at once.
const BATCH: usize = 8;
/// How long a line with no duration stays, at most.
const UNTIMED_MS: i64 = 5000;

/// A font by name.
pub type Font = (String, Vec<u8>);

/// The picture the last of these sets shows, decoded.
pub fn picture(sets: &[DisplaySet]) -> Option<Frame> {
    pgs::shown(sets, sets.len().checked_sub(1)?)
}

/// A file and where one of its subtitle tracks' lines are.
pub struct Index {
    client: reqwest::Client,
    url: String,
    headers: Vec<(String, String)>,
    track: Track,
    cues: Vec<Cue>,
    scale_ms: f64,
    /// The fonts the file carries, for a styled track.
    fonts: Vec<Font>,
}

async fn bytes(
    client: &reqwest::Client,
    url: &str,
    headers: &[(String, String)],
    from: u64,
    length: u64,
) -> Option<Vec<u8>> {
    let mut request = client.get(url).header(
        "Range",
        format!("bytes={from}-{}", from + length.saturating_sub(1)),
    );
    for (name, value) in headers {
        request = request.header(name, value);
    }
    let response = request.send().await.ok()?;
    // A whole file in answer would be the film.
    if response.status().as_u16() != 206 {
        return None;
    }
    Some(response.bytes().await.ok()?.to_vec())
}

/// The data of the element that starts at `at`.
async fn element(
    client: &reqwest::Client,
    url: &str,
    headers: &[(String, String)],
    at: u64,
) -> Option<Vec<u8>> {
    let start = bytes(client, url, headers, at, 16).await?;
    let head = mkv::head(&start)?;
    let size = head.size.filter(|s| *s > 0 && *s <= MOST)?;
    bytes(client, url, headers, at + head.length as u64, size).await
}

/// Opens the `nth` subtitle track of the Matroska file at `url`. None when
/// it can't be drawn from its index.
pub async fn open(
    client: reqwest::Client,
    url: String,
    headers: Vec<(String, String)>,
    nth: usize,
) -> Option<Arc<Index>> {
    let start = bytes(&client, &url, &headers, 0, HEAD_BYTES).await?;
    let layout = Layout::read(&start)?;
    let tracks = element(&client, &url, &headers, layout.tracks?).await?;
    let track = mkv::subtitle_tracks(&tracks).into_iter().nth(nth)?;
    if track.kind == Kind::Other {
        return None;
    }
    let scale_ms = match layout.info {
        Some(at) => mkv::scale_ms(&element(&client, &url, &headers, at).await?),
        None => 1.0,
    };
    let index = element(&client, &url, &headers, layout.cues?).await?;
    let cues = mkv::cues(&index, layout.segment, scale_ms).remove(&track.number)?;
    let mut fonts = Vec::new();
    if track.kind == Kind::Ass
        && let Some(at) = layout.attachments
        && let Some(carried) = element(&client, &url, &headers, at).await
    {
        fonts = mkv::fonts(&carried);
    }
    Some(Arc::new(Index {
        fonts,
        client,
        url,
        headers,
        track,
        cues,
        scale_ms,
    }))
}

/// When each of the file's subtitle tracks' lines show, from its index
/// alone, in the file's order. Empty when it is not such a file.
pub async fn spans(
    client: reqwest::Client,
    url: String,
    headers: Vec<(String, String)>,
) -> Vec<Vec<Span>> {
    let read = async {
        let start = bytes(&client, &url, &headers, 0, HEAD_BYTES).await?;
        let layout = Layout::read(&start)?;
        let tracks = element(&client, &url, &headers, layout.tracks?).await?;
        let scale_ms = match layout.info {
            Some(at) => mkv::scale_ms(&element(&client, &url, &headers, at).await?),
            None => 1.0,
        };
        let index = element(&client, &url, &headers, layout.cues?).await?;
        let cues = mkv::cues(&index, layout.segment, scale_ms);
        let lines = mkv::subtitle_tracks(&tracks).into_iter().map(|track| {
            let entries: Vec<_> = cues
                .get(&track.number)
                .into_iter()
                .flatten()
                .map(|c| (c.ms, c.duration_ms))
                .collect();
            align::index_lines(&entries, track.kind == Kind::Pgs)
        });
        Some(lines.collect())
    };
    read.await.unwrap_or_default()
}

/// One entry of the index, read.
#[derive(Debug, Clone)]
pub struct Line {
    pub number: usize,
    start_ms: i64,
    end_ms: i64,
    words: String,
    picture: Option<DisplaySet>,
    /// A styled line as the file has it.
    event: Option<Vec<u8>>,
}

impl Index {
    /// A styled track's header and the file's fonts.
    pub fn style(&self) -> Option<(&str, &[Font])> {
        (self.track.kind == Kind::Ass).then_some((self.track.header.as_str(), &self.fonts))
    }

    pub fn pictures(&self) -> bool {
        self.track.kind == Kind::Pgs
    }

    async fn line(&self, number: usize) -> Option<Line> {
        let cue = *self.cues.get(number)?;
        let read = |from, length| bytes(&self.client, &self.url, &self.headers, from, length);
        let cluster = Cluster::read(&read(cue.cluster, 64).await?, cue.cluster)?;
        // Without the block's place the whole cluster would have to be read.
        let at = cluster.data + cue.relative?;
        let mut held = read(at, BLOCK_BYTES).await?;
        let head = mkv::head(&held)?;
        let whole = head.length as u64 + head.size.filter(|s| *s <= MOST)?;
        if whole > held.len() as u64 {
            held = read(at, whole).await?;
        }
        let block = mkv::block(&held).filter(|b| b.track == self.track.number)?;
        let ms = |units: f64| (units * self.scale_ms) as i64;
        let start_ms = ms(cluster.timestamp as f64 + f64::from(block.relative));
        let duration = block
            .duration
            .map(|d| ms(d as f64))
            .or(cue.duration_ms)
            .unwrap_or(UNTIMED_MS);
        let payload = self.track.unpacked(block.payload)?;
        let event = (self.track.kind == Kind::Ass).then(|| payload.clone());
        let (words, picture) = match self.track.kind {
            Kind::Pgs => (String::new(), Some(DisplaySet::parse(&payload))),
            Kind::Ass => (ass_words(&self.track.words(&payload)), None),
            _ => (self.track.words(&payload), None),
        };
        Some(Line {
            number,
            start_ms,
            end_ms: start_ms + duration,
            words,
            picture,
            event,
        })
    }

    /// Reads these entries; those that fail are left out.
    pub async fn read(self: Arc<Self>, numbers: Vec<usize>) -> Vec<Line> {
        let reads = numbers.into_iter().map(|number| self.line(number));
        let read = futures_util::future::join_all(reads).await;
        read.into_iter().flatten().collect()
    }
}

/// An ASS event's words: its ninth field, without override blocks.
fn ass_words(event: &str) -> String {
    let text = event.splitn(9, ',').nth(8).unwrap_or_default();
    let mut out = String::new();
    let mut inside = false;
    for c in text.chars() {
        match c {
            '{' => inside = true,
            '}' => inside = false,
            _ if !inside => out.push(c),
            _ => {}
        }
    }
    out.replace("\\N", "\n")
        .replace("\\n", "\n")
        .replace("\\h", " ")
}

/// The lines read so far of one track.
pub struct Inside {
    pub index: Arc<Index>,
    read: BTreeMap<usize, Line>,
    asked: BTreeSet<usize>,
    reading: bool,
    /// The batch being read, and how often each entry has failed.
    batch: Vec<usize>,
    failed: BTreeMap<usize, u8>,
    /// The styled lines already handed on.
    handed: BTreeSet<usize>,
}

/// What shows now.
#[derive(Debug, Default, PartialEq)]
pub struct Showing {
    pub words: String,
    /// The picture's number, so it is only decoded when it changes.
    pub picture: Option<usize>,
}

impl Inside {
    pub fn new(index: Arc<Index>) -> Self {
        Self {
            index,
            read: BTreeMap::new(),
            asked: BTreeSet::new(),
            reading: false,
            batch: Vec::new(),
            failed: BTreeMap::new(),
            handed: BTreeSet::new(),
        }
    }

    /// The entries to read next for a playhead at `ms`; none while a batch is
    /// being read. Pictures also need those back to their epoch's start.
    pub fn wanted(&mut self, ms: i64) -> Vec<usize> {
        if self.reading {
            return Vec::new();
        }
        self.evict_behind(ms);
        let cues = &self.index.cues;
        let mut from = cues.partition_point(|c| c.ms < ms - BEHIND_MS);
        let to = cues.partition_point(|c| c.ms <= ms + AHEAD_MS);
        if self.index.pictures()
            && self.read.range(from..to).next().is_some()
            && !self.has_epoch(from)
        {
            from = from.saturating_sub(BATCH);
        }
        let numbers: Vec<usize> = (from..to)
            .filter(|n| !self.asked.contains(n))
            .take(BATCH)
            .collect();
        self.asked.extend(&numbers);
        self.batch.clone_from(&numbers);
        self.reading = !numbers.is_empty();
        numbers
    }

    fn has_epoch(&self, from: usize) -> bool {
        self.read
            .range(..=from)
            .any(|(_, line)| line.picture.as_ref().is_some_and(DisplaySet::starts_epoch))
    }

    pub fn take(&mut self, lines: Vec<Line>) {
        self.reading = false;
        for number in std::mem::take(&mut self.batch) {
            if lines.iter().any(|line| line.number == number) {
                continue;
            }
            // Asked for again, a few times; a read can fail in passing.
            let times = self.failed.entry(number).or_default();
            *times += 1;
            if *times < TRIES {
                self.asked.remove(&number);
            }
        }
        self.read
            .extend(lines.into_iter().map(|line| (line.number, line)));
    }

    /// Evicts entries well behind the playhead, preserving the active PGS epoch.
    pub fn evict_behind(&mut self, ms: i64) {
        let keep_from = self.index.cues.partition_point(|c| c.ms < ms - BEHIND_MS);
        let cutoff = if self.index.pictures() {
            self.read
                .range(..=keep_from)
                .rev()
                .find(|(_, line)| line.picture.as_ref().is_some_and(DisplaySet::starts_epoch))
                .map_or(keep_from, |(n, _)| *n)
        } else {
            keep_from.saturating_sub(BATCH)
        };
        if cutoff == 0 {
            return;
        }
        self.read.retain(|&n, _| n >= cutoff);
        self.handed.retain(|&n| n >= cutoff);
        self.asked.retain(|&n| n >= cutoff);
        self.failed.retain(|&n, _| n >= cutoff);
    }

    /// Styled lines read since last asked: each event, its start and length.
    pub fn events(&mut self) -> Vec<(Vec<u8>, i64, i64)> {
        let fresh = self.read.iter().filter(|(n, _)| !self.handed.contains(n));
        let found: Vec<_> = fresh
            .filter_map(|(n, line)| {
                let event = line.event.clone()?;
                Some((*n, event, line.start_ms, line.end_ms - line.start_ms))
            })
            .collect();
        self.handed.extend(found.iter().map(|f| f.0));
        found.into_iter().map(|(_, e, s, d)| (e, s, d)).collect()
    }

    pub fn showing(&self, ms: i64) -> Showing {
        if self.index.pictures() {
            // Each set stays until the next one of the index.
            let after = self.index.cues.partition_point(|c| c.ms <= ms);
            return Showing {
                words: String::new(),
                picture: after.checked_sub(1).filter(|n| self.read.contains_key(n)),
            };
        }
        let lo = self.index.cues.partition_point(|c| c.ms < ms - BEHIND_MS);
        let hi = self.index.cues.partition_point(|c| c.ms <= ms + AHEAD_MS);
        let words = self
            .read
            .range(lo..=hi)
            .filter(|(_, line)| line.start_ms <= ms && ms < line.end_ms)
            .map(|(_, line)| line.words.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        Showing {
            words,
            picture: None,
        }
    }

    /// What entry `number`'s picture is made of, for `picture` to decode
    /// away from the screen thread.
    pub fn sets(&self, number: usize) -> Vec<DisplaySet> {
        let from = number.saturating_sub(64);
        self.read
            .range(from..=number)
            .filter_map(|(_, line)| line.picture.clone())
            .collect()
    }
}
