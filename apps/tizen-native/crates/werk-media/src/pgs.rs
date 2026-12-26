//! Blu-ray picture subtitles, ported from the web app's
//! `lib/subtitles/pgs/display-set.ts`. A block holds a display set: what shows
//! from its time until the next, with palettes and pictures the later sets of
//! its epoch may reuse.

use std::collections::BTreeMap;

const PALETTE: u8 = 0x14;
const OBJECT: u8 = 0x15;
const COMPOSITION: u8 = 0x16;
/// Larger than any screen's subtitle.
const MOST_PIXELS: usize = 4096 * 2304;

#[derive(Debug, Clone, Copy)]
struct Placed {
    object: u16,
    x: u16,
    y: u16,
    /// Left, top, width, height.
    crop: Option<[u16; 4]>,
}

#[derive(Debug, Clone)]
struct Composition {
    width: u16,
    height: u16,
    epoch_start: bool,
    palette: u8,
    placed: Vec<Placed>,
}

#[derive(Debug, Clone, Default)]
struct Picture {
    width: u16,
    height: u16,
    rle: Vec<u8>,
}

#[derive(Debug, Clone, Default)]
pub struct DisplaySet {
    composition: Option<Composition>,
    /// Y, Cr, Cb and alpha by palette and entry.
    palettes: BTreeMap<u8, BTreeMap<u8, [u8; 4]>>,
    pictures: BTreeMap<u16, Picture>,
}

/// A picture to draw, in the video's pixels, as straight RGBA.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    pub x: u16,
    pub y: u16,
    pub width: u16,
    pub height: u16,
    pub rgba: Vec<u8>,
}

/// What shows, on a screen of `width` by `height`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub width: u16,
    pub height: u16,
    pub pictures: Vec<Shown>,
}

fn u16_at(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes(*bytes.get(at..)?.first_chunk::<2>()?))
}

impl DisplaySet {
    pub fn parse(mut bytes: &[u8]) -> Self {
        let mut set = DisplaySet::default();
        while let Some((&[kind, high, low], rest)) = bytes.split_first_chunk() {
            let size = usize::from(u16::from_be_bytes([high, low])).min(rest.len());
            let (segment, after) = rest.split_at(size);
            bytes = after;
            match kind {
                COMPOSITION => set.composition = composition(segment),
                PALETTE => set.palette(segment),
                OBJECT => {
                    set.object(segment);
                }
                _ => {}
            }
        }
        set
    }

    /// Whether what follows needs nothing from the sets before.
    pub fn starts_epoch(&self) -> bool {
        self.composition.as_ref().is_some_and(|c| c.epoch_start)
    }

    fn palette(&mut self, segment: &[u8]) {
        let Some((&[id, _version], entries)) = segment.split_first_chunk() else {
            return;
        };
        let palette = self.palettes.entry(id).or_default();
        for &[index, y, cr, cb, alpha] in entries.as_chunks().0 {
            palette.insert(index, [y, cr, cb, alpha]);
        }
    }

    fn object(&mut self, segment: &[u8]) -> Option<()> {
        let id = u16_at(segment, 0)?;
        // The first fragment carries the size; the rest only bytes.
        if segment.get(3)? & 0x80 != 0 {
            let picture = Picture {
                width: u16_at(segment, 7)?,
                height: u16_at(segment, 9)?,
                rle: segment.get(11..)?.to_vec(),
            };
            self.pictures.insert(id, picture);
        } else {
            self.pictures
                .get_mut(&id)?
                .rle
                .extend_from_slice(segment.get(4..)?);
        }
        Some(())
    }
}

fn composition(segment: &[u8]) -> Option<Composition> {
    let count = *segment.get(10)?;
    let mut placed = Vec::new();
    let mut at = 11;
    for _ in 0..count {
        if at + 8 > segment.len() {
            break;
        }
        // 0x80 cropped, 0x40 forced.
        let cropped = segment.get(at + 3)? & 0x80 != 0;
        let crop = |n: usize| u16_at(segment, at + 8 + 2 * n);
        placed.push(Placed {
            object: u16_at(segment, at)?,
            x: u16_at(segment, at + 4)?,
            y: u16_at(segment, at + 6)?,
            crop: match (cropped, crop(0), crop(1), crop(2), crop(3)) {
                (true, Some(x), Some(y), Some(w), Some(h)) => Some([x, y, w, h]),
                _ => None,
            },
        });
        at += if cropped { 16 } else { 8 };
    }
    Some(Composition {
        width: u16_at(segment, 0)?,
        height: u16_at(segment, 2)?,
        epoch_start: segment.get(7)? & 0x80 != 0,
        palette: *segment.get(9)?,
        placed,
    })
}

/// RGBA of a palette entry: limited range, BT.709 above SD.
fn colour([y, cr, cb, alpha]: [u8; 4], hd: bool) -> [u8; 4] {
    let (rv, gu, gv, bu) = if hd {
        (1.793, 0.213, 0.533, 2.112)
    } else {
        (1.596, 0.392, 0.813, 2.017)
    };
    let l = 1.164 * (f32::from(y) - 16.0);
    let (cr, cb) = (f32::from(cr) - 128.0, f32::from(cb) - 128.0);
    // A float cast to a byte clamps.
    let byte = |v: f32| v.round() as u8;
    [
        byte(l + rv * cr),
        byte(l - gu * cb - gv * cr),
        byte(l + bu * cb),
        alpha,
    ]
}

fn decode(picture: &Picture, palette: &[[u8; 4]; 256]) -> Vec<[u8; 4]> {
    let width = usize::from(picture.width);
    let total = width * usize::from(picture.height);
    let mut pixels = vec![[0; 4]; total];
    let (mut x, mut row) = (0, 0);
    let mut bytes = picture.rle.iter().copied();
    while row < total {
        let Some(byte) = bytes.next() else { break };
        let (length, entry) = if byte != 0 {
            (1, byte)
        } else {
            let flags = bytes.next().unwrap_or(0);
            if flags == 0 {
                (x, row) = (0, row + width);
                continue;
            }
            let mut length = usize::from(flags & 0x3f);
            if flags & 0x40 != 0 {
                length = length << 8 | usize::from(bytes.next().unwrap_or(0));
            }
            let entry = if flags & 0x80 != 0 {
                bytes.next().unwrap_or(0)
            } else {
                0
            };
            (length, entry)
        };
        let end = (x + length).min(width);
        if let (Some(span), Some(&colour)) = (
            pixels.get_mut(row + x.min(end)..row + end),
            palette.get(usize::from(entry)),
        ) {
            span.fill(colour);
        }
        x += length;
    }
    pixels
}

/// What set `at` shows, the earlier sets of its epoch supplying palettes and
/// pictures. `sets` are in time order; none shows nothing.
pub fn shown(sets: &[DisplaySet], at: usize) -> Option<Frame> {
    let composition = sets.get(at)?.composition.as_ref()?;
    if composition.placed.is_empty() {
        return None;
    }
    let before = sets.get(..=at)?;
    let from = before
        .iter()
        .rposition(DisplaySet::starts_epoch)
        .unwrap_or(0);
    let mut palette = [[0; 4]; 256];
    let mut pictures = BTreeMap::new();
    for set in before.get(from..)? {
        for (&index, &entry) in set.palettes.get(&composition.palette).into_iter().flatten() {
            if let Some(slot) = palette.get_mut(usize::from(index)) {
                *slot = colour(entry, composition.height > 576);
            }
        }
        pictures.extend(&set.pictures);
    }
    let drawn = composition
        .placed
        .iter()
        .filter_map(|placed| {
            let picture = pictures.get(&placed.object)?;
            let (full_width, full_height) = (picture.width, picture.height);
            let size = usize::from(full_width) * usize::from(full_height);
            if size == 0 || size > MOST_PIXELS {
                return None;
            }
            let pixels = decode(picture, &palette);
            let [left, top, width, height] = placed
                .crop
                .filter(|&[x, y, w, h]| {
                    w > 0
                        && h > 0
                        && x.checked_add(w).is_some_and(|r| r <= full_width)
                        && y.checked_add(h).is_some_and(|b| b <= full_height)
                })
                .unwrap_or([0, 0, full_width, full_height]);
            let rgba = if placed.crop.is_some() {
                let mut cropped = Vec::with_capacity(usize::from(width) * usize::from(height) * 4);
                for row in pixels
                    .chunks(usize::from(full_width))
                    .skip(usize::from(top))
                    .take(usize::from(height))
                {
                    for px in row.iter().skip(usize::from(left)).take(usize::from(width)) {
                        cropped.extend_from_slice(px);
                    }
                }
                cropped
            } else {
                // Convert in place without allocating a second full-frame RGBA buffer.
                pixels.into_iter().flatten().collect()
            };
            Some(Shown {
                x: placed.x,
                y: placed.y,
                width,
                height,
                rgba,
            })
        })
        .collect();
    Some(Frame {
        width: composition.width,
        height: composition.height,
        pictures: drawn,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn segment(kind: u8, data: &[u8]) -> Vec<u8> {
        let size = (data.len() as u16).to_be_bytes();
        [&[kind], &size[..], data].concat()
    }

    /// A white 3 by 2 picture at (10, 20): one pixel, a run of two, then a row
    /// of the same, on a 1920 by 1080 screen.
    fn set(crop: bool) -> DisplaySet {
        let mut composition = vec![7, 128, 4, 56, 0x10, 0, 0, 0x80, 0, 0, 1];
        composition.extend([0, 1, 0, if crop { 0x80 } else { 0 }, 0, 10, 0, 20]);
        if crop {
            composition.extend([0, 1, 0, 0, 0, 2, 0, 1]);
        }
        let palette = [0, 0, 1, 235, 128, 128, 255];
        let mut object = vec![0, 1, 0, 0xc0, 0, 0, 0, 0, 3, 0, 2];
        object.extend([1, 0, 0x82, 1, 0, 0]);
        object.extend([0, 0x83, 1, 0, 0]);
        let bytes = [
            segment(COMPOSITION, &composition),
            segment(PALETTE, &palette),
            segment(OBJECT, &object),
        ]
        .concat();
        DisplaySet::parse(&bytes)
    }

    #[test]
    fn a_picture_is_decoded_placed_and_cropped() {
        let frame = shown(&[set(false)], 0);
        let frame = frame.as_ref();
        assert_eq!(frame.map(|f| (f.width, f.height)), Some((1920, 1080)));
        let picture = frame.and_then(|f| f.pictures.first());
        assert_eq!(
            picture.map(|p| (p.x, p.y, p.width, p.height)),
            Some((10, 20, 3, 2))
        );
        assert_eq!(picture.map(|p| p.rgba.clone()), Some(vec![255; 24]));
        let frame = shown(&[set(true)], 0);
        let cropped = frame.as_ref().and_then(|f| f.pictures.first());
        assert_eq!(
            cropped.map(|p| (p.width, p.height, p.rgba.len())),
            Some((2, 1, 8))
        );
    }

    #[test]
    fn a_later_set_reuses_the_epochs_picture_and_an_empty_one_clears() {
        let clear = segment(COMPOSITION, &[7, 128, 4, 56, 0x10, 0, 1, 0, 0, 0, 0]);
        let again = segment(
            COMPOSITION,
            &[
                7, 128, 4, 56, 0x10, 0, 2, 0, 0, 0, 1, 0, 1, 0, 0, 0, 0, 0, 0,
            ],
        );
        let sets = [
            set(false),
            DisplaySet::parse(&clear),
            DisplaySet::parse(&again),
        ];
        assert!(sets.first().is_some_and(DisplaySet::starts_epoch));
        assert_eq!(shown(&sets, 1), None);
        assert_eq!(
            shown(&sets, 2).and_then(|f| f.pictures.first().map(|p| p.rgba.len())),
            Some(24)
        );
    }
}
