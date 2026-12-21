use crate::sports::{Competition, SportKey};

/// Static definition of a competition matching `packages/core/src/sports/catalog.ts`.
#[derive(Debug, Clone, Copy)]
pub struct CompetitionSpec {
    pub key: &'static str,
    pub sport: SportKey,
    pub league: &'static str,
    pub name: &'static str,
    pub espn_soccer_logo: Option<u32>,
    pub espn_league_logo: Option<&'static str>,
}

impl CompetitionSpec {
    pub fn to_competition(self) -> Competition {
        let (logo, logo_dark) = if let Some(id) = self.espn_soccer_logo {
            (
                Some(format!(
                    "https://a.espncdn.com/i/leaguelogos/soccer/500/{id}.png"
                )),
                Some(format!(
                    "https://a.espncdn.com/i/leaguelogos/soccer/500-dark/{id}.png"
                )),
            )
        } else if let Some(slug) = self.espn_league_logo {
            (
                Some(format!(
                    "https://a.espncdn.com/i/teamlogos/leagues/500/{slug}.png"
                )),
                None,
            )
        } else {
            (None, None)
        };
        Competition {
            key: self.key.to_owned(),
            sport: self.sport,
            league: self.league.to_owned(),
            name: self.name.to_owned(),
            logo,
            logo_dark,
        }
    }
}

/// All 30 canonical Werk competitions (exact order from `packages/core/src/sports/catalog.ts`).
pub const COMPETITIONS: &[CompetitionSpec] = &[
    CompetitionSpec {
        key: "soccer/eng.1",
        sport: SportKey::Soccer,
        league: "eng.1",
        name: "Premier League",
        espn_soccer_logo: Some(23),
        espn_league_logo: None,
    },
    CompetitionSpec {
        key: "soccer/uefa.champions",
        sport: SportKey::Soccer,
        league: "uefa.champions",
        name: "Champions League",
        espn_soccer_logo: Some(2),
        espn_league_logo: None,
    },
    CompetitionSpec {
        key: "soccer/esp.1",
        sport: SportKey::Soccer,
        league: "esp.1",
        name: "La Liga",
        espn_soccer_logo: Some(15),
        espn_league_logo: None,
    },
    CompetitionSpec {
        key: "soccer/ita.1",
        sport: SportKey::Soccer,
        league: "ita.1",
        name: "Serie A",
        espn_soccer_logo: Some(12),
        espn_league_logo: None,
    },
    CompetitionSpec {
        key: "soccer/ger.1",
        sport: SportKey::Soccer,
        league: "ger.1",
        name: "Bundesliga",
        espn_soccer_logo: Some(10),
        espn_league_logo: None,
    },
    CompetitionSpec {
        key: "soccer/fra.1",
        sport: SportKey::Soccer,
        league: "fra.1",
        name: "Ligue 1",
        espn_soccer_logo: Some(9),
        espn_league_logo: None,
    },
    CompetitionSpec {
        key: "soccer/bra.1",
        sport: SportKey::Soccer,
        league: "bra.1",
        name: "Brasileirão",
        espn_soccer_logo: Some(85),
        espn_league_logo: None,
    },
    CompetitionSpec {
        key: "soccer/conmebol.libertadores",
        sport: SportKey::Soccer,
        league: "conmebol.libertadores",
        name: "Libertadores",
        espn_soccer_logo: Some(58),
        espn_league_logo: None,
    },
    CompetitionSpec {
        key: "basketball/nba",
        sport: SportKey::Basketball,
        league: "nba",
        name: "NBA",
        espn_soccer_logo: None,
        espn_league_logo: Some("nba"),
    },
    CompetitionSpec {
        key: "racing/f1",
        sport: SportKey::Racing,
        league: "f1",
        name: "Formula 1",
        espn_soccer_logo: None,
        espn_league_logo: Some("f1"),
    },
    CompetitionSpec {
        key: "mma/ufc",
        sport: SportKey::Mma,
        league: "ufc",
        name: "UFC",
        espn_soccer_logo: None,
        espn_league_logo: Some("ufc"),
    },
    CompetitionSpec {
        key: "soccer/uefa.europa",
        sport: SportKey::Soccer,
        league: "uefa.europa",
        name: "Europa League",
        espn_soccer_logo: Some(2310),
        espn_league_logo: None,
    },
    CompetitionSpec {
        key: "soccer/uefa.europa.conf",
        sport: SportKey::Soccer,
        league: "uefa.europa.conf",
        name: "Conference League",
        espn_soccer_logo: Some(20296),
        espn_league_logo: None,
    },
    CompetitionSpec {
        key: "soccer/eng.fa",
        sport: SportKey::Soccer,
        league: "eng.fa",
        name: "FA Cup",
        espn_soccer_logo: Some(40),
        espn_league_logo: None,
    },
    CompetitionSpec {
        key: "soccer/eng.league_cup",
        sport: SportKey::Soccer,
        league: "eng.league_cup",
        name: "League Cup",
        espn_soccer_logo: Some(41),
        espn_league_logo: None,
    },
    CompetitionSpec {
        key: "soccer/esp.copa_del_rey",
        sport: SportKey::Soccer,
        league: "esp.copa_del_rey",
        name: "Copa del Rey",
        espn_soccer_logo: Some(80),
        espn_league_logo: None,
    },
    CompetitionSpec {
        key: "soccer/bra.copa_do_brazil",
        sport: SportKey::Soccer,
        league: "bra.copa_do_brazil",
        name: "Copa do Brasil",
        espn_soccer_logo: Some(528),
        espn_league_logo: None,
    },
    CompetitionSpec {
        key: "soccer/por.1",
        sport: SportKey::Soccer,
        league: "por.1",
        name: "Liga Portugal",
        espn_soccer_logo: Some(14),
        espn_league_logo: None,
    },
    CompetitionSpec {
        key: "soccer/ned.1",
        sport: SportKey::Soccer,
        league: "ned.1",
        name: "Eredivisie",
        espn_soccer_logo: Some(11),
        espn_league_logo: None,
    },
    CompetitionSpec {
        key: "soccer/arg.1",
        sport: SportKey::Soccer,
        league: "arg.1",
        name: "Liga Argentina",
        espn_soccer_logo: Some(745),
        espn_league_logo: None,
    },
    CompetitionSpec {
        key: "soccer/usa.1",
        sport: SportKey::Soccer,
        league: "usa.1",
        name: "MLS",
        espn_soccer_logo: Some(19),
        espn_league_logo: None,
    },
    CompetitionSpec {
        key: "soccer/mex.1",
        sport: SportKey::Soccer,
        league: "mex.1",
        name: "Liga MX",
        espn_soccer_logo: Some(22),
        espn_league_logo: None,
    },
    CompetitionSpec {
        key: "soccer/fifa.world",
        sport: SportKey::Soccer,
        league: "fifa.world",
        name: "World Cup",
        espn_soccer_logo: Some(4),
        espn_league_logo: None,
    },
    CompetitionSpec {
        key: "soccer/uefa.euro",
        sport: SportKey::Soccer,
        league: "uefa.euro",
        name: "Euro",
        espn_soccer_logo: Some(74),
        espn_league_logo: None,
    },
    CompetitionSpec {
        key: "soccer/conmebol.america",
        sport: SportKey::Soccer,
        league: "conmebol.america",
        name: "Copa América",
        espn_soccer_logo: Some(83),
        espn_league_logo: None,
    },
    CompetitionSpec {
        key: "football/nfl",
        sport: SportKey::Football,
        league: "nfl",
        name: "NFL",
        espn_soccer_logo: None,
        espn_league_logo: Some("nfl"),
    },
    CompetitionSpec {
        key: "hockey/nhl",
        sport: SportKey::Hockey,
        league: "nhl",
        name: "NHL",
        espn_soccer_logo: None,
        espn_league_logo: Some("nhl"),
    },
    CompetitionSpec {
        key: "baseball/mlb",
        sport: SportKey::Baseball,
        league: "mlb",
        name: "MLB",
        espn_soccer_logo: None,
        espn_league_logo: Some("mlb"),
    },
    CompetitionSpec {
        key: "tennis/atp",
        sport: SportKey::Tennis,
        league: "atp",
        name: "ATP Tour",
        espn_soccer_logo: None,
        espn_league_logo: None,
    },
    CompetitionSpec {
        key: "tennis/wta",
        sport: SportKey::Tennis,
        league: "wta",
        name: "WTA Tour",
        espn_soccer_logo: None,
        espn_league_logo: None,
    },
];

/// First 11 competitions enabled by default.
pub const DEFAULT_COMPETITIONS: &[&str] = &[
    "soccer/eng.1",
    "soccer/uefa.champions",
    "soccer/esp.1",
    "soccer/ita.1",
    "soccer/ger.1",
    "soccer/fra.1",
    "soccer/bra.1",
    "soccer/conmebol.libertadores",
    "basketball/nba",
    "racing/f1",
    "mma/ufc",
];

pub fn competition(key: &str) -> Option<Competition> {
    COMPETITIONS
        .iter()
        .find(|c| c.key == key)
        .map(|spec| spec.to_competition())
}

/// Regional broadcaster map matching `packages/core/src/sports/broadcasters.ts`.
pub fn regional_broadcasters(competition_key: &str, region: &str) -> &'static [&'static str] {
    match (competition_key, region) {
        ("soccer/eng.1", "BR") => &["espn", "disney"],
        ("soccer/eng.1", "UK") => &[
            "sky sports premier league",
            "sky sports main event",
            "sky sports football",
            "tnt sports",
        ],
        ("soccer/eng.1", "MENA") => &["bein sports"],
        ("soccer/eng.1", "US") => &["nbc sports", "usa network", "peacock"],
        ("soccer/eng.1", "EU") => &["dazn", "canal", "sky sport premier league", "movistar"],

        ("soccer/uefa.champions", "BR") => &["tnt sports", "sbt", "space", "max"],
        ("soccer/uefa.champions", "UK") => &["tnt sports"],
        ("soccer/uefa.champions", "MENA") => &["bein sports"],
        ("soccer/uefa.champions", "US") => &["cbs sports", "paramount"],
        ("soccer/uefa.champions", "EU") => &[
            "sky sport",
            "movistar liga de campeones",
            "canal",
            "dazn",
            "prime video",
        ],

        ("soccer/esp.1", "BR") => &["espn", "disney"],
        ("soccer/esp.1", "UK") => &["premier sports", "itv"],
        ("soccer/esp.1", "MENA") => &["bein sports"],
        ("soccer/esp.1", "US") => &["espn"],
        ("soccer/esp.1", "EU") => &["movistar la liga", "dazn la liga", "dazn"],

        ("soccer/ita.1", "BR") => &["espn", "disney", "cazetv"],
        ("soccer/ita.1", "UK") => &["tnt sports"],
        ("soccer/ita.1", "MENA") => &["abu dhabi sports", "ssc"],
        ("soccer/ita.1", "US") => &["cbs sports", "paramount"],
        ("soccer/ita.1", "EU") => &["dazn", "sky sport calcio", "sky sport"],

        ("soccer/ger.1", "BR") => &["cazetv", "sportv", "goat"],
        ("soccer/ger.1", "UK") => &["sky sports"],
        ("soccer/ger.1", "MENA") => &["bein sports"],
        ("soccer/ger.1", "US") => &["espn"],
        ("soccer/ger.1", "EU") => &["sky sport bundesliga", "dazn"],

        ("soccer/fra.1", "BR") => &["cazetv", "espn"],
        ("soccer/fra.1", "UK") => &["ligue 1"],
        ("soccer/fra.1", "MENA") => &["bein sports"],
        ("soccer/fra.1", "US") => &["bein sports"],
        ("soccer/fra.1", "EU") => &["ligue 1", "dazn", "canal"],

        ("soccer/bra.1", "BR") => &["premiere", "sportv", "globo", "cazetv", "record", "amazon"],
        ("soccer/bra.copa_do_brazil", "BR") => &["sportv", "premiere", "globo", "amazon"],
        ("soccer/conmebol.libertadores", "BR") => &["espn", "globo", "disney", "paramount"],
        ("soccer/conmebol.libertadores", "US") => &["bein sports"],
        ("soccer/conmebol.libertadores", "EU") => &["dazn"],

        ("basketball/nba", "BR") => &["espn", "prime video", "sportv"],
        ("basketball/nba", "UK") => &["tnt sports", "sky sports"],
        ("basketball/nba", "MENA") => &["bein sports"],
        ("basketball/nba", "US") => &["espn", "abc", "nbc sports", "nba tv", "prime video"],

        ("racing/f1", "BR") => &["globo", "sportv", "bandsports", "band"],
        ("racing/f1", "UK") => &["sky sports f1"],
        ("racing/f1", "MENA") => &["bein sports"],
        ("racing/f1", "US") => &["espn", "apple tv"],
        ("racing/f1", "EU") => &["dazn f1", "sky sport f1", "canal"],

        ("mma/ufc", "BR") => &["combate", "ufc fight pass"],
        ("mma/ufc", "UK") => &["tnt sports"],
        ("mma/ufc", "MENA") => &["starzplay"],
        ("mma/ufc", "US") => &["espn", "paramount", "ufc"],
        _ => &[],
    }
}

pub const ALL_REGIONS: &[&str] = &["BR", "UK", "US", "EU", "MENA"];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_has_30_competitions_and_11_defaults() {
        assert_eq!(COMPETITIONS.len(), 30);
        assert_eq!(DEFAULT_COMPETITIONS.len(), 11);
        assert_eq!(competition("soccer/bra.1").unwrap().name, "Brasileirão");
    }
}
