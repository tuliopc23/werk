//! The numbers the .NET host and the app speak in: `tizen-host/TvPlayer.cs`.

use crate::{Command, Event};

/// A command as the host takes it: what to do, how much, and for a load the
/// address with its headers, a line each.
pub fn command(command: &Command) -> (i32, i64, String) {
    match command {
        Command::Load {
            url,
            headers,
            start_ms,
            ..
        } => {
            let mut text = url.clone();
            for (name, value) in headers {
                text.push('\n');
                text.push_str(&format!("{name}: {value}"));
            }
            (0, *start_ms, text)
        }
        Command::Pause(paused) => (1, i64::from(*paused), String::new()),
        Command::Seek(ms) => (2, *ms, String::new()),
        Command::Speed(speed) => (3, (speed * 100.0) as i64, String::new()),
        Command::Fit(fit) => (4, *fit as i64, String::new()),
        Command::Audio(nth) => (5, *nth as i64, String::new()),
        Command::Volume(volume) => (6, (volume * 100.0) as i64, String::new()),
        Command::Stop => (7, 0, String::new()),
        Command::Subtitle(nth) => (8, nth.map_or(-1, |n| n as i64), String::new()),
    }
}

/// What the player saw: 0 loaded (`a` the length), 1 position (`a` of `b`),
/// 2 buffering, 3 paused, 4 ended, 5 failed (`text` says why), 6 tracks
/// (`text` is the audio names then the subtitle names, a line each, tabs
/// between), 7 a subtitle line that stays `a` milliseconds.
pub fn event(kind: i32, a: i64, b: i64, text: String) -> Option<Event> {
    Some(match kind {
        0 => Event::Loaded { duration_ms: a },
        1 => Event::Position {
            ms: a,
            duration_ms: b,
        },
        2 => Event::Buffering(a != 0),
        3 => Event::Paused(a != 0),
        4 => Event::Ended,
        5 => Event::Error(text),
        6 => {
            let (audio, subtitles) = text.split_once('\n').unwrap_or((&text, ""));
            let names = |line: &str| {
                line.split('\t')
                    .filter(|n| !n.is_empty())
                    .map(str::to_owned)
                    .collect()
            };
            Event::Tracks {
                audio: names(audio),
                subtitles: names(subtitles),
            }
        }
        7 => Event::Cue { text, ms: a },
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Fit;

    #[test]
    fn every_command_has_its_number_and_the_host_handles_it() {
        let all = [
            Command::Load {
                url: "u".into(),
                headers: vec![("Cookie".into(), "c".into())],
                start_ms: 5,
                convert: None,
                live: false,
            },
            Command::Pause(true),
            Command::Seek(9),
            Command::Speed(1.5),
            Command::Fit(Fit::parse("cover")),
            Command::Audio(2),
            Command::Volume(0.5),
            Command::Stop,
            Command::Subtitle(None),
        ];
        let host = include_str!("../../../tizen-host/TvPlayer.cs");
        for (number, sent) in all.iter().enumerate() {
            assert_eq!(command(sent).0, number as i32);
            assert!(host.contains(&format!("case {number}:")), "{number}");
        }
        assert_eq!(command(&all[0]).2, "u\nCookie: c");
        assert_eq!(command(&all[3]).1, 150);
        assert_eq!(command(&all[8]).1, -1);
    }

    #[test]
    fn events_are_numbered_as_the_host_numbers_them() {
        let host = include_str!("../../../tizen-host/TvPlayer.cs");
        assert!(host.contains(
            "Loaded = 0, Position = 1, Buffering = 2, Paused = 3, Ended = 4, Failed = 5, Tracks = 6, Cue = 7"
        ));
        assert_eq!(event(4, 0, 0, String::new()), Some(Event::Ended));
        assert_eq!(
            event(6, 0, 0, "en\tpt\nfr".into()),
            Some(Event::Tracks {
                audio: vec!["en".into(), "pt".into()],
                subtitles: vec!["fr".into()],
            })
        );
        for kind in 0..8 {
            assert!(event(kind, 1, 2, "x".into()).is_some());
        }
        assert_eq!(event(8, 0, 0, String::new()), None);
    }
}
