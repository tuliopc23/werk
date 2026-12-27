//! libass behind a safe face: a script or a track fed line by line goes in,
//! the part of the screen it paints comes out.

use std::ffi::{CString, c_char, c_int, c_longlong, c_void};
use std::ptr::{self, NonNull};

#[repr(C)]
struct Image {
    w: c_int,
    h: c_int,
    stride: c_int,
    bitmap: *const u8,
    color: u32,
    dst_x: c_int,
    dst_y: c_int,
    next: *const Image,
}

unsafe extern "C" {
    fn ass_library_init() -> *mut c_void;
    fn ass_library_done(library: *mut c_void);
    fn ass_set_extract_fonts(library: *mut c_void, extract: c_int);
    fn ass_add_font(library: *mut c_void, name: *const c_char, data: *const c_char, size: c_int);
    fn ass_renderer_init(library: *mut c_void) -> *mut c_void;
    fn ass_renderer_done(renderer: *mut c_void);
    fn ass_set_cache_limits(renderer: *mut c_void, glyph_max: c_int, bitmap_max_size: c_int);
    fn ass_set_frame_size(renderer: *mut c_void, w: c_int, h: c_int);
    fn ass_set_fonts(
        renderer: *mut c_void,
        default_font: *const c_char,
        default_family: *const c_char,
        provider: c_int,
        config: *const c_char,
        update: c_int,
    );
    fn ass_new_track(library: *mut c_void) -> *mut c_void;
    fn ass_free_track(track: *mut c_void);
    fn ass_process_data(track: *mut c_void, data: *const c_char, size: c_int);
    fn ass_process_codec_private(track: *mut c_void, data: *const c_char, size: c_int);
    fn ass_process_chunk(
        track: *mut c_void,
        data: *const c_char,
        size: c_int,
        start: c_longlong,
        duration: c_longlong,
    );
    fn ass_render_frame(
        renderer: *mut c_void,
        track: *mut c_void,
        now: c_longlong,
        changed: *mut c_int,
    ) -> *const Image;
}

/// The part of the frame the subtitles paint, in straight RGBA.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Overlay {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

pub struct Styled {
    library: NonNull<c_void>,
    renderer: NonNull<c_void>,
    track: NonNull<c_void>,
    family: CString,
    size: (u32, u32),
    /// The next frame is drawn even where libass sees no change.
    stale: bool,
    /// Fonts added since libass last looked through them.
    fonts: bool,
}

// SAFETY: the three handles belong to this value alone, and libass keeps no
// state outside them; it is only reached through `&mut self`.
unsafe impl Send for Styled {}

fn length(bytes: &[u8]) -> c_int {
    c_int::try_from(bytes.len()).unwrap_or(0)
}

impl Styled {
    /// A renderer for a frame of `width` by `height`, with `font` (of the
    /// family `family`) for whatever a line's own font can't be found.
    pub fn new(width: u32, height: u32, family: &str, font: &[u8]) -> Option<Self> {
        let family = CString::new(family).ok()?;
        // SAFETY: each handle is checked before the next call takes it, and
        // those made are freed on the way out of a failure.
        let (library, renderer, track) = unsafe {
            let library = NonNull::new(ass_library_init())?;
            ass_set_extract_fonts(library.as_ptr(), 1);
            let Some(renderer) = NonNull::new(ass_renderer_init(library.as_ptr())) else {
                ass_library_done(library.as_ptr());
                return None;
            };
            let Some(track) = NonNull::new(ass_new_track(library.as_ptr())) else {
                ass_renderer_done(renderer.as_ptr());
                ass_library_done(library.as_ptr());
                return None;
            };
            ass_set_cache_limits(renderer.as_ptr(), 0, 16);
            ass_set_frame_size(
                renderer.as_ptr(),
                width.try_into().unwrap_or(1280),
                height.try_into().unwrap_or(720),
            );
            (library, renderer, track)
        };
        let mut styled = Self {
            library,
            renderer,
            track,
            family,
            size: (width, height),
            stale: true,
            fonts: true,
        };
        styled.font("default", font);
        Some(styled)
    }

    /// A font the file carries.
    pub fn font(&mut self, name: &str, data: &[u8]) {
        let Ok(name) = CString::new(name) else {
            return;
        };
        // SAFETY: libass copies the name and the data before returning.
        unsafe {
            ass_add_font(
                self.library.as_ptr(),
                name.as_ptr(),
                data.as_ptr().cast(),
                length(data),
            );
        }
        // Looked through once, at the next frame: each look reads them all.
        self.fonts = true;
        self.stale = true;
    }

    /// A whole script.
    pub fn script(&mut self, text: &[u8]) {
        // SAFETY: libass reads `size` bytes and keeps its own copy.
        unsafe { ass_process_data(self.track.as_ptr(), text.as_ptr().cast(), length(text)) };
        self.stale = true;
    }

    /// A track's header, as Matroska keeps it.
    pub fn header(&mut self, text: &[u8]) {
        // SAFETY: as `script`.
        unsafe {
            ass_process_codec_private(self.track.as_ptr(), text.as_ptr().cast(), length(text))
        };
        self.stale = true;
    }

    /// One Matroska block's event; one already had is skipped by libass.
    pub fn line(&mut self, event: &[u8], start_ms: i64, duration_ms: i64) {
        // SAFETY: as `script`.
        unsafe {
            ass_process_chunk(
                self.track.as_ptr(),
                event.as_ptr().cast(),
                length(event),
                start_ms,
                duration_ms,
            )
        };
    }

    /// What shows at `ms`: nothing when the last answer still stands, else
    /// the painted part, or an empty answer for a bare screen.
    pub fn render(&mut self, ms: i64) -> Option<Option<Overlay>> {
        if std::mem::take(&mut self.fonts) {
            // SAFETY: a live renderer; libass copies the family name. No
            // system provider.
            unsafe {
                ass_set_fonts(
                    self.renderer.as_ptr(),
                    ptr::null(),
                    self.family.as_ptr(),
                    0,
                    ptr::null(),
                    0,
                );
            }
        }
        let mut changed = 0;
        // SAFETY: both handles are live; the list returned belongs to the
        // renderer and is read before the next call to it.
        let images = unsafe {
            let first = ass_render_frame(
                self.renderer.as_ptr(),
                self.track.as_ptr(),
                ms,
                &raw mut changed,
            );
            std::iter::successors(first.as_ref(), |image| image.next.as_ref())
        };
        if changed == 0 && !std::mem::take(&mut self.stale) {
            return None;
        }
        self.stale = false;
        Some(self.paint(images))
    }

    fn paint<'a>(&self, images: impl Iterator<Item = &'a Image>) -> Option<Overlay> {
        let (width, height) = (self.size.0 as i32, self.size.1 as i32);
        let images: Vec<&Image> = images
            .filter(|i| i.w > 0 && i.h > 0 && !i.bitmap.is_null())
            .collect();
        let left = images.iter().map(|i| i.dst_x).min()?.max(0);
        let top = images.iter().map(|i| i.dst_y).min()?.max(0);
        let right = images.iter().map(|i| i.dst_x + i.w).max()?.min(width);
        let bottom = images.iter().map(|i| i.dst_y + i.h).max()?.min(height);
        if right <= left || bottom <= top {
            return None;
        }
        let across = (right - left) as usize;
        let mut pixels = vec![0_u8; across * (bottom - top) as usize * 4];
        for image in images {
            let [r, g, b, gone] = image.color.to_be_bytes();
            let strength = 255 - u32::from(gone);
            for row in 0..image.h {
                let y = image.dst_y + row;
                if y < top || y >= bottom {
                    continue;
                }
                // SAFETY: the bitmap holds `w` bytes at every `stride`, for
                // `h` rows (the last may be shorter than the stride).
                let cover = unsafe {
                    std::slice::from_raw_parts(
                        image.bitmap.offset((row * image.stride) as isize),
                        image.w as usize,
                    )
                };
                for (column, &cover) in cover.iter().enumerate() {
                    let x = image.dst_x + column as i32;
                    let alpha = u32::from(cover) * strength / 255;
                    if alpha == 0 || x < left || x >= right {
                        continue;
                    }
                    let at = ((y - top) as usize * across + (x - left) as usize) * 4;
                    if let Some(under) = pixels.get_mut(at..at + 4) {
                        over(under, [r, g, b], alpha);
                    }
                }
            }
        }
        Some(Overlay {
            x: left as u32,
            y: top as u32,
            width: across as u32,
            height: (bottom - top) as u32,
            pixels,
        })
    }
}

/// `colour` at `alpha` laid over a straight RGBA pixel.
fn over(under: &mut [u8], colour: [u8; 3], alpha: u32) {
    let below = u32::from(under[3]) * (255 - alpha) / 255;
    let total = alpha + below;
    for (channel, new) in under.iter_mut().zip(colour) {
        *channel = ((u32::from(new) * alpha + u32::from(*channel) * below) / total) as u8;
    }
    under[3] = total as u8;
}

impl Drop for Styled {
    fn drop(&mut self) {
        // SAFETY: the handles are live, and freed once, the library last.
        unsafe {
            ass_free_track(self.track.as_ptr());
            ass_renderer_done(self.renderer.as_ptr());
            ass_library_done(self.library.as_ptr());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FONT: &[u8] = include_bytes!("../../../assets/fonts/diatype-400.ttf");

    const HEADER: &str = "[Script Info]\nScriptType: v4.00+\nPlayResX: 640\nPlayResY: 360\n\
        \n[V4+ Styles]\nFormat: Name, Fontname, Fontsize, PrimaryColour, Alignment\n\
        Style: Default,Nowhere,40,&H000000FF,2\n\
        \n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n";

    #[test]
    fn a_track_fed_by_the_line_paints_in_its_own_colour_and_clears() {
        let Some(mut styled) = Styled::new(640, 360, "ABC Diatype Trial", FONT) else {
            unreachable!("libass did not start");
        };
        styled.header(HEADER.as_bytes());
        styled.line(b"0,0,Default,,0,0,0,,Red words", 1000, 2000);
        let drawn = styled.render(1500).flatten();
        let Some(drawn) = drawn else {
            unreachable!("nothing was painted");
        };
        assert!(drawn.y > 180, "bottom aligned: {}", drawn.y);
        let solid: Vec<_> = drawn
            .pixels
            .chunks(4)
            .filter(|p| p[3] == 255 && p[0] == 255)
            .collect();
        assert!(!solid.is_empty());
        assert_eq!(styled.render(1600), None);
        assert_eq!(styled.render(4000), Some(None));
    }

    #[test]
    fn layers_blend() {
        let mut pixel = [0, 0, 0, 0];
        over(&mut pixel, [200, 0, 0], 255);
        over(&mut pixel, [0, 0, 0], 128);
        assert_eq!(pixel[3], 255);
        assert!(pixel[0] > 90 && pixel[0] < 110);
    }
}
