use fast_image_resize::{
    FilterType, IntoImageView, ResizeAlg, ResizeOptions, Resizer, images::Image as FirImage,
};
use image::{DynamicImage, GenericImageView, ImageFormat};
use resvg::tiny_skia::Pixmap;
use resvg::usvg::{Options as UsvgOptions, Transform, Tree};
use zune_jpeg::JpegDecoder;
use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::zune_core::options::DecoderOptions;

use crate::StorageError;

/// How a picture is prepared for the size it is drawn at, so the GPU never
/// holds more pixels than the screen shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Fit {
    /// Exactly this size, cropped to its shape, with corners already rounded:
    /// rounding here saves the GPU an offscreen layer per card. `top` keeps the
    /// picture's top edge where the crop is vertical.
    Cover {
        width: u32,
        height: u32,
        radius: u32,
        top: bool,
    },
    /// Its own shape, no larger than this.
    Within { width: u32, height: u32 },
    /// Blurred and darkened, to stand behind a whole page.
    Wash,
}

impl Fit {
    fn target(self, src_w: u32, src_h: u32) -> (u32, u32) {
        match self {
            Self::Cover { width, height, .. } => (width.max(1), height.max(1)),
            Self::Within { width, height } => fit_within(src_w, src_h, width, height),
            Self::Wash => (crate::wash::GRID_W as u32, crate::wash::GRID_H as u32),
        }
    }

    fn resize_options(self) -> ResizeOptions {
        // Pictures come near their size already, so the cheap filter does.
        let cheap = ResizeOptions::new().resize_alg(ResizeAlg::Convolution(FilterType::Bilinear));
        match self {
            Self::Cover { top, .. } => {
                cheap.fit_into_destination(Some((0.5, if top { 0.0 } else { 0.5 })))
            }
            Self::Within { .. } => cheap,
            Self::Wash => cheap.fit_into_destination(Some((0.5, 0.5))),
        }
    }
}

/// Premultiplied-free straight RGBA8 buffer ready for `slint::SharedPixelBuffer`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedRgba {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

impl DecodedRgba {
    pub fn byte_len(&self) -> usize {
        self.pixels.len()
    }
}

/// Computes aspect-preserving target dimensions that never upscale.
pub fn fit_within(src_w: u32, src_h: u32, max_w: u32, max_h: u32) -> (u32, u32) {
    if src_w == 0 || src_h == 0 {
        return (1, 1);
    }
    if src_w <= max_w && src_h <= max_h {
        return (src_w, src_h);
    }
    let scale_w = max_w as f64 / src_w as f64;
    let scale_h = max_h as f64 / src_h as f64;
    let scale = scale_w.min(scale_h);
    let dst_w = ((src_w as f64 * scale).round() as u32).clamp(1, max_w);
    let dst_h = ((src_h as f64 * scale).round() as u32).clamp(1, max_h);
    (dst_w, dst_h)
}

/// Fades the alpha of the four corners to a quarter circle of `radius`.
fn round_corners(image: &mut DecodedRgba, radius: u32) {
    let (w, h) = (image.width as usize, image.height as usize);
    let r = (radius as usize).min(w / 2).min(h / 2);
    for y in 0..r {
        for x in 0..r {
            let dx = r as f32 - x as f32 - 0.5;
            let dy = r as f32 - y as f32 - 0.5;
            let cover = (r as f32 - (dx * dx + dy * dy).sqrt() + 0.5).clamp(0.0, 1.0);
            if cover >= 1.0 {
                continue;
            }
            for (px, py) in [
                (x, y),
                (w - 1 - x, y),
                (x, h - 1 - y),
                (w - 1 - x, h - 1 - y),
            ] {
                let alpha = &mut image.pixels[(py * w + px) * 4 + 3];
                *alpha = (f32::from(*alpha) * cover).round() as u8;
            }
        }
    }
}

fn contains_ascii_ci(haystack: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() || haystack.len() < needle.len() {
        return false;
    }
    haystack
        .windows(needle.len())
        .any(|w| w.eq_ignore_ascii_case(needle))
}

fn looks_like_svg(bytes: &[u8]) -> bool {
    // Fast-reject common binary image magic headers without scanning.
    if looks_like_jpeg(bytes)
        || bytes.starts_with(&[0x89, b'P', b'N', b'G'])
        || bytes.starts_with(b"RIFF")
        || bytes.starts_with(b"GIF8")
    {
        return false;
    }
    let start = bytes
        .iter()
        .position(|b| !b.is_ascii_whitespace())
        .unwrap_or(bytes.len());
    let head = &bytes[start..bytes.len().min(start + 256)];
    if head.first() != Some(&b'<') {
        return false;
    }
    contains_ascii_ci(head, b"<svg")
        || (head.len() >= 5
            && head[..5].eq_ignore_ascii_case(b"<?xml")
            && contains_ascii_ci(head, b"svg"))
}

fn looks_like_jpeg(bytes: &[u8]) -> bool {
    bytes.len() >= 3 && bytes[0] == 0xFF && bytes[1] == 0xD8 && bytes[2] == 0xFF
}

fn rasterize_svg(bytes: &[u8], fit: Fit) -> Result<DecodedRgba, StorageError> {
    let opts = UsvgOptions::default();
    let tree = Tree::from_data(bytes, &opts)
        .map_err(|e| StorageError::Image(format!("svg parse failed: {e}")))?;
    let size = tree.size();
    let src_w = size.width().ceil().max(1.0) as u32;
    let src_h = size.height().ceil().max(1.0) as u32;
    let (dst_w, dst_h) = fit.target(src_w, src_h);

    let mut pixmap = Pixmap::new(dst_w, dst_h)
        .ok_or_else(|| StorageError::Image("failed to allocate svg pixmap".into()))?;
    let sx = dst_w as f32 / size.width().max(1.0);
    let sy = dst_h as f32 / size.height().max(1.0);
    resvg::render(&tree, Transform::from_scale(sx, sy), &mut pixmap.as_mut());

    // Convert premultiplied RGBA from tiny-skia to straight RGBA8 for Slint.
    let mut pixels = pixmap.take();
    for px in pixels.as_chunks_mut::<4>().0 {
        let a = px[3];
        if a > 0 && a < 255 {
            let af = a as f32 / 255.0;
            px[0] = ((px[0] as f32 / af).round()).min(255.0) as u8;
            px[1] = ((px[1] as f32 / af).round()).min(255.0) as u8;
            px[2] = ((px[2] as f32 / af).round()).min(255.0) as u8;
        }
    }
    Ok(DecodedRgba {
        width: dst_w,
        height: dst_h,
        pixels,
    })
}

fn decode_jpeg_fast(bytes: &[u8]) -> Result<DynamicImage, StorageError> {
    let opts = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGBA);
    let mut decoder = JpegDecoder::new_with_options(std::io::Cursor::new(bytes), opts);
    let pixels = decoder
        .decode()
        .map_err(|e| StorageError::Image(format!("jpeg decode failed: {e}")))?;
    let info = decoder
        .info()
        .ok_or_else(|| StorageError::Image("missing jpeg header info".into()))?;
    let img = image::RgbaImage::from_raw(u32::from(info.width), u32::from(info.height), pixels)
        .ok_or_else(|| StorageError::Image("jpeg buffer size mismatch".into()))?;
    Ok(DynamicImage::ImageRgba8(img))
}

/// A moving picture's frames at `width` by `height` with rounded corners, and
/// how long each shows in milliseconds. Empty for a still one.
pub fn frames(bytes: &[u8], width: u32, height: u32, radius: u32) -> Vec<(DecodedRgba, u32)> {
    use image::AnimationDecoder;
    use std::io::Cursor;
    let decoded = match image::guess_format(bytes) {
        Ok(ImageFormat::Gif) => {
            image::codecs::gif::GifDecoder::new(Cursor::new(bytes)).map(|d| d.into_frames())
        }
        Ok(ImageFormat::WebP) => {
            image::codecs::webp::WebPDecoder::new(Cursor::new(bytes)).map(|d| d.into_frames())
        }
        _ => return Vec::new(),
    };
    let Ok(frames) = decoded else {
        return Vec::new();
    };
    // A small file can claim an enormous canvas.
    let canvas = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()
        .and_then(|r| r.into_dimensions().ok());
    if canvas.is_none_or(|(w, h)| u64::from(w) * u64::from(h) > MOST_CANVAS) {
        return Vec::new();
    }
    let frames: Vec<_> = frames
        .take(MOST_FRAMES)
        .map_while(Result::ok)
        .map(|frame| {
            let (ms, per) = frame.delay().numer_denom_ms();
            // Browsers slow down what asks for no time at all.
            let ms = match ms / per.max(1) {
                0..=10 => 100,
                ms => ms,
            };
            let still = DynamicImage::ImageRgba8(frame.into_buffer());
            let still = still.resize_to_fill(width, height, image::imageops::Nearest);
            let mut pixels = DecodedRgba {
                width: still.width(),
                height: still.height(),
                pixels: still.into_rgba8().into_raw(),
            };
            round_corners(&mut pixels, radius);
            (pixels, ms)
        })
        .collect();
    if frames.len() > 1 { frames } else { Vec::new() }
}

/// What one card may hold of a moving picture (tighter cap on Linux/Tizen RAM).
#[cfg(target_os = "linux")]
const MOST_FRAMES: usize = 24;
#[cfg(not(target_os = "linux"))]
const MOST_FRAMES: usize = 60;
/// The most pixels a moving picture's canvas may have.
const MOST_CANVAS: u64 = 2048 * 2048;

/// Decodes JPEG (via `zune-jpeg`), PNG/WebP (via `image`), or SVG (via `resvg`)
/// and prepares it as `fit` asks, using `fast_image_resize`.
pub fn decode(bytes: &[u8], fit: Fit) -> Result<DecodedRgba, StorageError> {
    if fit == Fit::Wash {
        let grid = Fit::Cover {
            width: crate::wash::GRID_W as u32,
            height: crate::wash::GRID_H as u32,
            radius: 0,
            top: false,
        };
        return Ok(crate::wash::wash(&scaled(bytes, grid)?));
    }
    let mut image = scaled(bytes, fit)?;
    if let Fit::Cover { radius, .. } = fit {
        round_corners(&mut image, radius);
    }
    Ok(image)
}

/// One 4K picture max: keeps peak decode RAM bounded on TVs.
const MOST_PIXELS: u64 = 3840 * 2160;

fn scaled(bytes: &[u8], fit: Fit) -> Result<DecodedRgba, StorageError> {
    if bytes.is_empty() {
        return Err(StorageError::Image("empty image payload".into()));
    }

    if looks_like_svg(bytes) {
        return rasterize_svg(bytes, fit);
    }

    // A picture this large would take the TV's memory with it.
    let size = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()?
        .into_dimensions();
    if let Ok((width, height)) = size
        && u64::from(width) * u64::from(height) > MOST_PIXELS
    {
        return Err(StorageError::Image(format!("too large: {width}x{height}")));
    }

    let dyn_img = if looks_like_jpeg(bytes) {
        decode_jpeg_fast(bytes).or_else(|_| {
            image::load_from_memory_with_format(bytes, ImageFormat::Jpeg)
                .map_err(|e| StorageError::Image(format!("jpeg fallback decode failed: {e}")))
        })?
    } else {
        image::load_from_memory(bytes)
            .map_err(|e| StorageError::Image(format!("image decode failed: {e}")))?
    };

    let (src_w, src_h) = dyn_img.dimensions();
    let (dst_w, dst_h) = fit.target(src_w, src_h);

    if (dst_w, dst_h) == (src_w, src_h) {
        return Ok(DecodedRgba {
            width: src_w,
            height: src_h,
            pixels: dyn_img.into_rgba8().into_raw(),
        });
    }

    let rgba_src = DynamicImage::ImageRgba8(dyn_img.into_rgba8());
    let pixel_type = rgba_src
        .pixel_type()
        .ok_or_else(|| StorageError::Image("unsupported pixel type".into()))?;
    let mut dst_image = FirImage::new(dst_w, dst_h, pixel_type);
    thread_local! {
        static RESIZER: std::cell::RefCell<Resizer> = std::cell::RefCell::new(Resizer::new());
    }
    RESIZER
        .with(|resizer| {
            resizer
                .borrow_mut()
                .resize(&rgba_src, &mut dst_image, &fit.resize_options())
        })
        .map_err(|e| StorageError::Image(format!("resize failed: {e}")))?;

    Ok(DecodedRgba {
        width: dst_w,
        height: dst_h,
        pixels: dst_image.into_vec(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageBuffer, Rgba};
    use std::io::Cursor;

    fn png(width: u32, height: u32) -> Vec<u8> {
        let img: ImageBuffer<Rgba<u8>, Vec<u8>> =
            ImageBuffer::from_pixel(width, height, Rgba([230, 68, 21, 255]));
        let mut encoded = Vec::new();
        DynamicImage::ImageRgba8(img)
            .write_to(&mut Cursor::new(&mut encoded), ImageFormat::Png)
            .expect("encode png");
        encoded
    }

    #[test]
    fn covers_a_card_exactly_and_rounds_its_corners() {
        let fit = Fit::Cover {
            width: 249,
            height: 373,
            radius: 30,
            top: false,
        };
        let card = decode(&png(1000, 1000), fit).expect("decode");
        assert_eq!((card.width, card.height), (249, 373));
        let alpha = |x: usize, y: usize| card.pixels[(y * 249 + x) * 4 + 3];
        assert_eq!(alpha(0, 0), 0);
        assert_eq!(alpha(248, 372), 0);
        assert_eq!(alpha(124, 0), 255);
        assert_eq!(alpha(30, 30), 255);
    }

    #[test]
    fn a_fitted_picture_keeps_its_shape() {
        let fit = Fit::Within {
            width: 576,
            height: 168,
        };
        let logo = decode(&png(1000, 500), fit).expect("decode");
        assert_eq!((logo.width, logo.height), (336, 168));
    }

    #[test]
    fn rasterizes_svg_crest_within_96x96() {
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="200">
            <rect width="200" height="200" fill="#e64415"/>
        </svg>"##;
        let fit = Fit::Within {
            width: 96,
            height: 96,
        };
        let decoded = decode(svg, fit).expect("svg rasterize");
        assert_eq!((decoded.width, decoded.height), (96, 96));
        assert_eq!(decoded.pixels[..4], [0xe6, 0x44, 0x15, 0xff]);
    }

    #[test]
    fn never_upscales_small_image() {
        assert_eq!(fit_within(120, 180, 260, 390), (120, 180));
        assert_eq!(fit_within(1920, 1080, 1280, 720), (1280, 720));
    }

    #[test]
    fn a_huge_picture_is_refused_from_its_header() {
        // A PNG header that claims 20000 by 20000, and nothing else.
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        png.extend(20_000u32.to_be_bytes());
        png.extend(20_000u32.to_be_bytes());
        png.extend([8, 6, 0, 0, 0, 0xd9, 0x8f, 0x0e, 0x6e]);
        let said = decode(
            &png,
            Fit::Within {
                width: 10,
                height: 10,
            },
        );
        assert!(said.is_err(), "{said:?}");
    }

    #[test]
    fn a_moving_picture_gives_its_frames_and_a_still_one_none() {
        let mut gif = Vec::new();
        {
            let mut encoder = image::codecs::gif::GifEncoder::new(&mut gif);
            for shade in [0_u8, 200] {
                let frame = image::RgbaImage::from_pixel(4, 6, image::Rgba([shade, 0, 0, 255]));
                let delay = image::Delay::from_numer_denom_ms(40, 1);
                assert!(
                    encoder
                        .encode_frame(image::Frame::from_parts(frame, 0, 0, delay))
                        .is_ok()
                );
            }
        }
        let found = frames(&gif, 2, 3, 0);
        assert_eq!(found.len(), 2);
        assert_eq!(
            (found[0].0.width, found[0].0.height, found[0].1),
            (2, 3, 40)
        );
        assert!(frames(b"not a picture", 2, 3, 0).is_empty());
    }
}
