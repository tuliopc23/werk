//! Between the app's commands and the TV's player: where sound has to be
//! converted, the converter's address is opened in the file's place.

use std::cell::RefCell;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use werk_convert::{Converter, Stream};
use werk_media::{Command, Event};

use crate::{RUNTIME, deliver, log, runloop};

static CONVERTER: OnceLock<Option<Arc<Converter>>> = OnceLock::new();

#[derive(Default)]
struct State {
    /// Which opening is the current one: one still probing is dropped when
    /// another takes its place.
    opening: u64,
    /// Where to start the one being probed, moved by seeks meanwhile.
    waiting: Option<i64>,
    /// Paused while probing or converting: kept across the loads made here.
    paused: bool,
    converted: Option<Stream>,
    /// Where a continuous stream starts in the file: the player counts from
    /// there.
    from_ms: i64,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::default();
}

fn converter() -> Option<Arc<Converter>> {
    CONVERTER
        .get_or_init(|| {
            let runtime = RUNTIME.get()?.handle().clone();
            // No overall timeout: a read lasts as long as the film.
            reqwest::Client::builder()
                .user_agent("Werk-Tizen")
                .connect_timeout(Duration::from_secs(10))
                .build()
                .map_err(|e| e.to_string())
                .and_then(|client| {
                    Converter::start(runtime, client, log::line).map_err(|e| e.to_string())
                })
                .inspect_err(|e| log::line(&format!("convert: {e}")))
                .ok()
                .map(Arc::new)
        })
        .clone()
}

fn load(url: String, start_ms: i64) {
    crate::command(&Command::Load {
        url,
        headers: Vec::new(),
        start_ms,
        convert: None,
    });
}

/// Loads the converted stream from `start_ms`.
fn start(converter: &Converter, state: &mut State, start_ms: i64) {
    let Some(stream) = &state.converted else {
        return;
    };
    if stream.continuous {
        let (url, from_ms) = converter.from(stream, start_ms);
        state.from_ms = from_ms;
        load(url, 0);
    } else {
        state.from_ms = 0;
        load(stream.url.clone(), start_ms);
    }
    // A load starts playing unless told otherwise.
    if state.paused {
        crate::command(&Command::Pause(true));
    }
}

/// Ends what was converting or about to.
fn end(state: &mut State) {
    state.opening += 1;
    state.waiting = None;
    state.from_ms = 0;
    state.paused = false;
    state.converted = None;
    // Also ends a probe still reading.
    if let Some(Some(converter)) = CONVERTER.get() {
        converter.close();
    }
}

fn open(url: &str, headers: &[(String, String)], audio: usize, start_ms: i64) {
    let number = STATE.with_borrow_mut(|state| {
        end(state);
        state.waiting = Some(start_ms);
        state.opening
    });
    let (Some(converter), Some(runtime)) = (converter(), RUNTIME.get()) else {
        deliver(Event::Error("the sound can't be converted".into()));
        return;
    };
    // Whatever plays now stops while the file is read.
    crate::command(&Command::Stop);
    let url = url.to_owned();
    let headers: String = headers
        .iter()
        .map(|(name, value)| format!("{name}: {value}\n"))
        .collect();
    let audio = i32::try_from(audio).unwrap_or(-1);
    runtime.spawn_blocking(move || {
        let opened = converter.open(&url, &headers, audio);
        let _ = slint::invoke_from_event_loop(move || {
            opened_stream(number, opened);
            runloop::wake();
        });
    });
}

fn opened_stream(number: u64, opened: Result<Stream, String>) {
    let failed = STATE.with_borrow_mut(|state| {
        if state.opening != number {
            return None;
        }
        let start_ms = state.waiting.take()?;
        match opened {
            Ok(stream) => {
                log::line(&format!("convert: {}", stream.summary));
                state.converted = Some(stream);
                if let Some(converter) = converter() {
                    start(&converter, state, start_ms);
                }
                None
            }
            Err(error) => Some(error),
        }
    });
    if let Some(error) = failed {
        log::line(&format!("convert: {error}"));
        deliver(Event::Error(error));
    }
}

/// Carries out a command of the app's.
pub(crate) fn command(command: &Command) {
    match command {
        Command::Load {
            url,
            headers,
            start_ms,
            convert: Some(audio),
        } => open(url, headers, *audio, *start_ms),
        Command::Load { .. } | Command::Stop => {
            STATE.with_borrow_mut(end);
            crate::command(command);
        }
        Command::Seek(ms) => {
            let handled = STATE.with_borrow_mut(|state| {
                if let Some(waiting) = &mut state.waiting {
                    *waiting = *ms;
                    return true;
                }
                let continuous = state.converted.as_ref().is_some_and(|s| s.continuous);
                if continuous && let Some(converter) = converter() {
                    start(&converter, state, *ms);
                    return true;
                }
                false
            });
            if !handled {
                crate::command(command);
            }
        }
        Command::Pause(paused) => {
            STATE.with_borrow_mut(|state| state.paused = *paused);
            crate::command(command);
        }
        _ => crate::command(command),
    }
}

/// What the player saw, in the file's own time.
pub(crate) fn event(event: Event) -> Event {
    STATE.with_borrow(|state| {
        let Some(stream) = state.converted.as_ref().filter(|s| s.continuous) else {
            return event;
        };
        match event {
            Event::Loaded { .. } => Event::Loaded {
                duration_ms: stream.duration_ms,
            },
            Event::Position { ms, .. } => Event::Position {
                ms: ms + state.from_ms,
                duration_ms: stream.duration_ms,
            },
            other => other,
        }
    })
}
