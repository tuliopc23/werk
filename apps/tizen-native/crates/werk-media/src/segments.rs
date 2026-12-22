//! Intros, recaps and credits: the server's segments, or the file's chapter
//! titles (`features/player/segments.ts`, `lib/playback/chapters.ts`).

use serde_json::Value;

#[derive(Debug, Clone, PartialEq)]
pub struct Segment {
    pub kind: String,
    pub start_ms: i64,
    pub end_ms: i64,
}

impl Segment {
    /// What is said when it was passed over by itself.
    pub fn skipped(&self) -> &'static str {
        match self.kind.as_str() {
            "Intro" => "Skipped intro",
            "Recap" => "Skipped recap",
            "Outro" => "Skipped credits",
            "Preview" => "Skipped preview",
            "Commercial" => "Skipped ad",
            _ => "Skipped segment",
        }
    }

    pub fn label(&self) -> &'static str {
        match self.kind.as_str() {
            "Intro" => "Skip intro",
            "Recap" => "Skip recap",
            "Outro" => "Skip credits",
            "Preview" => "Skip preview",
            "Commercial" => "Skip ad",
            _ => "Skip",
        }
    }
}

/// The answer of `/MediaSegments/{id}`.
pub fn parse_segments(answer: &Value) -> Vec<Segment> {
    answer["Items"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|s| {
            let segment = Segment {
                kind: s["Type"].as_str()?.to_owned(),
                start_ms: s["StartTicks"].as_i64()? / 10_000,
                end_ms: s["EndTicks"].as_i64()? / 10_000,
            };
            (segment.end_ms > segment.start_ms).then_some(segment)
        })
        .collect()
}

/// A chapter title with everything but letters made one space.
fn plain(title: &str) -> String {
    title
        .to_lowercase()
        .split(|c: char| !c.is_ascii_lowercase())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn kind_of(title: &str) -> Option<&'static str> {
    Some(match plain(title).as_str() {
        "op" | "opening" | "opening credits" | "opening song" | "opening theme"
        | "title sequence" | "main title" | "main titles" => "Intro",
        "ed" | "ending" | "ending credits" | "ending song" | "ending theme" | "end credits"
        | "credits" | "closing credits" | "outro" => "Outro",
        "recap" | "previously" | "previously on" => "Recap",
        "preview" | "next episode preview" | "next episode" | "next time" => "Preview",
        _ => return None,
    })
}

/// Segments named by `(title, start)` chapters of a file `duration_ms` long.
pub fn chapter_segments(chapters: &[(String, i64)], duration_ms: i64) -> Vec<Segment> {
    let opening = chapters.iter().any(|c| kind_of(&c.0) == Some("Intro"));
    chapters
        .iter()
        .enumerate()
        .filter_map(|(i, (title, start))| {
            let kind = kind_of(title).or_else(|| {
                (!opening && matches!(plain(title).as_str(), "intro" | "introduction"))
                    .then_some("Intro")
            })?;
            let end = chapters.get(i + 1).map_or(duration_ms, |c| c.1);
            if end <= *start || (kind != "Outro" && end - start > 180_000) {
                return None;
            }
            Some(Segment {
                kind: kind.into(),
                start_ms: *start,
                end_ms: end,
            })
        })
        .collect()
}

/// TV anime openings and endings run a minute and a half.
const SONG_MS: std::ops::RangeInclusive<i64> = 85_000..=110_000;

/// Segments guessed from the lengths of chapters that are only numbered.
pub fn guessed_segments(chapters: &[(String, i64)], duration_ms: i64) -> Vec<Segment> {
    let numbered = |title: &str| matches!(plain(title).as_str(), "" | "chapter");
    if duration_ms <= 0 || !chapters.iter().all(|c| numbered(&c.0)) {
        return Vec::new();
    }
    chapters
        .iter()
        .enumerate()
        .filter_map(|(i, (_, start))| {
            let end = chapters.get(i + 1).map_or(duration_ms, |c| c.1);
            let kind = if end <= duration_ms / 3 {
                "Intro"
            } else if *start >= duration_ms * 2 / 3 {
                "Outro"
            } else {
                return None;
            };
            SONG_MS.contains(&(end - start)).then(|| Segment {
                kind: kind.into(),
                start_ms: *start,
                end_ms: end,
            })
        })
        .collect()
}

/// For each kind, the chapters' segments when preferred, else the server's;
/// guesses fill the kinds neither has.
pub fn shown_segments(
    server: Vec<Segment>,
    named: Vec<Segment>,
    guessed: Vec<Segment>,
    prefer_chapters: bool,
) -> Vec<Segment> {
    let (first, second) = if prefer_chapters {
        (named, server)
    } else {
        (server, named)
    };
    let mut out: Vec<Segment> = Vec::new();
    for source in [first, second, guessed] {
        let kinds: Vec<String> = out.iter().map(|s| s.kind.clone()).collect();
        out.extend(source.into_iter().filter(|s| !kinds.contains(&s.kind)));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chapters_name_the_opening_and_the_credits() {
        let chapters = [
            ("Intro".to_owned(), 0),
            ("Opening".to_owned(), 60_000),
            ("Part A".to_owned(), 150_000),
            ("End Credits".to_owned(), 1_300_000),
        ];
        let found = chapter_segments(&chapters, 1_400_000);
        let kinds: Vec<_> = found
            .iter()
            .map(|s| (s.kind.as_str(), s.start_ms))
            .collect();
        assert_eq!(kinds, [("Intro", 60_000), ("Outro", 1_300_000)]);
    }

    #[test]
    fn each_kind_comes_from_one_source_and_guesses_fill_the_rest() {
        let at = |kind: &str, start_ms| Segment {
            kind: kind.into(),
            start_ms,
            end_ms: start_ms + 90_000,
        };
        let found = shown_segments(
            vec![at("Intro", 1), at("Recap", 2)],
            vec![at("Intro", 3)],
            vec![at("Outro", 4)],
            true,
        );
        let kept: Vec<_> = found.iter().map(|s| s.start_ms).collect();
        assert_eq!(kept, [3, 2, 4]);
        let numbered = [
            ("Chapter 1".to_owned(), 0),
            ("Chapter 2".to_owned(), 90_000),
        ];
        assert_eq!(guessed_segments(&numbered, 1_400_000)[0].kind, "Intro");
    }
}
