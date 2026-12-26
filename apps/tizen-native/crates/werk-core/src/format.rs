//! How titles read on cards and the hero, as `web/src/lib/format.ts` writes them.

use crate::jellyfin::{Item, ItemExt};

const TICKS_PER_MS: i64 = 10_000;

pub fn ticks_to_ms(ticks: Option<i64>) -> i64 {
    ticks.unwrap_or(0) / TICKS_PER_MS
}

/// Strips raw Unicode emojis (pictographics, flags, variation selectors, ZWJ)
/// from server-provided catalog/row/item titles so Samsung TVs never render
/// missing-glyph tofu boxes (`□`).
pub fn strip_emojis(raw: &str) -> String {
    let is_emoji = |c: char| -> bool {
        let u = c as u32;
        matches!(
            u,
            0x200D
                | 0x20E3
                | 0xFE0E..=0xFE0F
                | 0x2300..=0x23FF
                | 0x2600..=0x27BF
                | 0x2B00..=0x2BFF
                | 0x1F000..=0x1FAFF
        )
    };
    let mut out = String::with_capacity(raw.len());
    let mut prev_space = true;
    for ch in raw.chars() {
        if is_emoji(ch) || ch.is_whitespace() {
            if !prev_space {
                out.push(' ');
                prev_space = true;
            }
        } else {
            out.push(ch);
            prev_space = false;
        }
    }
    let trimmed = out.trim();
    if trimmed.is_empty() {
        raw.trim().to_owned()
    } else {
        trimmed.to_owned()
    }
}

pub fn title(item: &Item) -> String {
    let series = item
        .is("Episode")
        .then_some(item.series_name.as_deref())
        .flatten();
    let raw = series
        .filter(|s| !s.is_empty())
        .or(item.name.as_deref())
        .unwrap_or_default();
    strip_emojis(raw)
}

pub fn episode_code(season: Option<i64>, episode: Option<i64>) -> Option<String> {
    match (season, episode) {
        (Some(s), Some(e)) => Some(format!("S{s}E{e}")),
        (None, Some(e)) => Some(format!("E{e}")),
        _ => None,
    }
}

/// The line under a card's title.
pub fn subtitle(item: &Item) -> String {
    if item.is("Program") {
        let at = item
            .start_date
            .as_deref()
            .and_then(|d| d.parse::<jiff::Timestamp>().ok())
            .map(|t| {
                let local = t.to_zoned(jiff::tz::TimeZone::system());
                local.strftime("%H:%M").to_string()
            });
        return [item.channel_name.clone(), at]
            .into_iter()
            .flatten()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" · ");
    }
    if item.is("Episode") {
        let code = episode_code(item.parent_index_number, item.index_number);
        return [code, item.name.clone()]
            .into_iter()
            .flatten()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" · ");
    }
    item.production_year
        .map(|y| y.to_string())
        .unwrap_or_default()
}

/// Such as `45m`, `1h 15m` or `2h`.
pub fn duration(ms: i64) -> String {
    let minutes = (ms as f64 / 60_000.0).round() as i64;
    match (minutes, minutes / 60, minutes % 60) {
        (..=0, ..) => String::new(),
        (_, 0, m) => format!("{m}m"),
        (_, h, 0) => format!("{h}h"),
        (_, h, m) => format!("{h}h {m}m"),
    }
}

/// How far into a title playback stopped, 0 to 100.
pub fn progress(item: &Item) -> Option<f64> {
    let data = item.user_data.as_ref()?;
    if let Some(pct) = data.played_percentage.filter(|p| *p > 0.0) {
        return Some(pct.min(100.0));
    }
    let position = data.playback_position_ticks.filter(|p| *p > 0)?;
    let total = item.run_time_ticks.filter(|t| *t > 0)?;
    Some((position as f64 / total as f64 * 100.0).min(100.0))
}

pub fn remaining_ms(item: &Item) -> i64 {
    let total = ticks_to_ms(item.run_time_ticks);
    let position = ticks_to_ms(
        item.user_data
            .as_ref()
            .and_then(|d| d.playback_position_ticks),
    );
    (total - position).max(0)
}

#[derive(Debug, Clone, PartialEq)]
pub struct Score {
    pub source: String,
    pub value: f64,
    pub scale: f64,
}

/// The item's scores, else the community and critic ratings any server sends.
pub fn scores(item: &Item) -> Vec<Score> {
    let listed = &item.extras().ratings;
    if !listed.is_empty() {
        return listed
            .iter()
            .filter_map(|s| {
                Some(Score {
                    source: s.source.clone()?,
                    value: s.value?,
                    scale: s.scale?,
                })
            })
            .collect();
    }
    let community = item
        .community_rating
        .filter(|r| *r != 0.0)
        .map(|value| Score {
            source: "community".into(),
            value,
            scale: 10.0,
        });
    let critic = item.critic_rating.filter(|r| *r != 0.0).map(|value| Score {
        source: "tomatoes".into(),
        value,
        scale: 100.0,
    });
    community.into_iter().chain(critic).collect()
}

impl Score {
    /// The text beside its icon, on the source's own scale.
    /// The site's logo, as the web app draws it beside the score.
    pub fn icon(&self) -> &'static str {
        // Rotten Tomatoes' line between fresh and rotten.
        let fresh = self.scale > 0.0 && self.value / self.scale >= 0.6;
        match self.source.as_str() {
            "imdb" => "score-imdb",
            "tomatoes" if fresh => "score-tomato",
            "tomatoes" => "score-tomato-rotten",
            "tomatoesAudience" if fresh => "score-popcorn",
            "tomatoesAudience" => "score-popcorn-spilled",
            "metacritic" => "score-metacritic",
            "letterboxd" => "score-letterboxd",
            "rogerebert" => "score-ebert",
            "trakt" => "score-trakt",
            "tmdb" => "score-tmdb",
            "mal" => "score-mal",
            _ => "star",
        }
    }

    pub fn text(&self) -> String {
        let share = if self.scale > 0.0 {
            self.value / self.scale
        } else {
            0.0
        };
        match self.source.as_str() {
            "tomatoes" | "tomatoesAudience" | "trakt" | "tmdb" => {
                format!("{}%", (share * 100.0).round())
            }
            "metacritic" => format!("{}", (share * 100.0).round()),
            "letterboxd" => format!("{:.1}", share * 5.0),
            "rogerebert" => {
                let halves = (share * 8.0).round() as usize;
                format!(
                    "{}{}",
                    "★".repeat(halves / 2),
                    if halves % 2 == 1 { "½" } else { "" }
                )
            }
            _ => format!("{:.1}", share * 10.0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_durations_like_the_web() {
        assert_eq!(duration(45 * 60_000), "45m");
        assert_eq!(duration(75 * 60_000), "1h 15m");
        assert_eq!(duration(120 * 60_000), "2h");
        assert_eq!(duration(10_000), "");
    }

    #[test]
    fn an_episode_reads_as_its_show_with_its_code() {
        let item = Item {
            kind: Some("Episode".into()),
            name: Some("Pilot".into()),
            series_name: Some("Severance".into()),
            parent_index_number: Some(1),
            index_number: Some(2),
            ..Item::default()
        };
        assert_eq!(title(&item), "Severance");
        assert_eq!(subtitle(&item), "S1E2 · Pilot");
    }

    #[test]
    fn progress_falls_back_to_the_position() {
        let item = Item {
            run_time_ticks: Some(1000),
            user_data: Some(crate::jellyfin::UserData {
                playback_position_ticks: Some(250),
                ..Default::default()
            }),
            ..Item::default()
        };
        assert_eq!(progress(&item), Some(25.0));
    }
}
