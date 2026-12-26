//! ESPN's public answers read into the shapes Werk's server gives:
//! `packages/core/src/sports/espn.ts` in the web app. They are undocumented,
//! so every field is read as possibly missing.

use serde_json::{Value, json};

/// A league to ask about: `sport/league`, as ESPN names them.
#[derive(Debug, Clone)]
pub struct League {
    pub sport: String,
    pub league: String,
    pub name: String,
    logo: Option<u32>,
}

impl League {
    pub fn key(&self) -> String {
        format!("{}/{}", self.sport, self.league)
    }

    pub fn json(&self) -> Value {
        let base = "https://a.espncdn.com/i";
        let (logo, dark) = match (self.sport.as_str(), self.logo) {
            ("soccer", Some(n)) => (
                Some(format!("{base}/leaguelogos/soccer/500/{n}.png")),
                Some(format!("{base}/leaguelogos/soccer/500-dark/{n}.png")),
            ),
            ("basketball" | "racing" | "mma" | "football" | "hockey" | "baseball", _) => (
                Some(format!("{base}/teamlogos/leagues/500/{}.png", self.league)),
                None,
            ),
            _ => (None, None),
        };
        json!({ "key": self.key(), "sport": self.sport, "league": self.league,
            "name": self.name, "logo": logo, "logoDark": dark })
    }
}

/// Every competition offered, with ESPN's number for a soccer league's mark.
const COMPETITIONS: [(&str, &str, &str, u32); 33] = [
    ("soccer", "eng.1", "Premier League", 23),
    ("soccer", "uefa.champions", "Champions League", 2),
    ("soccer", "esp.1", "La Liga", 15),
    ("soccer", "ita.1", "Serie A", 12),
    ("soccer", "ger.1", "Bundesliga", 10),
    ("soccer", "fra.1", "Ligue 1", 9),
    ("soccer", "bra.1", "Brasileirão", 85),
    ("soccer", "conmebol.libertadores", "Libertadores", 58),
    ("basketball", "nba", "NBA", 0),
    ("racing", "f1", "Formula 1", 0),
    ("mma", "ufc", "UFC", 0),
    ("soccer", "uefa.europa", "Europa League", 2310),
    ("soccer", "uefa.europa.conf", "Conference League", 20296),
    ("soccer", "eng.fa", "FA Cup", 40),
    ("soccer", "eng.league_cup", "League Cup", 41),
    ("soccer", "esp.copa_del_rey", "Copa del Rey", 80),
    ("soccer", "bra.copa_do_brazil", "Copa do Brasil", 528),
    ("soccer", "por.1", "Liga Portugal", 14),
    ("soccer", "ned.1", "Eredivisie", 11),
    ("soccer", "arg.1", "Liga Argentina", 745),
    ("soccer", "usa.1", "MLS", 19),
    ("soccer", "mex.1", "Liga MX", 22),
    ("soccer", "fifa.world", "World Cup", 4),
    ("soccer", "uefa.euro", "Euro", 74),
    ("soccer", "conmebol.america", "Copa América", 83),
    ("rugby", "270559", "Six Nations", 0),
    ("rugby", "270557", "Top 14", 0),
    ("rugby", "267979", "Premiership Rugby", 0),
    ("football", "nfl", "NFL", 0),
    ("hockey", "nhl", "NHL", 0),
    ("baseball", "mlb", "MLB", 0),
    ("tennis", "atp", "ATP Tour", 0),
    ("tennis", "wta", "WTA Tour", 0),
];

/// The competitions shown when none were picked.
const DEFAULTS: usize = 11;

fn listed((sport, league, name, logo): (&str, &str, &str, u32)) -> League {
    League {
        sport: sport.into(),
        league: league.into(),
        name: name.into(),
        logo: (logo > 0).then_some(logo),
    }
}

pub fn catalog() -> Value {
    let all: Vec<League> = COMPETITIONS.into_iter().map(listed).collect();
    json!({
        "competitions": all.iter().map(League::json).collect::<Vec<_>>(),
        "defaults": default_keys(),
    })
}

pub fn default_keys() -> Vec<String> {
    let first = COMPETITIONS.into_iter().take(DEFAULTS);
    first.map(|c| listed(c).key()).collect()
}

/// The league a key names. A club's schedule names competitions the list lacks.
pub fn league(key: &str) -> Option<League> {
    let found = COMPETITIONS
        .into_iter()
        .map(listed)
        .find(|c| c.key() == key);
    if found.is_some() {
        return found;
    }
    let (sport, league) = key.split_once('/')?;
    let plain = !league.is_empty()
        && league
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c));
    (plain && COMPETITIONS.iter().any(|c| c.0 == sport)).then(|| League {
        sport: sport.into(),
        league: league.into(),
        name: league.into(),
        logo: None,
    })
}

fn list(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}

fn text(v: &Value) -> Option<String> {
    match v {
        Value::String(s) if !s.is_empty() => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

fn number(v: &Value) -> Option<f64> {
    let n = match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) if !s.is_empty() => s.trim().parse().ok(),
        _ => None,
    };
    n.filter(|n| n.is_finite())
}

fn whole(v: &Value) -> Option<u32> {
    number(v)
        .filter(|n| *n >= 0.0 && n.fract() == 0.0)
        .map(|n| n as u32)
}

fn hex(v: &Value) -> Option<String> {
    let s = v.as_str()?;
    (s.len() == 6 && s.chars().all(|c| c.is_ascii_hexdigit())).then(|| format!("#{s}"))
}

fn flag(v: &Value) -> bool {
    v.as_bool() == Some(true)
}

pub fn status_of(status: &Value) -> &'static str {
    let kind = &status["type"];
    let name = kind["name"].as_str().unwrap_or_default();
    let has = |words: &[&str]| words.iter().any(|w| name.contains(w));
    if has(&["POSTPONED", "SUSPENDED", "DELAYED"]) {
        "postponed"
    } else if has(&["CANCEL", "ABANDONED", "FORFEIT"]) {
        "cancelled"
    } else if has(&["HALFTIME"]) {
        "halftime"
    } else {
        match kind["state"].as_str() {
            Some("in") => "live",
            Some("post") => "finished",
            _ => "scheduled",
        }
    }
}

pub fn team_of(t: &Value, form: &Value) -> Value {
    let name = text(&t["displayName"])
        .or_else(|| text(&t["name"]))
        .unwrap_or_default();
    let letters: Vec<String> = form
        .as_str()
        .unwrap_or_default()
        .to_uppercase()
        .chars()
        .filter(|c| "WDL".contains(*c))
        .map(String::from)
        .collect();
    let last = &letters[letters.len().saturating_sub(5)..];
    json!({
        "id": text(&t["id"]).unwrap_or_default(),
        "shortName": text(&t["shortDisplayName"]).unwrap_or_else(|| name.clone()),
        "abbr": text(&t["abbreviation"])
            .unwrap_or_else(|| name.chars().take(3).collect::<String>().to_uppercase()),
        "name": name,
        "logo": text(&t["logo"]).or_else(|| text(&t["logos"][0]["href"])),
        "color": hex(&t["color"]),
        "altColor": hex(&t["alternateColor"]),
        "form": last,
    })
}

fn score_of(v: &Value) -> Option<String> {
    if v.is_object() {
        text(&v["displayValue"]).or_else(|| text(&v["value"]))
    } else {
        text(v)
    }
}

fn entrants_of(competitors: &[Value]) -> Vec<Value> {
    let mut all: Vec<(u32, Value)> = competitors
        .iter()
        .enumerate()
        .filter_map(|(i, c)| {
            let name = text(&c["athlete"]["displayName"])
                .or_else(|| text(&c["team"]["displayName"]))
                .or_else(|| text(&c["roster"]["displayName"]))?;
            let order = whole(&c["order"]).unwrap_or(i as u32 + 1);
            let winner = flag(&c["winner"]).then_some(true);
            let v = json!({ "name": name, "flag": text(&c["athlete"]["flag"]["href"]),
                "order": order, "winner": winner });
            Some((order, v))
        })
        .collect();
    all.sort_by_key(|(order, _)| *order);
    all.into_iter().map(|(_, v)| v).collect()
}

fn fixture_of(c: &League, event: &Value, comp: &Value, id: &str) -> Value {
    let competitors = list(&comp["competitors"]);
    let side = |which: &str| {
        competitors
            .iter()
            .find(|x| x["homeAway"].as_str() == Some(which))
    };
    let (home, away) = (side("home"), side("away"));
    let versus = home
        .filter(|h| !h["team"].is_null())
        .zip(away.filter(|a| !a["team"].is_null()));
    let status = if comp["status"].is_null() {
        &event["status"]
    } else {
        &comp["status"]
    };
    let state = status_of(status);
    let started = matches!(state, "live" | "halftime" | "finished");
    let mut broadcasts: Vec<String> = Vec::new();
    let mut show = |name: Option<String>| {
        if let Some(name) = name
            && !broadcasts.contains(&name)
        {
            broadcasts.push(name);
        }
    };
    for b in list(&comp["broadcasts"]) {
        list(&b["names"]).iter().for_each(|n| show(text(n)));
        show(text(&b["media"]["shortName"]));
    }
    for b in list(&comp["geoBroadcasts"]) {
        show(text(&b["media"]["shortName"]));
    }
    let goals: Vec<Value> = list(&comp["details"])
        .iter()
        .filter(|d| flag(&d["scoringPlay"]) && !flag(&d["shootout"]))
        .filter_map(|d| {
            let (home, _) = versus?;
            let side = if text(&d["team"]["id"]) == text(&home["team"]["id"]) {
                "home"
            } else {
                "away"
            };
            let note = if flag(&d["ownGoal"]) {
                Some("own-goal")
            } else {
                flag(&d["penaltyKick"]).then_some("penalty")
            };
            let player = text(&d["athletesInvolved"][0]["shortName"])
                .or_else(|| text(&d["participants"][0]["athlete"]["shortName"]))
                .unwrap_or_default();
            Some(json!({ "side": side, "player": player,
                "minute": text(&d["clock"]["displayValue"]).unwrap_or_default(), "note": note }))
        })
        .collect();
    let teams = versus.map(|(h, a)| {
        (
            team_of(&h["team"], &h["form"]),
            team_of(&a["team"], &a["form"]),
        )
    });
    let title = match &teams {
        Some((h, a)) => format!(
            "{} v {}",
            h["name"].as_str().unwrap_or_default(),
            a["name"].as_str().unwrap_or_default()
        ),
        None => text(&event["name"]).unwrap_or_default(),
    };
    let score = |s: Option<&Value>| {
        s.filter(|_| versus.is_some() && started)
            .and_then(|x| score_of(&x["score"]))
    };
    let won = |s: Option<&Value>| s.is_some_and(|x| flag(&x["winner"]));
    let winner = if won(home) {
        Some("home")
    } else {
        won(away).then_some("away")
    };
    let venue = &comp["venue"];
    json!({
        "id": id,
        "eventId": text(&event["id"]).unwrap_or_else(|| id.to_owned()),
        "competition": c.key(),
        "start": text(&comp["date"]).or_else(|| text(&event["date"])).unwrap_or_default(),
        "status": state,
        "statusText": text(&status["type"]["shortDetail"]).unwrap_or_default(),
        "clock": if state == "live" { text(&status["displayClock"]) } else { None },
        "title": title,
        "subtitle": if teams.is_some() { None } else { text(&comp["type"]["abbreviation"]) },
        "home": teams.as_ref().map(|t| &t.0),
        "away": teams.as_ref().map(|t| &t.1),
        "homeScore": score(home),
        "awayScore": score(away),
        "winner": winner,
        "venue": text(&venue["fullName"]).or_else(|| text(&event["circuit"]["fullName"])),
        "city": text(&venue["address"]["city"]),
        "broadcasts": broadcasts,
        "goals": goals,
        "entrants": match teams {
            Some(_) => Vec::new(),
            None => entrants_of(competitors).into_iter().take(3).collect(),
        },
    })
}

fn start(f: &Value) -> &str {
    f["start"].as_str().unwrap_or_default()
}

pub fn scoreboard(c: &League, data: &Value) -> Vec<Value> {
    let mut out = Vec::new();
    for event in list(&data["events"]) {
        let comps = list(&event["competitions"]);
        let Some(id) = text(&event["id"]) else {
            continue;
        };
        match c.sport.as_str() {
            // A race weekend is several sessions; a fight card is one evening.
            "racing" => out.extend(comps.iter().enumerate().map(|(i, comp)| {
                let session = text(&comp["id"]).unwrap_or_else(|| i.to_string());
                fixture_of(c, event, comp, &format!("{id}-{session}"))
            })),
            "mma" => {
                let mut main = comps.last().cloned().unwrap_or_else(|| json!({}));
                main["date"] = event["date"].clone();
                if !event["status"].is_null() {
                    main["status"] = event["status"].clone();
                }
                let mut fixture = fixture_of(c, event, &main, &id);
                if let Some(name) = text(&event["name"]) {
                    fixture["title"] = name.into();
                }
                fixture["subtitle"] = Value::Null;
                out.push(fixture);
            }
            "tennis" => {
                let comp = json!({ "date": event["date"], "status": event["status"] });
                out.push(fixture_of(c, event, &comp, &id));
            }
            _ => out.extend(comps.first().map(|comp| fixture_of(c, event, comp, &id))),
        }
    }
    out.sort_by(|a, b| start(a).cmp(start(b)));
    out
}

/// A team's schedule spans competitions, so each event names its own.
pub fn schedule(c: &League, data: &Value) -> Vec<Value> {
    list(&data["events"])
        .iter()
        .filter_map(|event| {
            let comp = event["competitions"].get(0)?;
            let id = text(&event["id"])?;
            let mut own = c.clone();
            if let Some(slug) = text(&event["league"]["slug"]) {
                own.league = slug;
            }
            Some(fixture_of(&own, event, comp, &id))
        })
        .collect()
}

/// What a key event is, by the words ESPN describes it with.
fn kind_of(name: &str) -> Option<&'static str> {
    let has = |w: &str| name.contains(w);
    let after = |first: &str, then: &[&str]| {
        name.find(first)
            .is_some_and(|at| then.iter().any(|w| name[at + first.len()..].contains(w)))
    };
    Some(if has("own goal") || has("own-goal") || has("owngoal") {
        "own_goal"
    } else if after("penalty", &["missed", "saved"]) {
        "penalty_missed"
    } else if after("penalty", &["goal", "scored"]) {
        "penalty_goal"
    } else if has("goal") {
        "goal"
    } else if (has("second") && has("yellow")) || (has("yellow") && has("red")) {
        "second_yellow"
    } else if has("red") && has("card") {
        "red_card"
    } else if has("yellow") {
        "yellow_card"
    } else if has("substitution") {
        "substitution"
    } else if has("var") {
        "var"
    } else if has("halftime") || has("half time") || has("half-time") {
        "halftime"
    } else if has("fulltime")
        || has("full time")
        || has("full-time")
        || has("final")
        || (has("end") && has("regular"))
    {
        "fulltime"
    } else if has("kickoff") {
        "kickoff"
    } else {
        return None;
    })
}

pub fn summary(c: &League, event_id: &str, root: &Value) -> Option<Value> {
    let comp = root["header"]["competitions"].get(0)?;
    let competitors = list(&comp["competitors"]);
    let home_id = competitors
        .iter()
        .find(|x| x["homeAway"].as_str() == Some("home"))
        .and_then(|x| text(&x["team"]["id"]));
    let side_of = |team: &Value| {
        if text(team) == home_id {
            "home"
        } else {
            "away"
        }
    };
    let info = &root["gameInfo"];
    let with_form: Vec<Value> = competitors
        .iter()
        .map(|x| {
            let mut x = x.clone();
            if x["form"].is_null() {
                let own = list(&root["boxscore"]["form"])
                    .iter()
                    .find(|f| text(&f["team"]["id"]) == text(&x["team"]["id"]));
                let results: String = own
                    .map(|f| list(&f["events"]))
                    .unwrap_or_default()
                    .iter()
                    .filter_map(|e| e["gameResult"].as_str())
                    .collect();
                x["form"] = results.into();
            }
            x
        })
        .collect();
    let mut whole_match = comp.clone();
    whole_match["venue"] = info["venue"].clone();
    whole_match["competitors"] = with_form.into();
    if whole_match["broadcasts"].is_null() {
        whole_match["broadcasts"] = root["broadcasts"].clone();
    }
    let header = json!({ "id": event_id, "date": comp["date"] });
    let mut fixture = fixture_of(c, &header, &whole_match, event_id);

    let events: Vec<Value> = list(&root["keyEvents"])
        .iter()
        .filter_map(|e| {
            let said = |k: &str| e["type"][k].as_str().unwrap_or_default();
            let mut kind = kind_of(&format!("{} {}", said("type"), said("text")).to_lowercase())?;
            if kind != "own_goal" && kind != "penalty_goal" && flag(&e["scoringPlay"]) {
                kind = "goal";
            }
            let players: Vec<String> = list(&e["participants"])
                .iter()
                .filter_map(|p| text(&p["athlete"]["displayName"]))
                .collect();
            Some(json!({ "kind": kind,
                "minute": text(&e["clock"]["displayValue"]).unwrap_or_default(),
                "side": text(&e["team"]["id"]).map(|_| side_of(&e["team"]["id"])),
                "players": players, "text": text(&e["shortText"]) }))
        })
        .collect();
    if list(&fixture["goals"]).is_empty() {
        let goals: Vec<Value> = events
            .iter()
            .filter(|e| !e["side"].is_null())
            .filter_map(|e| {
                let note = match e["kind"].as_str()? {
                    "goal" => None,
                    "own_goal" => Some("own-goal"),
                    "penalty_goal" => Some("penalty"),
                    _ => return None,
                };
                Some(json!({ "side": e["side"],
                    "player": e["players"][0].as_str().unwrap_or_default(),
                    "minute": e["minute"], "note": note }))
            })
            .collect();
        fixture["goals"] = goals.into();
    }

    let teams = list(&root["boxscore"]["teams"]);
    let stats_of = |side: &str| {
        teams
            .iter()
            .find(|t| match t["homeAway"].as_str() {
                Some(own) => own == side,
                None => side_of(&t["team"]["id"]) == side,
            })
            .map(|t| list(&t["statistics"]))
            .unwrap_or_default()
    };
    let away = stats_of("away");
    let stats: Vec<Value> = stats_of("home")
        .iter()
        .filter_map(|home| {
            let name = text(&home["name"])?;
            let other = away
                .iter()
                .find(|s| text(&s["name"]).as_ref() == Some(&name))?;
            let h = text(&home["displayValue"])?;
            let a = text(&other["displayValue"])?;
            let value = |s: &str| number(&Value::from(s.replacen('%', "", 1)));
            let (hv, av) = (value(&h)?, value(&a)?);
            (hv != 0.0 || av != 0.0).then(|| {
                json!({ "key": name, "label": text(&home["label"]).unwrap_or_else(|| name.clone()),
                    "homeValue": hv, "awayValue": av, "homeDisplay": h, "awayDisplay": a })
            })
        })
        .collect();

    let lineups: Vec<Value> = list(&root["rosters"])
        .iter()
        .filter(|r| !list(&r["roster"]).is_empty())
        .map(|r| {
            let players: Vec<Value> = list(&r["roster"])
                .iter()
                .map(|p| {
                    let athlete = &p["athlete"];
                    json!({ "id": text(&athlete["id"]).unwrap_or_default(),
                        "name": text(&athlete["shortName"])
                            .or_else(|| text(&athlete["displayName"]))
                            .unwrap_or_default(),
                        "jersey": text(&p["jersey"]),
                        "position": text(&p["position"]["abbreviation"]),
                        "formationPlace": whole(&p["formationPlace"]).filter(|n| *n > 0),
                        "starter": flag(&p["starter"]), "subbedIn": flag(&p["subbedIn"]),
                        "subbedOut": flag(&p["subbedOut"]) })
                })
                .collect();
            let side = if r["homeAway"] == "away" {
                "away"
            } else {
                "home"
            };
            json!({ "side": side, "formation": text(&r["formation"]), "players": players })
        })
        .collect();

    Some(
        json!({ "fixture": fixture, "events": events, "stats": stats, "lineups": lineups,
        "bouts": [], "attendance": whole(&info["attendance"]).filter(|n| *n > 0) }),
    )
}

/// A fight card's or race's detail, from its scoreboard entry.
pub fn bouts(data: &Value, event_id: &str) -> Vec<Value> {
    let event = list(&data["events"])
        .iter()
        .find(|e| text(&e["id"]).as_deref() == Some(event_id));
    let comps = event.map(|e| list(&e["competitions"])).unwrap_or_default();
    comps
        .iter()
        .rev()
        .map(|comp| {
            let fighters: Vec<Value> = entrants_of(list(&comp["competitors"]))
                .into_iter()
                .take(10)
                .collect();
            json!({ "label": text(&comp["type"]["abbreviation"]).unwrap_or_default(),
                "status": status_of(&comp["status"]), "fighters": fighters })
        })
        .collect()
}

pub fn standings(data: &Value) -> Vec<Value> {
    fn visit(node: &Value, groups: &mut Vec<Value>) {
        let entries = list(&node["standings"]["entries"]);
        if !entries.is_empty() {
            let mut rows: Vec<(u32, Value)> = entries
                .iter()
                .enumerate()
                .map(|(i, entry)| {
                    let stat = |name: &str| {
                        list(&entry["stats"])
                            .iter()
                            .find(|s| s["name"].as_str() == Some(name))
                            .unwrap_or(&Value::Null)
                    };
                    let value = |name: &str| whole(&stat(name)["value"]);
                    let rank = value("rank")
                        .filter(|r| *r > 0)
                        .or_else(|| value("playoffSeed").filter(|r| *r > 0))
                        .unwrap_or(i as u32 + 1);
                    let note = &entry["note"];
                    let zone = text(&note["color"]).map(|color| {
                        json!({ "label": text(&note["description"]).unwrap_or_default(),
                            "colorHex": color })
                    });
                    let row = json!({ "rank": rank,
                        "team": team_of(&entry["team"], &Value::Null),
                        "played": value("gamesPlayed"), "wins": value("wins"),
                        "draws": value("ties"), "losses": value("losses"),
                        "goalsFor": value("pointsFor"), "goalsAgainst": value("pointsAgainst"),
                        "difference": text(&stat("pointDifferential")["displayValue"]),
                        "points": value("points"),
                        "percent": text(&stat("winPercent")["displayValue"]),
                        "zone": zone });
                    (rank, row)
                })
                .collect();
            rows.sort_by_key(|(rank, _)| *rank);
            let rows: Vec<Value> = rows.into_iter().map(|(_, row)| row).collect();
            groups.push(json!({ "name": text(&node["name"]).unwrap_or_default(), "rows": rows }));
        }
        list(&node["children"])
            .iter()
            .for_each(|c| visit(c, groups));
    }
    let mut groups = Vec::new();
    visit(data, &mut groups);
    groups
}

pub fn teams(data: &Value) -> Vec<Value> {
    list(&data["sports"][0]["leagues"][0]["teams"])
        .iter()
        .map(|t| team_of(&t["team"], &Value::Null))
        .filter(|t| t["id"] != "")
        .collect()
}
