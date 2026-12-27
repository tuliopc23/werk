//! The C remuxer (`c/dts_remux.h`) as safe types.

use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::io::Write;
use std::ptr::NonNull;
use std::sync::Arc;
use std::sync::atomic::{AtomicI32, Ordering};

#[repr(C)]
struct RemuxHandle {
    _private: [u8; 0],
}
#[repr(C)]
struct GenHandle {
    _private: [u8; 0],
}

/// `DtsRemuxInfo`.
#[repr(C)]
pub(crate) struct Info {
    pub duration_s: f64,
    pub width: c_int,
    pub height: c_int,
    video_codec: [c_char; 16],
    audio_codec: [c_char; 16],
    hdr: [c_char; 48],
    audio_ordinal: c_int,
    stream_index: c_int,
    in_channels: c_int,
    in_rate: c_int,
    out_channels: c_int,
    out_bitrate: c_int,
    out_codec: [c_char; 8],
    decoder_path: [c_char; 40],
    n_keyframes: c_int,
    pub n_segments: c_int,
    pub index_complete: c_int,
    pub max_segment_s: f64,
    pub size_bytes: i64,
    mp4: c_int,
    pub fps: f64,
    dv_profile: c_int,
    dv_el: c_int,
    dv_compat: c_int,
}

impl Info {
    fn text(bytes: &[c_char]) -> String {
        bytes
            .iter()
            .take_while(|&&c| c != 0)
            .map(|&c| char::from(c.to_ne_bytes()[0]))
            .collect()
    }

    /// `PQ` or `HLG`, when the container says the picture is HDR.
    pub fn range(&self) -> Option<&'static str> {
        let hdr = Self::text(&self.hdr);
        if hdr.starts_with("PQ") {
            Some("PQ")
        } else {
            (hdr == "HLG").then_some("HLG")
        }
    }

    pub fn summary(&self) -> String {
        format!(
            "{} {}x{}, {} -> {} {} ch ({}), {} segments",
            Self::text(&self.video_codec),
            self.width,
            self.height,
            Self::text(&self.audio_codec),
            Self::text(&self.out_codec),
            self.out_channels,
            Self::text(&self.decoder_path),
            self.n_segments,
        )
    }
}

/// `DtsRemuxStats`, which only the C side reads back.
#[repr(C)]
#[derive(Default)]
struct Stats {
    bytes_out: i64,
    video_pkts: std::ffi::c_long,
    audio_pkts: std::ffi::c_long,
    times: [f64; 6],
    fresh: c_int,
}

type WriteFn = unsafe extern "C" fn(*mut c_void, *const u8, c_int) -> c_int;

unsafe extern "C" {
    fn dts_remux_new(cancel: *const AtomicI32) -> *mut RemuxHandle;
    fn dts_remux_set_queue_budget_mib(mib: c_int);
    fn dts_remux_probe(
        remux: *mut RemuxHandle,
        url: *const c_char,
        headers: *const c_char,
        audio_ordinal: c_int,
        stereo_aac: c_int,
        seg_target_s: f64,
        err: *mut c_char,
        errn: usize,
    ) -> c_int;
    fn dts_remux_info(remux: *const RemuxHandle) -> *const Info;
    fn dts_remux_segment_duration(remux: *const RemuxHandle, seg: c_int) -> f64;
    fn dts_remux_keyframe_before(remux: *const RemuxHandle, seconds: f64) -> f64;
    fn dts_remux_cancel(remux: *mut RemuxHandle);
    fn dts_remux_close(remux: *mut RemuxHandle);
    fn dts_remux_gen_new(remux: *mut RemuxHandle, err: *mut c_char, errn: usize) -> *mut GenHandle;
    fn dts_remux_gen_next(generator: *const GenHandle) -> c_int;
    fn dts_remux_gen_run(
        generator: *mut GenHandle,
        seg: c_int,
        start_s: f64,
        format: *const c_char,
        write: WriteFn,
        opaque: *mut c_void,
        stop: *const AtomicI32,
        stats: *mut Stats,
        err: *mut c_char,
        errn: usize,
    ) -> c_int;
    fn dts_remux_gen_free(generator: *mut GenHandle);
    fn dts_remux_gen_interrupt(generator: *mut GenHandle);
}

/// Caps the FFmpeg packet queue memory budget across all active remux
/// generators (in MiB, clamped to 32..=512 by the C library).
pub fn set_queue_budget_mib(mib: i32) {
    // SAFETY: atomic store in C, safe from any thread.
    unsafe { dts_remux_set_queue_budget_mib(mib) };
}

/// Segments group keyframes to at least this long.
const SEGMENT_S: f64 = 6.0;

fn reason(err: &[u8]) -> String {
    CStr::from_bytes_until_nul(err)
        .map(|e| e.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// A probed source. Generators borrow it, so it outlives them.
pub(crate) struct Remux {
    handle: NonNull<RemuxHandle>,
    /// Read by the C side for as long as the handle lives.
    cancel: Arc<AtomicI32>,
}

// SAFETY: the C library locks what its threads share; `cancel` is atomic.
unsafe impl Send for Remux {}
// SAFETY: as above.
unsafe impl Sync for Remux {}

impl Remux {
    /// Reads the file's header and keyframe index. `audio` counts the file's
    /// audio tracks from 0, or -1 for its first DTS or TrueHD one.
    pub fn probe(
        url: &str,
        headers: &str,
        audio: i32,
        cancel: Arc<AtomicI32>,
    ) -> Result<Self, String> {
        let url = CString::new(url).map_err(|e| e.to_string())?;
        let headers = CString::new(headers).map_err(|e| e.to_string())?;
        // SAFETY: the flag is on the heap and kept beside the handle.
        let handle = unsafe { dts_remux_new(Arc::as_ptr(&cancel)) };
        let handle = NonNull::new(handle).ok_or("the converter is not built in")?;
        let remux = Self { handle, cancel };
        let mut err = [0_u8; 160];
        // SAFETY: the strings are terminated and the buffer's length is given.
        let probed = unsafe {
            dts_remux_probe(
                remux.handle.as_ptr(),
                url.as_ptr(),
                headers.as_ptr(),
                audio,
                // Stereo AAC over HLS avoids 5.1 AC3 stutter on older Tizen 4/5 sets.
                1,
                SEGMENT_S,
                err.as_mut_ptr().cast(),
                err.len(),
            )
        };
        if probed < 0 {
            return Err(reason(&err));
        }
        Ok(remux)
    }

    pub fn info(&self) -> Result<&Info, String> {
        // SAFETY: the info lives in the handle, which outlives the borrow.
        unsafe { dts_remux_info(self.handle.as_ptr()).as_ref() }.ok_or_else(|| "no info".into())
    }

    pub fn segment_duration(&self, seg: i32) -> f64 {
        // SAFETY: a live handle.
        unsafe { dts_remux_segment_duration(self.handle.as_ptr(), seg) }
    }

    pub fn keyframe_before(&self, seconds: f64) -> f64 {
        // SAFETY: a live handle.
        unsafe { dts_remux_keyframe_before(self.handle.as_ptr(), seconds) }
    }

    /// Ends every wait on the network, for good.
    pub fn cancel(&self) {
        self.cancel.store(1, Ordering::SeqCst);
        // SAFETY: a live handle; the call is safe from any thread.
        unsafe { dts_remux_cancel(self.handle.as_ptr()) }
    }
}

impl Drop for Remux {
    fn drop(&mut self) {
        // SAFETY: the generators hold an `Arc` of this, so all are gone.
        unsafe { dts_remux_close(self.handle.as_ptr()) }
    }
}

/// One reader and encoder. It continues from segment to segment without
/// seeking while they are asked for in order.
pub(crate) struct Generator {
    handle: NonNull<GenHandle>,
    _source: Arc<Remux>,
}

// SAFETY: one thread runs a generator at a time; only `interrupt` is called
// from others, which the C side allows.
unsafe impl Send for Generator {}
// SAFETY: as above.
unsafe impl Sync for Generator {}

struct Sink<'a>(&'a mut dyn Write);

/// # Safety
///
/// `opaque` must be the `Sink` of the running call, `data` hold `count` bytes.
unsafe extern "C" fn write(opaque: *mut c_void, data: *const u8, count: c_int) -> c_int {
    // SAFETY: the caller's contract.
    let (sink, data) = unsafe {
        (
            &mut *opaque.cast::<Sink<'_>>(),
            std::slice::from_raw_parts(data, usize::try_from(count).unwrap_or(0)),
        )
    };
    match sink.0.write_all(data) {
        Ok(()) => count,
        Err(_) => -1,
    }
}

impl Generator {
    pub fn new(source: &Arc<Remux>) -> Result<Self, String> {
        let mut err = [0_u8; 160];
        // SAFETY: a live handle and a buffer with its length.
        let handle = unsafe {
            dts_remux_gen_new(source.handle.as_ptr(), err.as_mut_ptr().cast(), err.len())
        };
        Ok(Self {
            handle: NonNull::new(handle).ok_or_else(|| reason(&err))?,
            _source: std::sync::Arc::clone(source),
        })
    }

    /// The segment it would produce without seeking, or -1.
    pub fn next(&self) -> i32 {
        // SAFETY: a live handle that is not running.
        unsafe { dts_remux_gen_next(self.handle.as_ptr()) }
    }

    /// Writes segment `seg` as MPEG-TS, or with a negative `seg` the whole
    /// stream from the keyframe before `start_s`.
    pub fn run(
        &self,
        seg: i32,
        start_s: f64,
        out: &mut dyn Write,
        stop: &AtomicI32,
    ) -> Result<(), String> {
        let mut sink = Sink(out);
        let mut stats = Stats::default();
        let mut err = [0_u8; 160];
        // SAFETY: the sink, flag, stats and buffer outlive the call, and only
        // this thread runs the generator.
        let ran = unsafe {
            dts_remux_gen_run(
                self.handle.as_ptr(),
                seg,
                start_s,
                c"mpegts".as_ptr(),
                write,
                (&raw mut sink).cast(),
                stop,
                &raw mut stats,
                err.as_mut_ptr().cast(),
                err.len(),
            )
        };
        match ran {
            0 => Ok(()),
            -2 => Err("stopped".into()),
            _ => Err(reason(&err)),
        }
    }

    pub fn interrupt(&self) {
        // SAFETY: a live handle; the call is safe from any thread.
        unsafe { dts_remux_gen_interrupt(self.handle.as_ptr()) }
    }
}

impl Drop for Generator {
    fn drop(&mut self) {
        // SAFETY: no run holds the handle: each run holds an `Arc` of this.
        unsafe { dts_remux_gen_free(self.handle.as_ptr()) }
    }
}
