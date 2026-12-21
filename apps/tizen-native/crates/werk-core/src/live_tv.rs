use std::collections::BTreeMap;

use nucleo_matcher::pattern::{CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Config, Matcher, Utf32Str};

use crate::jellyfin::{LiveTvChannel, LiveTvProgram};
use crate::sports::matcher::{normalize, read_channel};

/// Merged Live TV channel entry grouping duplicate quality/backup feeds under one logical channel.
#[derive(Debug, Clone)]
pub struct MergedChannel {
    pub key: String,
    pub display_name: String,
    pub region_badge: Option<String>,
    pub group: String,
    pub favourite: bool,
    /// Ordered highest-quality / preferred feed first for instant failover.
    pub feeds: Vec<ChannelFeed>,
}

#[derive(Debug, Clone)]
pub struct ChannelFeed {
    pub channel_id: String,
    pub raw_name: String,
    pub quality_badges: Vec<String>,
    pub quality_rank: u32,
}

/// Canonical `channelKey()` that normalizes region + clean channel name so 4K/FHD/HD/SD
/// feeds for the same channel merge cleanly into a single EPG row with automatic failover.
pub fn channel_key(name: &str) -> String {
    let parsed = read_channel(name);
    let region = parsed.region.as_deref().unwrap_or("");
    let clean = normalize(&parsed.clean);
    format!("{region}|{clean}")
}

/// Groups raw Jellyfin Live TV channels into merged logical channels, sorted by quality rank.
pub fn merge_channels(channels: &[LiveTvChannel]) -> Vec<MergedChannel> {
    let mut grouped: BTreeMap<String, MergedChannel> = BTreeMap::new();

    for ch in channels {
        let parsed = read_channel(&ch.name);
        let key = channel_key(&ch.name);
        let fav = ch
            .user_data
            .as_ref()
            .and_then(|u| u.is_favorite)
            .unwrap_or(false);
        let feed = ChannelFeed {
            channel_id: ch.id.clone(),
            raw_name: ch.name.clone(),
            quality_badges: parsed.badges,
            quality_rank: parsed.rank,
        };

        let entry = grouped.entry(key.clone()).or_insert_with(|| MergedChannel {
            key,
            display_name: parsed.clean,
            region_badge: parsed.badge,
            group: ch.group.clone().unwrap_or_else(|| "General".to_owned()),
            favourite: fav,
            feeds: Vec::new(),
        });
        entry.favourite |= fav;
        entry.feeds.push(feed);
    }

    let mut out: Vec<MergedChannel> = grouped
        .into_values()
        .map(|mut m| {
            m.feeds.sort_by_key(|a| std::cmp::Reverse(a.quality_rank));
            m
        })
        .collect();
    out.sort_by(|a, b| {
        b.favourite
            .cmp(&a.favourite)
            .then_with(|| a.display_name.cmp(&b.display_name))
    });
    out
}

/// Finds the currently airing programme for `channel_id` at `now_ms`.
pub fn current_program<'a>(
    programs: &'a [LiveTvProgram],
    channel_id: &str,
    now_ms: i64,
) -> Option<&'a LiveTvProgram> {
    programs.iter().find(|p| {
        if p.channel_id != channel_id {
            return false;
        }
        let start = p
            .start_date
            .as_deref()
            .and_then(|s| s.parse::<jiff::Timestamp>().ok())
            .map(|t| t.as_millisecond())
            .unwrap_or(0);
        let end = p
            .end_date
            .as_deref()
            .and_then(|s| s.parse::<jiff::Timestamp>().ok())
            .map(|t| t.as_millisecond())
            .unwrap_or(0);
        start <= now_ms && now_ms < end
    })
}

/// Instant fuzzy channel filter powered by `nucleo-matcher`.
pub fn fuzzy_filter_channels<'a>(
    channels: &'a [MergedChannel],
    query: &str,
    limit: usize,
) -> Vec<&'a MergedChannel> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return channels.iter().take(limit).collect();
    }
    let mut matcher = Matcher::new(Config::DEFAULT);
    let pattern = Pattern::parse(trimmed, CaseMatching::Ignore, Normalization::Smart);
    let mut buf = Vec::new();
    let mut scored: Vec<(u32, &'a MergedChannel)> = channels
        .iter()
        .filter_map(|ch| {
            buf.clear();
            let hay = Utf32Str::new(&ch.display_name, &mut buf);
            pattern.score(hay, &mut matcher).map(|score| (score, ch))
        })
        .collect();
    scored.sort_by_key(|a| std::cmp::Reverse(a.0));
    scored.into_iter().take(limit).map(|(_, ch)| ch).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merges_duplicate_quality_feeds_and_ranks_best_first() {
        let raw = vec![
            LiveTvChannel {
                id: "1".into(),
                name: "BR| ESPN HD".into(),
                group: Some("Sports".into()),
                ..Default::default()
            },
            LiveTvChannel {
                id: "2".into(),
                name: "BR| ESPN ⁴ᴷ 60fps".into(),
                group: Some("Sports".into()),
                ..Default::default()
            },
            LiveTvChannel {
                id: "3".into(),
                name: "UK| Sky Sports Main Event FHD".into(),
                group: Some("Sports".into()),
                ..Default::default()
            },
        ];

        let merged = merge_channels(&raw);
        assert_eq!(merged.len(), 2);
        let espn = merged.iter().find(|c| c.display_name == "ESPN").unwrap();
        assert_eq!(espn.feeds.len(), 2);
        assert_eq!(espn.feeds[0].channel_id, "2");
        assert_eq!(espn.feeds[1].channel_id, "1");

        let hits = fuzzy_filter_channels(&merged, "sky main", 5);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].display_name, "Sky Sports Main Event");
    }
}
