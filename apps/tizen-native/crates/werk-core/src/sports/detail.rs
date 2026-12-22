//! How a match is drawn: the two bar colours, and a line-up set out on a pitch.
//! The web app's `colors.ts` and `pitch.tsx`.

use super::{LineupPlayer, TeamLineup};

/// The page's dark surface, which a club colour has to show on.
const SURFACE: [u8; 3] = [0x1b, 0x1b, 0x19];

/// `#rrggbb` as its three parts.
fn rgb(hex: &str) -> Option<[u8; 3]> {
    let hex = hex.trim_start_matches('#');
    let part = |at: usize| u8::from_str_radix(hex.get(at..at + 2)?, 16).ok();
    Some([part(0)?, part(2)?, part(4)?])
}

fn lab(colour: [u8; 3]) -> [f64; 3] {
    let linear = |c: u8| {
        let c = f64::from(c) / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    let [r, g, b] = colour.map(linear);
    let f = |t: f64| {
        if t > 0.008856 {
            t.cbrt()
        } else {
            7.787 * t + 16.0 / 116.0
        }
    };
    let x = f((0.4124 * r + 0.3576 * g + 0.1805 * b) / 0.95047);
    let y = f(0.2126 * r + 0.7152 * g + 0.0722 * b);
    let z = f((0.0193 * r + 0.1192 * g + 0.9505 * b) / 1.08883);
    [116.0 * y - 16.0, 500.0 * (x - y), 200.0 * (y - z)]
}

fn apart(a: [u8; 3], b: [u8; 3]) -> f64 {
    let (a, b) = (lab(a), lab(b));
    a.iter()
        .zip(b)
        .map(|(a, b)| (a - b) * (a - b))
        .sum::<f64>()
        .sqrt()
}

/// The first of a club's colours that shows on the page and, beside the other
/// side's, can be told from it.
pub fn bar_colour<'a>(colours: &[Option<&'a str>], taken: Option<&str>) -> Option<&'a str> {
    let taken = taken.and_then(rgb);
    colours.iter().flatten().copied().find(|hex| {
        rgb(hex)
            .is_some_and(|c| apart(c, SURFACE) >= 30.0 && taken.is_none_or(|t| apart(c, t) >= 22.0))
    })
}

/// How far up the pitch a position stands, from the goal line.
fn depth(position: &str) -> u8 {
    let p = position.to_uppercase();
    let word = |names: &[&str]| {
        names.iter().any(|n| {
            p.strip_prefix(n)
                .is_some_and(|rest| !rest.starts_with(|c: char| c.is_ascii_alphanumeric()))
        })
    };
    if p == "G" || p == "GK" {
        0
    } else if word(&["F", "ST", "CF", "LF", "RF"]) {
        5
    } else if p.starts_with("AM") || p == "LW" || p == "RW" {
        4
    } else if p.starts_with("DM") {
        2
    } else if word(&["CD", "CB", "LB", "RB", "D", "SW"])
        || p.starts_with("LCB")
        || p.starts_with("RCB")
    {
        1
    } else {
        3
    }
}

/// Which side of the pitch: left, middle or right.
fn flank(position: &str) -> u8 {
    let p = position.to_uppercase();
    if p.starts_with('L') || p.ends_with("-L") {
        0
    } else if p.starts_with('R') || p.ends_with("-R") {
        2
    } else {
        1
    }
}

/// The starters in rows matching the formation, keeper first; none when it
/// can't be told.
pub fn pitch_rows(lineup: &TeamLineup) -> Option<Vec<Vec<&LineupPlayer>>> {
    let mut starters: Vec<&LineupPlayer> = lineup.players.iter().filter(|p| p.starter).collect();
    let counts: Vec<usize> = lineup
        .formation
        .as_deref()?
        .split('-')
        .map(|n| n.parse().ok())
        .collect::<Option<_>>()?;
    if starters.len() != 11 || counts.iter().sum::<usize>() != 10 {
        return None;
    }
    let position = |p: &LineupPlayer| p.position.clone().unwrap_or_default();
    starters.sort_by_key(|p| depth(&position(p)));
    let mut rest = starters.into_iter();
    let mut rows: Vec<Vec<&LineupPlayer>> = vec![rest.by_ref().take(1).collect()];
    for count in counts {
        let mut row: Vec<&LineupPlayer> = rest.by_ref().take(count).collect();
        row.sort_by_key(|p| flank(&position(p)));
        rows.push(row);
    }
    Some(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bar_colours_show_on_the_page_and_differ() {
        let black = Some("#111111");
        let red = Some("#d00027");
        let near = Some("#d00530");
        assert_eq!(bar_colour(&[black, red], None), red);
        assert_eq!(bar_colour(&[near, Some("#ffffff")], red), Some("#ffffff"));
        assert_eq!(bar_colour(&[black, None, Some("blue")], None), None);
    }

    #[test]
    fn starters_stand_in_their_formation_keeper_first() {
        let positions = [
            "CM-R", "F", "CB-R", "G", "LB", "CM-L", "CM", "RB", "CB-L", "LW", "RW",
        ];
        let players = positions
            .iter()
            .map(|p| LineupPlayer {
                id: (*p).to_owned(),
                name: (*p).to_owned(),
                jersey: None,
                position: Some((*p).to_owned()),
                formation_place: None,
                starter: true,
                subbed_in: false,
                subbed_out: false,
            })
            .collect();
        let mut lineup = TeamLineup {
            side: "home".into(),
            formation: Some("4-3-3".into()),
            players,
        };
        let rows: Vec<Vec<&str>> = pitch_rows(&lineup)
            .into_iter()
            .flatten()
            .map(|r| r.iter().map(|p| p.name.as_str()).collect())
            .collect();
        assert_eq!(
            rows,
            [
                vec!["G"],
                vec!["LB", "CB-L", "CB-R", "RB"],
                vec!["CM-L", "CM", "CM-R"],
                vec!["LW", "F", "RW"],
            ]
        );
        lineup.formation = Some("4-4-3".into());
        assert_eq!(pitch_rows(&lineup), None);
        lineup.formation = None;
        assert_eq!(pitch_rows(&lineup), None);
    }
}
