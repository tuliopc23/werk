//! The remote's key names.

use werk_app::keys::Key;

/// Keys the app takes from the system, so they arrive while it is in front.
pub const GRABBED: [&std::ffi::CStr; 30] = [
    c"XF86Back",
    c"XF86AudioPlay",
    c"XF86AudioPause",
    c"XF86PlayBack",
    c"XF86AudioStop",
    c"XF86AudioRewind",
    c"XF86AudioForward",
    c"XF86AudioNext",
    c"XF86AudioPrev",
    c"XF86RaiseChannel",
    c"XF86LowerChannel",
    c"XF86Info",
    c"XF86Red",
    c"XF86Green",
    c"XF86Yellow",
    c"XF86Blue",
    c"XF86AudioPlayPause",
    c"XF86PreviousChannel",
    c"XF86ChannelGuide",
    c"XF86ChannelList",
    c"0",
    c"1",
    c"2",
    c"3",
    c"4",
    c"5",
    c"6",
    c"7",
    c"8",
    c"9",
];

pub fn from_name(name: &str) -> Option<Key> {
    Some(match name {
        "Up" => Key::Up,
        "Down" => Key::Down,
        "Left" => Key::Left,
        "Right" => Key::Right,
        "Return" | "KP_Enter" => Key::Select,
        "XF86Back" | "Escape" => Key::Back,
        "XF86AudioPlay" => Key::Play,
        "XF86AudioPause" => Key::Pause,
        "XF86PlayBack" | "XF86AudioPlayPause" => Key::PlayPause,
        "XF86AudioStop" => Key::Stop,
        "XF86AudioRewind" => Key::Rewind,
        "XF86AudioForward" => Key::FastForward,
        "XF86AudioNext" => Key::Next,
        "XF86AudioPrev" => Key::Previous,
        "XF86RaiseChannel" => Key::ChannelUp,
        "XF86LowerChannel" => Key::ChannelDown,
        "XF86PreviousChannel" => Key::PreviousChannel,
        "XF86Info" => Key::Info,
        "XF86ChannelGuide" | "XF86ChannelList" => Key::Guide,
        "XF86Red" => Key::Red,
        "XF86Green" => Key::Green,
        "XF86Yellow" => Key::Yellow,
        "XF86Blue" => Key::Blue,
        "XF86Exit" => Key::Exit,
        _ => {
            let digit = name.strip_prefix("KP_").unwrap_or(name);
            let mut chars = digit.chars();
            match (chars.next().and_then(|c| c.to_digit(10)), chars.next()) {
                (Some(d), None) => Key::Digit(d as u8),
                _ => return None,
            }
        }
    })
}
