//! Which of the user's channels show a match:
//! `packages/core/src/sports/matcher.ts` and `broadcasters.ts` in the web app.

use std::collections::{HashMap, HashSet};

use serde_json::{Value, json};

#[derive(Debug, Clone, Default)]
pub struct Channel {
    pub id: String,
    pub name: String,
    pub group: String,
    pub favourite: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Programme {
    pub channel: String,
    pub title: String,
    pub start: i64,
    pub end: i64,
}

#[derive(Debug, Clone, Default)]
pub struct Options {
    pub languages: Vec<String>,
    pub regions: Vec<String>,
    pub broadcasters: bool,
    /// `4K`, `FHD`, `HD` or `ANY`.
    pub min_quality: String,
}

fn superscript(c: char) -> Option<char> {
    Some(match c {
        '⁰' => '0',
        '⁴' => '4',
        '⁵' => '5',
        '⁶' => '6',
        '⁸' => '8',
        'ᴷ' => 'k',
        'ᴴ' => 'h',
        'ᴰ' => 'd',
        'ᶠ' => 'f',
        'ᵁ' => 'u',
        'ˢ' => 's',
        'ᴿ' => 'r',
        'ᴬ' => 'a',
        'ᵂ' => 'w',
        _ => return None,
    })
}

/// The Latin letter under an accent, in either case.
fn plain(c: char) -> char {
    match c {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' => 'a',
        'ç' | 'ć' | 'č' => 'c',
        'ď' => 'd',
        'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ė' | 'ę' | 'ě' => 'e',
        'ğ' => 'g',
        'ì' | 'í' | 'î' | 'ï' | 'ī' | 'į' | 'ı' => 'i',
        'ñ' | 'ń' | 'ň' => 'n',
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ō' | 'ő' => 'o',
        'ř' => 'r',
        'ś' | 'š' | 'ş' | 'ș' => 's',
        'ť' | 'ţ' | 'ț' => 't',
        'ù' | 'ú' | 'û' | 'ü' | 'ū' | 'ů' | 'ű' => 'u',
        'ý' | 'ÿ' => 'y',
        'ź' | 'ż' | 'ž' => 'z',
        other => other,
    }
}

/// Lower-case Latin words and numbers, one space apart.
pub fn normalize(text: &str) -> String {
    let mut spaced = String::with_capacity(text.len());
    let mut raised = false;
    for c in text.chars() {
        let lifted = superscript(c);
        if lifted.is_some() != raised {
            spaced.push(' ');
            raised = lifted.is_some();
        }
        spaced.push(lifted.unwrap_or(c));
    }
    let folded: String = spaced
        .to_lowercase()
        .chars()
        .map(plain)
        .filter(|c| !('\u{300}'..='\u{36f}').contains(c))
        .map(|c| if c.is_ascii_alphanumeric() { c } else { ' ' })
        .collect();
    folded.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub(crate) fn has(haystack: &str, needle: &str) -> bool {
    !needle.is_empty() && format!(" {haystack} ").contains(&format!(" {needle} "))
}

const NOISE: [&str; 15] = [
    "fc", "afc", "cf", "sc", "ac", "as", "ca", "cd", "ec", "se", "sv", "club", "clube", "de", "the",
];

fn aliases(name: &str) -> &'static [&'static str] {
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

/// The ways a club is written in a channel's or programme's name.
pub fn team_tokens(names: &[&str]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut add = |token: String| {
        if !out.contains(&token) {
            out.push(token);
        }
    };
    for name in names.iter().filter(|n| !n.is_empty()) {
        let full = normalize(name);
        let bare: Vec<&str> = full.split(' ').filter(|w| !NOISE.contains(w)).collect();
        for value in [full.clone(), bare.join(" ")] {
            if value.len() >= 3 {
                add(value.clone());
            }
            aliases(&value).iter().for_each(|a| add((*a).to_owned()));
        }
    }
    out
}

const PREFIXES: [&str; 17] = [
    "latam", "uk", "us", "ar", "br", "pt", "es", "mx", "fr", "de", "it", "nl", "pl", "tr", "au",
    "ca", "s8",
];

fn language(region: &str) -> Option<&'static str> {
    Some(match region {
        "br" | "pt" => "pt",
        "uk" | "us" | "au" | "ca" => "en",
        "es" | "mx" | "latam" => "es",
        "fr" => "fr",
        "de" => "de",
        "it" => "it",
        "nl" => "nl",
        "pl" => "pl",
        "tr" => "tr",
        _ => return None,
    })
}

/// A leading region code set apart by punctuation: it, and the name after it.
fn prefix(name: &str) -> (Option<String>, &str) {
    let inner = name
        .trim_start()
        .trim_start_matches(['|', '[', '('])
        .trim_start();
    for code in PREFIXES.into_iter().chain(["lc"]) {
        let Some(head) = inner.get(..code.len()) else {
            continue;
        };
        if !head.eq_ignore_ascii_case(code) {
            continue;
        }
        let after = inner[code.len()..].trim_start();
        let marks = |c: char| "])|:-–".contains(c);
        if after.starts_with(marks) {
            return (
                Some(code.to_owned()),
                after.trim_start_matches(marks).trim_start(),
            );
        }
    }
    (None, name)
}

struct Read {
    text: String,
    clean: String,
    region: Option<String>,
    badges: Vec<&'static str>,
    rank: u32,
    quality: Option<&'static str>,
}

fn quality_word(w: &str) -> bool {
    matches!(
        w.to_lowercase().as_str(),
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
    )
}

fn read(name: &str) -> Read {
    let (region, rest) = prefix(name);
    let text = normalize(rest);
    let words: Vec<&str> = text.split(' ').collect();
    let any = |of: &[&str]| words.iter().any(|w| of.contains(w));
    let found = [
        (&["8k"][..], "8K", 95),
        (&["4k", "uhd", "2160", "2160p"], "4K", 90),
        (&["fhd", "1080", "1080p"], "FHD", 80),
        (&["hd", "720", "720p"], "HD", 65),
        (&["sd"], "SD", 40),
        (&["lq"], "LQ", 25),
    ]
    .into_iter()
    .find(|(of, _, _)| any(of));
    let quality = found.map(|f| f.1);
    let mut badges: Vec<&str> = quality.into_iter().collect();
    let mut rank = found.map_or(55, |f| f.2);
    let is_60 = any(&["60fps"]) || words.windows(2).any(|w| w[0] == "60" && w[1] == "fps");
    let is_50 = any(&["50fps"]) || words.windows(2).any(|w| w[0] == "50" && w[1] == "fps");
    if is_60 {
        rank += 5;
        badges.push("60fps");
    } else if is_50 {
        rank += 5;
        badges.push("50fps");
    }
    if any(&["hevc"]) {
        rank += 3;
        badges.push("HEVC");
    }
    if any(&["raw"]) {
        rank += 3;
        badges.push("RAW");
    }
    let clean: Vec<String> = rest
        .split_whitespace()
        .map(|w| {
            w.chars()
                .filter(|c| superscript(*c).is_none())
                .collect::<String>()
        })
        .filter(|w| !w.is_empty() && !quality_word(w.trim_matches(|c: char| !c.is_alphanumeric())))
        .collect();
    let clean = clean.join(" ");
    let clean = clean.trim_end_matches([' ', '|', ':', '-', '–']);
    Read {
        clean: if clean.is_empty() { name } else { clean }.to_owned(),
        text,
        region,
        badges,
        rank,
        quality,
    }
}

const SPORTY: [&str; 32] = [
    "sport", "sports", "espn", "sky", "bein", "dazn", "premiere", "sportv", "cazetv", "combate",
    "arena", "football", "futbol", "futebol", "soccer", "calcio", "f1", "formula", "nba", "ufc",
    "ppv", "event", "eventos", "match", "liga", "league", "canal", "movistar", "globo", "band",
    "tnt", "max",
];

/// Channels whose guide is worth reading for a match.
pub fn sporty(c: &Channel) -> bool {
    let text = normalize(&format!("{} {}", c.name, c.group));
    text.split(' ').any(|w| SPORTY.contains(&w))
}

fn regional(competition: &str) -> HashMap<&'static str, Vec<&'static str>> {
    const UK: &[&str] = &[
        "sky sports premier league",
        "sky sports main event",
        "sky sports football",
        "tnt sports",
    ];
    const MENA: &[&str] = &["bein sports"];
    let table: &[(&str, &[&str])] = match competition {
        "soccer/eng.1" => &[
            ("BR", &["espn", "disney"]),
            ("UK", UK),
            ("MENA", MENA),
            ("US", &["nbc sports", "usa network", "peacock"]),
            (
                "EU",
                &["dazn", "canal", "sky sport premier league", "movistar"],
            ),
        ],
        "soccer/uefa.champions" => &[
            ("BR", &["tnt sports", "sbt", "space", "max"]),
            ("UK", &["tnt sports"]),
            ("MENA", MENA),
            ("US", &["cbs sports", "paramount"]),
            (
                "EU",
                &[
                    "sky sport",
                    "movistar liga de campeones",
                    "canal",
                    "dazn",
                    "prime video",
                ],
            ),
        ],
        "soccer/esp.1" => &[
            ("BR", &["espn", "disney"]),
            ("UK", &["premier sports", "itv"]),
            ("MENA", MENA),
            ("US", &["espn"]),
            ("EU", &["movistar la liga", "dazn la liga", "dazn"]),
        ],
        "soccer/ita.1" => &[
            ("BR", &["espn", "disney", "cazetv"]),
            ("UK", &["tnt sports"]),
            ("MENA", &["abu dhabi sports", "ssc"]),
            ("US", &["cbs sports", "paramount"]),
            ("EU", &["dazn", "sky sport calcio", "sky sport"]),
        ],
        "soccer/ger.1" => &[
            ("BR", &["cazetv", "sportv", "goat"]),
            ("UK", &["sky sports"]),
            ("MENA", MENA),
            ("US", &["espn"]),
            ("EU", &["sky sport bundesliga", "dazn"]),
        ],
        "soccer/fra.1" => &[
            ("BR", &["cazetv", "espn"]),
            ("UK", &["ligue 1"]),
            ("MENA", MENA),
            ("US", &["bein sports"]),
            ("EU", &["ligue 1", "dazn", "canal"]),
        ],
        "soccer/bra.1" => &[(
            "BR",
            &["premiere", "sportv", "globo", "cazetv", "record", "amazon"],
        )],
        "soccer/bra.copa_do_brazil" => &[("BR", &["sportv", "premiere", "globo", "amazon"])],
        "soccer/conmebol.libertadores" => &[
            ("BR", &["espn", "globo", "disney", "paramount"]),
            ("US", &["bein sports"]),
            ("EU", &["dazn"]),
        ],
        "basketball/nba" => &[
            ("BR", &["espn", "prime video", "sportv"]),
            ("UK", &["tnt sports", "sky sports"]),
            ("MENA", MENA),
            (
                "US",
                &["espn", "abc", "nbc sports", "nba tv", "prime video"],
            ),
        ],
        "racing/f1" => &[
            ("BR", &["globo", "sportv", "bandsports", "band"]),
            ("UK", &["sky sports f1"]),
            ("MENA", MENA),
            ("US", &["espn", "apple tv"]),
            ("EU", &["dazn f1", "sky sport f1", "canal"]),
        ],
        "mma/ufc" => &[
            ("BR", &["combate", "ufc fight pass"]),
            ("UK", &["tnt sports"]),
            ("MENA", &["starzplay"]),
            ("US", &["espn", "paramount", "ufc"]),
        ],
        _ => &[],
    };
    table.iter().map(|(r, n)| (*r, n.to_vec())).collect()
}

const BEFORE: i64 = 30 * 60_000;
const AFTER: i64 = 150 * 60_000;

/// The channels showing `fixture`, likeliest first, as the server lists them.
pub fn channels_for(
    fixture: &Value,
    competition: &str,
    channels: &[Channel],
    guide: &[Programme],
    searched: &HashSet<String>,
    options: &Options,
) -> Vec<Value> {
    let said = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    let kickoff = said(&fixture["start"])
        .parse::<jiff::Timestamp>()
        .map_or(0, |t| t.as_millisecond());
    let club = |side: &str| {
        let team = &fixture[side];
        team_tokens(&[&said(&team["name"]), &said(&team["shortName"])])
    };
    let (home, away) = (club("home"), club("away"));
    let versus = !home.is_empty() && !away.is_empty();
    // Without two clubs, the event's own name and the competition's stand in.
    let names: Vec<String> = [said(&fixture["title"]), competition.to_owned()]
        .iter()
        .map(|n| normalize(n))
        .filter(|n| !versus && !n.is_empty())
        .collect();
    let both = |text: &str| {
        if versus {
            home.iter().any(|t| has(text, t)) && away.iter().any(|t| has(text, t))
        } else {
            names.iter().any(|n| has(text, n))
        }
    };
    let mut in_guide: HashMap<&str, &str> = HashMap::new();
    for p in guide {
        if p.end > kickoff - BEFORE && p.start < kickoff + AFTER && both(&normalize(&p.title)) {
            in_guide.entry(&p.channel).or_insert(&p.title);
        }
    }
    let official: Vec<String> = fixture["broadcasts"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(normalize)
        .filter(|n| n.len() > 2)
        .collect();
    let table = regional(&said(&fixture["competition"]));
    let mapped: Vec<&str> = if options.regions.is_empty() {
        table.values().flatten().copied().collect()
    } else {
        let picked = options.regions.iter();
        picked
            .filter_map(|r| table.get(r.to_uppercase().as_str()))
            .flatten()
            .copied()
            .collect()
    };
    let wanted = match options.min_quality.as_str() {
        "4K" => 88,
        "FHD" => 75,
        "HD" => 60,
        _ => 0,
    };
    let league = normalize(competition);

    let mut out: Vec<(u32, u32, String, Value)> = Vec::new();
    for channel in channels {
        let read = read(&channel.name);
        let all = normalize(&format!("{} {}", channel.name, channel.group));
        let programme = in_guide.get(channel.id.as_str()).copied();
        let one_club = || home.iter().chain(&away).any(|t| has(&read.text, t));
        let against = ["vs", "v", "x"].iter().any(|w| has(&read.text, w));
        let found = if programme.is_some() {
            Some((92.0, "guide"))
        } else if both(&read.text) {
            Some((if versus { 88.0 } else { 80.0 }, "event"))
        } else if versus && against && has(&all, &league) && one_club() {
            Some((72.0, "event"))
        } else if searched.contains(&channel.id) {
            Some((82.0, "search"))
        } else if options.broadcasters && official.iter().any(|n| has(&read.text, n)) {
            Some((74.0, "broadcaster"))
        } else if options.broadcasters && mapped.iter().any(|n| has(&read.text, n)) {
            Some((62.0, "broadcaster"))
        } else {
            None
        };
        let Some((base, source)) = found else {
            continue;
        };
        let tongue = read.region.as_deref().and_then(language);
        let spoken = tongue.is_some_and(|l| options.languages.iter().any(|o| o == l));
        let near = read
            .region
            .as_ref()
            .is_some_and(|r| options.regions.iter().any(|o| o.eq_ignore_ascii_case(r)));
        let low = matches!(read.quality, Some("SD" | "LQ"));
        let score: f64 = base
            + if spoken { 8.0 } else { 0.0 }
            + if near { 5.0 } else { 0.0 }
            + f64::from(read.rank) / 20.0
            + if channel.favourite { 6.0 } else { 0.0 }
            - if low { 6.0 } else { 0.0 };
        let confidence = score.clamp(0.0, 100.0).round() as u32;
        // A feed made for this match shows whatever its language or quality.
        if confidence < 55 || (source == "broadcaster" && read.rank < wanted) {
            continue;
        }
        let row = json!({ "channelId": channel.id, "channelName": read.clean,
            "rawName": channel.name, "badge": read.region.as_deref().map(str::to_uppercase),
            "language": tongue, "qualityBadges": read.badges, "qualityRank": read.rank,
            "source": source, "programme": programme, "confidence": confidence });
        out.push((confidence, read.rank, read.clean, row));
    }
    out.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then(b.1.cmp(&a.1))
            .then_with(|| a.2.to_lowercase().cmp(&b.2.to_lowercase()))
    });
    out.into_iter().take(40).map(|o| o.3).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn channel_names_are_read_as_the_web_reads_them() {
        assert_eq!(normalize("Atlético ᴴᴰ-São"), "atletico hd sao");
        let tokens = team_tokens(&["Manchester United", "FC Barcelona"]);
        for t in ["man utd", "barca", "barcelona"] {
            assert!(tokens.iter().any(|x| x == t), "{t}");
        }
        let found = read("[UK] Sky Sports 4K HEVC 50 FPS");
        assert_eq!(found.clean, "Sky Sports 50 FPS");
        assert_eq!(found.region.as_deref(), Some("uk"));
        assert_eq!(found.badges, ["4K", "50fps", "HEVC"]);
        assert_eq!(found.rank, 98);
        assert_eq!(read("Raw SD").badges, ["SD", "RAW"]);
        let sporty_one = Channel {
            name: "Canal 1".into(),
            ..Channel::default()
        };
        assert!(sporty(&sporty_one));
    }

    #[test]
    fn every_competition_with_rights_holders_finds_one_of_them() {
        for key in [
            "soccer/eng.1",
            "soccer/uefa.champions",
            "soccer/esp.1",
            "soccer/ita.1",
            "soccer/ger.1",
            "soccer/fra.1",
            "soccer/bra.1",
            "soccer/bra.copa_do_brazil",
            "soccer/conmebol.libertadores",
            "basketball/nba",
            "racing/f1",
            "mma/ufc",
        ] {
            let table = regional(key);
            let name = table.values().next().expect(key)[0];
            let channel = Channel {
                id: "1".into(),
                name: name.to_owned(),
                favourite: true,
                ..Channel::default()
            };
            let fixture = json!({ "competition": key, "title": "Grand Prix",
                "start": "2026-12-22T15:00:00Z" });
            let options = Options {
                broadcasters: true,
                ..Options::default()
            };
            let found = channels_for(&fixture, "Zzz", &[channel], &[], &HashSet::new(), &options);
            assert_eq!(found[0]["source"], "broadcaster", "{key}");
        }
    }
}
