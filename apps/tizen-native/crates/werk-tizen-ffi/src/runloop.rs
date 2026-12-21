//! Slint on the Ecore main loop .NET runs: frames while something moves, a
//! timer otherwise, and work handed over from other threads.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use slint::platform::{EventLoopProxy, Platform, WindowAdapter};
use slint::{EventLoopError, PlatformError};

use crate::log;
use crate::sys::*;
use crate::window::TvWindow;

type Work = Box<dyn FnOnce() + Send>;

/// Work other threads have sent for the UI's.
static SENT: Mutex<VecDeque<Work>> = Mutex::new(VecDeque::new());
static ECORE: std::sync::OnceLock<Ecore> = std::sync::OnceLock::new();

/// Frames measured before a line of timings is logged.
const FRAMES_PER_REPORT: usize = 120;

struct Loop {
    window: Rc<TvWindow>,
    animator: Ptr,
    timer: Ptr,
    frames: Vec<(f32, f32)>,
    last_frame: Option<Instant>,
}

thread_local! {
    static LOOP: RefCell<Option<Loop>> = const { RefCell::new(None) };
}

struct Proxy;

impl EventLoopProxy for Proxy {
    fn quit_event_loop(&self) -> Result<(), EventLoopError> {
        Ok(())
    }

    fn invoke_from_event_loop(&self, event: Work) -> Result<(), EventLoopError> {
        let ecore = ECORE.get().ok_or(EventLoopError::EventLoopTerminated)?;
        if let Ok(mut sent) = SENT.lock() {
            sent.push_back(event);
        }
        // SAFETY: callable from any thread, with a callback taking no data.
        unsafe { (ecore.ecore_main_loop_thread_safe_call_async)(run_sent, std::ptr::null_mut()) };
        Ok(())
    }
}

unsafe extern "C" fn run_sent(_: Ptr) {
    while let Some(work) = SENT.lock().ok().and_then(|mut sent| sent.pop_front()) {
        work();
    }
    wake();
}

struct Tizen {
    window: Rc<TvWindow>,
    started: Instant,
}

impl Platform for Tizen {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        Ok(self.window.clone())
    }

    fn duration_since_start(&self) -> Duration {
        self.started.elapsed()
    }

    fn new_event_loop_proxy(&self) -> Option<Box<dyn EventLoopProxy>> {
        Some(Box::new(Proxy))
    }
}

/// Makes this window Slint's, driven by the main loop of the calling thread.
pub fn install(window: Rc<TvWindow>) -> Result<(), PlatformError> {
    let ecore = Ecore::load().map_err(PlatformError::Other)?;
    // SAFETY: a frame time in seconds.
    unsafe { (ecore.ecore_animator_frametime_set)(1.0 / 60.0) };
    let _ = ECORE.set(ecore);
    slint::platform::set_platform(Box::new(Tizen {
        window: window.clone(),
        started: Instant::now(),
    }))
    .map_err(|e| PlatformError::Other(e.to_string()))?;
    LOOP.with_borrow_mut(|slot| {
        *slot = Some(Loop {
            window,
            animator: std::ptr::null_mut(),
            timer: std::ptr::null_mut(),
            frames: Vec::with_capacity(FRAMES_PER_REPORT),
            last_frame: None,
        })
    });
    wake();
    Ok(())
}

/// Starts drawing frames, if it isn't already.
pub fn wake() {
    LOOP.with(|slot| {
        // Held already while a frame is drawn; that frame looks again after.
        let Ok(mut slot) = slot.try_borrow_mut() else {
            return;
        };
        let (Some(state), Some(ecore)) = (slot.as_mut(), ECORE.get()) else {
            return;
        };
        if state.animator.is_null() {
            // SAFETY: the callback takes no data.
            state.animator = unsafe { (ecore.ecore_animator_add)(frame, std::ptr::null_mut()) };
        }
    });
}

unsafe extern "C" fn timer_due(_: Ptr) -> u8 {
    LOOP.with_borrow_mut(|slot| {
        if let Some(state) = slot {
            state.timer = std::ptr::null_mut();
        }
    });
    wake();
    CANCEL
}

unsafe extern "C" fn frame(_: Ptr) -> u8 {
    slint::platform::update_timers_and_animations();
    let Some(window) = LOOP.with_borrow(|slot| slot.as_ref().map(|s| s.window.clone())) else {
        return CANCEL;
    };
    let began = Instant::now();
    let moving = window.window().has_active_animations();
    let draw = window.dirty.take() || moving;
    if draw && let Err(error) = window.renderer.render() {
        log::line(&format!("draw: {error}"));
    }
    let again = window.window().has_active_animations() || window.dirty.get();

    let next = LOOP.with_borrow_mut(|slot| {
        let (Some(state), Some(ecore)) = (slot.as_mut(), ECORE.get()) else {
            return CANCEL;
        };
        if draw {
            let drawn = began.elapsed().as_secs_f32() * 1000.0;
            // The time since the last frame says whether one was missed.
            let apart = state
                .last_frame
                .map(|at| began.duration_since(at).as_secs_f32() * 1000.0)
                .filter(|_| moving);
            state.frames.push((drawn, apart.unwrap_or(0.0)));
            if state.frames.len() >= FRAMES_PER_REPORT {
                report(&mut state.frames);
            }
        }
        state.last_frame = again.then_some(began);
        if again {
            return RENEW;
        }
        state.animator = std::ptr::null_mut();
        if !state.timer.is_null() {
            // SAFETY: a timer of ours that hasn't fired.
            unsafe { (ecore.ecore_timer_del)(state.timer) };
            state.timer = std::ptr::null_mut();
        }
        if let Some(wait) = slint::platform::duration_until_next_timer_update() {
            // SAFETY: the callback takes no data.
            state.timer = unsafe {
                (ecore.ecore_timer_add)(wait.as_secs_f64(), timer_due, std::ptr::null_mut())
            };
        }
        CANCEL
    });
    // After the loop's state is released: the shell may draw or measure.
    if draw {
        crate::frame_drawn(began);
    }
    if next == CANCEL {
        crate::drawing_idle();
    }
    next
}

/// Resident memory in MiB, read from the kernel; none off Linux.
fn resident_mib() -> Option<f32> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let line = status.lines().find(|l| l.starts_with("VmRSS:"))?;
    let kib: f32 = line.split_whitespace().nth(1)?.parse().ok()?;
    Some(kib / 1024.0)
}

/// The middle and the slow end of the last frames.
fn report(frames: &mut Vec<(f32, f32)>) {
    let at = |values: &mut Vec<f32>, share: f32| {
        values.sort_by(f32::total_cmp);
        values
            .get(((values.len() as f32 - 1.0) * share) as usize)
            .copied()
            .unwrap_or(0.0)
    };
    let mut drawn: Vec<f32> = frames.iter().map(|f| f.0).collect();
    let mut apart: Vec<f32> = frames.iter().map(|f| f.1).filter(|a| *a > 0.0).collect();
    log::line(&format!(
        "frames: draw p50 {:.1} p95 {:.1} ms; interval p50 {:.1} p95 {:.1} ms ({} moving); rss {} MiB",
        at(&mut drawn, 0.5),
        at(&mut drawn, 0.95),
        at(&mut apart, 0.5),
        at(&mut apart, 0.95),
        apart.len(),
        resident_mib().map_or_else(|| "?".to_string(), |m| format!("{m:.0}")),
    ));
    frames.clear();
}
