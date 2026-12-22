use std::collections::HashMap;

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
    pub style: CueStyle,
}

/// What a styled (ASS) line asks for that is honoured here: no positions,
/// fonts or animation.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CueStyle {
    pub bold: bool,
    pub italic: bool,
    /// Opaque ARGB.
    pub color: Option<u32>,
    pub top: bool,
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
                let file =
                    SRT::parse(raw).map_err(|e| CoreError::Subtitle(format!("srt parse: {e}")))?;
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
                            style: CueStyle::default(),
                        });
                    }
                }
            }
            SubtitleFormat::Vtt => {
                let file =
                    VTT::parse(raw).map_err(|e| CoreError::Subtitle(format!("vtt parse: {e}")))?;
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
                            style: CueStyle::default(),
                        });
                    }
                }
            }
            SubtitleFormat::Ass => {
                let styles = ass_styles(raw);
                let file =
                    SSA::parse(raw).map_err(|e| CoreError::Subtitle(format!("ass parse: {e}")))?;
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
                            style: ass_cue_style(&ev.text, styles.get(ev.style.as_str())),
                        });
                    }
                }
            }
        }
        cues.sort_by_key(|c| c.start_ms);
        Ok(Self { cues })
    }

    /// Runs the lines at another rate, as for a subtitle timed for a
    /// different frame rate.
    pub fn stretch(&mut self, ratio: f64) {
        for cue in &mut self.cues {
            cue.start_ms = (cue.start_ms as f64 * ratio) as i64;
            cue.end_ms = (cue.end_ms as f64 * ratio) as i64;
        }
    }

    pub fn cues(&self) -> &[SubtitleCue] {
        &self.cues
    }

    pub fn len(&self) -> usize {
        self.cues.len()
    }

    pub fn is_empty(&self) -> bool {
        self.cues.is_empty()
    }

    /// The style of what `active_text` shows: that of its first line.
    pub fn active_style(&self, position_ms: i64, offset_ms: i32) -> CueStyle {
        let target = position_ms + i64::from(offset_ms);
        let idx = self.cues.partition_point(|c| c.start_ms <= target);
        self.cues[idx.saturating_sub(4)..idx]
            .iter()
            .find(|c| target <= c.end_ms)
            .map(|c| c.style)
            .unwrap_or_default()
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

/// `&HAABBGGRR` or `&HBBGGRR&` as opaque ARGB; white is left to the viewer's
/// own colour.
fn ass_color(value: &str) -> Option<u32> {
    let digits = value.trim().trim_start_matches("&H").trim_end_matches('&');
    let bgr = u32::from_str_radix(digits, 16).ok()? & 0x00ff_ffff;
    let rgb = (bgr & 0xff) << 16 | (bgr & 0xff00) | bgr >> 16;
    (rgb != 0x00ff_ffff).then_some(0xff00_0000 | rgb)
}

/// The named styles of a script, by the columns its `Format:` line gives.
fn ass_styles(raw: &str) -> HashMap<&str, CueStyle> {
    let mut columns: Vec<&str> = Vec::new();
    let mut styles = HashMap::new();
    let section = raw.split("Styles]").nth(1).unwrap_or_default();
    for line in section.lines().skip(1).map(str::trim) {
        if line.starts_with('[') {
            break;
        }
        if let Some(format) = line.strip_prefix("Format:") {
            columns = format.split(',').map(str::trim).collect();
        } else if let Some(values) = line.strip_prefix("Style:") {
            let values: Vec<&str> = values.split(',').map(str::trim).collect();
            let get = |name: &str| {
                let at = columns.iter().position(|c| *c == name)?;
                values.get(at).copied()
            };
            let Some(name) = get("Name") else { continue };
            // Version 4+ counts like the number pad: 7 to 9 are the top.
            let style = CueStyle {
                bold: get("Bold").is_some_and(|v| v != "0"),
                italic: get("Italic").is_some_and(|v| v != "0"),
                color: get("PrimaryColour").and_then(ass_color),
                top: get("Alignment").is_some_and(|v| matches!(v, "7" | "8" | "9")),
            };
            styles.insert(name, style);
        }
    }
    styles
}

/// The line's style with its own override tags on top.
fn ass_cue_style(text: &str, named: Option<&CueStyle>) -> CueStyle {
    let mut style = named.copied().unwrap_or_default();
    for block in text.split('{').skip(1) {
        let tags = block.split('}').next().unwrap_or_default();
        for tag in tags.split('\\').map(str::trim) {
            match tag {
                "b1" => style.bold = true,
                "b0" => style.bold = false,
                "i1" => style.italic = true,
                "i0" => style.italic = false,
                "an7" | "an8" | "an9" => style.top = true,
                "an1" | "an2" | "an3" | "an4" | "an5" | "an6" => style.top = false,
                _ => {
                    if let Some(c) = tag.strip_prefix("1c").or_else(|| tag.strip_prefix('c'))
                        && c.starts_with("&H")
                    {
                        style.color = ass_color(c);
                    }
                }
            }
        }
    }
    style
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

    #[test]
    fn keeps_the_plain_styling_of_a_script() {
        let ass = "[Script Info]\nScriptType: v4.00+\n\n[V4+ Styles]\n\
Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\n\
Style: Default,Arial,20,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,2,2,2,10,10,10,1\n\
Style: Sign,Arial,20,&H0000FFFF,&H000000FF,&H00000000,&H00000000,-1,0,0,0,100,100,0,0,1,2,2,8,10,10,10,1\n\n\
[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n\
Dialogue: 0,0:00:01.00,0:00:02.00,Sign,,0,0,0,,Exit\n\
Dialogue: 0,0:00:03.00,0:00:04.00,Default,,0,0,0,,{\\i1\\c&H0000FF&}Run{\\i0}\n";
        let track = SubtitleTrack::parse(ass, SubtitleFormat::Ass).expect("parse ass");
        let sign = track.active_style(1_500, 0);
        assert_eq!(
            sign,
            CueStyle {
                bold: true,
                italic: false,
                color: Some(0xffff_ff00),
                top: true
            }
        );
        let line = track.active_style(3_500, 0);
        assert_eq!(line.color, Some(0xffff_0000));
        assert!(!line.top && !line.bold);
        assert_eq!(track.active_text(3_500, 0).as_deref(), Some("Run"));
        assert_eq!(track.active_style(9_000, 0), CueStyle::default());
    }
}
