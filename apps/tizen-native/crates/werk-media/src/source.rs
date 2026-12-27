//! The versions of a title, from the server's PlaybackInfo
//! (`lib/playback/sources.ts`, `stream.ts`).

use serde_json::Value;

use crate::languages;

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
    pub hearing_impaired: bool,
    /// A file beside the video rather than a track in it.
    pub external: bool,
    /// Flagged as the language the title was made in.
    pub original: bool,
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
    /// Whether the server would convert it.
    pub convertible: bool,
    pub audio: Vec<Track>,
    /// The language the title was made in, empty where the server doesn't say.
    pub original_language: String,
    pub subtitles: Vec<Track>,
    /// A YouTube video, whose address is asked for on every play.
    pub youtube: Option<String>,
    /// The picture's dynamic range where it is more than standard, such as `HDR`.
    pub range: Option<String>,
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
        language: languages::of_track(
            s["Language"].as_str().unwrap_or_default(),
            &format!(
                "{} {}",
                s["DisplayTitle"].as_str().unwrap_or_default(),
                s["Title"].as_str().unwrap_or_default()
            ),
        ),
        codec: text(&s["Codec"]).to_ascii_lowercase(),
        layout: text(&s["ChannelLayout"]),
        default: s["IsDefault"] == true,
        forced: s["IsForced"] == true,
        hearing_impaired: s["IsHearingImpaired"] == true,
        external: s["IsExternal"] == true,
        original: s["IsOriginal"] == true,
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
            if !about.is_object() {
                about = serde_json::json!({});
            }
            if about["name"].as_str().is_none_or(str::is_empty) {
                about["name"] = s["Name"].clone();
            }
            if about["size"].as_i64().is_none_or(|n| n <= 0)
                && let Some(bytes) = size.filter(|n| *n > 0)
            {
                about["size"] = serde_json::json!(bytes);
            }
            let video_stream = s["MediaStreams"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|m| m["Type"] == "Video");
            let audio_stream = s["MediaStreams"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|m| m["Type"] == "Audio");
            if about["resolution"].as_str().is_none_or(str::is_empty)
                && let Some(v) = video_stream
            {
                let h = v["Height"].as_i64().unwrap_or(0);
                let w = v["Width"].as_i64().unwrap_or(0);
                let res = if h >= 2100 || w >= 3800 {
                    Some("2160p")
                } else if h >= 1000 || w >= 1900 {
                    Some("1080p")
                } else if h >= 700 || w >= 1200 {
                    Some("720p")
                } else if h >= 460 || w >= 640 {
                    Some("480p")
                } else {
                    None
                };
                if let Some(res) = res {
                    about["resolution"] = serde_json::json!(res);
                }
            }
            if about["visualTags"].as_array().is_none_or(Vec::is_empty)
                && let Some(v) = video_stream
            {
                let mut vtags = Vec::new();
                let rt = v["VideoRangeType"]
                    .as_str()
                    .unwrap_or_default()
                    .to_ascii_uppercase();
                let dv_profile = v["DvProfile"].as_i64().unwrap_or(0);
                if rt.contains("DOVI") || dv_profile > 0 {
                    vtags.push("DV");
                }
                if rt.contains("HDR10PLUS") || rt.contains("HDR10+") {
                    vtags.push("HDR10+");
                } else if rt.contains("HDR10") || rt == "HDR" {
                    vtags.push("HDR10");
                } else if rt.contains("HLG") {
                    vtags.push("HLG");
                }
                if !vtags.is_empty() {
                    about["visualTags"] = serde_json::json!(vtags);
                }
            }
            if about["audioTags"].as_array().is_none_or(Vec::is_empty)
                && let Some(a) = audio_stream
            {
                let codec = text(&a["Codec"]).to_ascii_lowercase();
                let title = text(&a["DisplayTitle"]).to_ascii_uppercase();
                let mut atags = Vec::new();
                if title.contains("ATMOS") {
                    atags.push("Atmos");
                }
                match codec.as_str() {
                    "truehd" => atags.push("TrueHD"),
                    "eac3" => atags.push("DD+"),
                    "ac3" => atags.push("DD"),
                    "dts" | "dca" => atags.push("DTS"),
                    "flac" => atags.push("FLAC"),
                    "aac" => atags.push("AAC"),
                    _ if codec.starts_with("dts") => atags.push("DTS"),
                    _ => {}
                }
                if !atags.is_empty() {
                    about["audioTags"] = serde_json::json!(atags);
                }
            }
            if about["audioChannels"].as_array().is_none_or(Vec::is_empty)
                && let Some(a) = audio_stream
                && let Some(layout) = a["ChannelLayout"].as_str().filter(|l| !l.is_empty())
            {
                about["audioChannels"] = serde_json::json!([layout]);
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
        convertible: s["SupportsTranscoding"] == true,
        audio: streams("Audio"),
        original_language: text(&extension["originalLanguage"]),
        subtitles: streams("Subtitle"),
        youtube: extension["ytId"].as_str().map(str::to_owned),
        range: s["MediaStreams"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|m| m["Type"] == "Video")
            .and_then(|m| {
                m["VideoRangeType"]
                    .as_str()
                    .filter(|r| !r.is_empty() && !r.eq_ignore_ascii_case("Unknown"))
                    .or_else(|| m["VideoRange"].as_str())
            })
            .filter(|r| {
                !r.is_empty()
                    && !r.eq_ignore_ascii_case("SDR")
                    && !r.eq_ignore_ascii_case("Unknown")
            })
            .map(str::to_owned)
            .or_else(|| {
                extension["visualTags"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .find(|t| {
                        let up = t.to_ascii_uppercase();
                        up == "DV" || up.starts_with("HDR") || up == "HLG"
                    })
                    .map(str::to_owned)
            }),
        default_audio: s["DefaultAudioStreamIndex"].as_i64(),
        default_subtitle: s["DefaultSubtitleStreamIndex"].as_i64(),
        bitrate: s["Bitrate"].as_i64(),
        size,
        runtime_ms: s["RunTimeTicks"].as_i64().unwrap_or(0) / 10_000,
        release: text(&extension["release"]),
        service,
    }
}

/// The most files of one language taken from OpenSubtitles.
const PER_LANGUAGE: usize = 8;

/// The files OpenSubtitles' addon answers with, in the languages asked for.
pub fn open_subtitles(answer: &Value, wanted: &[String]) -> Vec<Track> {
    let mut found: Vec<Track> = Vec::new();
    for language in wanted {
        let of = |matches: fn(&str, &str) -> bool| -> Vec<Track> {
            let mut files: Vec<Track> = Vec::new();
            for s in answer["subtitles"].as_array().into_iter().flatten() {
                let (Some(said), Some(url)) = (s["lang"].as_str(), s["url"].as_str()) else {
                    continue;
                };
                let held = found.iter().chain(&files);
                if files.len() < PER_LANGUAGE && matches(language, said) && { held }
                    .all(|f| f.url.as_deref() != Some(url))
                {
                    files.push(Track {
                        language: languages::code(said),
                        label: format!("{} - OpenSubtitles", languages::name(said)),
                        codec: "srt".into(),
                        external: true,
                        url: Some(url.to_owned()),
                        ..Default::default()
                    });
                }
            }
            files
        };
        // Portugal's where Brazil's isn't there, and the other way round.
        let mut new = of(languages::same);
        if new.is_empty() {
            new = of(languages::kin);
        }
        found.extend(new);
    }
    found
}

/// The versions that play, notices left out, in the server's order. On a TV,
/// Dolby Vision with nothing under it goes last.
pub fn versions(info: &Value, tv: bool) -> Vec<Version> {
    let mut list: Vec<Version> = info["MediaSources"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|s| s["Type"] != "Placeholder")
        .map(version)
        .collect();
    if tv {
        list.sort_by_key(Version::dolby_vision_only);
    }
    list
}

impl Version {
    /// Jellyfin's canonical `MediaSourceId`, preferring `source_id` over the
    /// addon's `id` when both are present.
    pub fn media_source_id(&self) -> &str {
        if !self.source_id.is_empty() {
            &self.source_id
        } else {
            &self.id
        }
    }

    /// Whether `id` names this version, by either of its ids.
    pub fn is(&self, id: &str) -> bool {
        self.id == id || self.source_id == id
    }

    /// Dolby Vision with no HDR10 under it, which these sets show wrongly.
    fn dolby_vision_only(&self) -> bool {
        let tags: Vec<&str> = self.about["visualTags"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        if tags.contains(&"DV") && !tags.iter().any(|t| t.starts_with("HDR") || *t == "HLG") {
            return true;
        }
        if let Some(range) = self.range.as_deref() {
            let up = range.to_ascii_uppercase();
            if up.contains("DOVI")
                && !up.contains("HDR")
                && !up.contains("HLG")
                && !up.contains("SDR")
            {
                return true;
            }
        }
        false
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
            self.media_source_id()
        )
    }
}

pub(crate) fn decodes(track: &Track) -> bool {
    !(matches!(track.codec.as_str(), "dts" | "dca" | "truehd" | "mlp")
        || track.codec.starts_with("dts"))
}

/// A server address that may be relative to the server.
pub(crate) fn absolute(base: &str, url: &str) -> String {
    if url.starts_with("http://") || url.starts_with("https://") {
        url.to_owned()
    } else {
        format!("{base}{url}")
    }
}

#[cfg(test)]
mod open_subtitle_tests {
    #[test]
    fn only_the_languages_asked_for_are_taken() {
        let answer = serde_json::json!({ "subtitles": [
            { "lang": "rus", "url": "http://a/1" },
            { "lang": "pob", "url": "http://a/2" },
            { "lang": "por", "url": "http://a/3" },
            { "lang": "pob", "url": "http://a/2" },
        ] });
        let found = super::open_subtitles(&answer, &["pt-BR".to_owned()]);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].language, "pt-BR");
        assert_eq!(found[0].url.as_deref(), Some("http://a/2"));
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
    fn notices_are_left_out() {
        let ids = |tv| {
            versions(&info(), tv)
                .into_iter()
                .map(|v| v.id)
                .collect::<Vec<_>>()
        };
        assert_eq!(ids(false), ["a", "b"]);
        assert_eq!(ids(true), ["a", "b"]);
    }

    #[test]
    fn an_address_is_the_link_or_the_servers_stream() {
        let list = versions(&info(), false);
        assert_eq!(list[0].url("http://s", "t", "i"), "http://cdn/a.mkv");
        assert_eq!(list[1].url("http://s", "t", "i"), "http://s/hls/b.m3u8");
        let plain = Version {
            id: "c".into(),
            direct: true,
            ..Default::default()
        };
        assert_eq!(
            plain.url("http://s", "t", "i"),
            "http://s/Videos/i/stream?static=true&MediaSourceId=c&ApiKey=t"
        );
    }

    #[test]
    fn a_tv_keeps_the_servers_order_and_puts_bare_dolby_vision_last() {
        let info = json!({ "MediaSources": [
            { "Id": "dv", "aiostreams": { "visualTags": ["DV"] } },
            { "Id": "dts", "DefaultAudioStreamIndex": 1,
              "MediaStreams": [{ "Type": "Audio", "Codec": "dts", "Index": 1 }] },
            { "Id": "hdr", "aiostreams": { "visualTags": ["DV", "HDR10"] } },
        ]});
        let ids = |tv| -> Vec<String> { versions(&info, tv).into_iter().map(|v| v.id).collect() };
        assert_eq!(ids(true), ["dts", "hdr", "dv"]);
        assert_eq!(ids(false), ["dv", "dts", "hdr"]);
    }

    #[test]
    fn decodes_checks_all_convertible_codecs_and_ignores_unknown_range() {
        for codec in ["dts", "dca", "dtshd", "dts-hd", "truehd", "mlp"] {
            assert!(!decodes(&Track {
                codec: codec.into(),
                ..Default::default()
            }));
        }
        assert!(decodes(&Track {
            codec: "eac3".into(),
            ..Default::default()
        }));
        let info = json!({ "MediaSources": [
            {
                "Id": "s",
                "Size": 5_000_000_000_i64,
                "MediaStreams": [
                    { "Type": "Video", "Height": 2160, "VideoRange": "Unknown" },
                    { "Type": "Audio", "Codec": "eac3", "ChannelLayout": "5.1" }
                ]
            }
        ]});
        let v = &versions(&info, false)[0];
        assert!(v.range.is_none());
        assert_eq!(v.about["resolution"], "2160p");
        assert_eq!(v.about["audioTags"], json!(["DD+"]));
    }
}
