//! The file being converted, read over HTTP in order, with a new ranged
//! request where the demuxer jumps. Called from the remuxer's C threads.

use std::ffi::{CStr, c_char, c_int};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicI32, Ordering};
use std::time::{Duration, Instant};

use reqwest::header::{
    AUTHORIZATION, CONTENT_RANGE, COOKIE, HeaderMap, HeaderName, HeaderValue, RANGE,
};

/// The runtime the reads wait on, and the client they share.
pub(crate) struct Net {
    pub runtime: tokio::runtime::Handle,
    pub client: reqwest::Client,
}

pub(crate) static NET: OnceLock<Net> = OnceLock::new();

/// A jump this short forward is read through rather than asked for again.
const SKIP: u64 = 512 * 1024;
const TRIES: u32 = 3;
const PATIENCE: Duration = Duration::from_secs(20);
const POLL: Duration = Duration::from_millis(100);

pub struct Source {
    url: reqwest::Url,
    headers: HeaderMap,
    /// Where the redirects ended, asked first while it still answers.
    ended: Option<reqwest::Url>,
    position: u64,
    size: Option<u64>,
    response: Option<reqwest::Response>,
    /// Where the next byte of `response` lies in the file.
    at: u64,
    pending: Vec<u8>,
    pending_pos: usize,
    waited: Duration,
}

/// `Name: value` lines as a header map; lines that are neither are left out.
pub(crate) fn header_map(lines: &str) -> HeaderMap {
    lines
        .lines()
        .filter_map(|line| line.split_once(':'))
        .filter_map(|(name, value)| {
            Some((
                HeaderName::from_bytes(name.trim().as_bytes()).ok()?,
                HeaderValue::from_str(value.trim()).ok()?,
            ))
        })
        .collect()
}

/// The whole size from `bytes 0-9/100`.
fn total(range: &str) -> Option<u64> {
    range.rsplit('/').next()?.trim().parse().ok()
}

/// Waits for `future`, giving up when either flag is raised or too long passes.
fn wait<T>(future: impl Future<Output = T>, stop: &[&AtomicI32]) -> Option<T> {
    let net = NET.get()?;
    net.runtime.block_on(async {
        let mut future = std::pin::pin!(future);
        let started = Instant::now();
        loop {
            if stop.iter().any(|flag| flag.load(Ordering::Relaxed) != 0)
                || started.elapsed() > PATIENCE
            {
                return None;
            }
            if let Ok(done) = tokio::time::timeout(POLL, &mut future).await {
                return Some(done);
            }
        }
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum More {
    Data,
    Eof,
    Err,
}

fn headers_for(origin: &reqwest::Url, target: &reqwest::Url, headers: &HeaderMap) -> HeaderMap {
    if origin.host_str() == target.host_str() {
        return headers.clone();
    }
    let mut filtered = headers.clone();
    filtered.remove(AUTHORIZATION);
    filtered.remove(COOKIE);
    filtered
}

impl Source {
    fn new(url: &str, headers: &str) -> Option<Self> {
        Some(Self {
            url: reqwest::Url::parse(url).ok()?,
            headers: header_map(headers),
            ended: None,
            position: 0,
            size: None,
            response: None,
            at: 0,
            pending: Vec::new(),
            pending_pos: 0,
            waited: Duration::ZERO,
        })
    }

    fn pending_len(&self) -> usize {
        self.pending.len().saturating_sub(self.pending_pos)
    }

    fn clear_pending(&mut self) {
        self.pending.clear();
        self.pending_pos = 0;
    }

    fn consume_pending(&mut self, count: usize) {
        self.pending_pos = (self.pending_pos + count).min(self.pending.len());
        if self.pending_pos >= self.pending.len() {
            self.clear_pending();
        }
    }

    /// Asks for the file from `position` on.
    fn ask(&mut self, stop: &[&AtomicI32]) -> bool {
        self.response = None;
        self.clear_pending();
        let Some(net) = NET.get() else { return false };
        let url = self.ended.as_ref().unwrap_or(&self.url).clone();
        let headers = headers_for(&self.url, &url, &self.headers);
        let request = net
            .client
            .get(url)
            .headers(headers)
            .header(RANGE, format!("bytes={}-", self.position));
        let Some(Ok(response)) = wait(request.send(), stop) else {
            self.ended = None;
            return false;
        };
        let status = response.status().as_u16();
        // A whole file is only good when the start was what was asked for.
        if status != 206 && !(status == 200 && self.position == 0) {
            self.ended = None;
            return false;
        }
        self.size = response
            .headers()
            .get(CONTENT_RANGE)
            .and_then(|v| v.to_str().ok())
            .and_then(total)
            .or_else(|| (status == 200).then(|| response.content_length()).flatten())
            .or(self.size);
        self.ended = Some(response.url().clone());
        self.at = self.position;
        self.response = Some(response);
        true
    }

    /// The next piece of the response, distinguishing clean EOF from failure.
    fn more(&mut self, stop: &[&AtomicI32]) -> More {
        let Some(response) = self.response.as_mut() else {
            return More::Err;
        };
        match wait(response.chunk(), stop) {
            Some(Ok(Some(chunk))) => {
                self.pending.extend_from_slice(&chunk);
                More::Data
            }
            Some(Ok(None)) => {
                self.response = None;
                More::Eof
            }
            Some(Err(_)) | None => {
                self.response = None;
                More::Err
            }
        }
    }

    /// Bytes read into `into`; 0 at the end of the file, -1 on failure.
    fn read(&mut self, into: &mut [u8], stop: &[&AtomicI32]) -> isize {
        if self.size.is_some_and(|size| self.position >= size) {
            return 0;
        }
        let started = Instant::now();
        let mut tries = 0;
        let read = loop {
            if stop.iter().any(|flag| flag.load(Ordering::Relaxed) != 0) {
                break -1;
            }
            let ahead = self.position.checked_sub(self.at);
            if self.response.is_none() && self.pending_len() == 0
                || ahead.is_none_or(|ahead| ahead > SKIP + self.pending_len() as u64)
            {
                tries += 1;
                if tries > TRIES {
                    break -1;
                }
                if !self.ask(stop) {
                    continue;
                }
            }
            // Drop what lies before the position (O(1) cursor advance, no memmove).
            let behind = usize::try_from(self.position - self.at).unwrap_or(usize::MAX);
            let dropped = behind.min(self.pending_len());
            self.consume_pending(dropped);
            self.at += dropped as u64;
            if self.at == self.position && self.pending_len() > 0 {
                let count = into.len().min(self.pending_len());
                let start = self.pending_pos;
                into[..count].copy_from_slice(&self.pending[start..start + count]);
                self.consume_pending(count);
                self.at += count as u64;
                self.position += count as u64;
                break isize::try_from(count).unwrap_or(-1);
            }
            match self.more(stop) {
                More::Data => {}
                More::Eof => {
                    if self.size.is_none() {
                        break 0;
                    }
                    self.clear_pending();
                }
                More::Err => {
                    if stop.iter().any(|flag| flag.load(Ordering::Relaxed) != 0) {
                        break -1;
                    }
                    self.clear_pending();
                    tries += 1;
                    if tries > TRIES {
                        break -1;
                    }
                }
            }
        };
        self.waited += started.elapsed();
        read
    }

    fn seek(&mut self, offset: i64, whence: c_int) -> i64 {
        let from = match whence {
            libc_whence::CUR => i64::try_from(self.position).ok(),
            libc_whence::END => self.size.and_then(|s| i64::try_from(s).ok()),
            _ => Some(0),
        };
        match from.and_then(|from| from.checked_add(offset)) {
            Some(to) if to >= 0 => {
                self.position = to.unsigned_abs();
                to
            }
            _ => -1,
        }
    }
}

mod libc_whence {
    pub const CUR: std::ffi::c_int = 1;
    pub const END: std::ffi::c_int = 2;
}

/// # Safety
///
/// Both strings must be terminated and non-null cancel flags must stay valid
/// for the call.
#[unsafe(no_mangle)]
unsafe extern "C" fn werk_source_open(
    url: *const c_char,
    headers: *const c_char,
    cancel: *const AtomicI32,
    interrupt: *const AtomicI32,
    ext_cancel: *const AtomicI32,
) -> *mut Source {
    if url.is_null() {
        return std::ptr::null_mut();
    }
    // SAFETY: `url` is non-null and NUL-terminated per caller contract; `headers` is checked.
    let (url, headers_str) = unsafe {
        let url = CStr::from_ptr(url);
        let headers = if headers.is_null() {
            std::borrow::Cow::Borrowed("")
        } else {
            CStr::from_ptr(headers).to_string_lossy()
        };
        (url, headers)
    };
    let source = url
        .to_str()
        .ok()
        .and_then(|url| Source::new(url, &headers_str));
    let Some(mut source) = source else {
        return std::ptr::null_mut();
    };
    let mut stop: Vec<&AtomicI32> = Vec::with_capacity(3);
    // SAFETY: non-null pointers remain valid for the duration of this call.
    unsafe {
        if !cancel.is_null() {
            stop.push(&*cancel);
        }
        if !interrupt.is_null() {
            stop.push(&*interrupt);
        }
        if !ext_cancel.is_null() {
            stop.push(&*ext_cancel);
        }
    }
    // Asked at once, as the demuxer wants the size before the first read.
    if !(0..TRIES).any(|_| {
        if stop.iter().any(|flag| flag.load(Ordering::Relaxed) != 0) {
            return false;
        }
        source.ask(&stop)
    }) {
        return std::ptr::null_mut();
    }
    Box::into_raw(Box::new(source))
}

/// # Safety
///
/// `source` must be from `werk_source_open`, `into` must hold `count` bytes,
/// and non-null flags must stay valid for the call.
#[unsafe(no_mangle)]
unsafe extern "C" fn werk_source_read(
    source: *mut Source,
    into: *mut u8,
    count: c_int,
    cancel: *const AtomicI32,
    interrupt: *const AtomicI32,
    ext_cancel: *const AtomicI32,
) -> c_int {
    if source.is_null() {
        return -1;
    }
    let Ok(len) = usize::try_from(count) else {
        return -1;
    };
    if len == 0 {
        return 0;
    }
    if into.is_null() {
        return -1;
    }
    // SAFETY: `source` and `into` are non-null and `len > 0` bytes are writable.
    let (source, into) = unsafe { (&mut *source, std::slice::from_raw_parts_mut(into, len)) };
    let mut stop: Vec<&AtomicI32> = Vec::with_capacity(3);
    // SAFETY: non-null pointers remain valid for the duration of this call.
    unsafe {
        if !cancel.is_null() {
            stop.push(&*cancel);
        }
        if !interrupt.is_null() {
            stop.push(&*interrupt);
        }
        if !ext_cancel.is_null() {
            stop.push(&*ext_cancel);
        }
    }
    c_int::try_from(source.read(into, &stop)).unwrap_or(-1)
}

/// # Safety
///
/// `source` must be from `werk_source_open`.
#[unsafe(no_mangle)]
unsafe extern "C" fn werk_source_seek(source: *mut Source, offset: i64, whence: c_int) -> i64 {
    if source.is_null() {
        return -1;
    }
    // SAFETY: `source` is non-null and comes from `werk_source_open`.
    unsafe { &mut *source }.seek(offset, whence)
}

/// # Safety
///
/// `source` must be from `werk_source_open`.
#[unsafe(no_mangle)]
unsafe extern "C" fn werk_source_size(source: *const Source) -> i64 {
    if source.is_null() {
        return -1;
    }
    // SAFETY: `source` is non-null and comes from `werk_source_open`.
    let size = unsafe { &*source }.size;
    size.and_then(|s| i64::try_from(s).ok()).unwrap_or(-1)
}

/// # Safety
///
/// `source` must be from `werk_source_open`.
#[unsafe(no_mangle)]
unsafe extern "C" fn werk_source_waited_ns(source: *const Source) -> u64 {
    if source.is_null() {
        return 0;
    }
    // SAFETY: `source` is non-null and comes from `werk_source_open`.
    let waited = unsafe { &*source }.waited;
    u64::try_from(waited.as_nanos()).unwrap_or(u64::MAX)
}

/// # Safety
///
/// `source` must be from `werk_source_open`, and is not used again.
#[unsafe(no_mangle)]
unsafe extern "C" fn werk_source_close(source: *mut Source) {
    if source.is_null() {
        return;
    }
    // SAFETY: `source` is non-null and comes from `werk_source_open`.
    drop(unsafe { Box::from_raw(source) });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headers_and_sizes_are_read_from_their_lines() {
        let map = header_map("Referer: http://a/b\nbad line\nX-Key:  v \n");
        assert_eq!(map.len(), 2);
        assert_eq!(map.get("x-key").and_then(|v| v.to_str().ok()), Some("v"));
        assert_eq!(total("bytes 0-9/100"), Some(100));
        assert_eq!(total("bytes 0-9/*"), None);
    }

    #[test]
    fn ffi_guards_reject_null_and_invalid_counts() {
        // SAFETY: passing null pointers exercises the documented null guards;
        // the dangling non-null pointer is never dereferenced because `count <= 0`
        // and `into.is_null()` return before any dereference.
        unsafe {
            assert!(
                werk_source_open(
                    std::ptr::null(),
                    std::ptr::null(),
                    std::ptr::null(),
                    std::ptr::null(),
                    std::ptr::null(),
                )
                .is_null()
            );
            assert_eq!(
                werk_source_read(
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    16,
                    std::ptr::null(),
                    std::ptr::null(),
                    std::ptr::null(),
                ),
                -1
            );
            let dummy = std::ptr::NonNull::<Source>::dangling().as_ptr();
            assert_eq!(
                werk_source_read(
                    dummy,
                    std::ptr::null_mut(),
                    -1,
                    std::ptr::null(),
                    std::ptr::null(),
                    std::ptr::null(),
                ),
                -1
            );
            assert_eq!(
                werk_source_read(
                    dummy,
                    std::ptr::null_mut(),
                    0,
                    std::ptr::null(),
                    std::ptr::null(),
                    std::ptr::null(),
                ),
                0
            );
            assert_eq!(
                werk_source_read(
                    dummy,
                    std::ptr::null_mut(),
                    8,
                    std::ptr::null(),
                    std::ptr::null(),
                    std::ptr::null(),
                ),
                -1
            );
            assert_eq!(werk_source_seek(std::ptr::null_mut(), 0, 0), -1);
            assert_eq!(werk_source_size(std::ptr::null()), -1);
            assert_eq!(werk_source_waited_ns(std::ptr::null()), 0);
            werk_source_close(std::ptr::null_mut());
        }
    }
}
