//! Which match leads the sports screen: `features/sports/lead.ts` in the web
//! app, with its cases.

use jiff::Timestamp;

use super::{Fixture, MatchStatus};

/// How long before kickoff the channel is worth opening.
pub const WATCH_EARLY_MS: i64 = 30 * 60_000;

fn live(f: &Fixture) -> bool {
    matches!(f.status, MatchStatus::Live | MatchStatus::Halftime)
}

/// Live now, or kicking off within half an hour: Watch opens a channel.
pub fn watch_soon(f: &Fixture, now_ms: i64) -> bool {
    let starts = || f.start.parse::<Timestamp>().map(|t| t.as_millisecond());
    live(f)
        || (f.status == MatchStatus::Scheduled
            && starts().is_ok_and(|at| at - now_ms <= WATCH_EARLY_MS))
}

/// Whether a followed team (`competition/team`) is on either side.
pub fn follows(f: &Fixture, pins: &[String]) -> bool {
    [&f.home, &f.away]
        .into_iter()
        .flatten()
        .any(|t| pins.contains(&format!("{}/{}", f.competition, t.id)))
}

/// The one match to lead with. The user's own team comes first: its live
/// match, else its next one, else its latest result. Without one, the
/// earliest live match, else the next to kick off. A finished match of a
/// team they don't follow never leads.
pub fn lead_match<'a>(fixtures: &[&'a Fixture], pins: &[String]) -> Option<&'a Fixture> {
    let in_order = |wanted: &dyn Fn(&Fixture) -> bool| {
        let mut list: Vec<&'a Fixture> = fixtures.iter().copied().filter(|f| wanted(f)).collect();
        list.sort_by(|a, b| a.start.cmp(&b.start));
        list
    };
    let on = in_order(&live);
    let next = in_order(&|f| f.status == MatchStatus::Scheduled);
    let done = in_order(&|f| f.status == MatchStatus::Finished && follows(f, pins));
    let mine = |list: &[&'a Fixture]| list.iter().copied().find(|f| follows(f, pins));
    mine(&on)
        .or_else(|| mine(&next))
        .or_else(|| done.last().copied())
        .or_else(|| on.first().copied())
        .or_else(|| next.first().copied())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(id: &str, status: MatchStatus, start: &str, home: &str, away: &str) -> Fixture {
        let team =
            |id: &str| serde_json::json!({"id": id, "name": id, "shortName": id, "abbr": ""});
        serde_json::from_value(serde_json::json!({
            "id": id, "eventId": id, "competition": "eng.1", "start": start,
            "status": status, "statusText": "", "title": id,
            "home": team(home), "away": team(away),
        }))
        .expect("fixture")
    }

    fn id(f: Option<&Fixture>) -> Option<&str> {
        f.map(|f| f.id.as_str())
    }

    fn mine() -> Vec<String> {
        vec!["eng.1/arsenal".into()]
    }

    use MatchStatus::{Finished, Halftime, Live, Postponed, Scheduled};

    #[test]
    fn your_team_leads_live_before_next_before_latest_result() {
        let done = game("1", Finished, "2026-12-14T12:00:00Z", "arsenal", "a");
        let next = game("2", Scheduled, "2026-12-14T20:00:00Z", "x", "arsenal");
        let other = game("3", Live, "2026-12-14T15:00:00Z", "h", "a");
        let on = game("4", Halftime, "2026-12-14T14:00:00Z", "arsenal", "a");
        let pins = mine();
        assert_eq!(id(lead_match(&[&done, &next, &other], &pins)), Some("2"));
        assert_eq!(
            id(lead_match(&[&done, &next, &other, &on], &pins)),
            Some("4")
        );
        assert_eq!(id(lead_match(&[&done, &other], &pins)), Some("1"));
    }

    #[test]
    fn without_your_team_the_earliest_live_match_then_the_next() {
        let later = game("1", Live, "2026-12-14T16:00:00Z", "h", "a");
        let earlier = game("2", Live, "2026-12-14T15:00:00Z", "h", "a");
        let next = game("3", Scheduled, "2026-12-14T18:00:00Z", "h", "a");
        let done = game("4", Finished, "2026-12-14T12:00:00Z", "h", "a");
        let off = game("5", Postponed, "2026-12-14T19:00:00Z", "arsenal", "a");
        let pins = mine();
        assert_eq!(id(lead_match(&[&later, &earlier, &next], &pins)), Some("2"));
        assert_eq!(id(lead_match(&[&next], &pins)), Some("3"));
        assert_eq!(id(lead_match(&[&done, &off], &pins)), None);
    }

    #[test]
    fn watch_opens_a_channel_when_live_or_close_to_kickoff() {
        let now: Timestamp = "2026-12-14T19:45:00Z".parse().expect("time");
        let now = now.as_millisecond();
        let at = |status, start| watch_soon(&game("1", status, start, "h", "a"), now);
        assert!(at(Live, "2026-12-14T19:44:00Z"));
        assert!(at(Scheduled, "2026-12-14T20:15:00Z"));
        assert!(!at(Scheduled, "2026-12-14T20:15:01Z"));
        assert!(!at(Finished, "2026-12-14T18:45:00Z"));
        assert!(!at(Scheduled, "not a time"));
    }
}
