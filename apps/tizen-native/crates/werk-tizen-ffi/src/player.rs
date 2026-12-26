//! Between the app's commands and the TV's player: where sound has to be
//! converted, the converter's address is opened in the file's place, and an
//! address that redirects is followed before the player sees it.

use std::cell::RefCell;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use werk_convert::{Converter, Stream};
use werk_media::{Command, Event};

use crate::{RUNTIME, deliver, log, runloop};

static CONVERTER: OnceLock<Option<Arc<Converter>>> = OnceLock::new();
static RESOLVER: OnceLock<Option<reqwest::Client>> = OnceLock::new();

/// How long a link may take to answer. Under the app's wait for a start.
const RESOLVE_TIMEOUT: Duration = Duration::from_secs(15);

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

fn converter() -> Option<Arc<Converter>> {
    CONVERTER
        .get_or_init(|| {
            werk_convert::set_queue_budget_mib(48);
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

fn load(url: String, headers: Vec<(String, String)>, start_ms: i64) {
    crate::command(&Command::Load {
        url,
        headers,
        start_ms,
        convert: None,
        live: false,
    });
}

/// Loads the converted stream from `start_ms`.
fn start(converter: &Converter, state: &mut State, start_ms: i64) {
    let Some(stream) = &state.converted else {
        return;
    };
    if stream.continuous {
        let (url, from_ms) = converter.from(stream, start_ms);
        state.pending_from_ms = Some(from_ms);
        load(url, Vec::new(), 0);
    } else {
        state.from_ms = 0;
        state.pending_from_ms = None;
        load(stream.url.clone(), Vec::new(), start_ms);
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

/// Whether an address may answer with a redirect. Playlists and channels are
/// left to the player.
fn may_redirect(url: &str) -> bool {
    let path = url.split(['?', '#']).next().unwrap_or(url);
    (url.starts_with("http://") || url.starts_with("https://"))
        && !path.ends_with(".m3u8")
        && !path.ends_with(".ts")
}

fn resolver() -> Option<reqwest::Client> {
    RESOLVER
        .get_or_init(|| {
            reqwest::Client::builder()
                .user_agent("Werk-Tizen")
                .timeout(RESOLVE_TIMEOUT)
                .build()
                .inspect_err(|e| log::line(&format!("resolve: {e}")))
                .ok()
        })
        .clone()
}

/// Where `url` ends up, asked for its first bytes alone.
async fn final_address(
    client: reqwest::Client,
    url: &str,
    headers: &[(String, String)],
) -> Result<String, reqwest::Error> {
    let mut request = client.get(url).header("Range", "bytes=0-63");
    for (name, value) in headers {
        request = request.header(name, value);
    }
    let response = request.send().await?.error_for_status()?;
    Ok(response.url().to_string())
}

fn strip_cross_host_headers(
    origin: &str,
    resolved: &str,
    headers: Vec<(String, String)>,
) -> Vec<(String, String)> {
    let origin_host = reqwest::Url::parse(origin)
        .ok()
        .and_then(|u| u.host_str().map(str::to_owned));
    let resolved_host = reqwest::Url::parse(resolved)
        .ok()
        .and_then(|u| u.host_str().map(str::to_owned));
    if origin_host.is_some() && origin_host == resolved_host {
        return headers;
    }
    headers
        .into_iter()
        .filter(|(name, _)| {
            !name.eq_ignore_ascii_case("authorization") && !name.eq_ignore_ascii_case("cookie")
        })
        .collect()
}

/// Loads `url` once its redirects are followed. The TV's player gives up on a
/// link whose first answer takes a few seconds, as one that looks a file up
/// before redirecting to it does.
fn follow(url: &str, headers: &[(String, String)], start_ms: i64) {
    let number = STATE.with_borrow_mut(|state| {
        end(state);
        state.waiting = Some(start_ms);
        state.opening
    });
    // Whatever plays now stops while the link is asked.
    crate::command(&Command::Stop);
    let url = url.to_owned();
    let headers = headers.to_vec();
    let (Some(client), Some(runtime)) = (resolver(), RUNTIME.get()) else {
        followed(number, url, headers);
        return;
    };
    runtime.spawn(async move {
        let (address, headers) = match final_address(client, &url, &headers).await {
            Ok(address) => {
                let filtered = strip_cross_host_headers(&url, &address, headers);
                (address, filtered)
            }
            // The player may still manage the link itself. The error can hold
            // the address, and with it a key.
            Err(error) => {
                log::line(&format!("resolve: {}", error.without_url()));
                (url, headers)
            }
        };
        let _ = slint::invoke_from_event_loop(move || {
            followed(number, address, headers);
            runloop::wake();
        });
    });
}

fn followed(number: u64, url: String, headers: Vec<(String, String)>) {
    STATE.with_borrow_mut(|state| {
        if state.opening != number {
            return;
        }
        let Some(start_ms) = state.waiting.take() else {
            return;
        };
        load(url, headers, start_ms);
        if state.paused {
            crate::command(&Command::Pause(true));
        }
    });
}

/// Carries out a command of the app's.
pub(crate) fn command(command: &Command) {
    match command {
        Command::Load {
            url,
            headers,
            start_ms,
            convert: Some(audio),
            live: _,
        } => open(url, headers, *audio, *start_ms),
        Command::Load {
            url,
            headers,
            start_ms,
            convert: None,
            live: false,
        } if may_redirect(url) => follow(url, headers, *start_ms),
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
