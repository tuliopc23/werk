use serde::{Deserialize, Serialize};

pub mod detail;
pub mod direct;
mod espn;
pub mod lead;
mod matcher;
#[cfg(test)]
mod tests;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SportKey {
    Soccer,
    Rugby,
    Basketball,
    Football,
    Hockey,
    Baseball,
    Racing,
    Tennis,
    Mma,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MatchStatus {
    Scheduled,
    Live,
    Halftime,
    Finished,
    Postponed,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Competition {
    pub key: String,
    pub sport: SportKey,
    pub league: String,
    pub name: String,
    pub logo: Option<String>,
    pub logo_dark: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Team {
    pub id: String,
    pub name: String,
    pub short_name: String,
    pub abbr: String,
    pub logo: Option<String>,
    pub color: Option<String>,
    pub alt_color: Option<String>,
    #[serde(default)]
    pub form: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GoalSummary {
    pub side: String,
    pub player: String,
    pub minute: String,
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entrant {
    pub name: String,
    pub flag: Option<String>,
    pub order: u32,
    pub winner: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Fixture {
    pub id: String,
    pub event_id: String,
    pub competition: String,
    pub start: String,
    pub status: MatchStatus,
    pub status_text: String,
    pub clock: Option<String>,
    pub title: String,
    pub subtitle: Option<String>,
    pub home: Option<Team>,
    pub away: Option<Team>,
    pub home_score: Option<String>,
    pub away_score: Option<String>,
    pub winner: Option<String>,
    pub venue: Option<String>,
    pub city: Option<String>,
    #[serde(default)]
    pub broadcasts: Vec<String>,
    #[serde(default)]
    pub goals: Vec<GoalSummary>,
    #[serde(default)]
    pub entrants: Vec<Entrant>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MatchEvent {
    pub kind: String,
    pub minute: String,
    pub side: Option<String>,
    #[serde(default)]
    pub players: Vec<String>,
    pub text: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MatchStat {
    pub key: String,
    pub label: String,
    pub home_value: f64,
    pub away_value: f64,
    pub home_display: String,
    pub away_display: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LineupPlayer {
    pub id: String,
    pub name: String,
    pub jersey: Option<String>,
    pub position: Option<String>,
    pub formation_place: Option<u32>,
    pub starter: bool,
    pub subbed_in: bool,
    pub subbed_out: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamLineup {
    pub side: String,
    pub formation: Option<String>,
    #[serde(default)]
    pub players: Vec<LineupPlayer>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Bout {
    pub label: String,
    pub status: MatchStatus,
    #[serde(default)]
    pub fighters: Vec<Entrant>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MatchDetail {
    pub fixture: Fixture,
    #[serde(default)]
    pub events: Vec<MatchEvent>,
    #[serde(default)]
    pub stats: Vec<MatchStat>,
    #[serde(default)]
    pub lineups: Vec<TeamLineup>,
    #[serde(default)]
    pub bouts: Vec<Bout>,
    pub attendance: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StandingZone {
    pub label: String,
    pub color_hex: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StandingRow {
    pub rank: u32,
    pub team: Team,
    pub played: Option<u32>,
    pub wins: Option<u32>,
    pub draws: Option<u32>,
    pub losses: Option<u32>,
    pub goals_for: Option<u32>,
    pub goals_against: Option<u32>,
    pub difference: Option<String>,
    pub points: Option<u32>,
    pub percent: Option<String>,
    pub zone: Option<StandingZone>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StandingGroup {
    pub name: String,
    #[serde(default)]
    pub rows: Vec<StandingRow>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HubGroup {
    pub competition: Competition,
    #[serde(default)]
    pub fixtures: Vec<Fixture>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Hub {
    pub date: String,
    #[serde(default)]
    pub groups: Vec<HubGroup>,
    #[serde(default)]
    pub latest: Vec<Fixture>,
    pub live: u32,
    pub partial: bool,
}
