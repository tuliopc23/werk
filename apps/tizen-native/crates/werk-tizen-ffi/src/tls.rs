//! Thread-local storage for when the host links this library itself.
//!
//! Some TVs refuse to load a sideloaded library, so the host copies it into
//! memory and links it (`tizen-host/ElfLoader.cs`). The system's loader then
//! knows nothing of the library's thread-local block, so the host binds
//! `__tls_get_addr` to [`werk_tls_get_addr`], which keeps one block a thread
//! under a `pthread` key. Nothing here may itself use thread-local storage.

use std::ffi::{c_int, c_void};
use std::sync::atomic::{AtomicUsize, Ordering};

/// What the compiler passes to `__tls_get_addr`.
#[repr(C)]
pub struct TlsIndex {
    pub module: usize,
    pub offset: usize,
}

static IMAGE: AtomicUsize = AtomicUsize::new(0);
static FILLED: AtomicUsize = AtomicUsize::new(0);
static SIZE: AtomicUsize = AtomicUsize::new(0);
static ALIGN: AtomicUsize = AtomicUsize::new(0);
static KEY: AtomicUsize = AtomicUsize::new(0);

unsafe extern "C" fn release(block: *mut c_void) {
    // SAFETY: the key only ever holds blocks from `posix_memalign`.
    unsafe { libc::free(block) }
}

/// Takes the library's `PT_TLS` segment: `filled` bytes at `image`, then
/// zeroes up to `size`. The host calls this once, before anything else here.
///
/// # Safety
///
/// `image` must stay readable for `filled` bytes for the life of the process.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn werk_tls_init(
    image: *const u8,
    filled: usize,
    size: usize,
    align: usize,
) -> c_int {
    if filled > size || (filled > 0 && image.is_null()) {
        return 1;
    }
    let mut key: libc::pthread_key_t = 0;
    // SAFETY: `key` is written by the call, and `release` matches its type.
    let made = unsafe { libc::pthread_key_create(&raw mut key, Some(release)) };
    if made != 0 {
        return 1;
    }
    IMAGE.store(image as usize, Ordering::Relaxed);
    FILLED.store(filled, Ordering::Relaxed);
    SIZE.store(size, Ordering::Relaxed);
    let align = align.max(align_of::<u64>()).next_power_of_two();
    ALIGN.store(align, Ordering::Relaxed);
    // Release publishes the preceding stores to any thread that observes `KEY` with Acquire.
    KEY.store(key as usize, Ordering::Release);
    0
}

/// This thread's block, made from the image the first time it is asked for.
fn block() -> *mut u8 {
    let key = KEY.load(Ordering::Acquire) as libc::pthread_key_t;
    // SAFETY: the key was made by `werk_tls_init`.
    let held = unsafe { libc::pthread_getspecific(key) }.cast::<u8>();
    if !held.is_null() {
        return held;
    }
    let (size, filled) = (SIZE.load(Ordering::Relaxed), FILLED.load(Ordering::Relaxed));
    let mut made: *mut c_void = std::ptr::null_mut();
    let align = ALIGN.load(Ordering::Relaxed);
    // SAFETY: `align` is a power of two no smaller than a pointer.
    if unsafe { libc::posix_memalign(&raw mut made, align, size.max(1)) } != 0 {
        // Without its variables the thread cannot go on.
        std::process::abort();
    }
    let made = made.cast::<u8>();
    // SAFETY: the block holds `size` bytes, the image `filled` of them, and
    // the two are separate allocations.
    unsafe {
        std::ptr::write_bytes(made, 0, size);
        if filled > 0 {
            std::ptr::copy_nonoverlapping(IMAGE.load(Ordering::Relaxed) as *const u8, made, filled);
        }
        libc::pthread_setspecific(key, made.cast());
    }
    made
}

/// Stands in for the system's `__tls_get_addr`. The library has one module, so
/// only the offset matters.
///
/// # Safety
///
/// `index` must point at a `TlsIndex` of this library's.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn werk_tls_get_addr(index: *const TlsIndex) -> *mut c_void {
    // SAFETY: the caller's contract.
    let offset = unsafe { (*index).offset };
    block().wrapping_add(offset).cast()
}

/// Uses thread-local variables on several threads, so the host can tell that a
/// library it linked itself works before starting the app. Zero when it does.
#[unsafe(no_mangle)]
pub extern "C" fn werk_selfcheck() -> c_int {
    use std::cell::Cell;
    thread_local! {
        static SEEN: Cell<u64> = const { Cell::new(7) };
    }
    SEEN.set(1);
    let others: Vec<_> = (0..4)
        .map(|n| {
            std::thread::spawn(move || {
                let fresh = SEEN.get() == 7;
                SEEN.set(n + 100);
                std::thread::yield_now();
                fresh && SEEN.get() == n + 100 && format!("{n}").len() == 1
            })
        })
        .collect();
    let all = others.into_iter().all(|t| t.join().unwrap_or(false));
    c_int::from(!(all && SEEN.get() == 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_thread_gets_the_image_and_keeps_its_own() {
        static IMAGE: [u8; 4] = [1, 2, 3, 4];
        // SAFETY: the image is static.
        assert_eq!(unsafe { werk_tls_init(IMAGE.as_ptr(), 4, 16, 8) }, 0);
        let read = || {
            let index = TlsIndex {
                module: 1,
                offset: 2,
            };
            // SAFETY: the index is a local one.
            let at = unsafe { werk_tls_get_addr(&raw const index) }.cast::<u8>();
            // SAFETY: offset 2 lies inside the sixteen bytes.
            let was = unsafe { at.read() };
            // SAFETY: the same place.
            unsafe { at.write(9) };
            was
        };
        assert_eq!(read(), 3);
        assert_eq!(read(), 9);
        assert_eq!(std::thread::spawn(read).join().ok(), Some(3));
        assert_eq!(werk_selfcheck(), 0);
    }
}
