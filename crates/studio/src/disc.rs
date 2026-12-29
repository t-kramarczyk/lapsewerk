//! The sun or the moon held still in the video (`--hold-disc`): its disc is looked for in every photo
//! ([`lapsewerk_core::disc`]), and the video looks where it is.

use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use lapsewerk_core::disc::{self, Held, Seen, Spot};
use lapsewerk_develop::{DevelopPlan, Output, REC2020_LUMINANCE, Sequence};

use crate::{CANCELLED, Reporter, Step};

/// Long edge (pixels) of the pictures the disc is looked for in: finer than those the brightness is
/// measured on, a tenth of a pixel here is a quarter at 4K.
const EDGE: usize = 1600;

/// Where the disc is in every photo.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DiscPath {
    /// Its middle, by shares of the photo's width and height; empty when no disc was found.
    pub middle: Vec<(f64, f64)>,
    pub seen: Vec<Seen>,
    /// Its radius, by a share of the photo's width.
    pub radius: f64,
    /// See [`disc::Track::sun_known`].
    pub sun_known: bool,
    /// Whether the brightness is evened by the disc's own ([`disc::shown`]) rather than the picture's.
    pub by_light: bool,
}

impl DiscPath {
    /// Where each frame's brightness is read when it is the disc's that counts: its place by shares (the
    /// radius of the width), none where it is not seen.
    #[must_use]
    pub fn spots(&self) -> Option<Vec<Option<Spot>>> {
        self.by_light.then(|| self.all_spots())
    }

    pub(crate) fn all_spots(&self) -> Vec<Option<Spot>> {
        self.middle
            .iter()
            .zip(&self.seen)
            .map(|((x, y), seen)| {
                (*seen != Seen::Bridged).then_some(Spot {
                    x: *x,
                    y: *y,
                    r: self.radius,
                    covered: *seen == Seen::Covered,
                })
            })
            .collect()
    }

    /// Brings the corona's brightness (frames [`Seen::Covered`]) to the crescents' beside it: the sun
    /// gone is what happened, not flicker. Within them the camera's changes stay to be evened.
    pub(crate) fn level(&self, stops: &mut [Option<f64>]) {
        let covered = |i: usize| self.seen.get(i) == Some(&Seen::Covered);
        let mut i = 0;
        while i < stops.len() {
            if !covered(i) {
                i += 1;
                continue;
            }
            // To the last covered one; what is not seen in between does not end it.
            let mut end = i;
            let mut k = i;
            while self
                .seen
                .get(k)
                .is_some_and(|s| matches!(s, Seen::Covered | Seen::Bridged))
            {
                if covered(k) {
                    end = k;
                }
                k += 1;
            }
            let few = |v: &mut dyn Iterator<Item = f64>| -> Option<f64> {
                let v: Vec<f64> = v.take(3).collect();
                (!v.is_empty()).then(|| v.iter().sum::<f64>() / v.len() as f64)
            };
            let before = few(&mut stops.iter().take(i).rev().filter_map(|v| *v));
            let after = few(&mut stops
                .iter()
                .enumerate()
                .skip(end + 1)
                .filter(|(j, _)| !covered(*j))
                .filter_map(|(_, v)| *v));
            let beside = match (before, after) {
                (Some(a), Some(b)) => Some((a + b) / 2.0),
                (a, b) => a.or(b),
            };
            let run = i..=end;
            let mut own: Vec<f64> = run
                .clone()
                .filter_map(|j| stops.get(j).copied().flatten())
                .collect();
            own.sort_by(f64::total_cmp);
            if let (Some(to), Some(&from)) = (beside, own.get(own.len() / 2)) {
                for j in run.filter(|j| covered(*j)) {
                    if let Some(Some(v)) = stops.get_mut(j) {
                        *v += to - from;
                    }
                }
            }
            i = end + 1;
        }
    }

    /// Fills in where the disc is not seen (clouds): as bright as in the frames beside, but for what the
    /// camera exposed otherwise (`exposed`: its exposure in stops; none known: left out).
    pub(crate) fn fill_unseen(&self, stops: &mut [Option<f64>], exposed: Option<&[f64]>) {
        let Some(exposed) = exposed else { return };
        let measured = stops.to_vec();
        let known = |j: usize| Some(measured.get(j).copied().flatten()? - exposed.get(j)?);
        for (i, v) in stops.iter_mut().enumerate().filter(|(_, v)| v.is_none()) {
            let before = (0..i).rev().find_map(|j| Some((j, known(j)?)));
            let after = (i + 1..measured.len()).find_map(|j| Some((j, known(j)?)));
            let there = match (before, after) {
                (Some((a, va)), Some((b, vb))) => Some(va + (vb - va) * (i - a) as f64 / (b - a) as f64),
                (a, b) => a.or(b).map(|p| p.1),
            };
            *v = there.zip(exposed.get(i)).map(|(t, e)| t + e);
        }
    }

    /// The frames (from 0) of this kind.
    #[must_use]
    pub fn frames(&self, kind: Seen) -> Vec<usize> {
        self.seen
            .iter()
            .enumerate()
            .filter_map(|(i, s)| (*s == kind).then_some(i))
            .collect()
    }

    /// How a video of `video` pixels, the disc wanted at `place` of it, holds it in every photo (of `photo` pixels, any scale;
    /// [`disc::views`]). `None` when no disc was found.
    #[must_use]
    pub fn views(&self, video: (usize, usize), place: (f64, f64), photo: (usize, usize)) -> Option<Held> {
        if self.middle.is_empty() || photo.1 == 0 || video.1 == 0 {
            return None;
        }
        Some(disc::views(
            &self.middle,
            self.radius,
            photo.0 as f64 / photo.1 as f64,
            video.0 as f64 / video.1 as f64,
            place,
        ))
    }
}

/// Looks for the disc in every photo of `seq`, developed with `plan`.
///
/// # Errors
/// When a render job cannot be made, or [`CANCELLED`].
pub fn find(
    seq: &mut Sequence,
    plan: &DevelopPlan,
    jobs: usize,
    rep: &dyn Reporter,
) -> Result<DiscPath, String> {
    let started = std::time::Instant::now();
    let n = seq.len();
    let mut queue = Vec::with_capacity(n);
    for i in 0..n {
        let settings = seq.with_own_profile(i, crate::measure::for_measuring(plan.settings(i, 0.0)));
        queue.push(Mutex::new(Some(
            seq.render_job(i, settings, EDGE, EDGE, Output::LinearRec2020)
                .map_err(|e| e.to_string())?,
        )));
    }
    type Found = (Vec<disc::Edge>, (usize, usize));
    let found: Vec<Mutex<Found>> = (0..n).map(|_| Mutex::new((Vec::new(), (0, 0)))).collect();
    let (next, done) = (AtomicUsize::new(0), AtomicUsize::new(0));
    rep.progress(Step::Measure, 0, n);
    std::thread::scope(|scope| {
        for _ in 0..jobs.max(1) {
            scope.spawn(|| {
                while !rep.cancelled() {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(slot) = queue.get(i) else { break };
                    let job = slot.lock().ok().and_then(|mut j| j.take());
                    // A photo that cannot be read shows no disc: bridged, and the render says it.
                    let edges = job.and_then(|job| {
                        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                            let r = job.run().rendered.ok()?;
                            let d = r.deep.as_ref()?;
                            let lapsewerk_develop::DeepSamples::F32(rgb) = &d.samples else {
                                return None;
                            };
                            let [lr, lg, lb] = REC2020_LUMINANCE;
                            let px = rgb.as_chunks::<3>().0;
                            let light: Vec<f32> =
                                px.iter().map(|[r, g, b]| lr * r + lg * g + lb * b).collect();
                            Some((disc::edges(&light, d.width, d.height), (d.width, d.height)))
                        }))
                        .ok()
                        .flatten()
                    });
                    if let (Some(e), Some(Ok(mut f))) = (edges, found.get(i).map(Mutex::lock)) {
                        *f = e;
                    }
                    rep.progress(Step::Measure, done.fetch_add(1, Ordering::Relaxed) + 1, n);
                }
            });
        }
    });
    if rep.cancelled() {
        return Err(CANCELLED.into());
    }
    let (edges, sizes): (Vec<_>, Vec<_>) = found
        .into_iter()
        .map(|f| f.into_inner().unwrap_or_default())
        .unzip();
    let (w, h) = sizes.iter().copied().find(|s| s.0 > 0).unwrap_or((0, 0));
    // Along the capture times (a pause: the disc went on); without them, frame by frame.
    let taken: Vec<f64> = seq
        .frames()
        .iter()
        .filter_map(|f| f.captured_ms.map(|t| t as f64 / 1000.0))
        .collect();
    let rising = taken.len() == n && taken.array_windows::<2>().all(|[a, b]| b > a);
    let times = if rising {
        taken
    } else {
        (0..n).map(|i| i as f64).collect()
    };
    let path = disc::track(&edges, &times, w, h).map_or_else(DiscPath::default, |t| DiscPath {
        middle: t
            .middle
            .iter()
            // (Pixel 0's middle lies half a pixel in.)
            .map(|p| ((p.0 + 0.5) / w as f64, (p.1 + 0.5) / h as f64))
            .collect(),
        seen: t.seen,
        radius: t.radius / w as f64,
        sun_known: t.sun_known,
        by_light: false,
    });
    rep.note(&format!(
        "hold disc:     looked for in {n} photos ({:.1} s)",
        started.elapsed().as_secs_f64()
    ));
    Ok(path)
}

/// What the log says of the disc held in a video `across` pixels wide and wanted at `wish`: `held` as
/// [`DiscPath::views`] gives it.
#[must_use]
pub fn words(path: &DiscPath, held: Option<&Held>, across: usize, wish: (f64, f64)) -> Vec<String> {
    let n = path.middle.len();
    let Some((view, held)) = held.and_then(|h| Some((h.views.first()?, h))) else {
        return vec![
            "warning:       no sun or moon found to hold still (it must be seen as a disc, with a clear rim, in a good part of the photos): the video is as without --hold-disc".into(),
        ];
    };
    let (covered, bridged) = (path.frames(Seen::Covered), path.frames(Seen::Bridged));
    let across = 2.0 * path.radius / view.width * across as f64;
    let mut lines = vec![format!(
        "hold disc:     found in {} of {n} frames, {across:.0} px across in the video; {:.0} % of the photo's width shown",
        n - bridged.len(),
        view.width * 100.0
    )];
    let at = held.at;
    lines.push(format!(
        "hold disc:     stands at {:.0} % from the left and {:.0} % from the top of the video{}",
        at.0 * 100.0,
        at.1 * 100.0,
        if (at.0 - wish.0).abs() > 0.02 || (at.1 - wish.1).abs() > 0.02 {
            format!(
                " (not at {:.0} % and {:.0} % as --position asks: its way comes too near the photo's edge)",
                wish.0 * 100.0,
                wish.1 * 100.0
            )
        } else {
            String::new()
        }
    ));
    if !covered.is_empty() {
        lines.push(format!(
            "hold disc:     the sun is covered whole in {}: held by the moon before it{}",
            crate::frames_said(&covered),
            if path.sun_known {
                ", less its way over the sun (from the frames before and after)"
            } else {
                " (its way over the sun is not in the series: the moon stays still, not the sun)"
            }
        ));
    }
    // Those out of the photo are said below.
    let unseen: Vec<usize> = bridged.into_iter().filter(|i| !held.cut.contains(i)).collect();
    if !unseen.is_empty() {
        lines.push(format!(
            "hold disc:     not found for sure in {} frame(s) (clouds before it, or burnt out), its way bridged there: {}",
            unseen.len(),
            crate::frames_said(&unseen)
        ));
    }
    if !held.cut.is_empty() {
        let advice = match held.ends() {
            (0, 0) => String::new(),
            (a, 0) => format!("; better left out: --skip-first {a}"),
            (0, b) => format!("; better left out: --skip-last {b}"),
            (a, b) => format!("; better left out: --skip-first {a} --skip-last {b}"),
        };
        lines.push(format!(
            "warning:       the disc is not whole in the photo in {} frame(s), cut by its edge or outside: {}{}",
            held.cut.len(),
            crate::frames_said(&held.cut),
            if advice.is_empty() {
                advice
            } else {
                format!("{advice} (on top of those left out already)")
            }
        ));
    }
    if !held.drifts.is_empty() {
        lines.push(format!(
            "warning:       the disc crosses too much of the photo to be held in {} frame(s): it drifts there (at least a third of the photo is shown): {}",
            held.drifts.len(),
            crate::frames_said(&held.drifts)
        ));
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(seen: &[Seen]) -> DiscPath {
        DiscPath {
            middle: vec![(0.5, 0.5); seen.len()],
            seen: seen.to_vec(),
            radius: 0.05,
            sun_known: false,
            by_light: true,
        }
    }

    #[test]
    fn the_corona_is_no_flicker_and_clouds_keep_the_cameras_exposure() {
        use Seen::{Bridged, Covered, Disc};
        let p = path(&[Disc, Disc, Covered, Covered, Covered, Disc, Disc]);
        let mut v: Vec<Option<f64>> = [-1.0, -1.0, -6.0, -5.0, -6.0, -1.0, -1.0].map(Some).to_vec();
        p.level(&mut v);
        // At the crescents' brightness, the camera's step within still there.
        assert_eq!(v, [-1.0, -1.0, -1.0, 0.0, -1.0, -1.0, -1.0].map(Some));
        let p = path(&[Disc, Bridged, Disc]);
        let mut v = vec![Some(-1.0), None, Some(-1.0)];
        p.fill_unseen(&mut v, None);
        assert_eq!(v[1], None);
        p.fill_unseen(&mut v, Some(&[0.0, 1.0, 0.0]));
        assert_eq!(v[1], Some(0.0));
    }

    #[test]
    fn where_the_disc_stands_and_which_frames_miss_it_is_said() {
        let mut p = path(&[Seen::Disc; 12]);
        // In from the left edge, whole in the photo from frame 5 on; frame 9 not found.
        for (i, m) in p.middle.iter_mut().enumerate() {
            m.0 = 0.02 * i as f64 - 0.02;
        }
        (p.seen[0], p.seen[8]) = (Seen::Bridged, Seen::Bridged);
        let held = p.views((1080, 1920), (0.5, 0.5), (600, 400)).unwrap();
        let said = words(&p, Some(&held), 1080, (0.5, 0.5)).join("\n");
        for part in [
            "found in 10 of 12 frames",
            "(not at 50 % and 50 % as --position asks",
            "not found for sure in 1 frame(s) (clouds before it, or burnt out), its way bridged there: [9]",
            "cut by its edge or outside: [1, 2, 3, 4]; better left out: --skip-first 4",
        ] {
            assert!(said.contains(part), "{part}\n{said}");
        }
    }
}
