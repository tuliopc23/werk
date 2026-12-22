//! The app's clock. It is the system's, except that a test can move it on, so
//! that waiting takes no time and always the same.

use std::cell::Cell;
use std::time::{Duration, Instant};

thread_local! {
    static AHEAD: Cell<Duration> = const { Cell::new(Duration::ZERO) };
}

pub fn now() -> Instant {
    Instant::now() + AHEAD.get()
}

/// Moves this thread's clock on. For tests.
pub fn advance(by: Duration) {
    AHEAD.set(AHEAD.get() + by);
}
