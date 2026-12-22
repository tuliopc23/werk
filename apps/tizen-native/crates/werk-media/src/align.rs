//! Lines an added subtitle up with one of the file's own, on timing alone, so
//! the two can be in different languages. The web app's
//! `lib/subtitles/align.ts`, `auto-sync.ts` and `matroska/lines.ts`.

/// One line's time on screen, which is when someone speaks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Span {
    pub start_ms: f64,
    pub end_ms: f64,
}

impl Span {
    pub fn new(start_ms: i64, end_ms: i64) -> Self {
        Self {
            start_ms: start_ms as f64,
            end_ms: end_ms as f64,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Alignment {
    /// Shows the target's lines in time with the reference's.
    pub delay_ms: i64,
    /// The target runs at this rate of the reference.
    pub ratio: f64,
    /// Clear of every other delay.
    pub confident: bool,
}

/// Longer lines are signs or songs, not speech.
const LONGEST_MS: f64 = 12_000.0;
/// A longer gap between the reference's lines was not read over.
const UNREAD_GAP_MS: f64 = 60_000.0;
const STEP_MS: f64 = 10.0;
const NEAR_MS: f64 = 3000.0;
const MIN_MATCH: f64 = 0.5;
const MIN_LEAD: f64 = 1.6;
const EDGE_MS: f64 = 150.0;
const MIN_EDGE_LEAD: f64 = 2.0;
const AGREE_MS: i64 = 300;
const FILM: f64 = 24000.0 / 1001.0;
/// Film played at the PAL rate and back.
const RATIOS: [f64; 3] = [1.0, 25.0 / FILM, FILM / 25.0];

fn spoken(l: &Span) -> bool {
    l.end_ms > l.start_ms && l.end_ms - l.start_ms <= LONGEST_MS
}

/// The speech in `lines`, in order, with overlapping lines joined.
fn speech(lines: &[Span], ratio: f64) -> Vec<Span> {
    let mut sorted: Vec<Span> = lines
        .iter()
        .filter(|l| spoken(l))
        .map(|l| Span {
            start_ms: l.start_ms * ratio,
            end_ms: l.end_ms * ratio,
        })
        .collect();
    sorted.sort_by(|a, b| a.start_ms.total_cmp(&b.start_ms));
    join(&sorted, 0.0)
}

/// Sorted spans with those less than `gap` apart joined.
fn join(spans: &[Span], gap: f64) -> Vec<Span> {
    let mut joined: Vec<Span> = Vec::new();
    for span in spans {
        match joined.last_mut() {
            Some(last) if span.start_ms - last.end_ms <= gap => {
                last.end_ms = last.end_ms.max(span.end_ms);
            }
            _ => joined.push(*span),
        }
    }
    joined
}

/// A curve over the delays from -limit to +limit, summed from its changes of
/// slope.
struct Curve {
    limit: f64,
    values: Vec<f64>,
    slope: f64,
    value: f64,
}

impl Curve {
    fn new(limit: f64) -> Self {
        Self {
            limit,
            values: vec![0.0; (2.0 * limit / STEP_MS).round() as usize + 1],
            slope: 0.0,
            value: 0.0,
        }
    }

    fn clear(&mut self) {
        self.values.fill(0.0);
        (self.slope, self.value) = (0.0, 0.0);
    }

    fn add(&mut self, delay: f64, change: f64) {
        let i = ((delay + self.limit) / STEP_MS).round();
        if i < 0.0 {
            self.slope += change;
            self.value -= change * i * STEP_MS;
        } else if let Some(v) = self.values.get_mut(i as usize) {
            *v += change;
        }
    }

    fn sum(&mut self) -> Vec<f64> {
        let (mut slope, mut value) = (self.slope, self.value);
        self.values
            .iter()
            .map(|change| {
                let now = value;
                slope += change;
                value += slope * STEP_MS;
                now
            })
            .collect()
    }
}

/// How long `target`, moved by each delay, overlaps `fixed`: each pair is a
/// trapezoid of delays, so the whole curve costs one pass.
fn overlaps(fixed: &[Span], target: &[Span], curve: &mut Curve) -> Vec<f64> {
    curve.clear();
    let limit = curve.limit;
    let (mut lo, mut hi) = (0, 0);
    for t in target {
        while lo < fixed.len() && fixed[lo].end_ms - t.start_ms <= -limit {
            lo += 1;
        }
        while hi < fixed.len() && fixed[hi].start_ms - t.end_ms < limit {
            hi += 1;
        }
        for f in fixed.iter().take(hi).skip(lo) {
            let first = f.start_ms - t.end_ms;
            let last = f.end_ms - t.start_ms;
            let full = (f.end_ms - f.start_ms).min(t.end_ms - t.start_ms);
            curve.add(first, 1.0);
            curve.add(first + full, -1.0);
            curve.add(last - full, -1.0);
            curve.add(last, 1.0);
        }
    }
    curve.sum()
}

/// How many of `target`'s times each delay brings near one of `fixed`'s.
fn meetings(fixed: &[f64], target: &[f64], curve: &mut Curve) -> Vec<f64> {
    curve.clear();
    let limit = curve.limit;
    let (mut lo, mut hi) = (0, 0);
    for t in target {
        while lo < fixed.len() && fixed[lo] - t < -limit - EDGE_MS {
            lo += 1;
        }
        while hi < fixed.len() && fixed[hi] - t <= limit + EDGE_MS {
            hi += 1;
        }
        for f in fixed.iter().take(hi).skip(lo) {
            let delay = f - t;
            curve.add(delay - EDGE_MS, 1.0 / EDGE_MS);
            curve.add(delay, -2.0 / EDGE_MS);
            curve.add(delay + EDGE_MS, 1.0 / EDGE_MS);
        }
    }
    curve.sum()
}

struct Peak {
    delay: f64,
    value: f64,
    lead: f64,
}

/// A curve's best delay, and its lead over the best delay clear of it.
fn peak(curve: &[f64], limit: f64) -> Peak {
    let mut best = 0;
    let mut sum = 0.0;
    for (i, v) in curve.iter().enumerate() {
        sum += v;
        if *v > curve[best] {
            best = i;
        }
    }
    let top = curve[best];
    let (mut left, mut right) = (best, best);
    while left > 0 && curve[left - 1] >= top * 0.99 {
        left -= 1;
    }
    while right + 1 < curve.len() && curve[right + 1] >= top * 0.99 {
        right += 1;
    }
    let next = curve
        .iter()
        .enumerate()
        .filter(|(i, _)| i.abs_diff(best) as f64 * STEP_MS > NEAR_MS)
        .fold(0.0_f64, |m, (_, v)| m.max(*v));
    let chance = sum / curve.len() as f64;
    Peak {
        delay: (left + right) as f64 / 2.0 * STEP_MS - limit,
        value: top,
        lead: if next > chance {
            (top - chance) / (next - chance)
        } else {
            f64::INFINITY
        },
    }
}

fn times(lines: &[Span], ratio: f64) -> (Vec<f64>, Vec<f64>) {
    let kept: Vec<&Span> = lines.iter().filter(|l| spoken(l)).collect();
    let mut starts: Vec<f64> = kept.iter().map(|l| l.start_ms * ratio).collect();
    let mut ends: Vec<f64> = kept.iter().map(|l| l.end_ms * ratio).collect();
    starts.sort_by(f64::total_cmp);
    ends.sort_by(f64::total_cmp);
    (starts, ends)
}

/// The delay within `limit_ms` that lines `target` up with `reference`, which
/// may cover only parts of the video.
pub fn align(reference: &[Span], target: &[Span], limit_ms: i64) -> Option<Alignment> {
    let heard = speech(reference, 1.0);
    let (first, last) = (heard.first()?, heard.last()?);
    let limit = limit_ms as f64;
    let range = (first.start_ms - limit, last.end_ms + limit);
    let read = join(&heard, UNREAD_GAP_MS);
    let (mut a, mut b) = (Curve::new(limit), Curve::new(limit));
    let spoken_ms: f64 = heard.iter().map(|s| s.end_ms - s.start_ms).sum();
    let mut found: Option<(Peak, f64)> = None;
    for ratio in RATIOS {
        let lines: Vec<Span> = speech(target, ratio)
            .into_iter()
            .filter(|s| s.end_ms > range.0 && s.start_ms < range.1)
            .collect();
        if lines.is_empty() {
            continue;
        }
        let shown = overlaps(&read, &lines, &mut b);
        let mut both = overlaps(&heard, &lines, &mut a);
        for (v, shown) in both.iter_mut().zip(&shown) {
            let either = spoken_ms + shown - *v;
            *v /= if either == 0.0 { 1.0 } else { either };
        }
        let best = peak(&both, limit);
        if found.as_ref().is_none_or(|(f, _)| best.value > f.value) {
            found = Some((best, ratio));
        }
    }
    let (best, ratio) = found?;
    // Dense dialogue overlaps almost as well seconds apart; the moments lines
    // start and end at still tell those apart.
    let mut edges_agree = || {
        let fixed = times(reference, 1.0);
        let moved = times(target, ratio);
        let inside = |t: Vec<f64>| -> Vec<f64> {
            t.into_iter()
                .filter(|t| *t > range.0 && *t < range.1)
                .collect()
        };
        let mut starts = meetings(&fixed.0, &inside(moved.0), &mut a);
        let ends = meetings(&fixed.1, &inside(moved.1), &mut b);
        for (s, e) in starts.iter_mut().zip(&ends) {
            *s += e;
        }
        let edge = peak(&starts, limit);
        edge.lead >= MIN_EDGE_LEAD && (edge.delay - best.delay).abs() <= AGREE_MS as f64
    };
    Some(Alignment {
        delay_ms: best.delay.round() as i64,
        ratio,
        confident: best.value >= MIN_MATCH && (best.lead >= MIN_LEAD || edges_agree()),
    })
}

/// The lines around the playhead each try matches with, so a scene a cut
/// moved soon wins.
const WINDOW_LINES: usize = 100;
const MIN_LINES: usize = 30;

/// Matches the reference's lines around `at_ms`, else all of them.
pub fn align_at(
    reference: &[Span],
    target: &[Span],
    limit_ms: i64,
    at_ms: i64,
) -> Option<Alignment> {
    if reference.len() < MIN_LINES {
        return None;
    }
    let next = reference.partition_point(|l| l.start_ms < at_ms as f64);
    let from = next
        .saturating_sub(WINDOW_LINES / 2)
        .min(reference.len().saturating_sub(WINDOW_LINES));
    let to = (from + WINDOW_LINES).min(reference.len());
    align(&reference[from..to], target, limit_ms)
        .filter(|a| a.confident)
        .or_else(|| align(reference, target, limit_ms))
}

/// How long a line whose index entry has no duration shows, at most.
const UNTIMED_MS: f64 = 4000.0;
/// A PGS entry this short clears the line before it.
const PGS_CLEAR_MS: f64 = 100.0;
const PGS_SHORTEST_MS: f64 = 250.0;
const PGS_LONGEST_MS: f64 = 12_000.0;
const PGS_ODD_LINE: u32 = 4;
const PGS_REPLACED: u32 = 1;
const PGS_CLEARED_TWICE: u32 = 3;

/// When a track's lines show, from its index entries: `(time, duration)`.
pub fn index_lines(entries: &[(i64, Option<i64>)], pictures: bool) -> Vec<Span> {
    let mut points: Vec<(f64, Option<f64>)> = Vec::new();
    for (time, duration) in entries {
        if points.last().map(|p| p.0) != Some(*time as f64) {
            points.push((*time as f64, duration.map(|d| d as f64)));
        }
    }
    if pictures {
        return pgs_lines(&points);
    }
    points
        .iter()
        .enumerate()
        .filter_map(|(i, (start, duration))| {
            let end = duration.map_or_else(
                || {
                    points
                        .get(i + 1)
                        .map_or(start + UNTIMED_MS, |n| n.0.min(start + UNTIMED_MS))
                },
                |d| start + d,
            );
            (end > *start).then_some(Span {
                start_ms: *start,
                end_ms: end,
            })
        })
        .collect()
}

/// PGS indexes the set that shows each line and the one that clears it. Where
/// the clears aren't marked by a short duration, each entry is labelled one or
/// the other, with the fewest odd lines and replaced or doubled clears.
fn pgs_lines(points: &[(f64, Option<f64>)]) -> Vec<Span> {
    let clears = points
        .iter()
        .filter(|p| p.1.is_some_and(|d| d <= PGS_CLEAR_MS))
        .count();
    if clears * 10 >= points.len() * 3 {
        return points
            .iter()
            .filter_map(|(start, duration)| {
                let d = duration.filter(|d| *d > PGS_CLEAR_MS)?;
                Some(Span {
                    start_ms: *start,
                    end_ms: start + d,
                })
            })
            .collect();
    }
    let n = points.len();
    if n < 2 {
        return Vec::new();
    }
    let line = |i: usize| match points.get(i + 1) {
        Some(next) => {
            let gap = next.0 - points[i].0;
            if !(PGS_SHORTEST_MS..=PGS_LONGEST_MS).contains(&gap) {
                PGS_ODD_LINE
            } else {
                0
            }
        }
        None => 0,
    };
    let (mut show, mut clear) = (vec![0; n], vec![0; n]);
    let (mut shown_after_show, mut clear_after_show) = (vec![false; n], vec![false; n]);
    show[0] = line(0);
    clear[0] = PGS_CLEARED_TWICE;
    for i in 1..n {
        let replaced = show[i - 1] + PGS_REPLACED;
        shown_after_show[i] = replaced < clear[i - 1];
        show[i] = if shown_after_show[i] {
            replaced
        } else {
            clear[i - 1]
        } + line(i);
        let twice = clear[i - 1] + PGS_CLEARED_TWICE;
        clear_after_show[i] = show[i - 1] <= twice;
        clear[i] = if clear_after_show[i] {
            show[i - 1]
        } else {
            twice
        };
    }
    let mut lines = Vec::new();
    let mut is_show = show[n - 1] < clear[n - 1];
    for i in (0..n).rev() {
        if is_show && i + 1 < n {
            lines.push(Span {
                start_ms: points[i].0,
                end_ms: points[i + 1].0,
            });
        }
        is_show = if is_show {
            shown_after_show[i]
        } else {
            clear_after_show[i]
        };
    }
    lines.reverse();
    lines
}

/// One of the file's own subtitle tracks, as a candidate to match against.
#[derive(Debug, Clone)]
pub struct Candidate {
    pub lines: Vec<Span>,
    pub same_language: bool,
    pub pictures: bool,
    /// Has sounds described.
    pub described: bool,
}

/// Lines this close together are the same line.
const SAME_LINE_MS: f64 = 80.0;
const SAME_SOURCE: f64 = 0.85;
const SAME_VIDEO_MS: i64 = 400;
const SAME_VIDEO_LIMIT_MS: i64 = 10_000;

/// The share of `a`'s lines that `b` starts and ends with too.
fn shared(a: &[Span], b: &[Span]) -> f64 {
    let mut from = 0;
    let mut count = 0;
    for line in a {
        while from < b.len() && b[from].start_ms < line.start_ms - SAME_LINE_MS {
            from += 1;
        }
        if b[from..]
            .iter()
            .take_while(|o| o.start_ms <= line.start_ms + SAME_LINE_MS)
            .any(|o| (o.end_ms - line.end_ms).abs() <= SAME_LINE_MS)
        {
            count += 1;
        }
    }
    count as f64 / a.len().max(1) as f64
}

/// The track to match an added subtitle against: a full one, in its language
/// where there is one, that the file's other subtitles back.
pub fn reference(tracks: &[Candidate]) -> Option<usize> {
    let mut order: Vec<usize> = (0..tracks.len())
        .filter(|i| tracks[*i].lines.len() >= MIN_LINES)
        .collect();
    order.sort_by_key(|i| {
        let t = &tracks[*i];
        (!t.same_language, t.pictures, t.described)
    });
    // Tracks timed alike, one source in two formats, count once.
    let mut sources: Vec<Vec<usize>> = Vec::new();
    for &i in &order {
        let found = sources.iter_mut().find(|s| {
            let (a, b) = (&tracks[s[0]].lines, &tracks[i].lines);
            shared(a, b) >= SAME_SOURCE && shared(b, a) >= SAME_SOURCE
        });
        match found {
            Some(source) => source.push(i),
            None => sources.push(vec![i]),
        }
    }
    let agree = |i: usize, j: usize| {
        align(
            &tracks[sources[i.min(j)][0]].lines,
            &tracks[sources[i.max(j)][0]].lines,
            SAME_VIDEO_LIMIT_MS,
        )
        .is_some_and(|a| a.confident && a.ratio == 1.0 && a.delay_ms.abs() <= SAME_VIDEO_MS)
    };
    let pictures = |i: usize| sources[i].iter().any(|t| tracks[*t].pictures);
    order.iter().copied().find(|track| {
        let Some(i) = sources.iter().position(|s| s.contains(track)) else {
            return false;
        };
        let others: Vec<usize> = (0..sources.len()).filter(|j| *j != i).collect();
        if others.is_empty() || others.iter().any(|j| agree(i, *j)) {
            return true;
        }
        if let [other] = others[..] {
            return pictures(i) || !pictures(other);
        }
        !others
            .iter()
            .any(|&j| others.iter().any(|&k| k > j && agree(j, k)))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lines at uneven times, as speech is.
    fn talk(shift: f64, rate: f64) -> Vec<Span> {
        let mut at = 20_000.0;
        (0u32..300)
            .map(|i| {
                at += 1500.0 + f64::from(i.wrapping_mul(2_654_435_761) % 4000);
                let long = 900.0 + f64::from(i.wrapping_mul(40_503) % 1700);
                Span {
                    start_ms: (at + shift) * rate,
                    end_ms: (at + long + shift) * rate,
                }
            })
            .collect()
    }

    #[test]
    fn a_late_subtitle_is_moved_back() {
        let found = align(&talk(0.0, 1.0), &talk(2500.0, 1.0), 600_000).expect("aligned");
        assert!(found.confident, "{found:?}");
        assert!((found.delay_ms + 2500).abs() <= 50, "{found:?}");
        assert_eq!(found.ratio, 1.0);
    }

    #[test]
    fn one_timed_for_another_frame_rate_is_found() {
        let found = align(&talk(0.0, 1.0), &talk(0.0, FILM / 25.0), 600_000).expect("aligned");
        assert!(
            found.confident && (found.ratio - 25.0 / FILM).abs() < 1e-9,
            "{found:?}"
        );
    }

    #[test]
    fn unrelated_lines_are_not_confident() {
        let other: Vec<Span> = talk(0.0, 1.0)
            .iter()
            .enumerate()
            .map(|(i, s)| Span {
                start_ms: s.start_ms + f64::from((i as u32).wrapping_mul(97_531) % 9000),
                end_ms: s.start_ms + f64::from((i as u32).wrapping_mul(97_531) % 9000) + 1200.0,
            })
            .collect();
        assert!(!align(&talk(0.0, 1.0), &other, 600_000).is_some_and(|a| a.confident));
    }

    #[test]
    fn index_entries_give_the_lines_of_text_and_pictures() {
        let text = index_lines(&[(1000, Some(500)), (2000, None), (2500, None)], false);
        assert_eq!(text.len(), 3);
        assert_eq!(text[1], Span::new(2000, 2500));
        // Show, clear, show, clear: a line between each pair.
        let pictures = index_lines(
            &[(1000, None), (3000, None), (20_000, None), (22_000, None)],
            true,
        );
        assert_eq!(pictures, [Span::new(1000, 3000), Span::new(20_000, 22_000)]);
    }

    #[test]
    fn the_reference_is_in_the_language_and_backed() {
        let track = |lines, same_language, pictures| Candidate {
            lines,
            same_language,
            pictures,
            described: false,
        };
        let all = [
            track(talk(0.0, 1.0), false, false),
            track(talk(30_000.0, 1.0), true, false),
            track(talk(100.0, 1.0), false, true),
        ];
        // The one in the language is out: the other two back each other.
        assert_eq!(reference(&all), Some(0));
        assert_eq!(reference(&all[1..2]), Some(0));
    }
}
