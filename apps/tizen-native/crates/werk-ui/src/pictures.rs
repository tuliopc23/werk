//! Decoded pictures held for drawing, within a memory budget.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use slint::{Image, Rgba8Pixel, SharedPixelBuffer};
use werk_storage::images::{DecodedRgba, Fit};

/// Pictures kept past what is on screen, so scrolling back shows at once.
const BUDGET: usize = 32 * 1024 * 1024;

/// A picture that didn't come is tried again this much later, then less often,
/// and given up after a few goes.
const RETRY: Duration = Duration::from_secs(15);
const TRIES: u32 = 4;

/// What became of a picture asked for.
enum Asked {
    Waiting { failed: u32 },
    Failed { times: u32, at: Instant },
}

struct Kept {
    image: Image,
    bytes: usize,
    used: u64,
}

#[derive(Default)]
pub struct Pictures {
    kept: HashMap<String, Kept>,
    /// Asked for and not yet had.
    asked: HashMap<String, Asked>,
    bytes: usize,
    /// Counts draws; what wasn't used in the latest one may be dropped.
    draw: u64,
}

impl Pictures {
    pub fn next_draw(&mut self) {
        self.draw += 1;
    }

    /// The picture at `url`, asking for it through `ask` the first time.
    pub fn get(&mut self, url: Option<String>, fit: Fit, ask: impl FnOnce(String, Fit)) -> Image {
        let Some(url) = url else {
            return Image::default();
        };
        if let Some(kept) = self.kept.get_mut(&url) {
            kept.used = self.draw;
            return kept.image.clone();
        }
        let failed = match self.asked.get(&url) {
            None => 0,
            Some(Asked::Failed { times, at })
                if *times < TRIES && werk_app::clock::now() >= *at + RETRY * *times =>
            {
                *times
            }
            Some(_) => return Image::default(),
        };
        self.asked.insert(url.clone(), Asked::Waiting { failed });
        ask(url, fit);
        Image::default()
    }

    /// The fetch was let go before it began.
    /// Nothing asked for is coming any more.
    pub fn abandon(&mut self) {
        self.asked.clear();
    }

    pub fn forget(&mut self, url: &str) {
        self.asked.remove(url);
    }

    /// Releases all decoded artwork textures and permanently failed entries
    /// (e.g. when entering video playback on memory-constrained TVs).
    pub fn clear(&mut self) {
        self.kept.clear();
        self.bytes = 0;
        self.asked
            .retain(|_, state| !matches!(state, Asked::Failed { times, .. } if *times >= TRIES));
    }

    pub fn put(&mut self, url: String, picture: Option<DecodedRgba>) {
        let Some(picture) = picture else {
            let failed = match self.asked.get(&url) {
                Some(Asked::Waiting { failed }) => *failed,
                Some(Asked::Failed { times, .. }) => *times,
                None => 0,
            };
            let at = werk_app::clock::now();
            self.asked.insert(
                url,
                Asked::Failed {
                    times: failed + 1,
                    at,
                },
            );
            return;
        };
        self.asked.remove(&url);
        let bytes = picture.byte_len();
        let buffer = SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
            &picture.pixels,
            picture.width,
            picture.height,
        );
        let kept = Kept {
            image: Image::from_rgba8(buffer),
            bytes,
            used: self.draw,
        };
        if let Some(old) = self.kept.insert(url, kept) {
            self.bytes -= old.bytes;
        }
        self.bytes += bytes;
        self.trim();
    }

    fn trim(&mut self) {
        while self.bytes > BUDGET {
            let oldest = self
                .kept
                .iter()
                .filter(|(_, k)| k.used < self.draw)
                .min_by_key(|(_, k)| k.used)
                .map(|(url, _)| url.clone());
            let Some(url) = oldest else {
                return;
            };
            if let Some(kept) = self.kept.remove(&url) {
                self.bytes -= kept.bytes;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_picture_is_tried_again_later_and_not_for_ever() {
        let mut pictures = Pictures::default();
        let mut asks = 0;
        let fit = Fit::Cover {
            width: 1,
            height: 1,
            radius: 0,
            top: false,
        };
        for _ in 0..10 {
            pictures.get(Some("a".into()), fit, |_, _| asks += 1);
            pictures.get(Some("a".into()), fit, |_, _| asks += 1);
            pictures.put("a".into(), None);
            // A second answer for the same fetch counts for nothing more.
            werk_app::clock::advance(RETRY * TRIES);
        }
        assert_eq!(asks, TRIES);
        pictures.forget("a");
        pictures.get(Some("a".into()), fit, |_, _| asks += 1);
        assert_eq!(asks, TRIES + 1);
    }

    #[test]
    fn clear_releases_decoded_bytes_and_exhausted_failures() {
        let mut pictures = Pictures::default();
        let fit = Fit::Cover {
            width: 1,
            height: 1,
            radius: 0,
            top: false,
        };
        pictures.put(
            "ok".into(),
            Some(DecodedRgba {
                width: 2,
                height: 2,
                pixels: vec![0; 16],
            }),
        );
        assert_eq!(pictures.bytes, 16);
        for _ in 0..TRIES {
            pictures.get(Some("bad".into()), fit, |_, _| {});
            pictures.put("bad".into(), None);
        }
        pictures.clear();
        assert_eq!(pictures.bytes, 0);
        assert!(pictures.kept.is_empty());
        assert!(!pictures.asked.contains_key("bad"));
    }
}
