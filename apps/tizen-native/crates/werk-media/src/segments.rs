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
}
