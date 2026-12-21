//! Decoded pictures held for drawing, within a memory budget.

use std::collections::HashMap;

use slint::{Image, Rgba8Pixel, SharedPixelBuffer};
use werk_storage::images::{DecodedRgba, Fit};

/// Pictures kept past what is on screen, so scrolling back shows at once.
const BUDGET: usize = 48 * 1024 * 1024;

struct Kept {
    image: Image,
    bytes: usize,
    used: u64,
}

#[derive(Default)]
pub struct Pictures {
    kept: HashMap<String, Kept>,
    /// Asked for and not yet answered.
    asked: HashMap<String, ()>,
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
        if self.asked.insert(url.clone(), ()).is_none() {
            ask(url, fit);
        }
        Image::default()
    }

    pub fn put(&mut self, url: String, picture: Option<DecodedRgba>) {
        // A failed picture stays asked for, so it isn't fetched again and again.
        let Some(picture) = picture else {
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
