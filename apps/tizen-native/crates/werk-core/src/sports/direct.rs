//! The sports calls answered on the TV, for a server without Werk's routes:
//! `lib/sports/data.ts` and `packages/core/src/sports/service.ts` in the web
//! app. ESPN is asked directly and the channels are matched here.

use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tokio::sync::Semaphore;
use tokio::task::JoinSet;

use super::espn::{self, League};
use super::matcher::{self, Channel, Options, Programme};
use crate::CoreError;
use crate::jellyfin::Client;

/// Where ESPN answers.
pub const ESPN: &str = "https://site.api.espn.com";
const ESPN_WEB: &str = "https://site.web.api.espn.com";

const DAY_MS: i64 = 86_400_000;
const KEPT: usize = 120;

type Kept = Mutex<HashMap<String, (Instant, Value)>>;

static KEEP: OnceLock<Kept> = OnceLock::new();

/// Clears the in-memory direct ESPN response cache (e.g. on sign-out or cache wipe).
pub fn clear_cache() {
    if let Some(keep) = KEEP.get() {
        keep.lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clear();
    }
}

/// What `ask` answered for `key` within `ttl` seconds, or for as long as it
/// fails.
async fn kept(
    key: String,
    ttl: u64,
    ask: impl Future<Output = Result<Value, CoreError>>,
) -> Result<Value, CoreError> {
    let keep = KEEP.get_or_init(Mutex::default);
    let lock = || {
        keep.lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    };
    let found = lock().get(&key).cloned();
    if let Some((at, value)) = &found
        && at.elapsed() < Duration::from_secs(ttl)
    {
        return Ok(value.clone());
    }
    match ask.await {
        Ok(value) => {
            let mut all = lock();
            if all.len() >= KEPT {
                let oldest = all.iter().min_by_key(|(_, v)| v.0).map(|(k, _)| k.clone());
                oldest.and_then(|k| all.remove(&k));
            }
            all.insert(key, (Instant::now(), value.clone()));
            Ok(value)
        }
        Err(error) => found.map(|f| f.1).ok_or(error),
    }
}

/// An ESPN address, six read at a time.
async fn read(http: reqwest::Client, url: String, ttl: u64) -> Result<Value, CoreError> {
    static TURNS: Semaphore = Semaphore::const_new(6);
    kept(url.clone(), ttl, async move {
        let _turn = TURNS.acquire().await;
        let answer = async {
            let response = http
                .get(&url)
                .timeout(Duration::from_secs(8))
                .send()
                .await?;
            response.error_for_status()?.bytes().await
        };
        match answer.await {
            Ok(body) => serde_json::from_slice(&body).map_err(CoreError::from),
            Err(e) => Err(CoreError::Connection(e.without_url().to_string())),
        }
    })
    .await
}

#[derive(Clone)]
struct Source {
    http: reqwest::Client,
    site: String,
    web: String,
}

impl Source {
    fn base(&self, c: &League) -> String {
        format!("{}/apis/site/v2/sports/{}/{}", self.site, c.sport, c.league)
    }

    async fn get(&self, url: String, ttl: u64) -> Result<Value, CoreError> {
        read(self.http.clone(), url, ttl).await
    }

    async fn scoreboard(&self, c: &League, dates: &str, ttl: u64) -> Result<Vec<Value>, CoreError> {
        let url = format!("{}/scoreboard?dates={dates}&limit=500", self.base(c));
        Ok(espn::scoreboard(c, &self.get(url, ttl).await?))
    }

    async fn month(&self, c: &League, month: &str) -> Result<Vec<Value>, CoreError> {
        let now = today();
        let ttl = if now.starts_with(month) { 30 } else { 600 };
        self.scoreboard(c, &month.replace('-', ""), ttl).await
    }

    async fn standings(&self, c: &League) -> Result<Vec<Value>, CoreError> {
        let url = format!(
            "{}/apis/v2/sports/{}/{}/standings?level=3",
            self.web, c.sport, c.league
        );
        Ok(espn::standings(&self.get(url, 900).await?))
    }

    /// The clubs from the table, then this month's matches, then ESPN's list.
    async fn teams(&self, c: &League) -> Result<Vec<Value>, CoreError> {
        let mut playing: Vec<Value> = self
            .standings(c)
            .await
            .unwrap_or_default()
            .iter()
            .flat_map(|g| g["rows"].as_array().into_iter().flatten())
            .map(|r| r["team"].clone())
            .collect();
        if playing.is_empty() {
            let month = today().get(..7).unwrap_or_default().to_owned();
            playing = self
                .month(c, &month)
                .await
                .unwrap_or_default()
                .into_iter()
                .flat_map(|f| [f["home"].clone(), f["away"].clone()])
                .filter(Value::is_object)
                .collect();
        }
        if playing.is_empty() {
            let url = format!("{}/teams?limit=100", self.base(c));
            return Ok(espn::teams(&self.get(url, 86_400).await?));
        }
        let mut seen = HashSet::new();
        playing.retain(|t| seen.insert(said(&t["id"])));
        playing.sort_by_key(|t| said(&t["name"]).to_lowercase());
        Ok(playing)
    }

    /// Fixtures around a day, live ones read often.
    async fn around(&self, c: &League, date: &str) -> Result<Vec<Value>, CoreError> {
        let at = noon(date);
        let near = (at - jiff::Timestamp::now().as_millisecond()).abs() < 2 * DAY_MS;
        let ttl = if near { 30 } else { 600 };
        // Leagues with games every day are too many to read by the month.
        let daily = matches!(c.sport.as_str(), "basketball" | "baseball" | "hockey");
        let by: &[i64] = if daily { &[-2, -1, 0, 1] } else { &[-5, 0, 1] };
        let mut spans: Vec<String> = Vec::new();
        for days in by {
            let day = day_at(at + days * DAY_MS).replace('-', "");
            let span = if daily {
                day
            } else {
                day.chars().take(6).collect()
            };
            if !spans.contains(&span) {
                spans.push(span);
            }
        }
        let mut found = Vec::new();
        for span in spans {
            found.extend(self.scoreboard(c, &span, ttl).await?);
        }
        let mut seen = HashSet::new();
        found.retain(|f| seen.insert(said(&f["id"])));
        Ok(found)
    }

    async fn hub(&self, keys: Vec<String>, date: String, tz: i64) -> Value {
        let keys = if keys.is_empty() {
            espn::default_keys()
        } else {
            keys
        };
        let mut reading = JoinSet::new();
        let mut partial = false;
        for (at, key) in keys.iter().take(30).enumerate() {
            let Some(league) = espn::league(key) else {
                partial = true;
                continue;
            };
            let (source, date) = (self.clone(), date.clone());
            reading.spawn(async move {
                let all = source.around(&league, &date).await;
                (at, league, all)
            });
        }
        let mut read = reading.join_all().await;
        read.sort_by_key(|r| r.0);
        let mut groups = Vec::new();
        let mut latest = Vec::new();
        let mut live = 0;
        for (_, league, all) in read {
            let Ok(all) = all else {
                partial = true;
                continue;
            };
            let on = |f: &Value| day_of(&said(&f["start"]), tz);
            latest.extend(
                all.iter()
                    .filter(|f| f["status"] == "finished" && on(f) < date)
                    .cloned(),
            );
            let fixtures: Vec<Value> = all.into_iter().filter(|f| on(f) == date).collect();
            live += fixtures
                .iter()
                .filter(|f| f["status"] == "live" || f["status"] == "halftime")
                .count();
            if !fixtures.is_empty() {
                groups.push(json!({ "competition": league.json(), "fixtures": fixtures }));
            }
        }
        latest.sort_by_key(|f| std::cmp::Reverse(said(&f["start"])));
        latest.truncate(12);
        json!({ "date": date, "groups": groups, "latest": latest, "live": live,
            "partial": partial })
    }

    async fn team(&self, c: &League, id: &str) -> Result<Value, CoreError> {
        let soccer = c.sport == "soccer";
        // A soccer club plays in many competitions, which `all` covers.
        let league = if soccer { "all" } else { &c.league };
        let url = format!(
            "{}/apis/site/v2/sports/{}/{league}/teams/{}/schedule",
            self.site,
            c.sport,
            url::form_urlencoded::byte_serialize(id.as_bytes()).collect::<String>(),
        );
        let past = self.get(url.clone(), 600).await?;
        let mut all = espn::schedule(c, &past);
        if soccer {
            all.extend(espn::schedule(
                c,
                &self.get(format!("{url}?fixture=true"), 600).await?,
            ));
        }
        let tables = self.standings(c).await.unwrap_or_default();
        let clubs = self.teams(c).await.unwrap_or_default();
        let mut seen = HashSet::new();
        all.retain(|f| seen.insert(said(&f["id"])));
        let rows: &[Value] = tables
            .iter()
            .filter_map(|g| g["rows"].as_array())
            .find(|rows| rows.iter().any(|r| r["team"]["id"] == id))
            .map_or(&[], Vec::as_slice);
        let nearby: Vec<&Value> = match rows.iter().position(|r| r["team"]["id"] == id) {
            Some(at) => {
                let from = at.saturating_sub(1).min(rows.len().saturating_sub(3));
                rows.iter().skip(from).take(3).collect()
            }
            None => Vec::new(),
        };
        let team = clubs
            .iter()
            .chain(all.iter().flat_map(|f| [&f["home"], &f["away"]]))
            .find(|t| t["id"] == id)
            .cloned()
            .unwrap_or_else(|| json!({ "id": id, "name": "", "shortName": "", "abbr": "" }));
        let mut upcoming: Vec<&Value> = all
            .iter()
            .filter(|f| f["status"] != "finished" && f["status"] != "cancelled")
            .collect();
        upcoming.sort_by_key(|f| said(&f["start"]));
        upcoming.truncate(10);
        let mut results: Vec<&Value> = all.iter().filter(|f| f["status"] == "finished").collect();
        results.sort_by_key(|f| std::cmp::Reverse(said(&f["start"])));
        results.truncate(8);
        Ok(
            json!({ "team": team, "upcoming": upcoming, "results": results,
            "standings": nearby }),
        )
    }

    async fn detail(&self, c: &League, event: &str, date: &str) -> Result<Value, CoreError> {
        let missing = || CoreError::NotFound("Match not found".into());
        if matches!(c.sport.as_str(), "racing" | "mma" | "tennis") {
            let date = if date.is_empty() {
                today()
            } else {
                date.to_owned()
            };
            let month: String = date.replace('-', "").chars().take(6).collect();
            let url = format!("{}/scoreboard?dates={month}&limit=500", self.base(c));
            let board = self.get(url, 30).await?;
            let card = event.split('-').next().unwrap_or(event);
            let fixtures = espn::scoreboard(c, &board);
            let fixture = fixtures
                .iter()
                .find(|f| f["id"] == event)
                .or_else(|| fixtures.iter().find(|f| f["eventId"] == card))
                .ok_or_else(missing)?;
            return Ok(
                json!({ "fixture": fixture, "events": [], "stats": [], "lineups": [],
                "bouts": espn::bouts(&board, card) }),
            );
        }
        let url = format!(
            "{}/summary?event={}",
            self.base(c),
            url::form_urlencoded::byte_serialize(event.as_bytes()).collect::<String>()
        );
        espn::summary(c, event, &self.get(url, 20).await?).ok_or_else(missing)
    }
}

fn said(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_owned()
}

fn day_at(ms: i64) -> String {
    jiff::Timestamp::from_millisecond(ms)
        .map(|t| t.to_zoned(jiff::tz::TimeZone::UTC).date().to_string())
        .unwrap_or_default()
}

fn today() -> String {
    day_at(jiff::Timestamp::now().as_millisecond())
}

fn noon(date: &str) -> i64 {
    format!("{date}T12:00:00Z")
        .parse::<jiff::Timestamp>()
        .map_or(0, |t| t.as_millisecond())
}

/// The day a time falls on, `tz` minutes behind UTC.
fn day_of(at: &str, tz: i64) -> String {
    at.parse::<jiff::Timestamp>()
        .map(|t| day_at(t.as_millisecond() - tz * 60_000))
        .unwrap_or_default()
}

fn split(list: &str) -> Vec<String> {
    let parts = list.split(',').map(str::trim);
    parts.filter(|p| !p.is_empty()).map(str::to_owned).collect()
}

const PAGE: usize = 500;
const MOST: usize = 5000;
const GUIDE_CHANNELS: usize = 600;

fn channel(item: &Value) -> Channel {
    let genres = item["Genres"].as_array().into_iter().flatten();
    Channel {
        id: said(&item["Id"]),
        name: said(&item["Name"]),
        group: genres
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join(" "),
        favourite: item["UserData"]["IsFavorite"] == true,
    }
}

/// The user's channels showing a match: the guide, channel names, a search and
/// who holds the rights.
async fn feeds(
    client: &Client,
    c: &League,
    fixture: &Value,
    options: &Options,
) -> Result<Vec<Value>, CoreError> {
    let user = client.user();
    let views: Value = client
        .fetch("/UserViews", &[("userId", user.clone())])
        .await?;
    let mut found = views["Items"].as_array().into_iter().flatten();
    if !found.any(|v| v["CollectionType"] == "livetv") {
        return Err(CoreError::NotFound("No Live TV".into()));
    }
    let at = format!("{}|{user}", client.base);
    let mut channels: Vec<Channel> = Vec::new();
    while channels.len() < MOST {
        let query = [
            ("userId", user.clone()),
            ("startIndex", channels.len().to_string()),
            ("limit", PAGE.to_string()),
            ("addCurrentProgram", "false".into()),
            ("enableTotalRecordCount", "true".into()),
        ];
        let key = format!("{at}|channels|{}", channels.len());
        let page = kept(key, 300, client.fetch("/LiveTv/Channels", &query)).await?;
        let items = page["Items"].as_array().cloned().unwrap_or_default();
        channels.extend(items.iter().map(channel));
        let total = page["TotalRecordCount"].as_u64().unwrap_or(0) as usize;
        if items.is_empty() || channels.len() >= total {
            break;
        }
    }
    if channels.is_empty() {
        return Ok(Vec::new());
    }
    let kickoff = said(&fixture["start"])
        .parse::<jiff::Timestamp>()
        .map_or(0, |t| t.as_millisecond());
    let time = |ms: i64| {
        jiff::Timestamp::from_millisecond(ms)
            .map(|t| t.to_string())
            .unwrap_or_default()
    };
    let read: Vec<String> = channels
        .iter()
        .filter(|c| matcher::sporty(c))
        .take(GUIDE_CHANNELS)
        .map(|c| c.id.clone())
        .collect();
    let mut guide = Vec::new();
    for ids in read.chunks(100) {
        let body = json!({ "UserId": user, "ChannelIds": ids,
            "MinEndDate": time(kickoff - 30 * 60_000),
            "MaxStartDate": time(kickoff + 180 * 60_000) });
        let key = format!("{at}|guide|{body}");
        let answer = kept(key, 300, client.post("/LiveTv/Programs", &body))
            .await
            .unwrap_or_default();
        for p in answer["Items"].as_array().into_iter().flatten() {
            let ms = |k: &str| {
                said(&p[k])
                    .parse::<jiff::Timestamp>()
                    .map_or(0, |t| t.as_millisecond())
            };
            guide.push(Programme {
                channel: said(&p["ChannelId"]),
                title: said(&p["Name"]),
                start: ms("StartDate"),
                end: ms("EndDate"),
            });
        }
    }
    // A search by one club's name alone would show its own channels for any match.
    let mut searched = HashSet::new();
    let (home, away) = (&fixture["home"], &fixture["away"]);
    if home.is_object() && away.is_object() {
        let term = matcher::team_tokens(&[&said(&home["shortName"])])
            .into_iter()
            .next()
            .unwrap_or_else(|| said(&home["name"]));
        let query = [
            ("userId", user),
            ("searchTerm", term),
            ("recursive", "true".into()),
            ("includeItemTypes", "TvChannel".into()),
            ("limit", "30".into()),
        ];
        let found: Value = client.fetch("/Items", &query).await.unwrap_or_default();
        let others = matcher::team_tokens(&[&said(&away["name"]), &said(&away["shortName"])]);
        for item in found["Items"].as_array().into_iter().flatten() {
            let c = channel(item);
            let name = c.name.to_lowercase();
            if !others.iter().any(|t| matcher::has(&name, t)) {
                continue;
            }
            searched.insert(c.id.clone());
            if !channels.iter().any(|o| o.id == c.id) {
                channels.push(c);
            }
        }
    }
    Ok(matcher::channels_for(
        fixture, &c.name, &channels, &guide, &searched, options,
    ))
}

/// Answers a `/Werk/Sports/...` call as the server would.
pub(crate) async fn answer(
    client: &Client,
    path: &str,
    query: &[(&str, String)],
) -> Result<Value, CoreError> {
    let asked = |key: &str| {
        let found = query.iter().find(|(k, _)| *k == key);
        found.map(|(_, v)| v.clone()).unwrap_or_default()
    };
    let site = client.sports_source().to_owned();
    let web = if site == ESPN { ESPN_WEB } else { &site }.to_owned();
    let source = Source {
        http: client.http().clone(),
        site,
        web,
    };
    let league = |sport: &str, league: &str| {
        espn::league(&format!("{sport}/{league}"))
            .ok_or_else(|| CoreError::NotFound("Unknown competition".into()))
    };
    let parts: Vec<&str> = path
        .trim_start_matches("/Werk/Sports/")
        .split('/')
        .collect();
    Ok(match parts.as_slice() {
        ["Catalog"] => espn::catalog(),
        ["Hub"] => {
            let date = asked("date");
            let date = if date.len() == 10 { date } else { today() };
            let tz = asked("tz").parse().unwrap_or(0);
            source.hub(split(&asked("leagues")), date, tz).await
        }
        ["Competitions", s, l, what] => {
            let c = league(s, l)?;
            match *what {
                "Matches" => {
                    let month = asked("month");
                    let month = if month.len() == 7 {
                        month
                    } else {
                        today().chars().take(7).collect()
                    };
                    source.month(&c, &month).await?.into()
                }
                "Standings" => source.standings(&c).await?.into(),
                _ => source.teams(&c).await?.into(),
            }
        }
        ["Teams", s, l, id] => source.team(&league(s, l)?, id).await?,
        ["Matches", s, l, event] => source.detail(&league(s, l)?, event, &asked("date")).await?,
        ["Matches", s, l, event, "Streams"] => {
            let c = league(s, l)?;
            let detail = source.detail(&c, event, &asked("date")).await?;
            let options = Options {
                languages: split(&asked("lang")),
                regions: split(&asked("region")),
                broadcasters: asked("useBroadcasters") != "false",
                min_quality: asked("minQuality"),
            };
            feeds(client, &c, &detail["fixture"], &options)
                .await?
                .into()
        }
        _ => return Err(CoreError::NotFound(path.to_owned())),
    })
}
