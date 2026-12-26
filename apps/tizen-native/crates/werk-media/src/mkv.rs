//! What the subtitles of a Matroska file need, ported from the web app's
//! `lib/subtitles/matroska`: its tracks, its index and single blocks, each
//! from the bytes the host read for it. Nothing here does any reading.

use std::collections::BTreeMap;

const EBML: u32 = 0x1a45_dfa3;
const SEGMENT: u32 = 0x1853_8067;
const SEEK_HEAD: u32 = 0x114d_9b74;
const SEEK: u32 = 0x4dbb;
const SEEK_ID: u32 = 0x53ab;
const SEEK_POSITION: u32 = 0x53ac;
const INFO: u32 = 0x1549_a966;
const TIMESTAMP_SCALE: u32 = 0x002a_d7b1;
const TRACKS: u32 = 0x1654_ae6b;
const TRACK_ENTRY: u32 = 0xae;
const TRACK_NUMBER: u32 = 0xd7;
const TRACK_TYPE: u32 = 0x83;
const CODEC_ID: u32 = 0x86;
const CODEC_PRIVATE: u32 = 0x63a2;
const CONTENT_ENCODINGS: u32 = 0x6d80;
const CONTENT_ENCODING: u32 = 0x6240;
const CONTENT_ENCODING_SCOPE: u32 = 0x5032;
const CONTENT_ENCODING_TYPE: u32 = 0x5033;
const CONTENT_COMPRESSION: u32 = 0x5034;
const CONTENT_COMP_ALGO: u32 = 0x4254;
const CONTENT_COMP_SETTINGS: u32 = 0x4255;
const CUES: u32 = 0x1c53_bb6b;
const CUE_POINT: u32 = 0xbb;
const CUE_TIME: u32 = 0xb3;
const CUE_TRACK_POSITIONS: u32 = 0xb7;
const CUE_TRACK: u32 = 0xf7;
const CUE_CLUSTER_POSITION: u32 = 0xf1;
const CUE_RELATIVE_POSITION: u32 = 0xf0;
const CUE_DURATION: u32 = 0xb2;
const CLUSTER: u32 = 0x1f43_b675;
const TIMESTAMP: u32 = 0xe7;
const SIMPLE_BLOCK: u32 = 0xa3;
const BLOCK_GROUP: u32 = 0xa0;
const BLOCK: u32 = 0xa1;
const BLOCK_DURATION: u32 = 0x9b;
const ATTACHMENTS: u32 = 0x1941_a469;
const ATTACHED_FILE: u32 = 0x61a7;
const FILE_NAME: u32 = 0x466e;
const FILE_DATA: u32 = 0x465c;
const SUBTITLE_TRACK: u64 = 0x11;

/// An element's id, the size of its data (none when the file leaves it
/// unknown) and the bytes the two take.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Head {
    pub id: u32,
    pub size: Option<u64>,
    pub length: usize,
}

fn vint(bytes: &[u8], marker: bool) -> Option<(u64, usize)> {
    let first = *bytes.first()?;
    if first == 0 {
        return None;
    }
    let length = first.leading_zeros() as usize + 1;
    let mask = (0xff_u16 >> length) as u8;
    let mut value = u64::from(if marker { first } else { first & mask });
    let mut unknown = !marker && first & mask == mask;
    for &byte in bytes.get(1..length)? {
        value = value << 8 | u64::from(byte);
        unknown &= byte == 0xff;
    }
    Some((if unknown { u64::MAX } else { value }, length))
}

pub fn head(bytes: &[u8]) -> Option<Head> {
    let (id, of_id) = vint(bytes, true)?;
    let (size, of_size) = vint(bytes.get(of_id..)?, false)?;
    Some(Head {
        id: u32::try_from(id).ok()?,
        size: Some(size).filter(|&s| s != u64::MAX),
        length: of_id + of_size,
    })
}

/// The whole elements in `bytes`: where each starts, its head and its data.
fn children(bytes: &[u8]) -> impl Iterator<Item = (usize, Head, &[u8])> {
    let mut at = 0;
    std::iter::from_fn(move || {
        let found = head(bytes.get(at..)?)?;
        let data = at.checked_add(found.length)?;
        let end = data.checked_add(usize::try_from(found.size?).ok()?)?;
        let here = (at, found, bytes.get(data..end)?);
        at = end;
        Some(here)
    })
}

fn uint(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0, |n, &b| n << 8 | u64::from(b))
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes)
        .trim_end_matches('\0')
        .to_owned()
}

/// Where the parts needed lie, as offsets in the file.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Layout {
    pub tracks: Option<u64>,
    pub info: Option<u64>,
    pub cues: Option<u64>,
    /// The fonts and other files carried along.
    pub attachments: Option<u64>,
    /// The start of the segment's data, which the index counts from.
    pub segment: u64,
}

impl Layout {
    /// From the file's first bytes; none when it isn't Matroska.
    pub fn read(start: &[u8]) -> Option<Self> {
        let ebml = head(start).filter(|h| h.id == EBML)?;
        let after = ebml.length + usize::try_from(ebml.size?).ok()?;
        let segment = head(start.get(after..)?).filter(|h| h.id == SEGMENT)?;
        let data = after + segment.length;
        let mut layout = Self {
            segment: data as u64,
            ..Self::default()
        };
        for (at, found, body) in children(start.get(data..)?) {
            match found.id {
                CLUSTER => break,
                SEEK_HEAD => layout.seek_head(body),
                id => layout.place(id, (data + at) as u64),
            }
        }
        Some(layout)
    }

    fn place(&mut self, id: u32, at: u64) {
        let slot = match id {
            TRACKS => &mut self.tracks,
            INFO => &mut self.info,
            CUES => &mut self.cues,
            ATTACHMENTS => &mut self.attachments,
            _ => return,
        };
        slot.get_or_insert(at);
    }

    fn seek_head(&mut self, bytes: &[u8]) {
        for (_, found, data) in children(bytes) {
            if found.id != SEEK {
                continue;
            }
            let (mut id, mut position) = (0, None);
            for (_, field, value) in children(data) {
                match field.id {
                    SEEK_ID => id = u32::try_from(uint(value)).unwrap_or(0),
                    SEEK_POSITION => position = Some(uint(value)),
                    _ => {}
                }
            }
            if let Some(position) = position {
                self.place(id, self.segment + position);
            }
        }
    }
}

/// How a track's blocks were packed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Packing {
    /// Zlib, the muxer's usual one.
    Zlib,
    /// These bytes were cut from the front of every block.
    Stripped(Vec<u8>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Text,
    Ass,
    Pgs,
    /// A subtitle that isn't drawn, such as VobSub; it still takes its place
    /// among the tracks.
    Other,
}

#[derive(Debug, Clone)]
pub struct Track {
    pub number: u64,
    pub codec: String,
    pub kind: Kind,
    /// An ASS track's script header.
    pub header: String,
    pub packing: Option<Packing>,
    private: u64,
}

impl Track {
    /// A block's bytes as they were before packing.
    pub fn unpacked(&self, payload: &[u8]) -> Option<Vec<u8>> {
        unpack(self.packing.as_ref(), payload)
    }

    /// The words of a text block. A WebM style WebVTT block starts with its
    /// cue's id and settings lines.
    pub fn words(&self, bytes: &[u8]) -> String {
        let all = text(bytes);
        if self.codec.starts_with("D_WEBVTT/") {
            all.splitn(3, '\n').nth(2).unwrap_or_default().to_owned()
        } else {
            all
        }
    }
}

fn unpack(packing: Option<&Packing>, payload: &[u8]) -> Option<Vec<u8>> {
    match packing {
        None => Some(payload.to_vec()),
        Some(Packing::Stripped(front)) => Some([front.as_slice(), payload].concat()),
        Some(Packing::Zlib) => {
            miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(payload, 16 << 20).ok()
        }
    }
}

/// A track's packing: of its blocks, and of its private data. None when it is
/// encrypted or packed in a way nothing here can undo.
fn packing(bytes: &[u8]) -> Option<(Option<Packing>, Option<Packing>)> {
    let mut blocks = None;
    let mut private = None;
    let mut found = false;
    for (_, h, data) in children(bytes) {
        if h.id != CONTENT_ENCODING {
            continue;
        }
        found = true;
        let (mut scope, mut kind, mut algo, mut settings) = (1, 0, 0, Vec::new());
        for (_, field, value) in children(data) {
            match field.id {
                CONTENT_ENCODING_SCOPE => scope = uint(value),
                CONTENT_ENCODING_TYPE => kind = uint(value),
                CONTENT_COMPRESSION => {
                    for (_, part, value) in children(value) {
                        match part.id {
                            CONTENT_COMP_ALGO => algo = uint(value),
                            CONTENT_COMP_SETTINGS => settings = value.to_vec(),
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
        }
        let used = match (kind, algo) {
            (0, 0) => Packing::Zlib,
            (0, 3) => Packing::Stripped(settings),
            _ => return None,
        };
        if scope & 1 != 0 {
            if blocks.is_some() {
                return None;
            }
            blocks = Some(used.clone());
        }
        if scope & 2 != 0 {
            if private.is_some() {
                return None;
            }
            private = Some(used);
        }
    }
    if !found {
        return Some((None, None));
    }
    Some((blocks, private))
}

/// The subtitle tracks in a `Tracks` element's data, in the file's order,
/// which is the player's numbering.
pub fn subtitle_tracks(bytes: &[u8]) -> Vec<Track> {
    let mut out = Vec::new();
    for (_, entry, data) in children(bytes) {
        if entry.id != TRACK_ENTRY {
            continue;
        }
        let mut track = Track {
            number: 0,
            codec: String::new(),
            kind: Kind::Other,
            header: String::new(),
            packing: None,
            private: 0,
        };
        let (mut kind, mut private, mut encodings) = (0, &[][..], &[][..]);
        for (_, field, value) in children(data) {
            match field.id {
                TRACK_TYPE => kind = uint(value),
                TRACK_NUMBER => track.number = uint(value),
                CODEC_ID => track.codec = text(value),
                CODEC_PRIVATE => private = value,
                CONTENT_ENCODINGS => encodings = value,
                _ => {}
            }
        }
        if kind != SUBTITLE_TRACK {
            continue;
        }
        track.kind = match track.codec.as_str() {
            "S_TEXT/ASS" | "S_TEXT/SSA" | "S_ASS" | "S_SSA" => Kind::Ass,
            "S_TEXT/UTF8" | "S_TEXT/ASCII" | "S_TEXT/WEBVTT" => Kind::Text,
            "D_WEBVTT/SUBTITLES" | "D_WEBVTT/CAPTIONS" => Kind::Text,
            "S_HDMV/PGS" => Kind::Pgs,
            _ => Kind::Other,
        };
        match packing(encodings) {
            Some((blocks, header)) => {
                track.packing = blocks;
                if track.kind == Kind::Ass {
                    track.header = unpack(header.as_ref(), private)
                        .map(|b| text(&b))
                        .unwrap_or_default();
                }
            }
            None => track.kind = Kind::Other,
        }
        track.private = private.len() as u64;
        out.push(track);
    }
    out
}

/// The fonts among the attachments, by name, from their element's data.
pub fn fonts(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut out = Vec::new();
    for (_, file, data) in children(bytes) {
        if file.id != ATTACHED_FILE {
            continue;
        }
        let (mut name, mut held) = (String::new(), &[][..]);
        for (_, field, value) in children(data) {
            match field.id {
                FILE_NAME => name = text(value),
                FILE_DATA => held = value,
                _ => {}
            }
        }
        let lower = name.to_ascii_lowercase();
        if [".ttf", ".otf", ".ttc"].iter().any(|e| lower.ends_with(e)) && !held.is_empty() {
            out.push((name, held.to_vec()));
        }
    }
    out
}

/// Milliseconds in one unit of the file's timestamps, from `Info`'s data.
pub fn scale_ms(info: &[u8]) -> f64 {
    children(info)
        .find(|(_, h, _)| h.id == TIMESTAMP_SCALE)
        .map(|(_, _, value)| uint(value) as f64 / 1e6)
        .filter(|s| *s > 0.0)
        .unwrap_or(1.0)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cue {
    pub ms: i64,
    /// Where its cluster starts in the file.
    pub cluster: u64,
    /// Where its block starts in the cluster's data.
    pub relative: Option<u64>,
    pub duration_ms: Option<i64>,
}

/// The index by track number, each track's entries in time order, from the
/// `Cues` element's data.
pub fn cues(bytes: &[u8], segment: u64, scale_ms: f64) -> BTreeMap<u64, Vec<Cue>> {
    let ms = |units: u64| (units as f64 * scale_ms) as i64;
    let mut out: BTreeMap<u64, Vec<Cue>> = BTreeMap::new();
    for (_, point, data) in children(bytes) {
        if point.id != CUE_POINT {
            continue;
        }
        let time = children(data)
            .find(|(_, h, _)| h.id == CUE_TIME)
            .map_or(0, |(_, _, v)| uint(v));
        for (_, field, position) in children(data) {
            if field.id != CUE_TRACK_POSITIONS {
                continue;
            }
            let (mut track, mut cluster, mut relative, mut duration) = (0, None, None, None);
            for (_, part, value) in children(position) {
                match part.id {
                    CUE_TRACK => track = uint(value),
                    CUE_CLUSTER_POSITION => cluster = Some(uint(value)),
                    CUE_RELATIVE_POSITION => relative = Some(uint(value)),
                    CUE_DURATION => duration = Some(uint(value)),
                    _ => {}
                }
            }
            if let (true, Some(cluster)) = (track > 0, cluster) {
                out.entry(track).or_default().push(Cue {
                    ms: ms(time),
                    cluster: segment + cluster,
                    relative,
                    duration_ms: duration.map(ms),
                });
            }
        }
    }
    for list in out.values_mut() {
        list.sort_by_key(|c| c.ms);
    }
    out
}

/// A cluster's start: where its data begins and its time in file units.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cluster {
    pub data: u64,
    pub timestamp: u64,
}

impl Cluster {
    /// From the first bytes of the cluster that starts at `at`.
    pub fn read(bytes: &[u8], at: u64) -> Option<Self> {
        let found = head(bytes).filter(|h| h.id == CLUSTER)?;
        // The cluster's size runs past these bytes: require TIMESTAMP to be present.
        let timestamp = children(bytes.get(found.length..)?)
            .find(|(_, h, _)| h.id == TIMESTAMP)
            .map(|(_, _, v)| uint(v))?;
        Some(Self {
            data: at + found.length as u64,
            timestamp,
        })
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Block<'a> {
    pub track: u64,
    /// Relative to the cluster, in the file's units.
    pub relative: i16,
    pub duration: Option<u64>,
    pub payload: &'a [u8],
}

fn simple(data: &[u8]) -> Option<Block<'_>> {
    let (track, length) = vint(data, false)?;
    let rest = data.get(length..)?;
    let (&[high, low, flags], payload) = rest.split_first_chunk()?;
    // Subtitle muxers never lace.
    (flags & 0x06 == 0).then(|| Block {
        track,
        relative: i16::from_be_bytes([high, low]),
        duration: None,
        payload,
    })
}

/// The block element at the start of `bytes`, with the size it takes; none
/// when `bytes` hold another element or stop short of its end.
pub fn block(bytes: &[u8]) -> Option<Block<'_>> {
    let (_, found, data) = children(bytes).next()?;
    match found.id {
        SIMPLE_BLOCK => simple(data),
        BLOCK_GROUP => {
            let mut block = None;
            let mut duration = None;
            for (_, field, value) in children(data) {
                match field.id {
                    BLOCK => block = simple(value),
                    BLOCK_DURATION => duration = Some(uint(value)),
                    _ => {}
                }
            }
            block.map(|b| Block { duration, ..b })
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn element(id: u32, data: &[u8]) -> Vec<u8> {
        let id = id.to_be_bytes();
        let id: Vec<u8> = id.iter().copied().skip_while(|&b| b == 0).collect();
        let size = (0x0100_0000_0000_0000_u64 | data.len() as u64).to_be_bytes();
        [id.as_slice(), &size, data].concat()
    }

    fn number(id: u32, value: u64) -> Vec<u8> {
        element(id, &value.to_be_bytes())
    }

    #[test]
    fn the_layout_follows_the_seek_head_and_stops_at_the_first_cluster() {
        let seek = |id: u32, at: u64| {
            element(
                SEEK,
                &[number(SEEK_ID, id.into()), number(SEEK_POSITION, at)].concat(),
            )
        };
        let segment = [
            element(SEEK_HEAD, &[seek(CUES, 900), seek(INFO, 40)].concat()),
            element(TRACKS, &[]),
            element(CLUSTER, &[]),
        ]
        .concat();
        let file = [element(EBML, &[]), element(SEGMENT, &segment)].concat();
        let layout = Layout::read(&file).unwrap_or_default();
        let base = layout.segment;
        assert_eq!(layout.cues, Some(base + 900));
        assert_eq!(layout.info, Some(base + 40));
        assert!(layout.tracks.is_some());
        assert_eq!(Layout::read(b"RIFF0000"), None);
    }

    #[test]
    fn tracks_keep_their_order_and_unpack_what_they_packed() {
        let entry = |number_, codec: &str, extra: &[u8]| {
            element(
                TRACK_ENTRY,
                &[
                    number(TRACK_TYPE, SUBTITLE_TRACK),
                    number(TRACK_NUMBER, number_),
                    element(CODEC_ID, codec.as_bytes()),
                    extra.to_vec(),
                ]
                .concat(),
            )
        };
        let stripped = element(
            CONTENT_ENCODINGS,
            &element(
                CONTENT_ENCODING,
                &element(
                    CONTENT_COMPRESSION,
                    &[
                        number(CONTENT_COMP_ALGO, 3),
                        element(CONTENT_COMP_SETTINGS, b"ab"),
                    ]
                    .concat(),
                ),
            ),
        );
        let tracks = subtitle_tracks(
            &[
                entry(3, "S_HDMV/PGS", &stripped),
                entry(4, "S_VOBSUB", &[]),
                entry(5, "S_TEXT/ASS", &element(CODEC_PRIVATE, b"[Script Info]")),
            ]
            .concat(),
        );
        let kinds: Vec<Kind> = tracks.iter().map(|t| t.kind).collect();
        assert_eq!(kinds, [Kind::Pgs, Kind::Other, Kind::Ass]);
        assert_eq!(
            tracks.first().and_then(|t| t.unpacked(b"cd")),
            Some(b"abcd".to_vec())
        );
        assert_eq!(
            tracks.last().map(|t| t.header.as_str()),
            Some("[Script Info]")
        );
    }

    #[test]
    fn the_index_and_its_blocks_give_times_in_milliseconds() {
        let position = element(
            CUE_TRACK_POSITIONS,
            &[
                number(CUE_TRACK, 3),
                number(CUE_CLUSTER_POSITION, 100),
                number(CUE_RELATIVE_POSITION, 7),
                number(CUE_DURATION, 2000),
            ]
            .concat(),
        );
        let point = element(CUE_POINT, &[number(CUE_TIME, 500), position].concat());
        let list = cues(&point, 1000, scale_ms(&number(TIMESTAMP_SCALE, 1_000_000)));
        assert_eq!(
            list.get(&3).and_then(|l| l.first()),
            Some(&Cue {
                ms: 500,
                cluster: 1100,
                relative: Some(7),
                duration_ms: Some(2000)
            })
        );

        let body = [&[0x83, 0xff, 0xfe, 0x00][..], b"hi"].concat();
        let group = element(
            BLOCK_GROUP,
            &[element(BLOCK, &body), number(BLOCK_DURATION, 30)].concat(),
        );
        let found = block(&group);
        assert_eq!(
            found,
            Some(Block {
                track: 3,
                relative: -2,
                duration: Some(30),
                payload: b"hi"
            })
        );
        assert_eq!(
            block(group.get(..group.len() - 1).unwrap_or_default()),
            None
        );

        let cluster = element(CLUSTER, &number(TIMESTAMP, 42));
        assert_eq!(
            Cluster::read(&cluster, 10).map(|c| (c.data, c.timestamp)),
            Some((22, 42))
        );
    }

    #[test]
    fn only_the_fonts_are_taken_from_the_attachments() {
        let file = |name: &str| {
            let fields = [
                element(FILE_NAME, name.as_bytes()),
                element(FILE_DATA, b"data"),
            ];
            element(ATTACHED_FILE, &fields.concat())
        };
        let all = [file("Comic.TTF"), file("cover.jpg")].concat();
        assert_eq!(fonts(&all), [("Comic.TTF".to_owned(), b"data".to_vec())]);
    }
}
