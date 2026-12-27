//! What a device's player opens as it is, and how it takes the rest
//! (`lib/playback/device-profile.ts`).

use serde_json::{Value, json};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Device {
    /// A player that opens any file.
    Any,
    /// Samsung's player, by Tizen major version.
    Tizen(u8),
}

pub fn profile(device: Device, max_bitrate: Option<u64>) -> Value {
    let direct = match device {
        Device::Any => json!([{ "Type": "Video" }]),
        Device::Tizen(major) => json!([{
            "Type": "Video",
            "Container": "mkv,mp4,m4v,mov,ts",
            "VideoCodec": if major >= 6 { "h264,hevc,av1" } else { "h264,hevc" },
            // Include dts/truehd so Jellyfin returns direct URLs for local werk-convert remuxing.
            "AudioCodec": "aac,mp3,ac3,eac3,dts,truehd",
        }]),
    };
    // Samsung's conversions are stereo: 5.1 through its HLS path stutters on
    // the older sets.
    let channels = if device == Device::Any { "6" } else { "2" };
    let mut profile = json!({
        "DirectPlayProfiles": direct,
        "TranscodingProfiles": [{
            "Type": "Video",
            "Container": "ts",
            "Protocol": "hls",
            "Context": "Streaming",
            "VideoCodec": "h264",
            "AudioCodec": "aac,mp3",
            "MaxAudioChannels": channels,
            "MinSegments": 1,
            "BreakOnNonKeyFrames": true,
        }],
        "SubtitleProfiles": [
            { "Format": "ass", "Method": "External" },
            { "Format": "vtt", "Method": "External" },
        ],
    });
    if let Some(bitrate) = max_bitrate {
        profile["MaxStreamingBitrate"] = bitrate.into();
    }
    profile
}
