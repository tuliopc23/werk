use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::sports::Fixture;
use crate::sports::catalog::{ALL_REGIONS, regional_broadcasters};

#[derive(Debug, Clone)]
pub struct Channel {
    pub id: String,
    pub name: String,
    pub group: Option<String>,
    pub favourite: bool,
}

#[derive(Debug, Clone)]
pub struct GuideEntry {
    pub channel_id: String,
    pub title: String,
    pub start_ms: i64,
    pub end_ms: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StreamSource {
    Guide,
    Event,
    Broadcaster,
    Search,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MinQuality {
    #[serde(rename = "4K")]
    Uhd4k,
    #[serde(rename = "FHD")]
    Fhd,
    #[serde(rename = "HD")]
    Hd,
    #[serde(rename = "ANY")]
    Any,
}

impl MinQuality {
    const fn min_rank(self) -> u32 {
        match self {
            Self::Any => 0,
            Self::Hd => 60,
            Self::Fhd => 75,
            Self::Uhd4k => 88,
        }
    }
}

#[derive(Debug, Clone)]
pub struct MatchOptions {
    pub languages: Vec<String>,
    pub regions: Vec<String>,
    pub use_broadcasters: bool,
    pub min_quality: MinQuality,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MatchedStream {
    pub channel_id: String,
    pub channel_name: String,
    pub raw_name: String,
    pub badge: Option<String>,
    pub language: Option<String>,
    pub quality_badges: Vec<String>,
    pub quality_rank: u32,
    pub source: StreamSource,
    pub programme: Option<String>,
    pub confidence: u32,
}

#[derive(Debug, Clone)]
pub struct ParsedChannel {
    pub text: String,
    pub clean: String,
    pub badge: Option<String>,
    pub region: Option<String>,
    pub language: Option<String>,
    pub badges: Vec<String>,
    pub rank: u32,
    pub quality: Option<&'static str>,
}

/// Normalises channel/team text: expands IPTV superscripts, folds common diacritics,
/// lowercases, and collapses non-alphanumerics to single spaces.
pub fn normalize(text: &str) -> String {
    let mut expanded = String::with_capacity(text.len() + 8);
    let mut in_sup = false;
    for ch in text.chars() {
        let sup = match ch {
            '⁰' => Some('0'),
            '⁴' => Some('4'),
            '⁵' => Some('5'),
            '⁶' => Some('6'),
            '⁸' => Some('8'),
            'ᴬ' => Some('a'),
            'ᴰ' => Some('d'),
            'ᴴ' => Some('h'),
            'ᴷ' => Some('k'),
            'ᴿ' => Some('r'),
            'ᵁ' => Some('u'),
            'ᵂ' => Some('w'),
            'ᶠ' => Some('f'),
            'ˢ' => Some('s'),
            _ => None,
        };
        if let Some(c) = sup {
            if !in_sup {
                expanded.push(' ');
                in_sup = true;
            }
            expanded.push(c);
        } else {
            if in_sup {
                expanded.push(' ');
                in_sup = false;
            }
            expanded.push(fold_diacritic(ch));
        }
    }

    let mut out = String::with_capacity(expanded.len());
    let mut prev_space = true;
    for ch in expanded.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_space = false;
        } else if !prev_space {
            out.push(' ');
            prev_space = true;
        }
    }
    out.trim().to_owned()
}

fn fold_diacritic(ch: char) -> char {
    match ch {
        'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' | 'Á' | 'À' | 'Â' | 'Ã' | 'Ä' | 'Å' => 'a',
        'é' | 'è' | 'ê' | 'ë' | 'É' | 'È' | 'Ê' | 'Ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' | 'Í' | 'Ì' | 'Î' | 'Ï' => 'i',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' | 'ø' | 'Ó' | 'Ò' | 'Ô' | 'Õ' | 'Ö' | 'Ø' => 'o',
        'ú' | 'ù' | 'û' | 'ü' | 'Ú' | 'Ù' | 'Û' | 'Ü' => 'u',
        'ç' | 'Ç' => 'c',
        'ñ' | 'Ñ' => 'n',
        'ý' | 'ÿ' | 'Ý' => 'y',
        other => other,
    }
}

fn has_word_seq(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return false;
    }
    let padded_hay = format!(" {haystack} ");
    let padded_ndl = format!(" {needle} ");
    padded_hay.contains(&padded_ndl)
}

const NOISE_WORDS: &[&str] = &[
    "fc", "afc", "cf", "sc", "ac", "as", "ca", "cd", "ec", "se", "sv", "club", "clube", "de", "the",
];

fn aliases_for(name: &str) -> &'static [&'static str] {
    match name {
        "manchester united" => &["man united", "man utd"],
        "manchester city" => &["man city"],
        "tottenham hotspur" => &["tottenham", "spurs"],
        "wolverhampton wanderers" => &["wolves"],
        "nottingham forest" => &["nottm forest"],
        "newcastle united" => &["newcastle"],
        "west ham united" => &["west ham"],
        "brighton hove albion" => &["brighton"],
        "paris saint germain" => &["psg", "paris sg"],
        "olympique marseille" => &["marseille", "om"],
        "olympique lyonnais" => &["lyon"],
        "internazionale" => &["inter milan", "inter"],
        "ac milan" => &["milan"],
        "atletico madrid" => &["atletico de madrid", "atl madrid"],
        "athletic club" => &["athletic bilbao"],
        "barcelona" => &["barca"],
        "bayern munich" => &["bayern", "bayern munchen"],
        "borussia dortmund" => &["dortmund", "bvb"],
        "borussia monchengladbach" => &["gladbach", "monchengladbach"],
        "bayer leverkusen" => &["leverkusen"],
        "sporting cp" => &["sporting lisbon"],
        "atletico mg" => &["atletico mineiro", "galo"],
        "athletico pr" => &["athletico paranaense"],
        "red bull bragantino" => &["bragantino"],
        "sao paulo" => &["spfc"],
        "vasco da gama" => &["vasco"],
        _ => &[],
    }
}

pub fn team_tokens(names: &[Option<&str>]) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    let mut push_unique = |s: String| {
        if s.len() >= 3 && seen.insert(s.clone()) {
            out.push(s);
        }
    };

    for name in names.iter().flatten() {
        let full = normalize(name);
        let bare: String = full
            .split_whitespace()
            .filter(|w| !NOISE_WORDS.contains(w))
            .collect::<Vec<_>>()
            .join(" ");
        for val in [full, bare] {
            for alias in aliases_for(&val) {
                push_unique((*alias).to_owned());
            }
            push_unique(val);
        }
    }
    out
}

const KNOWN_PREFIXES: &[&str] = &[
    "UK", "US", "AR", "BR", "PT", "ES", "MX", "FR", "DE", "IT", "NL", "PL", "TR", "AU", "CA",
    "LATAM", "S8", "LC",
];

fn region_language(region: &str) -> Option<&'static str> {
    match region {
        "br" | "pt" => Some("pt"),
        "uk" | "us" | "au" | "ca" => Some("en"),
        "es" | "mx" | "latam" => Some("es"),
        "fr" => Some("fr"),
        "de" => Some("de"),
        "it" => Some("it"),
        "nl" => Some("nl"),
        "pl" => Some("pl"),
        "tr" => Some("tr"),
        _ => None,
    }
}

fn strip_region_prefix(raw: &str) -> (Option<String>, &str) {
    let trimmed = raw.trim_start();
    let after_open = trimmed
        .strip_prefix('|')
        .or_else(|| trimmed.strip_prefix('['))
        .or_else(|| trimmed.strip_prefix('('))
        .unwrap_or(trimmed)
        .trim_start();

    for &pfx in KNOWN_PREFIXES {
        if after_open.len() > pfx.len() && after_open[..pfx.len()].eq_ignore_ascii_case(pfx) {
            let rest = &after_open[pfx.len()..];
            let sep_trimmed = rest.trim_start();
            let first = sep_trimmed.chars().next();
            if matches!(first, Some(']' | ')' | '|' | ':' | '-' | '–')) {
                let cleaned = sep_trimmed.trim_start_matches([']', ')', '|', ':', '-', '–', ' ']);
                return (Some(pfx.to_ascii_lowercase()), cleaned);
            }
        }
    }
    (None, raw)
}

/// Parses IPTV channel region prefix, quality tier, FPS/codec badges, and clean display name.
pub fn read_channel(name: &str) -> ParsedChannel {
    let (region, rest) = strip_region_prefix(name);
    let text = normalize(rest);
    let tokens: Vec<&str> = text.split_whitespace().collect();

    let (quality, mut rank) = if tokens.contains(&"8k") {
        (Some("8K"), 95)
    } else if tokens
        .iter()
        .any(|t| matches!(*t, "4k" | "uhd" | "2160" | "2160p"))
    {
        (Some("4K"), 90)
    } else if tokens
        .iter()
        .any(|t| matches!(*t, "fhd" | "1080" | "1080p"))
    {
        (Some("FHD"), 80)
    } else if tokens.iter().any(|t| matches!(*t, "hd" | "720" | "720p")) {
        (Some("HD"), 65)
    } else if tokens.contains(&"sd") {
        (Some("SD"), 40)
    } else if tokens.contains(&"lq") {
        (Some("LQ"), 25)
    } else {
        (None, 55)
    };

    let mut badges = Vec::new();
    if let Some(q) = quality {
        badges.push(q.to_owned());
    }
    if tokens.contains(&"50fps")
        || tokens.contains(&"60fps")
        || text.contains("50 fps")
        || text.contains("60 fps")
    {
        rank += 5;
        badges.push("50fps".to_owned());
    }
    if tokens.contains(&"raw") {
        rank += 3;
        badges.push("RAW".to_owned());
    } else if tokens.contains(&"hevc") {
        rank += 3;
        badges.push("HEVC".to_owned());
    }

    let clean_words: Vec<&str> = rest
        .split_whitespace()
        .filter(|w| {
            let low = normalize(w);
            !matches!(
                low.as_str(),
                "8k" | "4k"
                    | "uhd"
                    | "fhd"
                    | "hd"
                    | "sd"
                    | "lq"
                    | "hevc"
                    | "raw"
                    | "h265"
                    | "50fps"
                    | "60fps"
                    | ""
            )
        })
        .collect();
    let clean = clean_words
        .join(" ")
        .trim_end_matches([' ', '|', ':', '-', '–'])
        .to_owned();

    let badge = region.as_ref().map(|r| r.to_ascii_uppercase());
    let language = region
        .as_deref()
        .and_then(region_language)
        .map(str::to_owned);

    ParsedChannel {
        text,
        clean: if clean.is_empty() {
            name.to_owned()
        } else {
            clean
        },
        badge,
        region,
        language,
        badges,
        rank,
        quality,
    }
}

const BEFORE_MS: i64 = 30 * 60_000;
const AFTER_MS: i64 = 150 * 60_000;

/// 4-signal Sports-to-IPTV matcher matching `packages/core/src/sports/matcher.ts`:
/// 1. EPG Guide match (92)
/// 2. Event channel match (88/80/72)
/// 3. Searched channel match (82)
/// 4. Official / regional broadcaster match (74/62)
pub fn match_channels(
    fixture: &Fixture,
    competition_name: &str,
    channels: &[Channel],
    guide: &[GuideEntry],
    searched: &HashSet<String>,
    options: &MatchOptions,
) -> Vec<MatchedStream> {
    let kickoff_ms = fixture
        .start
        .parse::<jiff::Timestamp>()
        .map(|ts| ts.as_millisecond())
        .unwrap_or(0);

    let home = fixture
        .home
        .as_ref()
        .map(|t| team_tokens(&[Some(t.name.as_str()), Some(t.short_name.as_str())]))
        .unwrap_or_default();
    let away = fixture
        .away
        .as_ref()
        .map(|t| team_tokens(&[Some(t.name.as_str()), Some(t.short_name.as_str())]))
        .unwrap_or_default();
    let versus = !home.is_empty() && !away.is_empty();

    let event_names: Vec<String> = if versus {
        Vec::new()
    } else {
        [normalize(&fixture.title), normalize(competition_name)]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect()
    };

    let matches_both = |text: &str| -> bool {
        if versus {
            home.iter().any(|t| has_word_seq(text, t)) && away.iter().any(|t| has_word_seq(text, t))
        } else {
            event_names.iter().any(|n| has_word_seq(text, n))
        }
    };

    let mut in_guide: HashMap<&str, &str> = HashMap::new();
    for entry in guide {
        if entry.end_ms <= kickoff_ms - BEFORE_MS || entry.start_ms >= kickoff_ms + AFTER_MS {
            continue;
        }
        if matches_both(&normalize(&entry.title)) {
            in_guide
                .entry(entry.channel_id.as_str())
                .or_insert(entry.title.as_str());
        }
    }

    let official: Vec<String> = fixture
        .broadcasts
        .iter()
        .map(|b| normalize(b))
        .filter(|n| n.len() > 2)
        .collect();

    let regions_to_check: Vec<String> = if options.regions.is_empty() {
        ALL_REGIONS.iter().map(|r| (*r).to_owned()).collect()
    } else {
        options
            .regions
            .iter()
            .map(|r| r.to_ascii_uppercase())
            .collect()
    };
    let mapped: Vec<&'static str> = regions_to_check
        .iter()
        .flat_map(|r| {
            regional_broadcasters(&fixture.competition, r)
                .iter()
                .copied()
        })
        .collect();

    let comp_norm = normalize(competition_name);
    let mut out = Vec::new();

    for channel in channels {
        let read = read_channel(&channel.name);
        let all = normalize(&format!(
            "{} {}",
            channel.name,
            channel.group.as_deref().unwrap_or("")
        ));

        let programme = in_guide.get(channel.id.as_str()).copied();
        let (base, source) = if programme.is_some() {
            (92.0, StreamSource::Guide)
        } else if matches_both(&read.text) {
            (if versus { 88.0 } else { 80.0 }, StreamSource::Event)
        } else if versus
            && (has_word_seq(&read.text, "vs")
                || has_word_seq(&read.text, "v")
                || has_word_seq(&read.text, "x"))
            && has_word_seq(&all, &comp_norm)
            && home
                .iter()
                .chain(away.iter())
                .any(|t| has_word_seq(&read.text, t))
        {
            (72.0, StreamSource::Event)
        } else if searched.contains(&channel.id) {
            (82.0, StreamSource::Search)
        } else if options.use_broadcasters {
            if official.iter().any(|n| has_word_seq(&read.text, n)) {
                (74.0, StreamSource::Broadcaster)
            } else if mapped.iter().any(|n| has_word_seq(&read.text, n)) {
                (62.0, StreamSource::Broadcaster)
            } else {
                continue;
            }
        } else {
            continue;
        };

        let low = matches!(read.quality, Some("SD" | "LQ"));
        let lang_bonus = if read
            .language
            .as_ref()
            .is_some_and(|l| options.languages.iter().any(|wl| wl == l))
        {
            8.0
        } else {
            0.0
        };
        let region_bonus = if read
            .region
            .as_ref()
            .is_some_and(|r| options.regions.iter().any(|wr| wr.eq_ignore_ascii_case(r)))
        {
            5.0
        } else {
            0.0
        };
        let fav_bonus = if channel.favourite { 6.0 } else { 0.0 };
        let low_penalty = if low { 6.0 } else { 0.0 };

        let score =
            base + lang_bonus + region_bonus + (read.rank as f64 / 20.0) + fav_bonus - low_penalty;
        let confidence = score.round().clamp(0.0, 100.0) as u32;
        if confidence < 55 {
            continue;
        }
        if source == StreamSource::Broadcaster && read.rank < options.min_quality.min_rank() {
            continue;
        }

        out.push(MatchedStream {
            channel_id: channel.id.clone(),
            channel_name: read.clean,
            raw_name: channel.name.clone(),
            badge: read.badge,
            language: read.language,
            quality_badges: read.badges,
            quality_rank: read.rank,
            source,
            programme: programme.map(str::to_owned),
            confidence,
        });
    }

    out.sort_by(|a, b| {
        b.confidence
            .cmp(&a.confidence)
            .then_with(|| b.quality_rank.cmp(&a.quality_rank))
            .then_with(|| a.channel_name.cmp(&b.channel_name))
    });
    out.truncate(40);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sports::{MatchStatus, Team};

    #[test]
    fn matches_epg_event_and_broadcaster_signals_in_confidence_order() {
        let fixture = Fixture {
            id: "f1".into(),
            event_id: "e1".into(),
            competition: "soccer/eng.1".into(),
            start: "2026-12-20T15:00:00Z".into(),
            status: MatchStatus::Live,
            status_text: "LIVE".into(),
            clock: Some("42'".into()),
            title: "Arsenal vs Manchester City".into(),
            subtitle: None,
            home: Some(Team {
                id: "1".into(),
                name: "Arsenal FC".into(),
                short_name: "Arsenal".into(),
                abbr: "ARS".into(),
                ..Default::default()
            }),
            away: Some(Team {
                id: "2".into(),
                name: "Manchester City".into(),
                short_name: "Man City".into(),
                abbr: "MCI".into(),
                ..Default::default()
            }),
            home_score: Some("1".into()),
            away_score: Some("1".into()),
            winner: None,
            venue: None,
            city: None,
            broadcasts: vec!["ESPN".into()],
            goals: vec![],
            entrants: vec![],
        };

        let channels = vec![
            Channel {
                id: "ch-epg".into(),
                name: "BR| ESPN ⁴ᴷ 60fps".into(),
                group: Some("Sports".into()),
                favourite: true,
            },
            Channel {
                id: "ch-event".into(),
                name: "UK: Arsenal vs Man City FHD".into(),
                group: Some("Events".into()),
                favourite: false,
            },
            Channel {
                id: "ch-broadcaster".into(),
                name: "UK| Sky Sports Premier League HD".into(),
                group: Some("Sports".into()),
                favourite: false,
            },
        ];

        let kickoff = "2026-12-20T15:00:00Z"
            .parse::<jiff::Timestamp>()
            .unwrap()
            .as_millisecond();
        let guide = vec![GuideEntry {
            channel_id: "ch-epg".into(),
            title: "Premier League: Arsenal x Man City".into(),
            start_ms: kickoff,
            end_ms: kickoff + 120 * 60_000,
        }];

        let opts = MatchOptions {
            languages: vec!["pt".into(), "en".into()],
            regions: vec!["BR".into(), "UK".into()],
            use_broadcasters: true,
            min_quality: MinQuality::Hd,
        };

        let matched = match_channels(
            &fixture,
            "Premier League",
            &channels,
            &guide,
            &HashSet::new(),
            &opts,
        );
        assert_eq!(matched.len(), 3);
        assert_eq!(matched[0].channel_id, "ch-epg");
        assert_eq!(matched[0].source, StreamSource::Guide);
        assert_eq!(matched[1].channel_id, "ch-event");
        assert_eq!(matched[1].source, StreamSource::Event);
        assert_eq!(matched[2].channel_id, "ch-broadcaster");
        assert_eq!(matched[2].source, StreamSource::Broadcaster);
    }
}
