use serde::{Deserialize, Serialize};

use crate::jellyfin::MediaSourceInfo;

/// Hardware capabilities of Samsung Q60T (`NikeL`, Tizen 5.5, AVPlay).
#[derive(Debug, Clone, Copy)]
pub struct HardwareProfile {
    pub max_width: i32,
    pub max_height: i32,
    pub supports_hevc: bool,
    pub supports_av1: bool,
    pub supports_dolby_vision: bool,
    pub supports_truehd: bool,
    pub supports_dts: bool,
    pub max_bitrate_bps: u64,
}

impl HardwareProfile {
    /// Samsung Q60T (2020 NikeL, Tizen 5.5): 4K HEVC Main10 + HDR10/HDR10+, H.264,
    /// AAC/AC3/EAC3. No AV1, no Dolby Vision, no DTS, no TrueHD passthrough.
    pub const fn samsung_q60t() -> Self {
        Self {
            max_width: 3840,
            max_height: 2160,
            supports_hevc: true,
            supports_av1: false,
            supports_dolby_vision: false,
            supports_truehd: false,
            supports_dts: false,
            max_bitrate_bps: 80_000_000,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RankedSource {
    pub index: usize,
    pub source_id: String,
    pub label: String,
    pub score: i32,
    pub direct_play_compatible: bool,
    pub warnings: Vec<String>,
}

/// Ranks Jellyfin/AIOStreams `MediaSourceInfo` candidates specifically for Samsung Q60T AVPlay.
pub fn rank_sources_for_hardware(
    sources: &[MediaSourceInfo],
    hw: HardwareProfile,
) -> Vec<RankedSource> {
    let mut ranked: Vec<RankedSource> = sources
        .iter()
        .enumerate()
        .map(|(idx, src)| score_source(idx, src, hw))
        .collect();

    ranked.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.index.cmp(&b.index)));
    ranked
}

fn score_source(index: usize, src: &MediaSourceInfo, hw: HardwareProfile) -> RankedSource {
    let mut score: i32 = 100;
    let mut warnings = Vec::new();
    let mut compatible = true;

    let video = src
        .media_streams
        .iter()
        .find(|s| s.kind.as_deref() == Some("Video"));
    let audio = src
        .media_streams
        .iter()
        .find(|s| s.kind.as_deref() == Some("Audio") && s.is_default.unwrap_or(false))
        .or_else(|| {
            src.media_streams
                .iter()
                .find(|s| s.kind.as_deref() == Some("Audio"))
        });

    if let Some(v) = video {
        let codec = v.codec.as_deref().unwrap_or("").to_ascii_lowercase();
        let range_type = v
            .video_range_type
            .as_deref()
            .unwrap_or("")
            .to_ascii_lowercase();

        if codec == "av1" && !hw.supports_av1 {
            score -= 120;
            compatible = false;
            warnings.push("AV1 unsupported on Q60T".to_owned());
        } else if codec == "hevc" || codec == "h265" {
            if hw.supports_hevc {
                score += 20;
            } else {
                score -= 100;
                compatible = false;
            }
        } else if codec == "h264" || codec == "avc" {
            score += 15;
        }

        if range_type.contains("dovi") && !hw.supports_dolby_vision {
            // Profile 7/8 with HDR10 fallback can still play, but pure DoVi Profile 5 gives green/purple tint.
            if range_type.contains("hdr10") {
                score -= 5;
                warnings.push("Dolby Vision falls back to HDR10".to_owned());
            } else {
                score -= 80;
                compatible = false;
                warnings.push("Dolby Vision without HDR10 fallback".to_owned());
            }
        }

        let height = v.height.unwrap_or(0);
        if height >= 2160 && height <= hw.max_height {
            score += 30;
        } else if height >= 1080 {
            score += 20;
        } else if height >= 720 {
            score += 10;
        } else if height > hw.max_height {
            score -= 90;
            compatible = false;
            warnings.push("Exceeds 4K panel limit".to_owned());
        }
    }

    if let Some(a) = audio {
        let acodec = a.codec.as_deref().unwrap_or("").to_ascii_lowercase();
        if (acodec.contains("dts") && !hw.supports_dts)
            || (acodec == "truehd" && !hw.supports_truehd)
        {
            score -= 35;
            warnings.push(format!("Audio {acodec} unsupported on Q60T"));
        } else if matches!(acodec.as_str(), "eac3" | "ac3" | "aac") {
            score += 12;
        }
    }

    if let Some(br) = src.bitrate
        && br > 0
        && (br as u64) > hw.max_bitrate_bps
    {
        score -= 25;
        warnings.push("Bitrate exceeds configured cap".to_owned());
    }

    if src.supports_direct_play.unwrap_or(false) {
        score += 15;
    }

    RankedSource {
        index,
        source_id: src.id.clone().unwrap_or_else(|| format!("src-{index}")),
        label: src
            .name
            .clone()
            .unwrap_or_else(|| format!("Stream #{}", index + 1)),
        score,
        direct_play_compatible: compatible,
        warnings,
    }
}

/// Ordered failover queue that advances through ranked stream candidates on playback error.
#[derive(Debug, Clone)]
pub struct FailoverQueue {
    candidates: Vec<RankedSource>,
    cursor: usize,
}

impl FailoverQueue {
    pub fn new(candidates: Vec<RankedSource>) -> Self {
        Self {
            candidates,
            cursor: 0,
        }
    }

    pub fn current(&self) -> Option<&RankedSource> {
        self.candidates.get(self.cursor)
    }

    pub fn advance(&mut self) -> Option<&RankedSource> {
        if self.cursor + 1 < self.candidates.len() {
            self.cursor += 1;
            self.candidates.get(self.cursor)
        } else {
            None
        }
    }

    pub fn remaining(&self) -> usize {
        self.candidates.len().saturating_sub(self.cursor + 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::jellyfin::MediaStream;

    #[test]
    fn q60t_ranker_prefers_4k_hevc_eac3_over_av1_and_dovi5() {
        let av1 = MediaSourceInfo {
            id: Some("av1".into()),
            name: Some("4K AV1".into()),
            supports_direct_play: Some(true),
            media_streams: vec![MediaStream {
                kind: Some("Video".into()),
                codec: Some("av1".into()),
                height: Some(2160),
                ..Default::default()
            }],
            ..Default::default()
        };
        let hevc = MediaSourceInfo {
            id: Some("hevc".into()),
            name: Some("4K HEVC HDR10 EAC3".into()),
            supports_direct_play: Some(true),
            media_streams: vec![
                MediaStream {
                    kind: Some("Video".into()),
                    codec: Some("hevc".into()),
                    height: Some(2160),
                    video_range_type: Some("HDR10".into()),
                    ..Default::default()
                },
                MediaStream {
                    kind: Some("Audio".into()),
                    codec: Some("eac3".into()),
                    is_default: Some(true),
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        let dovi5 = MediaSourceInfo {
            id: Some("dovi5".into()),
            name: Some("4K DoVi Profile 5".into()),
            supports_direct_play: Some(true),
            media_streams: vec![MediaStream {
                kind: Some("Video".into()),
                codec: Some("hevc".into()),
                height: Some(2160),
                video_range_type: Some("DOVI".into()),
                ..Default::default()
            }],
            ..Default::default()
        };

        let ranked =
            rank_sources_for_hardware(&[av1, dovi5, hevc], HardwareProfile::samsung_q60t());
        assert_eq!(ranked[0].source_id, "hevc");
        assert!(ranked[0].direct_play_compatible);
        assert!(!ranked[1].direct_play_compatible);
        assert!(!ranked[2].direct_play_compatible);

        let mut fq = FailoverQueue::new(ranked);
        assert_eq!(fq.current().unwrap().source_id, "hevc");
        assert_eq!(fq.remaining(), 2);
        assert!(fq.advance().is_some());
        assert_eq!(fq.remaining(), 1);
    }
}
