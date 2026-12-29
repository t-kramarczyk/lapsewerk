//! A sequence of frames and what can be learned from their capture times.

use std::path::PathBuf;

use crate::exposure::Exposure;

/// One frame of a sequence.
#[derive(Debug, Clone, PartialEq)]
pub struct Frame {
    /// The original file; never written to.
    pub path: PathBuf,
    /// Capture time in milliseconds since the Unix epoch (camera clock, no time zone).
    pub captured_ms: Option<i64>,
    /// Camera settings, when the file has them.
    pub exposure: Option<Exposure>,
}

/// Timing of a sequence.
#[derive(Debug, Clone, PartialEq)]
pub struct Timing {
    /// Median time between consecutive frames, in milliseconds.
    pub interval_ms: i64,
    /// Frames that follow a pause noticeably longer than the interval (the shoot was interrupted,
    /// a card was changed, or frames are missing).
    pub gaps_before: Vec<usize>,
    /// Frames whose capture time is earlier than the frame before (files out of order, or the camera
    /// clock was changed).
    pub out_of_order: Vec<usize>,
}

/// A pause counts as a gap when it is longer than one and a half intervals (at least one frame is
/// missing), as `quality::missing_frames` counts them.
const GAP_HALVES: i64 = 3;

/// Timing of `frames` in file order; `None` when fewer than two frames have capture times.
#[must_use]
pub fn timing(frames: &[Frame]) -> Option<Timing> {
    let times: Vec<(usize, i64)> = frames
        .iter()
        .enumerate()
        .filter_map(|(i, f)| Some((i, f.captured_ms?)))
        .collect();
    let mut deltas: Vec<i64> = times
        .windows(2)
        .filter_map(|w| match w {
            [(_, a), (_, b)] if b >= a => Some(b - a),
            _ => None,
        })
        .collect();
    if deltas.is_empty() {
        return None;
    }
    deltas.sort_unstable();
    let interval_ms = deltas.get(deltas.len() / 2).copied()?;
    let mut gaps_before = Vec::new();
    let mut out_of_order = Vec::new();
    for w in times.windows(2) {
        let [(_, a), (j, b)] = w else { continue };
        if b < a {
            out_of_order.push(*j);
        } else if interval_ms > 0 && (b - a).saturating_mul(2) > GAP_HALVES.saturating_mul(interval_ms) {
            gaps_before.push(*j);
        }
    }
    Some(Timing {
        interval_ms,
        gaps_before,
        out_of_order,
    })
}

/// Frames at a series' start or end set apart from the rest by a long pause: test shots taken
/// before the series was started, or frames after it was stopped. Only offered to be left out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct StrayEnds {
    /// Frames before the series (0: none).
    pub lead: usize,
    /// From the first of them to the series' first frame (ms).
    pub lead_pause_ms: i64,
    /// Frames after the series (0: none).
    pub trail: usize,
    /// From the series' last frame to the last of them (ms).
    pub trail_pause_ms: i64,
}

/// A pause sets frames apart as strays when it is at least this many intervals…
const STRAY_INTERVALS: i64 = 4;

/// …and at least this long (ms): a card changed in a hurry is not a series stopped. (A test shot
/// looked at on the camera and the settings changed: about a minute.)
const STRAY_PAUSE_MS: i64 = 30_000;

/// The frames at the start and end of `frames` cut off from the series by a long pause
/// ([`STRAY_INTERVALS`], [`STRAY_PAUSE_MS`]), at most a quarter of the frames at each end; with
/// several such pauses near an end, the one nearest the series.
#[must_use]
pub fn stray_ends(frames: &[Frame], timing: &Timing) -> StrayEnds {
    let n = frames.len();
    let most = n / 4;
    let pause = |j: usize| -> Option<i64> {
        let b = frames.get(j)?.captured_ms?;
        let a = frames.get(j.checked_sub(1)?)?.captured_ms?;
        let p = b - a;
        (p >= STRAY_PAUSE_MS && p >= timing.interval_ms.saturating_mul(STRAY_INTERVALS)).then_some(p)
    };
    let mut ends = StrayEnds::default();
    for &j in &timing.gaps_before {
        if j > most {
            break;
        }
        if pause(j).is_some() {
            ends.lead = j;
        }
    }
    for &j in timing.gaps_before.iter().rev() {
        if n - j > most || j <= ends.lead {
            break;
        }
        if pause(j).is_some() {
            ends.trail = n - j;
        }
    }
    // How long before the series the first test shot was taken (after it, the last one): what
    // people remember, not the last pause alone.
    let at = |i: usize| frames.get(i).and_then(|f| f.captured_ms);
    if ends.lead > 0
        && let (Some(a), Some(b)) = (at(0), at(ends.lead))
    {
        ends.lead_pause_ms = b - a;
    }
    if ends.trail > 0
        && let (Some(a), Some(b)) = (at(n - ends.trail - 1), at(n - 1))
    {
        ends.trail_pause_ms = b - a;
    }
    ends
}

/// [`stray_ends`] with the frames `besides` not counted (photos of another shoot kept in the series: their
/// times say nothing of its start or end). The counts are of `frames`, those besides among the strays
/// included, so `--skip-first`/`--skip-last` with them leave out what is said.
#[must_use]
pub fn stray_ends_besides(frames: &[Frame], besides: &[usize]) -> StrayEnds {
    let kept: Vec<usize> = (0..frames.len()).filter(|i| !besides.contains(i)).collect();
    let own: Vec<Frame> = kept.iter().filter_map(|&i| frames.get(i).cloned()).collect();
    let Some(t) = timing(&own) else {
        return StrayEnds::default();
    };
    let mut s = stray_ends(&own, &t);
    if s.lead > 0 {
        s.lead = kept.get(s.lead).copied().unwrap_or(s.lead);
    }
    if s.trail > 0
        && let Some(&first) = kept.get(own.len() - s.trail)
    {
        s.trail = frames.len() - first;
    }
    s
}

/// What is known of a photo before it is opened, read from its EXIF: when and with what it was
/// taken ([`foreign`]).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Shot {
    /// Capture time in milliseconds since the Unix epoch (camera clock, no time zone).
    pub captured_ms: Option<i64>,
    /// The camera's make and model as recorded.
    pub camera: Option<String>,
    /// The camera's serial number, when recorded.
    pub serial: Option<String>,
    /// The lens model, when recorded (a manual lens on an adapter has none).
    pub lens: Option<String>,
    /// The focal length in tenths of a millimetre, when recorded.
    pub focal_tenths: Option<u32>,
    /// Width and height as recorded (another crop of the sensor differs), when recorded.
    pub size: Option<(u32, u32)>,
    /// Whether the photo is upright, when recorded.
    pub upright: Option<bool>,
}

/// Why a photo does not belong to the series ([`foreign`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForeignWhy {
    /// Its capture time lies far from the series' (another day, another shoot), or jumps out of
    /// the series' course and back.
    Time,
    /// Taken with another camera (model or serial number) than the rest.
    Camera,
    /// Taken with another lens than the rest (its time fits).
    Lens,
}

/// A photo that does not belong to the series, by its place in the list given to [`foreign`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Foreign {
    pub at: usize,
    pub why: ForeignWhy,
}

/// Consecutive photos further apart than this many intervals (and [`RUN_BREAK_MS`]) start a new run
/// of photos when looking for foreign ones; so does a step back in time.
const RUN_BREAK_INTERVALS: i64 = 10;
const RUN_BREAK_MS: i64 = 5 * 60_000;

/// A run further than this from the series (and [`FAR_INTERVALS`] intervals) was taken at another
/// shoot: a series paused for a while (clouds, a battery) stays one series.
const FAR_MS: i64 = 3 * 3_600_000;
const FAR_INTERVALS: i64 = 100;

/// A few photos the series runs on across as if they were not there, taken more than this long
/// (and [`INSERTED_OUTSIDE_INTERVALS`] intervals) before or after their neighbours, are foreign too.
const INSERTED_OUTSIDE_MS: i64 = 10 * 60_000;
const INSERTED_OUTSIDE_INTERVALS: i64 = 10;
const INSERTED_MOST: usize = 3;

/// At most this share of the photos (and at least [`FOREIGN_FEW`]) is called foreign for one reason:
/// more is not a stray photo but a second series (several nights joined, two cameras on purpose).
const FOREIGN_SHARE: usize = 20;
const FOREIGN_FEW: usize = 3;

/// Photos that do not belong to the series: taken at another time (another day, or out of the
/// series' course: files from another shoot with the same numbers), or with another camera or lens.
///
/// Times are compared in runs of photos taken one after another ([`RUN_BREAK_INTERVALS`]); the
/// largest run is the series, and runs within [`FAR_MS`] of it join it one by one (pauses, test
/// shots, a series across midnight, files out of order after the numbers rolled over). The typical
/// interval is the median step, so pauses and a changed interval do not move it. Exposure is never
/// looked at: a day-to-night series changes it on purpose.
#[must_use]
pub fn foreign(shots: &[Shot]) -> Vec<Foreign> {
    parts(shots).0
}

/// Photos that differ from the series as [`foreign`] ones do (another time, camera or lens), but too
/// many to be stray photos (more than [`FOREIGN_SHARE`]): a second series joined on purpose, or a mix-up.
/// Never left out, only said; each photo once (by time first).
#[must_use]
pub fn mixed(shots: &[Shot]) -> Vec<Foreign> {
    parts(shots).1
}

/// [`foreign`] and [`mixed`].
fn parts(shots: &[Shot]) -> (Vec<Foreign>, Vec<Foreign>) {
    let n = shots.len();
    let most = (n / FOREIGN_SHARE).max(FOREIGN_FEW);
    let mut why: Vec<Option<ForeignWhy>> = vec![None; n];
    let mut many: Vec<Option<ForeignWhy>> = vec![None; n];
    let (in_time, too_many) = foreign_in_time(shots, most);
    for at in too_many {
        if let Some(w) = many.get_mut(at) {
            *w = Some(ForeignWhy::Time);
        }
    }
    for at in in_time {
        if let Some(w) = why.get_mut(at) {
            *w = Some(ForeignWhy::Time);
        }
    }
    // Another camera, then another lens, among the photos whose time fits: the few that differ from
    // the most common one.
    for reason in [ForeignWhy::Camera, ForeignWhy::Lens] {
        let candidates: Vec<usize> = (0..n)
            .filter(|&i| {
                why.get(i).is_some_and(Option::is_none)
                    && many.get(i).is_some_and(Option::is_none)
                    && shots.get(i).is_some_and(|s| gear_known(s, reason))
            })
            .collect();
        // The most common: the one most others record exactly so (a serial number missing in a few
        // files does not make them the measure).
        let Some(common) = candidates
            .iter()
            .filter_map(|&i| shots.get(i))
            .max_by_key(|s| {
                candidates
                    .iter()
                    .filter(|&&j| {
                        shots.get(j).is_some_and(|o| {
                            (&o.camera, &o.serial, &o.lens) == (&s.camera, &s.serial, &s.lens)
                        })
                    })
                    .count()
            })
            .cloned()
        else {
            continue;
        };
        let odd: Vec<usize> = candidates
            .into_iter()
            .filter(|&i| shots.get(i).is_some_and(|s| gear_differs(&common, s, reason)))
            .collect();
        let list = if odd.len() <= most { &mut why } else { &mut many };
        for at in odd {
            if let Some(w) = list.get_mut(at) {
                *w = Some(reason);
            }
        }
    }
    let listed = |v: Vec<Option<ForeignWhy>>| -> Vec<Foreign> {
        v.into_iter()
            .enumerate()
            .filter_map(|(at, w)| Some(Foreign { at, why: w? }))
            .collect()
    };
    (listed(why), listed(many))
}

/// Whether `s` records the camera (or the lens) at all: a manual lens on an adapter names none.
fn gear_known(s: &Shot, what: ForeignWhy) -> bool {
    match what {
        ForeignWhy::Camera => s.camera.is_some(),
        ForeignWhy::Lens => s.lens.as_deref().is_some_and(|l| !l.trim().is_empty()),
        ForeignWhy::Time => false,
    }
}

/// Whether `b` was taken with another camera (or lens) than `a`; a serial number counts only where
/// both record one.
fn gear_differs(a: &Shot, b: &Shot, what: ForeignWhy) -> bool {
    match what {
        ForeignWhy::Camera => {
            a.camera != b.camera || matches!((&a.serial, &b.serial), (Some(x), Some(y)) if x != y)
        }
        ForeignWhy::Lens => a.lens != b.lens,
        ForeignWhy::Time => false,
    }
}

/// The photos [`foreign`] finds by time, at most `most` of them; and those found so but too many (runs
/// of more than `most` photos far from the series, or more than `most` in all).
fn foreign_in_time(shots: &[Shot], most: usize) -> (Vec<usize>, Vec<usize>) {
    let times: Vec<(usize, i64)> = shots
        .iter()
        .enumerate()
        .filter_map(|(i, s)| Some((i, s.captured_ms?)))
        .collect();
    if times.len() < 3 {
        return (Vec::new(), Vec::new());
    }
    let mut steps: Vec<i64> = times
        .windows(2)
        .filter_map(|w| match w {
            [(_, a), (_, b)] if b > a => Some(b - a),
            _ => None,
        })
        .collect();
    steps.sort_unstable();
    // Identical times (a burst, or no seconds recorded): a second.
    let interval = steps.get(steps.len() / 2).copied().unwrap_or(0).max(1000);
    let brk = RUN_BREAK_MS.max(interval.saturating_mul(RUN_BREAK_INTERVALS));
    let mut runs: Vec<Vec<(usize, i64)>> = Vec::new();
    for &(i, t) in &times {
        match runs.last_mut() {
            Some(run) if run.last().is_some_and(|&(_, p)| t >= p && t - p <= brk) => run.push((i, t)),
            _ => runs.push(vec![(i, t)]),
        }
    }
    let span = |run: &[(usize, i64)]| -> (i64, i64) {
        run.iter()
            .fold((i64::MAX, i64::MIN), |(lo, hi), &(_, t)| (lo.min(t), hi.max(t)))
    };
    let Some(core) = (0..runs.len()).max_by_key(|&k| (runs.get(k).map_or(0, Vec::len), std::cmp::Reverse(k)))
    else {
        return (Vec::new(), Vec::new());
    };
    let (mut lo, mut hi) = runs.get(core).map_or((0, 0), |r| span(r));
    let far = FAR_MS.max(interval.saturating_mul(FAR_INTERVALS));
    let mut joined = vec![false; runs.len()];
    if let Some(j) = joined.get_mut(core) {
        *j = true;
    }
    loop {
        let mut grew = false;
        for (k, run) in runs.iter().enumerate() {
            if joined.get(k).copied().unwrap_or(true) {
                continue;
            }
            let (a, b) = span(run);
            if a <= hi.saturating_add(far) && b >= lo.saturating_sub(far) {
                if let Some(j) = joined.get_mut(k) {
                    *j = true;
                }
                lo = lo.min(a);
                hi = hi.max(b);
                grew = true;
            }
        }
        if !grew {
            break;
        }
    }
    let mut found: Vec<usize> = Vec::new();
    let mut too_many: Vec<usize> = Vec::new();
    for (k, run) in runs.iter().enumerate() {
        if !joined.get(k).copied().unwrap_or(true) {
            if run.len() <= most {
                &mut found
            } else {
                &mut too_many
            }
            .extend(run.iter().map(|&(i, _)| i));
        }
    }
    // A few photos between two runs that go on into each other as if they were not there, taken
    // well before or after them: files of another shoot that share numbers with the series.
    let outside = INSERTED_OUTSIDE_MS.max(interval.saturating_mul(INSERTED_OUTSIDE_INTERVALS));
    for k in 1..runs.len().saturating_sub(1) {
        let (Some(before), Some(run), Some(after)) = (runs.get(k - 1), runs.get(k), runs.get(k + 1)) else {
            continue;
        };
        let (Some(&(_, last)), Some(&(_, next))) = (before.last(), after.first()) else {
            continue;
        };
        let (a, b) = span(run);
        let room = (run.len() as i64 + 1).saturating_mul(interval).saturating_mul(2);
        if run.len() <= INSERTED_MOST
            && next >= last
            && next - last <= room
            && (b < last.saturating_sub(outside) || a > next.saturating_add(outside))
        {
            found.extend(run.iter().map(|&(i, _)| i));
        }
    }
    found.sort_unstable();
    found.dedup();
    if found.len() > most {
        too_many.append(&mut found);
    }
    too_many.sort_unstable();
    too_many.dedup();
    (found, too_many)
}

/// The calendar day of a time in milliseconds since the Unix epoch: (year, month, day).
#[must_use]
pub fn day_of(ms: i64) -> (i64, u32, u32) {
    // Howard Hinnant's days-to-civil.
    let z = ms.div_euclid(86_400_000) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(ms: Option<i64>) -> Frame {
        Frame {
            path: PathBuf::from("x.arw"),
            captured_ms: ms,
            exposure: None,
        }
    }

    fn shot(ms: i64) -> Shot {
        Shot {
            captured_ms: Some(ms),
            camera: Some("SONY ILCE-6400".into()),
            serial: None,
            lens: Some("E 11mm F1.8".into()),
            ..Shot::default()
        }
    }

    const DAY: i64 = 86_400_000;

    #[test]
    fn a_foreign_photo_kept_near_the_end_makes_no_test_shots_of_the_last_ones() {
        // 60 photos every 35 s, one of another night kept as the 46th: the 15 after it are the series.
        let start = 20_107 * DAY;
        let mut frames: Vec<Frame> = (0..60).map(|k| frame(Some(start + k * 35_000))).collect();
        frames.insert(45, frame(Some(start - 120 * DAY)));
        let t = timing(&frames).unwrap();
        assert!(
            stray_ends(&frames, &t).trail > 0,
            "the photo makes the last ones look apart"
        );
        assert_eq!(stray_ends_besides(&frames, &[45]), StrayEnds::default());
        // Real test shots after the series stay said, counted with the foreign photo among them.
        let mut late = frames.clone();
        late.push(frame(Some(start + 60 * 35_000 + 600_000)));
        late.insert(55, frame(Some(start - 120 * DAY)));
        let s = stray_ends_besides(&late, &[45, 55]);
        assert_eq!(s.trail, 1);
        late.push(frame(Some(start - 120 * DAY)));
        assert_eq!(stray_ends_besides(&late, &[45, 55, 63]).trail, 2);
    }

    #[test]
    fn a_large_block_of_another_day_is_said_not_left_out() {
        // 234 photos of one evening, and 20 of another day with another lens put in after them.
        let start = 20_107 * DAY + 17 * 3_600_000;
        let mut shots: Vec<Shot> = (0..234).map(|k| shot(start + k * 35_000)).collect();
        let other = 20_100 * DAY + 10 * 3_600_000;
        shots.extend((0..20).map(|k| Shot {
            lens: Some("Viltrox 25mm".into()),
            ..shot(other + k * 2_000)
        }));
        assert!(foreign(&shots).is_empty());
        let m = mixed(&shots);
        assert_eq!(m.len(), 20, "{m:?}");
        assert!(m.iter().all(|f| f.why == ForeignWhy::Time && f.at >= 234));
        // The same 20 at the series' time, only another lens: said by their lens.
        let mut lens: Vec<Shot> = (0..254).map(|k| shot(start + k * 35_000)).collect();
        for s in lens.iter_mut().skip(234) {
            s.lens = Some("Viltrox 25mm".into());
        }
        assert!(foreign(&lens).is_empty());
        let m = mixed(&lens);
        assert_eq!(m.len(), 20);
        assert!(m.iter().all(|f| f.why == ForeignWhy::Lens));
        // One series alone: nothing.
        assert!(mixed(&lens[..234]).is_empty());
    }

    #[test]
    fn photos_of_another_night_with_the_same_numbers_are_foreign() {
        // 234 photos every 35 s on 19 Jan; three from a night in September among them by name.
        let start = 20_107 * DAY + 17 * 3_600_000;
        let mut shots: Vec<Shot> = (0..234).map(|k| shot(start + k * 35_000)).collect();
        let sept = 19_978 * DAY + 21 * 3_600_000;
        shots[85] = shot(sept);
        shots[113] = shot(sept + 464_000);
        shots[114] = shot(sept + 474_000);
        let f = foreign(&shots);
        assert_eq!(f.iter().map(|f| f.at).collect::<Vec<_>>(), vec![85, 113, 114]);
        assert!(f.iter().all(|f| f.why == ForeignWhy::Time));
        assert_eq!(day_of(sept), (2024, 9, 12));
        assert_eq!(day_of(start), (2025, 1, 19));
    }

    #[test]
    fn pauses_midnight_interval_changes_and_rolled_over_numbers_are_no_foreign_photos() {
        let at = |k: i64| shot(20_000 * DAY + 22 * 3_600_000 + k * 5000);
        // Across midnight, with a 25 min pause, then every 30 s instead of 5 s.
        let mut shots: Vec<Shot> = (0..300).map(at).collect();
        shots.extend((0..100).map(|k| at(600 + k)));
        shots.extend((0..60).map(|k| at(700 + k * 6)));
        assert!(foreign(&shots).is_empty());
        // A two-hour pause (clouds) and test shots ten minutes before: one series.
        let mut shots: Vec<Shot> = (0..3).map(|k| at(k * 30)).collect();
        shots.extend((0..200).map(|k| at(200 + k)));
        shots.extend((0..200).map(|k| at(200 + 200 + 1440 + k)));
        assert!(foreign(&shots).is_empty());
        // The numbers rolled over (DSC00001 sorts first): the later photos come first in the list.
        let mut shots: Vec<Shot> = (100..150).map(at).collect();
        shots.extend((0..100).map(at));
        assert!(foreign(&shots).is_empty());
        // Several nights joined on purpose: no night is foreign.
        let mut shots = Vec::new();
        for night in 0..3 {
            shots.extend((0..100).map(|k| shot(20_000 * DAY + night * DAY + 21 * 3_600_000 + k * 30_000)));
        }
        assert!(foreign(&shots).is_empty());
        // Exposure is never looked at; photos without time are left alone.
        let mut shots: Vec<Shot> = (0..50).map(at).collect();
        shots[20].captured_ms = None;
        assert!(foreign(&shots).is_empty());
    }

    #[test]
    fn a_photo_from_earlier_the_same_day_in_the_middle_is_foreign() {
        let at = |k: i64| shot(20_000 * DAY + 18 * 3_600_000 + k * 10_000);
        let mut shots: Vec<Shot> = (0..100).map(at).collect();
        // An hour before, sorted in by its number.
        shots[50] = shot(20_000 * DAY + 17 * 3_600_000);
        let f = foreign(&shots);
        assert_eq!(
            f,
            vec![Foreign {
                at: 50,
                why: ForeignWhy::Time
            }]
        );
    }

    #[test]
    fn another_camera_or_lens_is_foreign_when_few() {
        let at = |k: i64| shot(20_000 * DAY + k * 10_000);
        let mut shots: Vec<Shot> = (0..100).map(at).collect();
        shots[10].camera = Some("SONY ILCE-7M3".into());
        shots[60].lens = Some("FE 24mm F1.4 GM".into());
        // An adapted lens names none: not foreign.
        shots[70].lens = None;
        let f = foreign(&shots);
        assert_eq!(
            f,
            vec![
                Foreign {
                    at: 10,
                    why: ForeignWhy::Camera
                },
                Foreign {
                    at: 60,
                    why: ForeignWhy::Lens
                }
            ]
        );
        // The serial number tells two bodies of one model apart; one missing does not.
        let mut shots: Vec<Shot> = (0..100).map(at).collect();
        for s in &mut shots {
            s.serial = Some("111".into());
        }
        shots[5].serial = Some("222".into());
        shots[6].serial = None;
        assert_eq!(
            foreign(&shots),
            vec![Foreign {
                at: 5,
                why: ForeignWhy::Camera
            }]
        );
        // Half with each camera: two cameras on purpose, nothing foreign.
        let mut shots: Vec<Shot> = (0..100).map(at).collect();
        for s in shots.iter_mut().skip(50) {
            s.camera = Some("SONY ILCE-7M3".into());
        }
        assert!(foreign(&shots).is_empty());
    }

    #[test]
    fn interval_gaps_and_order() {
        let frames: Vec<Frame> = [0, 5000, 10_000, 15_000, 60_000, 65_000, 64_000]
            .into_iter()
            .map(|t| frame(Some(t)))
            .collect();
        let t = timing(&frames).unwrap();
        assert_eq!(t.interval_ms, 5000);
        assert_eq!(t.gaps_before, vec![4]);
        assert_eq!(t.out_of_order, vec![6]);
    }

    #[test]
    fn missing_times() {
        assert_eq!(timing(&[frame(Some(1)), frame(None)]), None);
        let t = timing(&[frame(Some(0)), frame(None), frame(Some(2000)), frame(Some(4000))]).unwrap();
        assert_eq!(t.interval_ms, 2000);
        assert!(t.gaps_before.is_empty());
    }

    #[test]
    fn test_shots_before_and_after() {
        // Three test shots minutes apart, then 40 frames every 5 s, then one more 10 min later.
        let mut times = vec![0, 120_000, 240_000];
        times.extend((0..40).map(|k| 600_000 + k * 5000));
        times.push(600_000 + 39 * 5000 + 600_000);
        let frames: Vec<Frame> = times.iter().map(|t| frame(Some(*t))).collect();
        let t = timing(&frames).unwrap();
        let s = stray_ends(&frames, &t);
        assert_eq!((s.lead, s.lead_pause_ms), (3, 600_000));
        assert_eq!((s.trail, s.trail_pause_ms), (1, 600_000));
        // A card changed in 25 s near the start, or a long pause in the middle: no strays.
        let mut times: Vec<i64> = (0..5).map(|k| k * 5000).collect();
        times.extend((0..35).map(|k| 45_000 + k * 5000));
        times.extend((0..40).map(|k| 600_000 + k * 5000));
        let frames: Vec<Frame> = times.iter().map(|t| frame(Some(*t))).collect();
        let t = timing(&frames).unwrap();
        assert_eq!(stray_ends(&frames, &t), StrayEnds::default());
    }
}
