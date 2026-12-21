use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use slint::{Image, Rgba8Pixel, SharedPixelBuffer};
use tokio::sync::Semaphore;
use werk_storage::images::{DecodedRgba, ImageSlot, decode_and_resize};
use werk_storage::{CacheCategory, TIZEN_L2_BUDGET_BYTES, WerkStorage};

fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn slot_tag(slot: ImageSlot) -> &'static str {
    match slot {
        ImageSlot::Card => "card",
        ImageSlot::Wide => "wide",
        ImageSlot::Hero => "hero",
        ImageSlot::Crest => "crest",
        ImageSlot::Logo => "logo",
    }
}

/// Encodes a `DecodedRgba` into a compact headered byte slice `[u32 w][u32 h][rgba...]`
/// for zero-decode L1 `moka` RAM cache hits.
fn pack_rgba(decoded: &DecodedRgba) -> Vec<u8> {
    let mut out = Vec::with_capacity(8 + decoded.pixels.len());
    out.extend_from_slice(&decoded.width.to_le_bytes());
    out.extend_from_slice(&decoded.height.to_le_bytes());
    out.extend_from_slice(&decoded.pixels);
    out
}

fn unpack_rgba(bytes: &[u8]) -> Option<DecodedRgba> {
    if bytes.len() < 8 {
        return None;
    }
    let width = u32::from_le_bytes(bytes[0..4].try_into().ok()?);
    let height = u32::from_le_bytes(bytes[4..8].try_into().ok()?);
    let expected = (width as usize).checked_mul(height as usize)?.checked_mul(4)?;
    if bytes.len() != 8 + expected {
        return None;
    }
    Some(DecodedRgba {
        width,
        height,
        pixels: bytes[8..].to_vec(),
    })
}

/// Converts a CPU-decoded `DecodedRgba` into a `slint::Image` (must be called on UI thread).
pub fn decoded_to_slint_image(decoded: &DecodedRgba) -> Image {
    let mut buf = SharedPixelBuffer::<Rgba8Pixel>::new(decoded.width, decoded.height);
    let dst = buf.make_mut_slice();
    for (px, chunk) in dst.iter_mut().zip(decoded.pixels.as_chunks::<4>().0) {
        *px = Rgba8Pixel::new(chunk[0], chunk[1], chunk[2], chunk[3]);
    }
    Image::from_rgba8(buf)
}

/// 3-tier VRAM-safe async image pipeline for Samsung Q60T:
/// L1 `moka` decoded RGBA8 (48 MiB) -> L2 SQLite `zstd` compressed bytes (50 MiB) -> HTTP fetch.
/// Concurrency capped at 4 simultaneous downloads so ARMv7 CPU & GLES2 never stutter.
#[derive(Clone)]
pub struct ImageService {
    storage: Arc<WerkStorage>,
    limiter: Arc<Semaphore>,
}

impl ImageService {
    pub fn new(storage: Arc<WerkStorage>) -> Self {
        Self {
            storage,
            limiter: Arc::new(Semaphore::new(4)),
        }
    }

    pub async fn fetch_rgba(&self, url: &str, slot: ImageSlot) -> Option<DecodedRgba> {
        if url.is_empty() {
            return None;
        }
        let cache_key = format!("img:{}:{url}", slot_tag(slot));

        // 1. L1 RAM cache (already decoded & downscaled)
        if let Some(packed) = self.storage.get_l1(&cache_key)
            && let Some(decoded) = unpack_rgba(&packed)
        {
            return Some(decoded);
        }

        // 2. L2 SQLite zstd cache (raw bytes -> decode + resize off main thread)
        if let Ok(Some(entry)) = self.storage.get_l2_entry(&cache_key, now_secs()) {
            let raw = entry.payload;
            if let Ok(Ok(decoded)) =
                tokio::task::spawn_blocking(move || decode_and_resize(&raw, slot)).await
            {
                self.storage.put_l1(cache_key, pack_rgba(&decoded));
                return Some(decoded);
            }
        }

        // 3. Network fetch under concurrency semaphore
        let _permit = self.limiter.acquire().await.ok()?;
        let client = werk_core::build_http_client("WerkTizen/0.1.0").ok()?;
        let resp = client.get(url).send().await.ok()?;
        if !resp.status().is_success() {
            return None;
        }
        let content_type = resp
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("image/jpeg")
            .to_owned();
        let bytes = resp.bytes().await.ok()?.to_vec();
        if bytes.is_empty() {
            return None;
        }

        let _ = self.storage.put_l2_zstd_with_etag(
            &cache_key,
            CacheCategory::Artwork,
            "artwork|",
            &content_type,
            None,
            &bytes,
            now_secs(),
        );
        let _ = self.storage.prune_l2(TIZEN_L2_BUDGET_BYTES);

        let decoded = tokio::task::spawn_blocking(move || decode_and_resize(&bytes, slot))
            .await
            .ok()?
            .ok()?;
        self.storage.put_l1(cache_key, pack_rgba(&decoded));
        Some(decoded)
    }
}
