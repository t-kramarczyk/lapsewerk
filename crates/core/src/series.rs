//! The series in a folder that holds more than one: photos taken one after another in a steady rhythm
//! with the same camera, lens and framing, told apart from each other and from single photos. Only
//! proposed; what does not belong to a series *chosen* is found by [`crate::sequence::foreign`].

use crate::sequence::Shot;

/// A series found: its photos by their place in the list given to [`find`], in that order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Series {
    pub photos: Vec<usize>,
    /// The typical time from one photo to the next (ms).
    pub interval_ms: i64,
    /// Capture time of its earliest and its latest photo (ms, camera clock).
    pub from_ms: i64,
    pub to_ms: i64,
}

/// What [`find`] makes of a folder.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Found {
    /// By the time they start.
    pub series: Vec<Series>,
    /// Photos in none: single pictures, test shots, photos without a capture time.
    pub singles: Vec<usize>,
}

/// Fewer photos in a rhythm are no series.
const FEWEST: usize = 10;

/// Faster than this (ms) the finger on the button makes a rhythm too: more photos are asked for.
const QUICK_MS: i64 = 2_500;
const FEWEST_QUICK: usize = 40;

/// Faster still is a camera's burst.
const BURST_MS: i64 = 400;

/// A pause of at least this many intervals and this long (ms) may be where one series ends and the
/// next starts…
const PAUSE_INTERVALS: i64 = 4;
const PAUSE_MS: i64 = 20_000;

/// …but one series goes on over it while the picture stays the same, up to this long (ms) and this many
/// intervals (as for [`crate::sequence::foreign`]); without a look at the pictures, up to
/// [`BLIND_MS`] with the same interval before and after.
const LONGEST_MS: i64 = 3 * 3_600_000;
const LONGEST_INTERVALS: i64 = 100;
const BLIND_MS: i64 = 30 * 60_000;

/// Steps looked at on either side for the interval there (it changes in the course of a series from
/// day to night).
const AROUND: usize = 7;

/// The share of the steps that keep to the interval around them, in percent, that makes a rhythm; of a
/// short one (fewer than [`SHORT`] photos) more: a few pictures by hand fall into one by chance.
const STEADY_PERCENT: usize = 70;
const SHORT: usize = 30;
const SHORT_STEADY_PERCENT: usize = 90;

/// The series in `shots`. `same_view` says whether two photos show the same picture (the camera was
/// not moved between them), `None` when it cannot tell; asked only at the few pauses where the times
/// leave it open.
#[must_use]
pub fn find(shots: &[Shot], same_view: &mut dyn FnMut(usize, usize) -> Option<bool>) -> Found {
    let mut found = Found::default();
    for camera in by_camera(shots) {
        for part in by_gear(shots, camera) {
            split_by_time(shots, &part, same_view, &mut found);
        }
    }
    for s in &mut found.series {
        s.photos.sort_unstable();
    }
    found
        .series
        .sort_by_key(|s| (s.from_ms, s.photos.first().copied()));
    let mut of_series = vec![false; shots.len()];
    for &i in found.series.iter().flat_map(|s| &s.photos) {
        if let Some(o) = of_series.get_mut(i) {
            *o = true;
        }
    }
    found.singles = of_series
        .iter()
        .enumerate()
        .filter_map(|(i, of)| (!of).then_some(i))
        .collect();
    found
}

/// A photo with a capture time: its place in the list, and the time.
type Timed = (usize, i64);

/// The photos with a time, each camera's for itself (two cameras may have worked at once), by time. A
/// photo without a serial number goes with the first camera of its model.
fn by_camera(shots: &[Shot]) -> Vec<Vec<Timed>> {
    let mut cameras: Vec<(&Shot, Vec<Timed>)> = Vec::new();
    for (i, s) in shots.iter().enumerate() {
        let Some(t) = s.captured_ms else { continue };
        let same = |c: &Shot| {
            c.camera == s.camera && !matches!((&c.serial, &s.serial), (Some(a), Some(b)) if a != b)
        };
        match cameras.iter_mut().find(|(c, _)| same(c)) {
            Some((_, list)) => list.push((i, t)),
            None => cameras.push((s, vec![(i, t)])),
        }
    }
    cameras
        .into_iter()
        .map(|(_, mut list)| {
            list.sort_by_key(|&(i, t)| (t, i));
            list
        })
        .collect()
}

/// `photos` (by time) cut wherever lens, focal length, or picture size change.
fn by_gear(shots: &[Shot], photos: Vec<Timed>) -> Vec<Vec<Timed>> {
    let mut parts: Vec<Vec<Timed>> = Vec::new();
    // What the part's photos have said so far: one that names no lens does not hide a change.
    let (mut lens, mut focal, mut size) = (None, None, None);
    for (i, t) in photos {
        let Some(s) = shots.get(i) else { continue };
        let named = s.lens.as_ref().filter(|l| !l.trim().is_empty());
        let other = matches!((lens, named), (Some(a), Some(b)) if a != b)
            || matches!((size, s.size), (Some(a), Some(b)) if a != b)
            || matches!((focal, s.focal_tenths), (Some(a), Some(b)) if !same_focal(a, b));
        if other || parts.is_empty() {
            parts.push(Vec::new());
            (lens, focal, size) = (None, None, None);
        }
        lens = lens.or(named);
        focal = focal.or(s.focal_tenths);
        size = size.or(s.size);
        if let Some(p) = parts.last_mut() {
            p.push((i, t));
        }
    }
    parts
}

/// Within 3 %: a zoom's reading moves a little with focus.
fn same_focal(a: u32, b: u32) -> bool {
    u64::from(a.abs_diff(b)) * 100 <= u64::from(a.max(b)) * 3
}

fn median(steps: &[i64]) -> Option<i64> {
    let mut s = steps.to_vec();
    s.sort_unstable();
    s.get(s.len() / 2).copied()
}

/// The time from each photo to the next.
fn steps(photos: &[Timed]) -> Vec<i64> {
    photos
        .windows(2)
        .filter_map(|w| match w {
            [(_, a), (_, b)] => Some(b - a),
            _ => None,
        })
        .collect()
}

/// Whether `step` keeps to the interval `i`. `fine`: the times have fractions of a second (many cameras
/// record whole ones). A quick rhythm is told from a finger on the button only by how even it is.
fn keeps_to(step: i64, i: i64, fine: bool) -> bool {
    let play = match (i < QUICK_MS, fine) {
        (true, true) => i / 8 + 50,
        (true, false) => 0,
        (false, true) => (i / 4).max(700),
        (false, false) => (i / 4).max(1_050),
    };
    (step - i).abs() <= play
}

/// The series in one part of a camera's photos, into `found`.
fn split_by_time(
    shots: &[Shot],
    part: &[Timed],
    same_view: &mut dyn FnMut(usize, usize) -> Option<bool>,
    found: &mut Found,
) {
    let steps = steps(part);
    let fine = part.iter().any(|&(_, t)| t % 1000 != 0);
    // First the stretches between longer pauses, each made to series of its own…
    let mut stretches: Vec<Series> = Vec::new();
    let mut start = 0;
    for k in 0..=steps.len() {
        let ends = steps.get(k).is_none_or(|&step| {
            let before = steps.get(k.saturating_sub(AROUND).max(start)..k).and_then(median);
            let after = steps
                .get(k + 1..(k + 1 + AROUND).min(steps.len()))
                .and_then(median);
            let slower = before.max(after).unwrap_or(0).max(1_000);
            step >= PAUSE_MS && step >= slower.saturating_mul(PAUSE_INTERVALS)
        });
        if ends {
            if let Some(s) = part.get(start..=k) {
                rhythm(s, fine, &mut stretches);
            }
            start = k + 1;
        }
    }
    // …then those joined again that are one series with a pause in it.
    let mut last: Option<Series> = None;
    for s in stretches {
        match last.as_mut() {
            Some(l) if goes_on(shots, l, &s, same_view) => {
                l.photos.extend(&s.photos);
                l.to_ms = s.to_ms;
                if s.photos.len() * 2 > l.photos.len() {
                    l.interval_ms = s.interval_ms;
                }
            }
            _ => found.series.extend(last.replace(s)),
        }
    }
    found.series.extend(last);
}

/// Whether `b` is `a` going on after a pause.
fn goes_on(
    shots: &[Shot],
    a: &Series,
    b: &Series,
    same_view: &mut dyn FnMut(usize, usize) -> Option<bool>,
) -> bool {
    let pause = b.from_ms - a.to_ms;
    let (low, high) = (
        a.interval_ms.min(b.interval_ms).max(1_000),
        a.interval_ms.max(b.interval_ms).max(1_000),
    );
    if pause > LONGEST_MS.max(high.saturating_mul(LONGEST_INTERVALS)) {
        return false;
    }
    let (Some(&from), Some(&to)) = (a.photos.last(), b.photos.first()) else {
        return false;
    };
    // Turned from wide to upright in the pause (a camera pointing at the zenith may note either way:
    // only when each side is of one mind).
    let upright = |s: &Series| {
        let mut all = s.photos.iter().filter_map(|&i| shots.get(i)?.upright);
        let first = all.next()?;
        all.all(|u| u == first).then_some(first)
    };
    if matches!((upright(a), upright(b)), (Some(x), Some(y)) if x != y) {
        return false;
    }
    same_view(from, to).unwrap_or(pause <= BLIND_MS && keeps_to(high, low, false))
}

/// Adds `photos` (no longer pause among them) to `out` when they were taken in a rhythm; when only a
/// stretch of them was (single shots right before it), that stretch.
fn rhythm(photos: &[Timed], fine: bool, out: &mut Vec<Series>) {
    let steps = steps(photos);
    let steady: Vec<bool> = (0..steps.len())
        .map(|k| {
            let near = steps.get(k.saturating_sub(AROUND / 2)..(k + AROUND / 2 + 1).min(steps.len()));
            matches!((steps.get(k), near.and_then(median)), (Some(&s), Some(m)) if keeps_to(s, m, fine))
        })
        .collect();
    // The longest stretch that starts and ends in the rhythm and keeps it on the whole.
    let mut best: Option<(usize, usize)> = None;
    let mut from = 0;
    while from < steady.len() {
        if !settled(&steady, from) {
            from += 1;
            continue;
        }
        let (mut to, mut kept) = (from, 0);
        for k in from..steady.len() {
            if steady.get(k) == Some(&true) {
                kept += 1;
                if kept * 100 >= (k + 1 - from) * STEADY_PERCENT {
                    to = k + 1;
                }
            }
        }
        if best.is_none_or(|(a, b)| to - from > b - a) {
            best = Some((from, to));
        }
        from = to.max(from + 1);
    }
    let Some((from, to)) = best else { return };
    let Some(own) = photos.get(from..=to) else { return };
    let Some(interval_ms) = steps.get(from..to).and_then(median) else {
        return;
    };
    let fewest = if interval_ms < QUICK_MS {
        FEWEST_QUICK
    } else {
        FEWEST
    };
    let kept = steady
        .get(from..to)
        .map_or(0, |s| s.iter().filter(|&&k| k).count());
    if interval_ms < BURST_MS
        || own.len() < fewest
        || (own.len() < SHORT && kept * 100 < (to - from) * SHORT_STEADY_PERCENT)
    {
        return;
    }
    let (Some(&(_, from_ms)), Some(&(_, to_ms))) = (own.first(), own.last()) else {
        return;
    };
    out.push(Series {
        photos: own.iter().map(|&(i, _)| i).collect(),
        interval_ms,
        from_ms,
        to_ms,
    });
    // More before and after it (a series right after another, its interval changed): looked at alike.
    if let Some(rest) = photos.get(..from).filter(|r| r.len() >= FEWEST) {
        let mut before = Vec::new();
        rhythm(rest, fine, &mut before);
        let at = out.len().saturating_sub(1);
        out.splice(at..at, before);
    }
    if let Some(rest) = photos.get(to + 1..).filter(|r| r.len() >= FEWEST) {
        rhythm(rest, fine, out);
    }
}

/// Whether the rhythm is there from step `from` on: this step and the two after it keep to it.
fn settled(steady: &[bool], from: usize) -> bool {
    steady.get(from..from + 3).is_some_and(|s| s.iter().all(|&k| k))
}

/// Whether the folder is worth asking about: two or more series, or one among many single photos (a few
/// strays are left out by themselves, [`crate::sequence::foreign`]).
#[must_use]
pub fn worth_asking(found: &Found) -> bool {
    let own = found.series.iter().map(|s| s.photos.len()).sum::<usize>();
    found.series.len() > 1 || (found.series.len() == 1 && found.singles.len() * 10 > own)
}

#[cfg(test)]
mod tests {
    use super::*;

    const H: i64 = 3_600_000;
    const START: i64 = 20_000 * 24 * H + 20 * H;

    fn shot(ms: i64, focal: u32) -> Shot {
        Shot {
            captured_ms: Some(ms),
            camera: Some("SONY ILCE-6400".into()),
            serial: Some("1".into()),
            lens: Some("E 11mm F1.8".into()),
            focal_tenths: Some(focal),
            size: Some((6000, 4000)),
            upright: Some(false),
        }
    }

    fn every(from: i64, n: i64, step: i64, focal: u32) -> Vec<Shot> {
        (0..n).map(|k| shot(from + k * step, focal)).collect()
    }

    /// Lengths of the series found, and the number of single photos.
    fn lengths(shots: &[Shot], view: Option<bool>) -> (Vec<usize>, usize) {
        let f = find(shots, &mut |_, _| view);
        (f.series.iter().map(|s| s.photos.len()).collect(), f.singles.len())
    }

    #[test]
    fn series_with_single_photos_between_them_are_told_apart() {
        let mut s = every(START, 300, 5_000, 110);
        // Single pictures: no rhythm.
        let mut t = START + H;
        for k in 0..25_i64 {
            t += 7_000 + (k * k * 7_919 + k * 31_337) % 90_000;
            s.push(shot(t, 110));
        }
        s.extend(every(START + 3 * H, 200, 10_000, 110));
        // The same evening right after it, another focal length.
        s.extend(every(START + 3 * H + 201 * 10_000, 120, 10_000, 350));
        assert_eq!(lengths(&s, None), (vec![300, 200, 120], 25));
    }

    #[test]
    fn midnight_a_changing_interval_and_pauses_do_not_cut_a_series() {
        // From 5 s by day to 30 s at night, over midnight.
        let mut t = START + 2 * H;
        let mut s = Vec::new();
        for k in 0..900 {
            s.push(shot(t, 110));
            t += 5_000 + 25_000 * k / 900;
        }
        assert_eq!(lengths(&s, None), (vec![900], 0));
        // Suddenly from 5 s to 30 s: no pause either.
        let mut s = every(START, 100, 5_000, 110);
        s.extend(every(START + 99 * 5_000 + 30_000, 100, 30_000, 110));
        assert_eq!(lengths(&s, None), (vec![200], 0));
        // A battery changed (4 minutes), and clouds waited for (2 hours) with the camera left standing.
        for (pause, view) in [(240_000, None), (2 * H, Some(true))] {
            let mut s = every(START, 100, 10_000, 110);
            s.extend(every(START + 99 * 10_000 + pause, 100, 10_000, 110));
            assert_eq!(lengths(&s, view), (vec![200], 0), "{pause}");
            assert_eq!(lengths(&s, Some(false)), (vec![100, 100], 0), "{pause}");
        }
        // The next evening from the same place: another series, whatever it shows.
        let mut s = every(START, 100, 10_000, 110);
        s.extend(every(START + 24 * H, 100, 10_000, 110));
        assert_eq!(lengths(&s, Some(true)), (vec![100, 100], 0));
        // One photo a day is a series.
        assert_eq!(lengths(&every(START, 200, 24 * H, 110), None), (vec![200], 0));
    }

    #[test]
    fn two_cameras_at_once_are_two_series_and_missing_data_cuts_none() {
        let a = every(START, 100, 10_000, 110);
        let mut b = every(START + 3_000, 100, 10_000, 110);
        for s in &mut b {
            s.serial = Some("2".into());
        }
        let mixed: Vec<Shot> = a
            .iter()
            .zip(&b)
            .flat_map(|(a, b)| [a.clone(), b.clone()])
            .collect();
        let f = find(&mixed, &mut |_, _| None);
        assert_eq!(f.series.len(), 2);
        assert_eq!(f.series[1].photos[..3], [1, 3, 5]);
        let mut c = a.clone();
        c[40].lens = None;
        c[41].focal_tenths = None;
        c[42].serial = None;
        c[43].upright = Some(true);
        assert_eq!(lengths(&c, None), (vec![100], 0));
        c[50].captured_ms = None;
        assert_eq!(lengths(&c, None), (vec![99], 1));
    }

    #[test]
    fn pictures_by_hand_are_no_series() {
        // Quick ones, a second or two apart, and bursts.
        let mut t = START;
        let mut s = Vec::new();
        for k in 0..200_i64 {
            t += [1_000, 2_000, 1_000, 14_000, 0, 0, 6_000, 45_000][(k % 8) as usize] + (k * 37) % 5 * 900;
            s.push(shot(t, 110));
        }
        assert_eq!(lengths(&s, None).0, Vec::<usize>::new());
        // About a second apart for a whole minute, as the finger goes; a timer is even.
        let by_hand = |k: i64| START + k * 1_000 + (k * k * k * 7_919 + k * k * 104_729) % 893;
        let s: Vec<Shot> = (0..60).map(|k| shot(by_hand(k), 110)).collect();
        assert_eq!(lengths(&s, None).0, Vec::<usize>::new());
        assert_eq!(lengths(&every(START, 60, 1_000, 110), None).0, [60]);
        assert_eq!(lengths(&every(START, 60, 190, 110), None).0, Vec::<usize>::new());
        // Three test shots by hand right before the series.
        let mut s = vec![
            shot(START, 110),
            shot(START + 11_000, 110),
            shot(START + 29_000, 110),
        ];
        s.extend(every(START + 40_000, 100, 5_000, 110));
        let (series, singles) = lengths(&s, None);
        assert_eq!(series.len(), 1);
        assert!(series[0] >= 99 && singles <= 4, "{series:?} {singles}");
        let f = find(&s, &mut |_, _| None);
        assert!(
            !worth_asking(&f),
            "a whole series with test shots needs no question"
        );
    }
}
