//! When waiting for the picture counts as failing (`lib/playback/stall-watch.ts`).

/// Buffering this long with nothing more arriving.
pub const STALL_MS: u64 = 15_000;
/// A link gets this long to show a first frame.
pub const START_MS: u64 = 30_000;
/// A player that can't say what it holds gets at least this long.
const UNMEASURED_STALL_MS: u64 = 45_000;
/// Waiting this long counts as failing even while the link still delivers.
const MAX_STALL_MS: u64 = 90_000;

/// Follows one wait for the picture.
#[derive(Debug, Clone)]
pub struct StallWatch {
    limit: u64,
    loaded: Option<i64>,
    quiet: u64,
    waited: u64,
    /// The limit holds even where nothing can be measured.
    exact: bool,
}

impl StallWatch {
    pub fn new(limit_ms: u64, loaded: Option<i64>) -> Self {
        StallWatch {
            limit: limit_ms,
            loaded,
            quiet: 0,
            waited: 0,
            exact: false,
        }
    }

    /// A channel's: a short wait is already an outage.
    pub fn exact(limit_ms: u64) -> Self {
        StallWatch {
            exact: true,
            ..StallWatch::new(limit_ms, None)
        }
    }

    /// Call every `step_ms` with how much the player holds, or nothing where
    /// it can't say; true once the wait counts as failed.
    pub fn over(&mut self, now: Option<i64>, step_ms: u64) -> bool {
        self.quiet = if now == self.loaded {
            self.quiet + step_ms
        } else {
            0
        };
        self.waited += step_ms;
        self.loaded = now;
        let limit = if now.is_none() && !self.exact {
            self.limit.max(UNMEASURED_STALL_MS)
        } else {
            self.limit
        };
        self.quiet >= limit || self.waited >= MAX_STALL_MS
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn steps(watch: &mut StallWatch, now: Option<i64>) -> u64 {
        let mut n = 1;
        while !watch.over(now, 1000) {
            n += 1;
        }
        n
    }

    #[test]
    fn quiet_links_fail_and_busy_ones_wait_longer() {
        assert_eq!(steps(&mut StallWatch::new(STALL_MS, Some(0)), Some(0)), 15);
        assert_eq!(steps(&mut StallWatch::new(STALL_MS, None), None), 45);
        let mut watch = StallWatch::new(STALL_MS, Some(0));
        let mut n = 1;
        while !watch.over(Some(n), 1000) {
            n += 1;
        }
        assert_eq!(n, 90);
    }
}
