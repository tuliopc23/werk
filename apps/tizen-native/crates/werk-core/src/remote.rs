//! What another device asks this one to do, as the server's socket brings it:
//! the web app's `lib/remote/commands.ts`.

use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Remote {
    /// Open a title's page.
    Show(String),
    Play {
        item_id: String,
        start_ms: Option<i64>,
        source: Option<String>,
    },
    Transport(Transport),
}

/// For what is playing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transport {
    Pause,
    Unpause,
    Toggle,
    Stop,
    Next,
    Previous,
    Rewind,
    FastForward,
    Seek(i64),
}

/// A Jellyfin id without dashes; `None` for anything else, as ids go into
/// paths.
fn id(value: &Value) -> Option<String> {
    let plain = value.as_str()?.replace('-', "").to_ascii_lowercase();
    (plain.len() == 32 && plain.bytes().all(|b| b.is_ascii_hexdigit())).then_some(plain)
}

fn number(value: &Value) -> Option<i64> {
    value.as_i64().or_else(|| value.as_str()?.parse().ok())
}

/// The command in a socket message, if it is one.
pub fn parse(message: &Value) -> Option<Remote> {
    let data = &message["Data"];
    match message["MessageType"].as_str()? {
        "Playstate" => {
            let transport = match data["Command"].as_str()? {
                "Pause" => Transport::Pause,
                "Unpause" => Transport::Unpause,
                "PlayPause" => Transport::Toggle,
                "Stop" => Transport::Stop,
                "NextTrack" => Transport::Next,
                "PreviousTrack" => Transport::Previous,
                "Rewind" => Transport::Rewind,
                "FastForward" => Transport::FastForward,
                "Seek" => Transport::Seek(number(&data["SeekPositionTicks"])? / 10_000),
                _ => return None,
            };
            Some(Remote::Transport(transport))
        }
        "Play" => {
            if data["PlayCommand"].as_str().unwrap_or("PlayNow") != "PlayNow" {
                return None;
            }
            let ids = data["ItemIds"].as_array()?;
            let at = number(&data["StartIndex"]).and_then(|n| usize::try_from(n).ok());
            let item_id = id(ids.get(at.unwrap_or(0)).or(ids.first())?)?;
            Some(Remote::Play {
                start_ms: number(&data["StartPositionTicks"]).map(|t| t / 10_000),
                // The item's own id names its first version.
                source: id(&data["MediaSourceId"]).filter(|s| *s != item_id),
                item_id,
            })
        }
        "GeneralCommand" if data["Name"] == "DisplayContent" => {
            id(&data["Arguments"]["ItemId"]).map(Remote::Show)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const A: &str = "0123456789abcdef0123456789abcdef";

    #[test]
    fn reads_what_the_server_sends() {
        let state = |c: &str| {
            parse(&json!({"MessageType": "Playstate",
                "Data": {"Command": c, "SeekPositionTicks": "600000000"}}))
        };
        for (name, want) in [
            ("Pause", Transport::Pause),
            ("Unpause", Transport::Unpause),
            ("PlayPause", Transport::Toggle),
            ("Stop", Transport::Stop),
            ("NextTrack", Transport::Next),
            ("PreviousTrack", Transport::Previous),
            ("Rewind", Transport::Rewind),
            ("FastForward", Transport::FastForward),
            ("Seek", Transport::Seek(60_000)),
        ] {
            assert_eq!(state(name), Some(Remote::Transport(want)), "{name}");
        }
        assert_eq!(state("Other"), None);
        let play = parse(&json!({"MessageType": "Play", "Data": {
            "ItemIds": [A], "StartPositionTicks": 10_000_000, "MediaSourceId": A}}));
        assert_eq!(
            play,
            Some(Remote::Play {
                item_id: A.into(),
                start_ms: Some(1000),
                source: None
            })
        );
        let queued = json!({"MessageType": "Play",
            "Data": {"ItemIds": [A], "PlayCommand": "PlayLast"}});
        assert_eq!(parse(&queued), None);
        let show = json!({"MessageType": "GeneralCommand",
            "Data": {"Name": "DisplayContent", "Arguments": {"ItemId": A}}});
        assert_eq!(parse(&show), Some(Remote::Show(A.into())));
        let path = json!({"MessageType": "GeneralCommand",
            "Data": {"Name": "DisplayContent", "Arguments": {"ItemId": "../x"}}});
        assert_eq!(parse(&path), None);
        assert_eq!(parse(&json!({"MessageType": "KeepAlive"})), None);
    }
}
