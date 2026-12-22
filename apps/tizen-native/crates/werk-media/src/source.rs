//! The versions of a title, from the server's PlaybackInfo
//! (`lib/playback/sources.ts`, `stream.ts`).

use serde_json::Value;

/// An audio or subtitle stream of a version.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Track {
    /// The server's stream index.
    pub index: i64,
    pub label: String,
    pub language: String,
    pub codec: String,
    /// The speakers it is mixed for, such as `5.1`.
    pub layout: String,
    pub default: bool,
    pub forced: bool,
    /// Where a text subtitle is fetched from.
    pub url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Version {
    pub id: String,
    /// The server's id of the media source, which its lists name it by.
    pub source_id: String,
    pub binge: String,
    pub name: String,
    /// The second line: size, service, how it plays.
    pub detail: String,
    /// The server's own words about it, which badges and filters match.
    pub about: Value,
    pub path: String,
    pub headers: Vec<(String, String)>,
    pub transcoding_url: Option<String>,
    pub direct: bool,
    /// No sound in it that this TV plays.
    pub silent: bool,
    pub audio: Vec<Track>,
    pub subtitles: Vec<Track>,
    pub default_audio: Option<i64>,
    pub default_subtitle: Option<i64>,
    pub bitrate: Option<i64>,
    pub size: Option<i64>,
    pub runtime_ms: i64,
    pub release: String,
    pub service: String,
}

fn text(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_owned()
}

fn track(s: &Value) -> Track {
    Track {
        index: s["Index"].as_i64().unwrap_or(-1),
        label: s["DisplayTitle"]
            .as_str()
            .or(s["Title"].as_str())
            .or(s["Language"].as_str())
            .unwrap_or("Track")
            .to_owned(),
        language: text(&s["Language"]),
        codec: text(&s["Codec"]).to_ascii_lowercase(),
        layout: text(&s["ChannelLayout"]),
        default: s["IsDefault"] == true,
        forced: s["IsForced"] == true,
        url: s["DeliveryUrl"].as_str().map(str::to_owned),
    }
}

fn version(s: &Value) -> Version {
    let extension = &s["aiostreams"];
    let streams = |kind: &str| -> Vec<Track> {
        s["MediaStreams"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|m| m["Type"] == kind)
            .map(track)
            .collect()
    };
    let size = s["Size"].as_i64();
    let service = text(&extension["service"]);
    let detail = [
        size.filter(|n| *n > 0)
            .map(|n| format!("{:.1} GB", n as f64 / 1e9)),
        Some(service.clone()).filter(|s| !s.is_empty()),
        extension["addon"].as_str().map(str::to_owned),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join("  ·  ");
    Version {
        // The server's own id outlives a fresh listing.
        id: extension["id"]
            .as_str()
            .or(s["Id"].as_str())
            .unwrap_or_default()
            .to_owned(),
        source_id: text(&s["Id"]),
        binge: text(&extension["bingeGroup"]),
        name: s["Name"].as_str().unwrap_or("Version").to_owned(),
        detail,
        about: {
            let mut about = extension.clone();
            if about["name"].as_str().is_none_or(str::is_empty) {
                about["name"] = s["Name"].clone();
            }
            about
        },
        path: text(&s["Path"]),
        headers: s["RequiredHttpHeaders"]
            .as_object()
            .into_iter()
            .flatten()
            .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_owned())))
            .collect(),
        transcoding_url: s["TranscodingUrl"].as_str().map(str::to_owned),
        direct: s["SupportsDirectPlay"] != false,
        silent: false,
        audio: streams("Audio"),
        subtitles: streams("Subtitle"),
        default_audio: s["DefaultAudioStreamIndex"].as_i64(),
        default_subtitle: s["DefaultSubtitleStreamIndex"].as_i64(),
        bitrate: s["Bitrate"].as_i64(),
        size,
        runtime_ms: s["RunTimeTicks"].as_i64().unwrap_or(0) / 10_000,
        release: text(&extension["release"]),
        service,
    }
}

/// The versions that play, notices left out. With `tv_audio`, those whose
/// audio the TV decodes come first, each group in the server's order.
pub fn versions(info: &Value, tv_audio: bool) -> Vec<Version> {
    let mut list: Vec<Version> = info["MediaSources"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|s| s["Type"] != "Placeholder")
        .map(version)
        .collect();
    if tv_audio {
        for version in &mut list {
            version.fit_the_tv();
        }
        list.sort_by_key(|v| (v.silent, !v.audio_decodes(), v.dolby_vision_only()));
    }
    list
}

impl Version {
    /// Whether the audio it starts on is one a TV decodes.
    fn audio_decodes(&self) -> bool {
        let start = self
            .audio
            .iter()
            .find(|t| Some(t.index) == self.default_audio)
            .or_else(|| self.audio.iter().find(|t| t.default))
            .or(self.audio.first());
        start.is_none_or(decodes)
    }

    /// Starts on a sound a TV plays where the file has one, and notes a file
    /// that has none and that the server doesn't convert.
    /// Whether `id` names this version, by either of its ids.
    pub fn is(&self, id: &str) -> bool {
        self.id == id || self.source_id == id
    }

    /// Dolby Vision with no HDR10 under it, which these sets show wrongly.
    fn dolby_vision_only(&self) -> bool {
        let tags = self.about["visualTags"].as_array();
        let tags: Vec<&str> = tags
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        tags.contains(&"DV") && !tags.iter().any(|t| t.starts_with("HDR"))
    }

    fn fit_the_tv(&mut self) {
        if self.audio_decodes() {
            return;
        }
        match self.audio.iter().find(|t| decodes(t)) {
            Some(track) => self.default_audio = Some(track.index),
            None => self.silent = self.direct,
        }
    }

    /// The address to open, on the server at `base` for the user with `token`.
    pub fn url(&self, base: &str, token: &str, item_id: &str) -> String {
        if !self.direct
            && let Some(url) = &self.transcoding_url
        {
            return absolute(base, url);
        }
        if self.path.starts_with("http://") || self.path.starts_with("https://") {
            return self.path.clone();
        }
        format!(
            "{base}/Videos/{item_id}/stream?static=true&MediaSourceId={}&ApiKey={token}",
            self.id
        )
    }
}

pub(crate) fn decodes(track: &Track) -> bool {
    !matches!(track.codec.as_str(), "dts" | "truehd")
}

/// A server address that may be relative to the server.
pub(crate) fn absolute(base: &str, url: &str) -> String {
    if url.starts_with("http") {
        url.to_owned()
    } else {
        format!("{base}{url}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn info() -> Value {
        json!({ "MediaSources": [
            { "Id": "n", "Type": "Placeholder" },
            { "Id": "a", "Path": "http://cdn/a.mkv", "MediaStreams": [{ "Type": "Audio", "Codec": "truehd", "Index": 1 }] },
            { "Id": "b", "SupportsDirectPlay": false, "TranscodingUrl": "/hls/b.m3u8" },
        ]})
    }

    #[test]
    fn notices_are_left_out_and_tv_audio_leads() {
        let ids = |tv| {
            versions(&info(), tv)
                .into_iter()
                .map(|v| v.id)
                .collect::<Vec<_>>()
        };
        assert_eq!(ids(false), ["a", "b"]);
        assert_eq!(ids(true), ["b", "a"]);
    }

    #[test]
    fn an_address_is_the_link_or_the_servers_stream() {
        let list = versions(&info(), false);
        assert_eq!(list[0].url("http://s", "t", "i"), "http://cdn/a.mkv");
        assert_eq!(list[1].url("http://s", "t", "i"), "http://s/hls/b.m3u8");
        let plain = Version {
            id: "c".into(),
            direct: true,
            silent: false,
            ..Default::default()
        };
        assert_eq!(
            plain.url("http://s", "t", "i"),
            "http://s/Videos/i/stream?static=true&MediaSourceId=c&ApiKey=t"
        );
    }

    #[test]
    fn a_tv_starts_on_a_sound_it_plays_and_marks_a_file_without_one() {
        let info = json!({ "MediaSources": [
            { "Id": "only", "Path": "http://cdn/o.mkv", "SupportsDirectPlay": true,
              "MediaStreams": [{ "Type": "Audio", "Codec": "dts", "Index": 1 }] },
            { "Id": "both", "Path": "http://cdn/b.mkv", "SupportsDirectPlay": true,
              "DefaultAudioStreamIndex": 1,
              "MediaStreams": [
                { "Type": "Audio", "Codec": "truehd", "Index": 1 },
                { "Type": "Audio", "Codec": "ac3", "Index": 2 } ] },
        ]});
        let list = versions(&info, true);
        assert_eq!((list[0].id.as_str(), list[0].silent), ("both", false));
        assert_eq!(list[0].default_audio, Some(2));
        assert!(list[1].silent);
        assert!(versions(&info, false).iter().all(|v| !v.silent));
    }
}
