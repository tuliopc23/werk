//! Image addresses, as `web/src/lib/artwork/urls.ts` builds them for a TV.

use super::{Client, Item, ItemExt};

/// Widths are asked for in steps, so the same addresses come back.
const STEPS: [u32; 10] = [120, 160, 240, 320, 400, 480, 640, 800, 960, 1280];
/// Backdrops are drawn wide, but never decoded past this on a TV.
const BACKDROP_MAX: u32 = 1280;
const QUALITY: u32 = 75;

/// Device pixels for an image drawn `css` logical pixels wide.
fn device_width(css: f32, ratio: f32) -> u32 {
    let px = (css * ratio).min(1920.0).ceil() as u32;
    STEPS.into_iter().find(|s| *s >= px).unwrap_or(px)
}

/// Draws the addresses for one screen: `ratio` device pixels to a logical one.
#[derive(Clone, Copy)]
pub struct Artwork<'a> {
    pub client: &'a Client,
    pub ratio: f32,
}

impl Artwork<'_> {
    fn image(&self, id: Option<&str>, kind: &str, tag: Option<&str>, css: f32) -> Option<String> {
        let (id, tag) = (id?, tag?);
        let path = if kind == "Backdrop" {
            format!("/Items/{id}/Images/Backdrop/0")
        } else {
            format!("/Items/{id}/Images/{kind}")
        };
        let mut width = device_width(css, self.ratio);
        if kind == "Backdrop" {
            width = width.min(BACKDROP_MAX);
        }
        Some(self.client.url(
            &path,
            &[
                ("tag", tag.to_owned()),
                ("maxWidth", width.to_string()),
                ("quality", QUALITY.to_string()),
            ],
        ))
    }

    fn own<'i>(item: &'i Item, kind: &str) -> Option<&'i str> {
        item.image_tags.get(kind).map(String::as_str)
    }

    /// A portrait poster; an episode borrows its show's.
    pub fn poster(&self, item: &Item, css: f32) -> Option<String> {
        let id = Some(item.id.as_str());
        let series = item.series_id.as_deref();
        let series_tag = item.series_primary_image_tag.as_deref();
        match item.kind.as_deref() {
            Some("Episode") => self
                .image(series, "Primary", series_tag, css)
                .or_else(|| self.image(id, "Primary", Self::own(item, "Primary"), css)),
            Some("Season") => {
                let own = Self::own(item, "Primary");
                (own != series_tag)
                    .then(|| self.image(id, "Primary", own, css))
                    .flatten()
                    .or_else(|| self.image(series, "Primary", series_tag, css))
            }
            _ => self.image(id, "Primary", Self::own(item, "Primary"), css),
        }
    }

    pub fn backdrop(&self, item: &Item, css: f32) -> Option<String> {
        let own = item.backdrop_image_tags.first().map(String::as_str);
        self.image(Some(&item.id), "Backdrop", own, css)
            .or_else(|| {
                self.image(
                    item.parent_backdrop_item_id.as_deref(),
                    "Backdrop",
                    item.parent_backdrop_image_tags.first().map(String::as_str),
                    css,
                )
            })
    }

    /// A 16:9 picture: an episode's still, else a thumb or backdrop.
    pub fn landscape(&self, item: &Item, css: f32) -> Option<String> {
        let id = Some(item.id.as_str());
        if item.is("Episode") {
            return self
                .image(id, "Primary", Self::own(item, "Primary"), css)
                .or_else(|| {
                    self.image(
                        item.parent_thumb_item_id.as_deref(),
                        "Thumb",
                        item.parent_thumb_image_tag.as_deref(),
                        css,
                    )
                })
                .or_else(|| self.backdrop(item, css));
        }
        self.image(id, "Thumb", Self::own(item, "Thumb"), css)
            .or_else(|| self.backdrop(item, css))
            .or_else(|| self.image(id, "Primary", Self::own(item, "Primary"), css))
    }

    pub fn logo(&self, item: &Item, css: f32) -> Option<String> {
        self.image(Some(&item.id), "Logo", Self::own(item, "Logo"), css)
            .or_else(|| {
                self.image(
                    item.parent_logo_item_id.as_deref(),
                    "Logo",
                    item.parent_logo_image_tag.as_deref(),
                    css,
                )
            })
    }
}
