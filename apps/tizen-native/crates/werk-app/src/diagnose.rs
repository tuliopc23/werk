//! "Why won't it play": four plain checks, each from what was measured here,
//! as the web app's `lib/playback/diagnose.ts` makes and its dialog words
//! them.

use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use werk_core::i18n::current::{tr, trn};
use werk_core::jellyfin::Client;

const SLOW_SERVER_MS: u128 = 1500;
/// What full quality usually needs without a cap.
const FULL_QUALITY_MBPS: f64 = 25.0;
const UNUSABLE_MBPS: f64 = 1.5;
const OLD_FAILURE_S: i64 = 7 * 86_400;
/// A stream keeps this share of the measured speed spare.
const HEADROOM: f64 = 0.8;
const SERVER_TIMEOUT: Duration = Duration::from_secs(8);
const SPEED_READ: Duration = Duration::from_secs(5);
const SPEED_TIMEOUT: Duration = Duration::from_secs(15);
const SPEED_BYTES: u64 = 10 * 1024 * 1024;
const SPEED_MIN_BYTES: usize = 128 * 1024;

/// The last time a video didn't play here.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Failure {
    pub message: String,
    /// Seconds since 1970.
    pub at: i64,
    pub title: String,
    /// Partway through, rather than before anything played.
    pub partway: bool,
    pub format: String,
    pub converted: bool,
}

const KEY: &str = "werk-last-failure";

pub fn note(store: &werk_storage::WerkStorage, failure: &Failure) {
    if let Ok(text) = serde_json::to_string(failure) {
        crate::logbook::note(&format!("playback failed: {text}"));
        let _ = store.set_setting("device", KEY, &text, failure.at);
    }
}

pub fn last(store: &werk_storage::WerkStorage) -> Option<Failure> {
    serde_json::from_str(&store.get_setting("device", KEY).ok()??).ok()
}

/// The qualities offered, in bits a second; 0 is the original.
pub const QUALITIES: [u64; 7] = [
    0, 20_000_000, 10_000_000, 8_000_000, 4_000_000, 2_000_000, 1_000_000,
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Server {
    Pending,
    Answered(u128),
    SignedOut,
    Error(u16),
    NoAnswer,
    Timeout,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Speed {
    Pending,
    Mbps(f64),
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum State {
    Ok,
    Unknown,
    Warn,
    Fail,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Check {
    pub state: State,
    pub checking: bool,
    pub title: String,
    pub detail: String,
}

fn check(state: State, title: &str, detail: String) -> Check {
    Check {
        state,
        checking: false,
        title: tr(title),
        detail,
    }
}

pub struct Input<'a> {
    pub server: Server,
    pub speed: Speed,
    /// The most a stream may take, in bits a second; 0 for the original.
    pub cap: u64,
    pub caps: &'a [u64],
    pub can_convert: bool,
    pub last: Option<&'a Failure>,
    pub now: i64,
}

/// The highest cap that fits in a measured speed, keeping room spare.
pub fn cap_for(mbps: f64, caps: &[u64]) -> u64 {
    let room = mbps * 1e6 * HEADROOM;
    caps.iter()
        .copied()
        .filter(|c| *c > 0 && *c as f64 <= room)
        .max()
        .unwrap_or(0)
}

/// The quality a finding suggests setting, or 0.
pub fn suggested(input: &Input) -> u64 {
    let Speed::Mbps(mbps) = input.speed else {
        return 0;
    };
    let slow = if input.cap > 0 {
        mbps * 1e6 * HEADROOM < input.cap as f64
    } else {
        mbps < FULL_QUALITY_MBPS
    };
    if slow && input.can_convert {
        cap_for(mbps, input.caps)
    } else {
        0
    }
}

pub fn quality_label(bitrate: u64) -> String {
    let height = match bitrate {
        0 => return tr("Original"),
        10_000_000.. => "1080p",
        4_000_000.. => "720p",
        2_000_000.. => "480p",
        _ => "360p",
    };
    format!("{height}, {} Mbps", bitrate / 1_000_000)
}

fn server(input: &Input) -> Check {
    match input.server {
        Server::Pending => Check {
            checking: true,
            ..check(State::Unknown, "Server", tr("Asking the server…"))
        },
        Server::Answered(ms) if ms > SLOW_SERVER_MS => check(
            State::Warn,
            "The server is slow to answer",
            trn(
                "It took {seconds} seconds. A busy server, or a long way to it, holds a video up before it starts.",
                &[("seconds", &format!("{:.1}", ms as f64 / 1000.0))],
            ),
        ),
        Server::Answered(ms) => check(
            State::Ok,
            "The server answers",
            trn("In {ms} ms.", &[("ms", &ms.to_string())]),
        ),
        Server::SignedOut => check(
            State::Fail,
            "The server no longer knows this device",
            tr("Sign out and back in, then try again."),
        ),
        Server::Error(status) => check(
            State::Fail,
            "The server answered with an error",
            trn(
                "Code {status}. Whoever runs the server can find out more in its logs.",
                &[("status", &status.to_string())],
            ),
        ),
        Server::NoAnswer => check(
            State::Fail,
            "The server isn't answering",
            tr(
                "It may be down or restarting, or something between here and the server blocks the way. The app keeps trying on its own.",
            ),
        ),
        Server::Timeout => check(
            State::Fail,
            "The server didn't answer in time",
            trn(
                "Nothing came back within {seconds} seconds, so a video wouldn't start either.",
                &[("seconds", "8")],
            ),
        ),
    }
}

/// The TV decodes the usual formats; other sound is converted here.
fn decoders() -> Check {
    check(
        State::Ok,
        "This device decodes the usual formats",
        trn(
            "Video: {video}. Sound: {audio}. The server converts anything else.",
            &[
                ("video", "H.264, HEVC"),
                (
                    "audio",
                    "AAC, MP3, Dolby Digital, Dolby Digital Plus, DTS, Dolby TrueHD",
                ),
            ],
        ),
    )
}

fn connection(input: &Input) -> Check {
    let mbps = match input.speed {
        Speed::Pending => {
            return Check {
                checking: true,
                ..check(
                    State::Unknown,
                    "Connection",
                    tr("Measuring the speed from the server…"),
                )
            };
        }
        Speed::Failed => {
            return check(
                State::Unknown,
                "Couldn't measure the connection",
                tr("The speed test didn't finish, which happens when the server doesn't answer."),
            );
        }
        Speed::Mbps(mbps) => mbps,
    };
    let said = if mbps >= 10.0 {
        format!("{mbps:.0}")
    } else {
        format!("{mbps:.1}")
    };
    let fast = if input.cap > 0 {
        mbps * 1e6 * HEADROOM >= input.cap as f64
    } else {
        mbps >= FULL_QUALITY_MBPS
    };
    if fast {
        return check(
            State::Ok,
            "The connection is fast enough",
            trn("About {mbps} Mbps from the server.", &[("mbps", &said)]),
        );
    }
    let state = if mbps < UNUSABLE_MBPS {
        State::Fail
    } else {
        State::Warn
    };
    let suggest = suggested(input);
    let label = quality_label(suggest);
    if input.cap > 0 {
        let cap = quality_label(input.cap);
        let detail = if suggest > 0 {
            trn(
                "About {mbps} Mbps from the server, and your setting allows {cap}. {suggested} plays smoothly at this speed.",
                &[("mbps", &said), ("cap", &cap), ("suggested", &label)],
            )
        } else {
            trn(
                "About {mbps} Mbps from the server, and your setting allows {cap}. Even the lowest quality may stutter at this speed.",
                &[("mbps", &said), ("cap", &cap)],
            )
        };
        return check(
            state,
            "The connection is slower than your quality setting",
            detail,
        );
    }
    let detail = if suggest > 0 {
        trn(
            "About {mbps} Mbps from the server, and full-quality files often need {full} Mbps or more. {suggested} plays smoothly at this speed.",
            &[("mbps", &said), ("full", "25"), ("suggested", &label)],
        )
    } else {
        trn(
            "About {mbps} Mbps from the server, and full-quality files often need {full} Mbps or more.",
            &[("mbps", &said), ("full", "25")],
        )
    };
    check(state, "The connection is slow for full quality", detail)
}

fn failure(input: &Input, server: &Check, connection: &Check) -> Check {
    let Some(last) = input.last else {
        return check(
            State::Ok,
            "Nothing has failed here",
            tr("This device hasn't kept a failure to play."),
        );
    };
    let old = input.now - last.at > OLD_FAILURE_S;
    let cause = if old {
        "That was a while ago, so it says little about now."
    } else if server.state == State::Fail {
        "Most likely the server, which isn't answering now."
    } else if connection.state == State::Fail || (last.partway && connection.state != State::Ok) {
        "Most likely the connection, which is slow right now."
    } else {
        "Everything here checks out, so most likely that version itself. Another version should play."
    };
    let when = jiff::Timestamp::from_second(last.at)
        .map(|t| {
            t.to_zoned(jiff::tz::TimeZone::system())
                .strftime("%d %b %H:%M")
                .to_string()
        })
        .unwrap_or_default();
    let line = if last.format.is_empty() {
        trn(
            "{when}: {message}",
            &[("when", &when), ("message", &last.message)],
        )
    } else {
        trn(
            "{when}, {format}: {message}",
            &[
                ("when", &when),
                ("format", &last.format),
                ("message", &last.message),
            ],
        )
    };
    let title = if last.title.is_empty() {
        tr("Last failure")
    } else {
        trn("Last failure: {title}", &[("title", &last.title)])
    };
    Check {
        state: if old { State::Ok } else { State::Warn },
        checking: false,
        title,
        detail: format!("{line} {}", tr(cause)),
    }
}

/// The four checks, in the order the dialog lists them.
pub fn diagnose(input: &Input) -> [Check; 4] {
    let server = server(input);
    let connection = connection(input);
    let failure = failure(input, &server, &connection);
    [server, decoders(), connection, failure]
}

/// The line over the checks.
pub fn headline(checks: &[Check]) -> String {
    if let Some(failed) = checks.iter().find(|c| c.state == State::Fail) {
        return failed.title.clone();
    }
    if checks.iter().any(|c| c.checking) {
        return tr("Checking the server, this device and the connection…");
    }
    match checks.iter().find(|c| c.state == State::Warn) {
        Some(warned) => warned.title.clone(),
        None => tr(
            "Everything checks out here. If a video still won't play, try another version of it.",
        ),
    }
}

/// Asks the server something that needs the device signed in, and times it.
pub async fn probe_server(client: &Client) -> Server {
    let started = Instant::now();
    let asked = client.get::<serde_json::Value>("/System/Info", &[]);
    match tokio::time::timeout(SERVER_TIMEOUT, asked).await {
        Err(_) => Server::Timeout,
        Ok(Ok(_)) => Server::Answered(started.elapsed().as_millis()),
        Ok(Err(werk_core::CoreError::Api { status, .. })) => match status {
            401 | 403 => Server::SignedOut,
            status => Server::Error(status),
        },
        Ok(Err(_)) => Server::NoAnswer,
    }
}

/// How fast a test file arrives, timed from its first byte.
pub async fn measure_speed(client: &Client) -> Speed {
    let token = client.token.clone().unwrap_or_default();
    let url = format!(
        "{}/Playback/BitrateTest?Size={SPEED_BYTES}&api_key={token}",
        client.base
    );
    let read = async {
        let mut response = client.http().get(url).send().await.ok()?;
        if !response.status().is_success() {
            return None;
        }
        let started = Instant::now();
        let mut bytes = 0;
        while let Ok(Some(chunk)) = response.chunk().await {
            bytes += chunk.len();
            if started.elapsed() > SPEED_READ {
                break;
            }
        }
        let seconds = started.elapsed().as_secs_f64();
        (bytes >= SPEED_MIN_BYTES && seconds > 0.0).then_some(bytes as f64 * 8.0 / seconds / 1e6)
    };
    match tokio::time::timeout(SPEED_TIMEOUT, read).await {
        Ok(Some(mbps)) => Speed::Mbps(mbps),
        _ => Speed::Failed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CAPS: [u64; 4] = [0, 20_000_000, 8_000_000, 2_000_000];

    fn input(server: Server, speed: Speed, last: Option<&Failure>) -> Input<'_> {
        Input {
            server,
            speed,
            cap: 0,
            caps: &CAPS,
            can_convert: true,
            last,
            now: 1000,
        }
    }

    #[test]
    fn a_failed_check_leads_then_a_warned_one() {
        let fine = diagnose(&input(Server::Answered(20), Speed::Mbps(80.0), None));
        assert!(fine.iter().all(|c| c.state == State::Ok));
        assert!(headline(&fine).starts_with("Everything checks out"));
        let slow = diagnose(&input(Server::Answered(20), Speed::Mbps(12.0), None));
        assert_eq!(headline(&slow), "The connection is slow for full quality");
        assert!(slow[2].detail.contains("8 Mbps"), "{}", slow[2].detail);
        let down = diagnose(&input(Server::NoAnswer, Speed::Failed, None));
        assert_eq!(headline(&down), "The server isn't answering");
        let waiting = diagnose(&input(Server::Pending, Speed::Pending, None));
        assert!(headline(&waiting).starts_with("Checking"));
    }

    #[test]
    fn the_last_failure_is_put_down_to_what_the_checks_found() {
        let last = Failure {
            message: "it stalled".into(),
            at: 900,
            title: "Film".into(),
            partway: true,
            ..Default::default()
        };
        let cause = |server, speed| {
            diagnose(&input(server, speed, Some(&last)))[3]
                .detail
                .clone()
        };
        assert!(cause(Server::Timeout, Speed::Failed).contains("the server"));
        assert!(cause(Server::Answered(1), Speed::Mbps(3.0)).contains("the connection"));
        assert!(cause(Server::Answered(1), Speed::Mbps(90.0)).contains("that version"));
        let mut old = input(Server::Answered(1), Speed::Mbps(90.0), Some(&last));
        old.now = 900 + OLD_FAILURE_S + 1;
        assert_eq!(diagnose(&old)[3].state, State::Ok);
        assert_eq!(cap_for(1.0, &CAPS), 0);
        assert_eq!(cap_for(100.0, &CAPS), 20_000_000);
    }
}
