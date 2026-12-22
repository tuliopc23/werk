//! The visual-effects tier, decided as the web app decides it
//! (`packages/web/src/lib/perf`): the TV is measured, not guessed from its
//! model. How much of each frame is lost in the moments after a key press says
//! whether the TV keeps up with the effects; one slow measure steps this run
//! down at once, and two slow runs in a row keep it down for a week.
//!
//! The web starts a TV in its lite skin and measures for the step below; the
//! native renderer starts with every effect and measures for the step to
//! `Light`, which is the web's `constrained`: no blur, no art wash, no card
//! scaling, no page crossfade. Focus rings and spoiler covers stay.

use std::collections::VecDeque;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tier {
    #[default]
    Full,
    Light,
}

impl Tier {
    pub fn is_light(self) -> bool {
        self == Tier::Light
    }

    pub fn from_name(name: &str) -> Option<Tier> {
        match name {
            "full" => Some(Tier::Full),
            "light" | "lite" | "constrained" => Some(Tier::Light),
            _ => None,
        }
    }
}

/// `lib/perf/frame-pace.ts`' policy, in milliseconds.
#[derive(Debug, Clone, Copy)]
pub struct Policy {
    /// Time after a key press in which late frames are counted.
    pub window_ms: f64,
    /// Key presses per verdict: the median over this many windows.
    pub sample_keys: usize,
    pub frame_ms: f64,
    /// A frame interval longer than this counts as lost time.
    pub late_frame_ms: f64,
    /// A longer gap is a stall, not steady pacing: the window is dropped.
    pub max_frame_interval_ms: f64,
    /// Samples older than this do not chain into a verdict.
    pub sample_max_age_ms: f64,
    /// A 2025 OLED loses about 33 ms of each window, a 2019 entry-level set 75
    /// to 120 ms. The limit sits between.
    pub slow_lost_ms: f64,
    /// Startup renders and first-run network work are not the steady state.
    pub warmup_ms: f64,
}

pub const POLICY: Policy = Policy {
    window_ms: 350.0,
    sample_keys: 12,
    frame_ms: 16.7,
    late_frame_ms: 25.0,
    max_frame_interval_ms: 250.0,
    sample_max_age_ms: 30_000.0,
    slow_lost_ms: 60.0,
    warmup_ms: 20_000.0,
};

/// Shortest span of motion after a key that is scaled up to a whole window,
/// for a glide that ends before the window does.
const SHORTEST_SPAN_MS: f64 = 200.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Verdict {
    /// The median lost time over the last key presses.
    Slow {
        lost_ms: f64,
    },
    Steady,
}

struct Window {
    key_at: f64,
    first_frame: Option<f64>,
    last_frame: Option<f64>,
    lost: f64,
}

pub fn median(values: &[f64]) -> f64 {
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    sorted.get(sorted.len() / 2).copied().unwrap_or(0.0)
}

/// Measures the frames after key presses. Times are milliseconds on any
/// monotonic clock.
pub struct Pace {
    policy: Policy,
    started: f64,
    samples: VecDeque<(f64, f64)>,
    window: Option<Window>,
    reported: bool,
    steady: bool,
    suspended: bool,
}

impl Pace {
    pub fn new(now: f64) -> Self {
        Self::with_policy(POLICY, now)
    }

    pub fn with_policy(policy: Policy, now: f64) -> Self {
        Pace {
            policy,
            started: now,
            samples: VecDeque::new(),
            window: None,
            reported: false,
            steady: false,
            suspended: false,
        }
    }

    /// While the TV's own player is working, playback is not billed.
    pub fn set_suspended(&mut self, suspended: bool) {
        self.suspended = suspended;
        if suspended {
            self.window = None;
        }
    }

    /// Stops measuring for good, as when a tier is chosen by hand.
    pub fn stop(&mut self) {
        self.reported = true;
        self.window = None;
    }

    /// Call on every key press; presses during an open window are covered by it.
    pub fn note_key(&mut self, now: f64) {
        if self.reported
            || self.window.is_some()
            || self.suspended
            || now - self.started < self.policy.warmup_ms
        {
            return;
        }
        self.window = Some(Window {
            key_at: now,
            first_frame: None,
            last_frame: None,
            lost: 0.0,
        });
    }

    /// Call each time a frame is drawn.
    pub fn frame(&mut self, now: f64) -> Option<Verdict> {
        let window = self.window.as_mut()?;
        if self.suspended || self.reported {
            self.window = None;
            return None;
        }
        match window.last_frame {
            None => {
                // Anchored to the first frame, so dispatch and the wait for
                // the display are not billed.
                if now - window.key_at > self.policy.max_frame_interval_ms {
                    self.window = None;
                    return None;
                }
                window.first_frame = Some(now);
            }
            Some(last) => {
                let interval = now - last;
                if interval > self.policy.max_frame_interval_ms {
                    self.window = None;
                    return None;
                }
                if interval > self.policy.late_frame_ms {
                    window.lost += interval - self.policy.frame_ms;
                }
            }
        }
        window.last_frame = Some(now);
        if now - window.key_at < self.policy.window_ms {
            return None;
        }
        let lost = window.lost;
        self.window = None;
        self.judge(now, lost)
    }

    /// Call when drawing stops because nothing moves: a glide that ended
    /// before its window did is judged over what it showed.
    pub fn idle(&mut self) -> Option<Verdict> {
        let window = self.window.take()?;
        let (first, last) = (window.first_frame?, window.last_frame?);
        let span = last - first;
        if span < SHORTEST_SPAN_MS || self.reported || self.suspended {
            return None;
        }
        let lost = window.lost * (self.policy.window_ms / span.max(self.policy.window_ms));
        self.judge(last, lost)
    }

    fn judge(&mut self, now: f64, lost: f64) -> Option<Verdict> {
        while self
            .samples
            .front()
            .is_some_and(|(at, _)| now - at > self.policy.sample_max_age_ms)
        {
            self.samples.pop_front();
        }
        self.samples.push_back((now, lost));
        if self.samples.len() > self.policy.sample_keys {
            self.samples.pop_front();
        }
        if self.samples.len() < self.policy.sample_keys {
            return None;
        }
        let lost: Vec<f64> = self.samples.iter().map(|(_, l)| *l).collect();
        let typical = median(&lost);
        if typical > self.policy.slow_lost_ms {
            self.reported = true;
            return Some(Verdict::Slow { lost_ms: typical });
        }
        if !self.steady {
            self.steady = true;
            return Some(Verdict::Steady);
        }
        None
    }
}

/// What a TV's measured tier remembers between launches: one slow run only
/// steps that run down; the tier sticks once two runs in a row were slow, and
/// even then the TV is measured again after a week.
pub const CONFIRMING_SLOW_SESSIONS: u32 = 2;
pub const RECHECK_AFTER_MS: i64 = 7 * 24 * 60 * 60 * 1000;

#[derive(Debug, Clone, PartialEq)]
pub struct TierRecord {
    pub app_version: String,
    pub lost_ms: f64,
    pub at_ms: i64,
    pub slow_sessions: u32,
}

impl TierRecord {
    /// `version|slow sessions|at|lost`, kept as a setting.
    pub fn encode(&self) -> String {
        format!(
            "{}|{}|{}|{:.1}",
            self.app_version, self.slow_sessions, self.at_ms, self.lost_ms
        )
    }

    pub fn parse(text: &str) -> Option<TierRecord> {
        let mut parts = text.split('|');
        Some(TierRecord {
            app_version: parts.next()?.to_owned(),
            slow_sessions: parts.next()?.parse().ok()?,
            at_ms: parts.next()?.parse().ok()?,
            lost_ms: parts.next()?.parse().ok()?,
        })
    }
}

/// A record of another build doesn't count: a new build may be lighter.
fn current(record: Option<&TierRecord>, version: &str) -> Option<TierRecord> {
    record.filter(|r| r.app_version == version).cloned()
}

/// `Light` when this build was measured slow in confirming runs recently.
pub fn measured_tier(record: Option<&TierRecord>, version: &str, now_ms: i64) -> Tier {
    match current(record, version) {
        Some(r)
            if r.slow_sessions >= CONFIRMING_SLOW_SESSIONS
                && now_ms - r.at_ms < RECHECK_AFTER_MS =>
        {
            Tier::Light
        }
        _ => Tier::Full,
    }
}

pub fn record_slow_session(
    previous: Option<&TierRecord>,
    version: &str,
    lost_ms: f64,
    now_ms: i64,
) -> TierRecord {
    let slow_sessions = current(previous, version).map_or(0, |r| r.slow_sessions.max(1)) + 1;
    TierRecord {
        app_version: version.to_owned(),
        lost_ms,
        at_ms: now_ms,
        slow_sessions,
    }
}

/// The frame time the TV is held to.
const TARGET_MS: f32 = 33.0;

/// One line about a screen's last frames, each the milliseconds it took to
/// draw and since the frame before (zero when nothing was moving).
pub fn frame_report(screen: &str, frames: &[(f32, f32)]) -> String {
    let sorted = |values: Vec<f32>| {
        let mut values = values;
        values.sort_by(f32::total_cmp);
        values
    };
    let at = |values: &[f32], share: f32| {
        let last = values.len().saturating_sub(1) as f32;
        values.get((last * share) as usize).copied().unwrap_or(0.0)
    };
    let drawn = sorted(frames.iter().map(|f| f.0).collect());
    let apart = sorted(frames.iter().map(|f| f.1).filter(|a| *a > 0.0).collect());
    let late = apart.iter().filter(|a| **a > TARGET_MS).count();
    format!(
        "frames [{screen}]: draw p50 {:.1} p95 {:.1} ms; interval p50 {:.1} p95 {:.1} ms; \
         {late} of {} moving over {TARGET_MS} ms",
        at(&drawn, 0.5),
        at(&drawn, 0.95),
        at(&apart, 0.5),
        at(&apart, 0.95),
        apart.len(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const NO_WARMUP: Policy = Policy {
        warmup_ms: 0.0,
        ..POLICY
    };

    /// One key press, then a frame every `gap` milliseconds until its window
    /// closes. Returns the verdict and the time after.
    fn press(pace: &mut Pace, start: f64, gap: f64) -> (Option<Verdict>, f64) {
        let mut time = start;
        pace.note_key(time);
        let mut verdict = None;
        for _ in 0..40 {
            time += gap;
            if let Some(v) = pace.frame(time) {
                verdict = Some(v);
                break;
            }
        }
        (verdict, time)
    }

    #[test]
    fn the_median_is_the_middle_value_and_zero_for_nothing() {
        assert_eq!(median(&[3.0, 1.0, 2.0]), 2.0);
        assert_eq!(median(&[4.0, 1.0, 3.0, 2.0]), 3.0);
        assert_eq!(median(&[]), 0.0);
    }

    #[test]
    fn a_slow_tv_is_reported_once_after_twelve_presses() {
        let mut pace = Pace::with_policy(NO_WARMUP, 0.0);
        let mut time = 0.0;
        // 40 ms frames lose about 23 ms each, so a window loses well over 60.
        for _ in 0..11 {
            let (verdict, end) = press(&mut pace, time, 40.0);
            assert_eq!(verdict, None);
            time = end + 1000.0;
        }
        let (verdict, end) = press(&mut pace, time, 40.0);
        let Some(Verdict::Slow { lost_ms }) = verdict else {
            panic!("expected a slow verdict, got {verdict:?}");
        };
        assert!(lost_ms > POLICY.slow_lost_ms);
        // Measuring stops after the verdict.
        let (again, _) = press(&mut pace, end + 1000.0, 40.0);
        assert_eq!(again, None);
    }

    #[test]
    fn a_steady_tv_is_reported_steady_once() {
        let mut pace = Pace::with_policy(NO_WARMUP, 0.0);
        let mut time = 0.0;
        for _ in 0..11 {
            let (verdict, end) = press(&mut pace, time, 16.7);
            assert_eq!(verdict, None);
            time = end + 1000.0;
        }
        let (verdict, end) = press(&mut pace, time, 16.7);
        assert_eq!(verdict, Some(Verdict::Steady));
        let (again, _) = press(&mut pace, end + 1000.0, 16.7);
        assert_eq!(again, None);
    }

    #[test]
    fn a_stall_is_not_billed_as_lost_time() {
        let mut pace = Pace::with_policy(NO_WARMUP, 0.0);
        let mut time = 0.0;
        for _ in 0..12 {
            let (verdict, end) = press(&mut pace, time, POLICY.max_frame_interval_ms + 50.0);
            assert_eq!(verdict, None);
            time = end + 1000.0;
        }
    }

    #[test]
    fn nothing_is_measured_during_warm_up_or_while_suspended() {
        let mut pace = Pace::new(0.0);
        pace.note_key(1000.0);
        assert_eq!(pace.frame(1016.0), None);
        assert!(pace.window.is_none());
        pace.note_key(20_000.0);
        assert!(pace.window.is_some());
        pace.set_suspended(true);
        assert!(pace.window.is_none());
        pace.note_key(21_000.0);
        assert!(pace.window.is_none());
    }

    #[test]
    fn a_glide_that_ends_early_is_judged_over_what_it_showed() {
        let mut pace = Pace::with_policy(NO_WARMUP, 0.0);
        let mut time = 0.0;
        let mut verdict = None;
        for _ in 0..12 {
            pace.note_key(time);
            // Frames 40 ms apart for 240 ms, then nothing moves.
            for i in 1..=6 {
                assert_eq!(pace.frame(time + 40.0 * i as f64), None);
            }
            verdict = pace.idle();
            time += 1000.0;
        }
        assert!(matches!(verdict, Some(Verdict::Slow { .. })), "{verdict:?}");
    }

    #[test]
    fn a_stopped_pace_measures_nothing() {
        let mut pace = Pace::with_policy(NO_WARMUP, 0.0);
        pace.stop();
        let (verdict, _) = press(&mut pace, 0.0, 40.0);
        assert_eq!(verdict, None);
    }

    #[test]
    fn the_tier_sticks_after_two_slow_runs_and_lapses_after_a_week() {
        let first = record_slow_session(None, "1.0.0", 80.0, 1_000);
        assert_eq!(first.slow_sessions, 1);
        assert_eq!(measured_tier(Some(&first), "1.0.0", 2_000), Tier::Full);
        let second = record_slow_session(Some(&first), "1.0.0", 90.0, 5_000);
        assert_eq!(second.slow_sessions, 2);
        assert_eq!(measured_tier(Some(&second), "1.0.0", 6_000), Tier::Light);
        assert_eq!(
            measured_tier(Some(&second), "1.0.0", 5_000 + RECHECK_AFTER_MS),
            Tier::Full
        );
        // A new build is measured again.
        assert_eq!(measured_tier(Some(&second), "1.0.1", 6_000), Tier::Full);
        let restarted = record_slow_session(Some(&second), "1.0.1", 70.0, 7_000);
        assert_eq!(restarted.slow_sessions, 1);
    }

    #[test]
    fn a_record_survives_being_kept_as_text() {
        let record = record_slow_session(None, "0.1.0", 82.5, 123_456);
        assert_eq!(TierRecord::parse(&record.encode()), Some(record));
        assert_eq!(TierRecord::parse("junk"), None);
    }

    #[test]
    fn tiers_are_named_as_the_web_names_them() {
        assert_eq!(Tier::from_name("constrained"), Some(Tier::Light));
        assert_eq!(Tier::from_name("full"), Some(Tier::Full));
        assert_eq!(Tier::from_name("other"), None);
    }

    #[test]
    fn a_frame_report_says_where_and_how_many_were_late() {
        let frames = [(4.0, 0.0), (5.0, 16.0), (6.0, 40.0), (30.0, 17.0)];
        assert_eq!(
            frame_report("Live", &frames),
            "frames [Live]: draw p50 5.0 p95 6.0 ms; interval p50 17.0 p95 17.0 ms; \
             1 of 3 moving over 33 ms"
        );
        assert!(frame_report("Home", &[]).ends_with("0 of 0 moving over 33 ms"));
    }
}
