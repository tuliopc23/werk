use fast_image_resize::{IntoImageView, Resizer, images::Image as FirImage};
use image::{DynamicImage, GenericImageView, ImageFormat};
use resvg::tiny_skia::Pixmap;
use resvg::usvg::{Options as UsvgOptions, Transform, Tree};
use zune_jpeg::JpegDecoder;
use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::zune_core::options::DecoderOptions;

use crate::StorageError;

/// Q60T VRAM-safe artwork slots. Every texture is downscaled on CPU before
/// OpenGL ES 2.0 upload so a 1080p browse screen never exceeds the 48 MiB budget.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ImageSlot {
    /// 2:3 vertical poster card (260x390).
    Card,
    /// 16:9 landscape / episode / match card (420x236).
    Wide,
    /// 16:9 hero backdrop (1280x720).
    Hero,
    /// Club / league crest or avatar (96x96).
    Crest,
    /// Title clearlogo / network wordmark (360x120).
    Logo,
}

impl ImageSlot {
    pub const fn max_dimensions(self) -> (u32, u32) {
        match self {
            Self::Card => (260, 390),
            Self::Wide => (420, 236),
            Self::Hero => (1280, 720),
            Self::Crest => (96, 96),
            Self::Logo => (360, 120),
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

fn looks_like_svg(bytes: &[u8]) -> bool {
    let head = bytes
        .iter()
        .copied()
        .skip_while(|b| b.is_ascii_whitespace())
        .take(256)
        .collect::<Vec<_>>();
    let Ok(text) = std::str::from_utf8(&head) else {
        return false;
    };
    let lower = text.to_ascii_lowercase();
    lower.contains("<svg") || (lower.starts_with("<?xml") && lower.contains("svg"))
}

fn looks_like_jpeg(bytes: &[u8]) -> bool {
    bytes.len() >= 3 && bytes[0] == 0xFF && bytes[1] == 0xD8 && bytes[2] == 0xFF
}

fn rasterize_svg(bytes: &[u8], slot: ImageSlot) -> Result<DecodedRgba, StorageError> {
    let opts = UsvgOptions::default();
    let tree = Tree::from_data(bytes, &opts)
        .map_err(|e| StorageError::Image(format!("svg parse failed: {e}")))?;
    let size = tree.size();
    let src_w = size.width().ceil().max(1.0) as u32;
    let src_h = size.height().ceil().max(1.0) as u32;
    let (max_w, max_h) = slot.max_dimensions();
    let (dst_w, dst_h) = fit_within(src_w, src_h, max_w, max_h);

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

/// Decodes JPEG (via `zune-jpeg`), PNG/WebP (via `image`), or SVG (via `resvg`)
/// and downscales to fit `slot.max_dimensions()` using `fast_image_resize`.
pub fn decode_and_resize(bytes: &[u8], slot: ImageSlot) -> Result<DecodedRgba, StorageError> {
    if bytes.is_empty() {
        return Err(StorageError::Image("empty image payload".into()));
    }

    if looks_like_svg(bytes) {
        return rasterize_svg(bytes, slot);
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
    let (max_w, max_h) = slot.max_dimensions();
    let (dst_w, dst_h) = fit_within(src_w, src_h, max_w, max_h);

    if dst_w == src_w && dst_h == src_h {
        let rgba = dyn_img.to_rgba8();
        return Ok(DecodedRgba {
            width: src_w,
            height: src_h,
            pixels: rgba.into_raw(),
        });
    }

    let rgba_src = DynamicImage::ImageRgba8(dyn_img.to_rgba8());
    let pixel_type = rgba_src
        .pixel_type()
        .ok_or_else(|| StorageError::Image("unsupported pixel type".into()))?;
    let mut dst_image = FirImage::new(dst_w, dst_h, pixel_type);
    let mut resizer = Resizer::new();
    resizer
        .resize(&rgba_src, &mut dst_image, None)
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

    #[test]
    fn downscales_large_png_to_card_slot() {
        let img: ImageBuffer<Rgba<u8>, Vec<u8>> =
            ImageBuffer::from_pixel(1000, 1500, Rgba([230, 68, 21, 255]));
        let mut encoded = Vec::new();
        DynamicImage::ImageRgba8(img)
            .write_to(&mut Cursor::new(&mut encoded), ImageFormat::Png)
            .expect("encode png");

        let decoded = decode_and_resize(&encoded, ImageSlot::Card).expect("decode+resize");
        assert_eq!((decoded.width, decoded.height), (260, 390));
        assert_eq!(decoded.pixels.len(), (260 * 390 * 4) as usize);
    }

    #[test]
    fn rasterizes_svg_crest_within_96x96() {
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="200">
            <rect width="200" height="200" fill="#e64415"/>
        </svg>"##;
        let decoded = decode_and_resize(svg, ImageSlot::Crest).expect("svg rasterize");
        assert_eq!((decoded.width, decoded.height), (96, 96));
        assert_eq!(decoded.pixels[0], 0xe6);
        assert_eq!(decoded.pixels[1], 0x44);
        assert_eq!(decoded.pixels[2], 0x15);
        assert_eq!(decoded.pixels[3], 0xff);
    }

    #[test]
    fn never_upscales_small_image() {
        assert_eq!(fit_within(120, 180, 260, 390), (120, 180));
        assert_eq!(fit_within(1920, 1080, 1280, 720), (1280, 720));
    }
}
