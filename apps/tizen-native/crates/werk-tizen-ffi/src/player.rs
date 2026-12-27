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
    /// Pending `from_ms` while a restarted `prog.ts` seek is loading.
    pending_from_ms: Option<i64>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::default();
}

/// Commands to dispatch to the host player *after* releasing the `STATE` borrow
/// so synchronous re-entrant `werk_player_event` callbacks cannot panic.
struct PendingLoad {
    url: String,
    start_ms: i64,
    paused: bool,
}

impl PendingLoad {
    fn dispatch(self) {
        crate::command(&Command::Load {
            url: self.url,
            headers: Vec::new(),
            start_ms: self.start_ms,
            convert: None,
            live: false,
        });
        // A load starts playing unless told otherwise.
        if self.paused {
            crate::command(&Command::Pause(true));
        }
    }
}

fn converter() -> Option<Arc<Converter>> {
    CONVERTER
        .get_or_init(|| {
            werk_convert::set_queue_budget_mib(48);
            let runtime = RUNTIME.get()?.handle().clone();
            // No overall timeout: a read lasts as long as the film.
            reqwest::Client::builder()
                .user_agent("Werk-Tizen")
                .connect_timeout(Duration::from_secs(10))
                .dns_resolver(werk_core::shared_dns_resolver())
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

/// Prepares the converted stream load from `start_ms` without invoking the host
/// player while `STATE` is mutably borrowed.
fn prepare_start(converter: &Converter, state: &mut State, start_ms: i64) -> Option<PendingLoad> {
    let stream = state.converted.as_ref()?;
    let (url, load_start_ms) = if stream.continuous {
        let (url, from_ms) = converter.from(stream, start_ms);
        state.pending_from_ms = Some(from_ms);
        (url, 0)
    } else {
        state.from_ms = 0;
        state.pending_from_ms = None;
        (stream.url.clone(), start_ms)
    };
    Some(PendingLoad {
        url,
        start_ms: load_start_ms,
        paused: state.paused,
    })
}

/// Ends what was converting or about to.
fn end(state: &mut State) {
    state.opening += 1;
    state.waiting = None;
    state.from_ms = 0;
    state.pending_from_ms = None;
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
    enum Outcome {
        Ignore,
        Load(PendingLoad),
        Error(String),
    }
    let outcome = STATE.with_borrow_mut(|state| {
        if state.opening != number {
            return Outcome::Ignore;
        }
        let Some(start_ms) = state.waiting.take() else {
            return Outcome::Ignore;
        };
        match opened {
            Ok(stream) => {
                log::line(&format!("convert: {}", stream.summary));
                state.converted = Some(stream);
                if let Some(converter) = converter()
                    && let Some(pending) = prepare_start(&converter, state, start_ms)
                {
                    return Outcome::Load(pending);
                }
                Outcome::Ignore
            }
            Err(error) => Outcome::Error(error),
        }
    });
    match outcome {
        Outcome::Ignore => {}
        Outcome::Load(pending) => pending.dispatch(),
        Outcome::Error(error) => {
            log::line(&format!("convert: {error}"));
            deliver(Event::Error(error));
        }
    }
}

/// Carries out a command of the app's.
/// Direct-play URLs go straight to Tizen's player (matching `packages/tizen`)
/// without pre-probing via Range GET, which can consume single-use debrid
/// links or stall start by up to 15 seconds.
pub(crate) fn command(command: &Command) {
    match command {
        Command::Load {
            url,
            headers,
            start_ms,
            convert: Some(audio),
            live: _,
        } => open(url, headers, *audio, *start_ms),
        Command::Load { .. } | Command::Stop => {
            STATE.with_borrow_mut(end);
            crate::command(command);
        }
        Command::Seek(ms) => {
            enum SeekAction {
                PassThrough,
                Handled,
                Load(PendingLoad),
            }
            let action = STATE.with_borrow_mut(|state| {
                if let Some(waiting) = &mut state.waiting {
                    *waiting = *ms;
                    return SeekAction::Handled;
                }
                let continuous = state.converted.as_ref().is_some_and(|s| s.continuous);
                if continuous
                    && let Some(converter) = converter()
                    && let Some(pending) = prepare_start(&converter, state, *ms)
                {
                    return SeekAction::Load(pending);
                }
                SeekAction::PassThrough
            });
            match action {
                SeekAction::PassThrough => crate::command(command),
                SeekAction::Handled => {}
                SeekAction::Load(pending) => pending.dispatch(),
            }
        }
        Command::Pause(paused) => {
            STATE.with_borrow_mut(|state| state.paused = *paused);
            crate::command(command);
        }
        _ => crate::command(command),
    }
}

/// What the player saw, in the file's own time, or `None` for stale
/// positions from before a restarted `prog.ts` seek finishes loading.
pub(crate) fn event(event: Event) -> Option<Event> {
    STATE.with_borrow_mut(|state| {
        let Some(stream) = state.converted.as_ref().filter(|s| s.continuous) else {
            return Some(event);
        };
        match event {
            Event::Loaded { .. } => {
                if let Some(pending) = state.pending_from_ms.take() {
                    state.from_ms = pending;
                }
                Some(Event::Loaded {
                    duration_ms: stream.duration_ms,
                })
            }
            Event::Position { ms, .. } => {
                if state.pending_from_ms.is_some() {
                    return None;
                }
                Some(Event::Position {
                    ms: ms + state.from_ms,
                    duration_ms: stream.duration_ms,
                })
            }
            other => Some(other),
        }
    })
}
