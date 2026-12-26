//! The audio and subtitle tracks a version starts with, from the viewer's
//! settings (`lib/playback/track-picks.ts`, `lib/subtitles/tracks.ts`).
//!
//! Audio goes to the title's original language first, then the viewer's, then
//! English, then the version's own default. Subtitles are only ever files
//! beside the video: tracks inside it are not offered.

use crate::{Track, languages, source::decodes};

/// What the settings keep for the viewer.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Prefs {
    /// Audio languages in order, `OriginalLanguage` among them or not.
    pub audio: Vec<String>,
    /// Audio kinds in order: `main`, `description`, `commentary`.
    pub audio_types: Vec<String>,
    pub subtitles: Vec<String>,
    /// Jellyfin's subtitle mode, empty for `Default`.
    pub mode: String,
    /// Subtitle kinds in order: `normal`, `sdh`, `forced`, `signs`.
    pub types: Vec<String>,
}

pub const ORIGINAL: &str = "OriginalLanguage";

fn says(label: &str, words: &[&str]) -> bool {
    let label = label.to_lowercase();
    let mut said = label.split(|c: char| !c.is_alphanumeric());
    said.any(|w| words.contains(&w))
}

fn audio_kind(track: &Track) -> &'static str {
    let label = track.label.to_lowercase();
    if ["audio description", "descriptive audio", "described video"]
        .iter()
        .any(|w| label.contains(w))
    {
        "description"
    } else if says(&label, &["commentary"]) {
        "commentary"
    } else {
        "main"
    }
}

/// Signs before forced, as files often flag a signs and songs track forced.
pub fn subtitle_kind(track: &Track) -> &'static str {
    let label = &track.label;
    if says(label, &["commentary"]) {
        "commentary"
    } else if says(label, &["sign", "signs", "song", "songs"]) {
        "signs"
    } else if track.forced || says(label, &["forced"]) {
        "forced"
    } else if track.hearing_impaired
        || says(label, &["sdh", "cc"])
        || label.to_lowercase().contains("hearing")
    {
        "sdh"
    } else {
        "normal"
    }
}

/// The place of `kind` in the viewer's order, ones left out after the rest.
fn rank(order: &[String], usual: &[&str], kind: &str) -> usize {
    order.iter().position(|k| k == kind).unwrap_or_else(|| {
        order.len() + usual.iter().position(|k| *k == kind).unwrap_or(usual.len())
    })
}

/// The audio track to start with. `original` is the language the title was made
/// in, empty where unknown. Without `converts`, tracks the TV can't decode are
/// passed over where there is another.
pub fn audio(
    tracks: &[Track],
    original: &str,
    default: Option<i64>,
    prefs: &Prefs,
    converts: bool,
) -> Option<i64> {
    let playable: Vec<&Track> = tracks.iter().filter(|t| converts || decodes(t)).collect();
    let pool = if playable.is_empty() {
        tracks.iter().collect()
    } else {
        playable
    };
    let kinds = ["main", "description", "commentary"];
    let kind = |t: &Track| rank(&prefs.audio_types, &kinds, audio_kind(t));
    let main = rank(&prefs.audio_types, &kinds, "main");
    let usual: Vec<&Track> = pool.iter().copied().filter(|t| kind(t) <= main).collect();
    let pool = if usual.is_empty() { pool } else { usual };
    // Within a language: the best kind, one that needs no conversion, then the
    // server's own pick.
    let best = |language: &str| {
        pool.iter()
            .copied()
            .filter(|t| languages::same(language, &t.language))
            .min_by_key(|t| (kind(t), !decodes(t), Some(t.index) != default))
    };
    let of_default = tracks
        .iter()
        .find(|t| Some(t.index) == default)
        .map_or("", |t| t.language.as_str());
    pool.iter()
        .copied()
        .filter(|t| t.original)
        .min_by_key(|t| (kind(t), !decodes(t), Some(t.index) != default))
        .or_else(|| best(original))
        .or_else(|| {
            prefs.audio.iter().find_map(|l| match l.as_str() {
                // With the original unknown, only the server's pick can tell.
                ORIGINAL if original.is_empty() => best(of_default),
                ORIGINAL => None,
                l => best(l),
            })
        })
        .or_else(|| best("eng"))
        .or_else(|| pool.iter().copied().find(|t| Some(t.index) == default))
        .or_else(|| pool.iter().copied().find(|t| t.default))
        .or_else(|| pool.first().copied())
        .map(|t| t.index)
}

/// The subtitle file to start with, `None` for none. With the audio already in
/// one of the viewer's subtitle languages only forced lines are wanted, except
/// under `Always`. `Default` is read as `Smart`: with no tracks from inside the
/// video it would otherwise show nothing.
pub fn subtitle(tracks: &[Track], audio_language: &str, prefs: &Prefs) -> Option<i64> {
    if prefs.mode == "None" {
        return None;
    }
    let understood = prefs
        .subtitles
        .iter()
        .any(|l| languages::kin(l, audio_language));
    let forced_only = prefs.mode == "OnlyForced" || (prefs.mode != "Always" && understood);
    let kinds = ["normal", "sdh", "forced", "signs"];
    let files = || {
        tracks.iter().filter(|t| {
            let kind = subtitle_kind(t);
            t.external
                && t.url.is_some()
                && kind != "commentary"
                && (!forced_only || kind == "forced" || kind == "signs")
        })
    };
    let best = |found: Vec<&Track>| {
        found
            .into_iter()
            .min_by_key(|t| rank(&prefs.types, &kinds, subtitle_kind(t)))
            .map(|t| t.index)
    };
    prefs.subtitles.iter().find_map(|wanted| {
        best(
            files()
                .filter(|t| languages::same(wanted, &t.language))
                .collect(),
        )
        // Brazil's where Portugal's isn't there, and the other way round.
        .or_else(|| {
            best(
                files()
                    .filter(|t| languages::kin(wanted, &t.language))
                    .collect(),
            )
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(index: i64, language: &str, label: &str) -> Track {
        Track {
            index,
            language: language.into(),
            label: label.into(),
            codec: "aac".into(),
            external: true,
            url: Some(format!("/{index}")),
            ..Default::default()
        }
    }

    fn prefs(audio: &[&str], subtitles: &[&str], mode: &str) -> Prefs {
        let own = |all: &[&str]| all.iter().map(|s| (*s).to_owned()).collect();
        Prefs {
            audio: own(audio),
            subtitles: own(subtitles),
            mode: mode.into(),
            ..Default::default()
        }
    }

    #[test]
    fn the_original_audio_wins_over_the_viewers_languages() {
        let tracks = [
            track(1, "rus", "Russian"),
            track(2, "por", "Portuguese"),
            track(3, "eng", "English Commentary"),
            track(4, "jpn", "Japanese"),
            track(5, "eng", "English"),
        ];
        let mine = prefs(&["por"], &[], "");
        assert_eq!(audio(&tracks, "ja", Some(1), &mine, true), Some(4));
        // Unknown original: the viewer's, then English over the file's default.
        assert_eq!(audio(&tracks, "", Some(1), &mine, true), Some(2));
        assert_eq!(
            audio(&tracks, "", Some(1), &Prefs::default(), true),
            Some(5)
        );
    }

    #[test]
    fn a_track_the_tv_cannot_decode_is_passed_over_when_nothing_converts() {
        let mut tracks = [track(1, "eng", "English"), track(2, "eng", "English 2")];
        tracks[0].codec = "truehd".into();
        assert_eq!(
            audio(&tracks, "eng", Some(1), &Prefs::default(), false),
            Some(2)
        );
    }

    #[test]
    fn subtitles_follow_the_viewers_language_and_skip_forced_ones() {
        let mut tracks = [
            track(1, "rus", "Russian"),
            track(2, "pt-BR", "Portuguese (Brazil) - Forced"),
            track(3, "pt-BR", "Portuguese (Brazil) - SDH"),
            track(4, "pt-BR", "Portuguese (Brazil)"),
        ];
        let mine = prefs(&[], &["pt-BR"], "");
        assert_eq!(subtitle(&tracks, "eng", &mine), Some(4));
        // Audio already understood: forced lines alone.
        assert_eq!(subtitle(&tracks, "por", &mine), Some(2));
        assert_eq!(
            subtitle(&tracks, "por", &prefs(&[], &["pt-BR"], "Always")),
            Some(4)
        );
        assert_eq!(
            subtitle(&tracks, "eng", &prefs(&[], &["pt-BR"], "None")),
            None
        );
        // One inside the video is never picked, link or none.
        for t in &mut tracks {
            t.external = false;
        }
        assert_eq!(subtitle(&tracks, "eng", &mine), None);
    }

    #[test]
    fn original_audio_prefers_decodable_track() {
        let mut tracks = [
            track(1, "jpn", "Japanese TrueHD"),
            track(2, "jpn", "Japanese EAC3"),
        ];
        tracks[0].original = true;
        tracks[0].codec = "truehd".into();
        tracks[1].original = true;
        tracks[1].codec = "eac3".into();
        assert_eq!(
            audio(&tracks, "", None, &prefs(&["eng"], &[], ""), false),
            Some(2)
        );
    }
}
