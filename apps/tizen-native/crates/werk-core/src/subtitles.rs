use rsubs_lib::{SRT, SSA, VTT};

use crate::CoreError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubtitleFormat {
    Srt,
    Vtt,
    Ass,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubtitleCue {
    pub start_ms: i64,
    pub end_ms: i64,
    pub text: String,
}

/// Parsed subtitle track sorted by `start_ms` for O(log n) frame-accurate Slint overlay lookup.
#[derive(Debug, Clone, Default)]
pub struct SubtitleTrack {
    cues: Vec<SubtitleCue>,
}

impl SubtitleTrack {
    pub fn parse(raw: &str, format: SubtitleFormat) -> Result<Self, CoreError> {
        let mut cues = Vec::new();
        match format {
            SubtitleFormat::Srt => {
                let file = SRT::parse(raw)
                    .map_err(|e| CoreError::Subtitle(format!("srt parse: {e}")))?;
                for line in file.lines {
                    let text = clean_cue_text(&line.text);
                    if !text.is_empty() {
                        cues.push(SubtitleCue {
                            start_ms: hms_ms(
                                line.start.hour(),
                                line.start.minute(),
                                line.start.second(),
                                line.start.millisecond(),
                            ),
                            end_ms: hms_ms(
                                line.end.hour(),
                                line.end.minute(),
                                line.end.second(),
                                line.end.millisecond(),
                            ),
                            text,
                        });
                    }
                }
            }
            SubtitleFormat::Vtt => {
                let file = VTT::parse(raw)
                    .map_err(|e| CoreError::Subtitle(format!("vtt parse: {e}")))?;
                for line in file.lines {
                    let text = clean_cue_text(&line.text);
                    if !text.is_empty() {
                        cues.push(SubtitleCue {
                            start_ms: hms_ms(
                                line.start.hour(),
                                line.start.minute(),
                                line.start.second(),
                                line.start.millisecond(),
                            ),
                            end_ms: hms_ms(
                                line.end.hour(),
                                line.end.minute(),
                                line.end.second(),
                                line.end.millisecond(),
                            ),
                            text,
                        });
                    }
                }
            }
            SubtitleFormat::Ass => {
                let file = SSA::parse(raw)
                    .map_err(|e| CoreError::Subtitle(format!("ass parse: {e}")))?;
                for ev in file.events {
                    let text = clean_ass_text(&ev.text);
                    if !text.is_empty() {
                        cues.push(SubtitleCue {
                            start_ms: hms_ms(
                                ev.start.hour(),
                                ev.start.minute(),
                                ev.start.second(),
                                ev.start.millisecond(),
                            ),
                            end_ms: hms_ms(
                                ev.end.hour(),
                                ev.end.minute(),
                                ev.end.second(),
                                ev.end.millisecond(),
                            ),
                            text,
                        });
                    }
                }
            }
        }
        cues.sort_by_key(|c| c.start_ms);
        Ok(Self { cues })
    }

    pub fn len(&self) -> usize {
        self.cues.len()
    }

    pub fn is_empty(&self) -> bool {
        self.cues.is_empty()
    }

    /// Returns all active subtitle lines at `position_ms` adjusted by `offset_ms`.
    pub fn active_text(&self, position_ms: i64, offset_ms: i32) -> Option<String> {
        let target = position_ms + i64::from(offset_ms);
        let idx = self.cues.partition_point(|c| c.start_ms <= target);
        if idx == 0 {
            return None;
        }
        let mut active = Vec::new();
        let start_scan = idx.saturating_sub(4);
        for cue in &self.cues[start_scan..idx] {
            if cue.start_ms <= target && target <= cue.end_ms {
                active.push(cue.text.as_str());
            }
        }
        if active.is_empty() {
            None
        } else {
            Some(active.join("\n"))
        }
    }
}

fn hms_ms(hour: u8, minute: u8, second: u8, millis: u16) -> i64 {
    i64::from(hour) * 3_600_000
        + i64::from(minute) * 60_000
        + i64::from(second) * 1_000
        + i64::from(millis)
}

fn clean_cue_text(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut in_tag = false;
    for ch in raw.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out.trim().to_owned()
}

fn clean_ass_text(raw: &str) -> String {
    let mut stripped = String::with_capacity(raw.len());
    let mut in_brace = false;
    for ch in raw.chars() {
        match ch {
            '{' => in_brace = true,
            '}' => in_brace = false,
            _ if !in_brace => stripped.push(ch),
            _ => {}
        }
    }
    stripped
        .replace("\\N", "\n")
        .replace("\\n", "\n")
        .trim()
        .to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_srt_and_resolves_cues_with_offset() {
        let srt = "1\n00:00:01,000 --> 00:00:03,500\n<i>Good design</i> is as little design as possible.\n\n2\n00:00:05,000 --> 00:00:07,000\nDieter Rams\n";
        let track = SubtitleTrack::parse(srt, SubtitleFormat::Srt).expect("parse srt");
        assert_eq!(track.len(), 2);
        assert_eq!(
            track.active_text(2_000, 0).as_deref(),
            Some("Good design is as little design as possible.")
        );
        assert_eq!(track.active_text(4_000, 0), None);
        assert_eq!(
            track.active_text(4_000, 1_500).as_deref(),
            Some("Dieter Rams")
        );
    }
}
