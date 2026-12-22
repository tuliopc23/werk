//! What the screen thread's work costs, printed at the end when `WERK_PERF` is
//! set: each step on it (a key, an answer arriving), each frame, and how long
//! after a key the next frame was done.

use std::cell::RefCell;
use std::time::{Duration, Instant};

#[derive(Default)]
struct Perf {
    steps: Vec<Duration>,
    frames: Vec<Duration>,
    answers: Vec<Duration>,
    frame: Option<Instant>,
    key: Option<Instant>,
}

thread_local! {
    static PERF: RefCell<Perf> = RefCell::default();
}

/// Runs one step of the screen thread's and keeps what it took.
pub fn step<T>(run: impl FnOnce() -> T) -> T {
    let from = Instant::now();
    let done = run();
    PERF.with_borrow_mut(|p| p.steps.push(from.elapsed()));
    done
}

pub fn pressed() {
    PERF.with_borrow_mut(|p| p.key = Some(Instant::now()));
}

pub fn frame_begins() {
    PERF.with_borrow_mut(|p| p.frame = Some(Instant::now()));
}

pub fn frame_done() {
    PERF.with_borrow_mut(|p| {
        if let Some(from) = p.frame.take() {
            p.frames.push(from.elapsed());
        }
        if let Some(from) = p.key.take() {
            p.answers.push(from.elapsed());
        }
    });
}

fn line(name: &str, mut all: Vec<Duration>) {
    all.sort_unstable();
    let at = |part: usize| {
        let i = (all.len() * part / 100).min(all.len().saturating_sub(1));
        all.get(i).copied().unwrap_or_default()
    };
    println!(
        "perf {name}: {} of them, half under {:?}, 95% under {:?}, worst {:?}",
        all.len(),
        at(50),
        at(95),
        at(100),
    );
}

pub fn report() {
    if std::env::var_os("WERK_PERF").is_none() {
        return;
    }
    PERF.with_borrow_mut(|p| {
        line("step", std::mem::take(&mut p.steps));
        line("frame", std::mem::take(&mut p.frames));
        line("key to frame", std::mem::take(&mut p.answers));
    });
}
