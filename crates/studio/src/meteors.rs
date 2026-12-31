//! Shooting stars: looking through a night series for them, and one picture with the chosen ones.
//!
//! What is found are *possible* shooting stars: a trail in a single photo well up in the sky. The picture is a
//! composite and says so in its file.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex};

use lapsewerk_core::astro::Star;
use lapsewerk_core::meteor::{self, Chance, Single, Sorted};
use lapsewerk_core::skymask::SkyMatte;
use lapsewerk_core::starfield::{self, SkyMap};
use lapsewerk_core::temporal::Image16;
use lapsewerk_core::transient::{LightTrails, Streak, TransientParams, star_motion};
use lapsewerk_develop::{DevelopPlan, Output, OutputSpace, Sequence};

use crate::stage::{AstroParams, Crop, RepairParams, Stage};
use crate::{CANCELLED, Reporter, Step};

/// The width (long side) the photos are looked through at.
const EDGE: usize = 1920;

/// A possible shooting star.
#[derive(Clone, Debug)]
pub struct Meteor {
    /// The photo it is in (from 0).
    pub frame: usize,
    /// When that was taken (the camera's clock, ms).
    pub taken: Option<i64>,
    /// Where, in a photo of [`Found::size`].
    pub streak: Streak,
    /// How likely it is one (0..1).
    pub chance: f32,
    pub crop: Crop,
}

impl Meteor {
    #[must_use]
    pub fn rating(&self) -> Chance {
        Chance::of(self.chance)
    }

    /// The time of day of its photo, `HH:MM:SS` by the camera's clock.
    #[must_use]
    pub fn clock(&self) -> Option<String> {
        let s = self.taken?.div_euclid(1000).rem_euclid(86_400);
        Some(format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60))
    }
}

/// What looking through a series found.
#[derive(Clone, Debug, Default)]
pub struct Found {
    /// The likeliest first within each photo; photos in order.
    pub list: Vec<Meteor>,
    /// The size the photos were looked through at.
    pub size: (usize, usize),
    /// No sky was found: nothing was looked for.
    pub no_sky: bool,
    /// Photos dark enough to look in.
    pub looked: usize,
    /// Photos with something flying, and trails left out for another reason.
    pub flying: usize,
    pub left_out: Sorted,
    /// The stars of every photo, to follow the sky.
    pub stars: Vec<Vec<Star>>,
    /// The sky in the photos; `None` when it moves (the camera pans).
    pub sky: Option<SkyMatte>,
}

/// How photos are developed: with which settings, how large (the long side), on how many threads.
#[derive(Clone, Copy)]
pub(crate) struct Developing<'a> {
    pub plan: &'a DevelopPlan,
    pub offsets: &'a [f64],
    pub size: usize,
    pub jobs: usize,
}

/// Develops the photos `which` and hands them on in order.
pub(crate) fn develop(
    seq: &mut Sequence,
    how: Developing<'_>,
    which: &[usize],
    rep: &dyn Reporter,
    each: &mut dyn FnMut(usize, Image16) -> Result<(), String>,
) -> Result<(), String> {
    struct State {
        next: usize,
        taken: usize,
        stop: bool,
        done: BTreeMap<usize, Result<Image16, String>>,
    }
    let Developing {
        plan,
        offsets,
        size,
        jobs,
    } = how;
    let mut work = Vec::with_capacity(which.len());
    for &i in which {
        let settings = plan.settings(i, offsets.get(i).copied().unwrap_or(0.0));
        let job = seq
            .render_job(i, settings, size, size, Output::Display16(OutputSpace::Srgb))
            .map_err(|e| e.to_string())?;
        work.push(Mutex::new(Some(job)));
    }
    let n = work.len();
    let jobs = jobs.clamp(1, 16);
    let state = Mutex::new(State {
        next: 0,
        taken: 0,
        stop: false,
        done: BTreeMap::new(),
    });
    let changed = Condvar::new();
    let mut result = Ok(());
    std::thread::scope(|scope| {
        for _ in 0..jobs.min(n) {
            scope.spawn(|| {
                loop {
                    let k = {
                        let Ok(mut s) = state.lock() else { return };
                        while !s.stop && s.next < n && s.next >= s.taken + jobs + 2 {
                            s = match changed.wait(s) {
                                Ok(s) => s,
                                Err(_) => return,
                            };
                        }
                        if s.stop || s.next >= n {
                            return;
                        }
                        s.next += 1;
                        s.next - 1
                    };
                    let job = work.get(k).and_then(|j| j.lock().ok().and_then(|mut j| j.take()));
                    let image = job
                        .ok_or_else(|| "render job missing".to_owned())
                        .and_then(|job| {
                            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| job.run()))
                                .map_err(|_| "the renderer crashed".to_owned())
                                .and_then(|d| crate::export::image_of(d.rendered))
                        });
                    if let Ok(mut s) = state.lock() {
                        s.done.insert(k, image);
                    }
                    changed.notify_all();
                }
            });
        }
        for (k, &i) in which.iter().enumerate() {
            let image = {
                let Ok(mut s) = state.lock() else { return };
                loop {
                    if let Some(f) = s.done.remove(&k) {
                        s.taken = k + 1;
                        break f;
                    }
                    s = match changed.wait(s) {
                        Ok(s) => s,
                        Err(_) => return,
                    };
                }
            };
            changed.notify_all();
            result = if rep.cancelled() {
                Err(CANCELLED.to_owned())
            } else {
                image
                    .map_err(|e| format!("photo {}: {e}", i + 1))
                    .and_then(|image| each(i, image))
            };
            if result.is_err() {
                break;
            }
        }
        if let Ok(mut s) = state.lock() {
            s.stop = true;
        }
        changed.notify_all();
    });
    result
}

/// Looks through the series for possible shooting stars.
///
/// # Errors
/// When a photo cannot be developed, or [`CANCELLED`].
pub fn find(
    seq: &mut Sequence,
    plan: &DevelopPlan,
    offsets: &[f64],
    jobs: usize,
    rep: &dyn Reporter,
) -> Result<Found, String> {
    let n = seq.len();
    if n < 3 {
        return Err("too few photos to compare".into());
    }
    rep.progress(Step::Meteors, 0, n);
    let how = Developing {
        plan,
        offsets,
        size: EDGE,
        jobs,
    };
    // The sky, in a few photos: where it lies elsewhere in a later one, it is looked for in each.
    let mut skies: Vec<SkyMatte> = Vec::new();
    let mut whole: Vec<SkyMatte> = Vec::new();
    let few: Vec<usize> = {
        let mut v = vec![0, n / 4, n / 2, 3 * n / 4, n - 1];
        v.dedup();
        v
    };
    develop(seq, how, &few, rep, &mut |_, image| {
        skies.extend(lapsewerk_core::astro::sky_matte(&image));
        whole.extend(lapsewerk_core::astro::all_sky(&image));
        Ok(())
    })?;
    let mut all_open = whole.len() == few.len();
    let sky = if skies.is_empty() && all_open {
        whole.pop()
    } else {
        all_open = false;
        skies.first().cloned()
    };
    let moving = !all_open
        && skies.first().is_some_and(|a| {
            skies
                .iter()
                .skip(1)
                .any(|b| lapsewerk_core::skymask::differ(a, b))
        });
    let mut stage = Stage::new(None, 1, AstroParams::default(), &RepairParams::default(), 0);
    let params = TransientParams {
        trails: LightTrails::Moving,
        birds: false,
    };
    stage.set_transients(params, sky.clone(), moving);
    stage.set_looking();
    let mut size = (0, 0);
    if sky.is_some() {
        let every: Vec<usize> = (0..n).collect();
        develop(seq, how, &every, rep, &mut |i, image| {
            size = (image.width, image.height);
            stage.push(i, image);
            rep.progress(Step::Meteors, i + 1, n);
            Ok(())
        })?;
        stage.finish();
    }
    let done = stage.transients().cloned().unwrap_or_default();
    let looked = done.looking.unwrap_or_default();
    let singles: Vec<Single> = looked.singles.iter().map(|(s, _)| *s).collect();
    let flying: Vec<(usize, Streak)> = done
        .trails
        .iter()
        .flat_map(|(f, v)| v.iter().map(|s| (*f, *s)))
        .collect();
    let (kept, left_out) = meteor::sort_out(&singles, &flying, size.0);
    let mut list: Vec<Meteor> = kept
        .into_iter()
        .map(|(s, chance)| Meteor {
            frame: s.frame,
            taken: seq.frames().get(s.frame).and_then(|f| f.captured_ms),
            streak: s.streak,
            chance,
            crop: looked
                .singles
                .iter()
                .find(|(o, _)| *o == s)
                .map(|(_, c)| c.clone())
                .unwrap_or_default(),
        })
        .collect();
    list.sort_by(|a, b| a.frame.cmp(&b.frame).then(b.chance.total_cmp(&a.chance)));
    Ok(Found {
        list,
        size,
        no_sky: sky.is_none(),
        looked: done.looked.0,
        flying: done.trails.len(),
        left_out,
        stars: looked.stars,
        sky: sky.filter(|_| !moving),
    })
}

/// The way of the sky from photo `from` to photo `to`: step by step, and laid on the stars of `from` itself
/// again and again so no error adds up.
fn way(found: &Found, from: usize, to: usize) -> Option<Vec<SkyMap>> {
    let (w, h) = found.size;
    let stars = |i: usize| found.stars.get(i).map(Vec::as_slice).unwrap_or_default();
    let places = |i: usize| -> Vec<(f64, f64)> {
        stars(i)
            .iter()
            .take(400)
            .map(|s| (f64::from(s.x), f64::from(s.y)))
            .collect()
    };
    let through = |maps: &[SkyMap], x: f64, y: f64| maps.iter().fold((x, y), |p, m| m.at(p.0, p.1));
    let mut maps: Vec<SkyMap> = Vec::new();
    let mut at = from;
    while at != to {
        // The next photo; past up to four that show too few stars (a cloud).
        let mut stepped = false;
        for skip in 1..=5usize {
            let k = if to > at { at + skip } else { at.checked_sub(skip)? };
            if (to > at && k > to) || (to < at && k < to) {
                break;
            }
            let Some(m) = star_motion(&places(at), &places(k), w, h) else {
                continue;
            };
            let Some(step) = starfield::sky_map(stars(at), stars(k), w, h, &|x, y| m.at(x, y)) else {
                continue;
            };
            let guess = |x: f64, y: f64| {
                let p = through(&maps, x, y);
                step.at(p.0, p.1)
            };
            match starfield::sky_map(stars(from), stars(k), w, h, &guess) {
                Some(direct) => maps = vec![direct],
                None => maps.push(step),
            }
            at = k;
            stepped = true;
            break;
        }
        if !stepped {
            return None;
        }
    }
    Some(maps)
}

/// Where `map` takes to (x, y): its way back.
fn back(map: &dyn Fn(f64, f64) -> (f64, f64), x: f64, y: f64) -> Option<(f64, f64)> {
    let (mut px, mut py) = (x, y);
    for _ in 0..40 {
        let (qx, qy) = map(px, py);
        let (ex, ey) = (x - qx, y - qy);
        if ex.hypot(ey) < 0.01 {
            return Some((px, py));
        }
        let (ax, ay) = map(px + 1.0, py);
        let (bx, by) = map(px, py + 1.0);
        let (a, b, c, d) = (ax - qx, bx - qx, ay - qy, by - qy);
        let det = a * d - b * c;
        if det.abs() < 0.05 {
            return None;
        }
        let (dx, dy) = ((d * ex - b * ey) / det, (a * ey - c * ex) / det);
        // Not further than a quarter of the frame at once.
        let far = dx.hypot(dy).max(1e-9);
        let hold = (480.0 / far).min(1.0);
        px += dx * hold;
        py += dy * hold;
    }
    None
}

/// The picture to make.
#[derive(Clone, Debug)]
pub struct Composite {
    /// The chosen shooting stars, by their place in [`Found::list`].
    pub chosen: Vec<usize>,
    /// The photo they go on.
    pub base: usize,
    /// Each at its place among the stars (the sky turned meanwhile); otherwise where it was in its photo.
    pub follow: bool,
    /// The TIFF; the JPEG goes beside it.
    pub out: PathBuf,
    pub overwrite: bool,
}

/// What became of them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Placed {
    pub tiff: PathBuf,
    pub jpeg: PathBuf,
    /// In the picture.
    pub shown: usize,
    /// Photos those come from.
    pub photos: usize,
    /// Out of the picture or behind the land at the time of the base photo.
    pub outside: usize,
    /// The stars between its photo and the base could not be followed (clouds).
    pub lost: usize,
}

/// The JPEG beside a composite's TIFF.
#[must_use]
pub fn jpeg_beside(tiff: &Path) -> PathBuf {
    tiff.with_extension("jpg")
}

fn light(v: u16) -> f32 {
    let v = f32::from(v) / 65535.0;
    if v <= 0.040_45 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

fn shade(v: f32) -> u16 {
    let v = v.clamp(0.0, 1.0);
    let e = if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    };
    (e * 65535.0).round() as u16
}

/// A place between pixels, linear light.
fn sample(img: &Image16, x: f64, y: f64) -> Option<[f32; 3]> {
    if x < 0.0 || y < 0.0 || x > (img.width - 1) as f64 || y > (img.height - 1) as f64 {
        return None;
    }
    let (x0, y0) = (x.floor() as usize, y.floor() as usize);
    let (fx, fy) = ((x - x0 as f64) as f32, (y - y0 as f64) as f32);
    let mut out = [0.0f32; 3];
    for (dx, dy, k) in [
        (0, 0, (1.0 - fx) * (1.0 - fy)),
        (1, 0, fx * (1.0 - fy)),
        (0, 1, (1.0 - fx) * fy),
        (1, 1, fx * fy),
    ] {
        if k <= 0.0 {
            continue;
        }
        let i = ((y0 + dy) * img.width + x0 + dx) * 3;
        for (o, v) in out.iter_mut().zip(img.data.get(i..i + 3)?) {
            *o += k * light(*v);
        }
    }
    Some(out)
}

/// Makes the picture: the base photo with the light of the chosen shooting stars added, and nothing else of
/// their photos (what the photos before and after show at the place is taken off).
///
/// # Errors
/// When nothing is chosen, a photo cannot be developed or the files not written, or [`CANCELLED`].
pub fn composite(
    seq: &mut Sequence,
    plan: &DevelopPlan,
    offsets: &[f64],
    found: &Found,
    want: &Composite,
    rep: &dyn Reporter,
) -> Result<Placed, String> {
    let n = seq.len();
    let chosen: Vec<&Meteor> = want.chosen.iter().filter_map(|i| found.list.get(*i)).collect();
    if chosen.is_empty() {
        return Err("no shooting star is chosen".into());
    }
    if want.base >= n || found.size.0 == 0 {
        return Err("the base photo is not in the series".into());
    }
    let (tiff, jpeg) = (want.out.clone(), jpeg_beside(&want.out));
    let photos: Vec<PathBuf> = seq.frames().iter().map(|f| f.path.clone()).collect();
    for p in [&tiff, &jpeg] {
        crate::check_target(&photos, p, false)?;
        if p.exists() && !want.overwrite {
            return Err(format!("{} exists already", p.display()));
        }
    }
    let mut by_photo: BTreeMap<usize, Vec<Streak>> = BTreeMap::new();
    for m in &chosen {
        by_photo.entry(m.frame).or_default().push(m.streak);
    }
    let total = by_photo.len() + 1;
    rep.progress(Step::Meteors, 0, total);
    // As large as the photo is.
    let edge = crate::developed_size(seq, plan, want.base)
        .map_or(6000, |(w, h)| w.max(h))
        .max(64);
    let how = Developing {
        plan,
        offsets,
        size: edge,
        jobs: 1,
    };
    let one = |seq: &mut Sequence, i: usize| -> Result<Image16, String> {
        let mut got = None;
        develop(seq, how, &[i], rep, &mut |_, image| {
            got = Some(image);
            Ok(())
        })?;
        got.ok_or_else(|| "nothing developed".to_owned())
    };
    let base = one(seq, want.base)?;
    let (w, h) = (base.width, base.height);
    // Pixels of the picture to one of those the shooting stars were found in.
    let k = w as f64 / found.size.0 as f64;
    let mut out: Vec<f32> = base.data.iter().map(|v| light(*v)).collect();
    let mut placed = Placed {
        tiff: tiff.clone(),
        jpeg: jpeg.clone(),
        ..Placed::default()
    };
    for (step, (&photo, streaks)) in by_photo.iter().enumerate() {
        rep.progress(Step::Meteors, step + 1, total);
        let maps = if want.follow && photo != want.base {
            way(found, want.base, photo)
        } else {
            Some(Vec::new())
        };
        let Some(maps) = maps else {
            placed.lost += streaks.len();
            continue;
        };
        // From the picture's place to its photo's, in the size they were found in.
        let there = |x: f64, y: f64| maps.iter().fold((x, y), |p, m| m.at(p.0, p.1));
        if photo == want.base {
            // In the base photo already.
            placed.shown += streaks.len();
            placed.photos += 1;
            continue;
        }
        let image = one(seq, photo)?;
        let mut beside: Vec<(Image16, Option<SkyMap>)> = Vec::new();
        for o in [photo.checked_sub(1), Some(photo + 1).filter(|o| *o < n)]
            .into_iter()
            .flatten()
        {
            let map = way(found, photo, o).and_then(|m| m.first().copied());
            beside.push((one(seq, o)?, map));
        }
        // The light of the photo over what its neighbours show there, the stars laid on each other.
        let over = |x: f64, y: f64| -> Option<[f32; 3]> {
            let here = sample(&image, x * k, y * k)?;
            let mut out = [0.0f32; 3];
            let shown: Vec<[f32; 3]> = beside
                .iter()
                .filter_map(|(img, map)| {
                    let (nx, ny) = map.map_or((x, y), |m| m.at(x, y));
                    sample(img, nx * k, ny * k)
                })
                .collect();
            if shown.is_empty() {
                return None;
            }
            for (c, (o, v)) in out.iter_mut().zip(here).enumerate() {
                let sum: f32 = shown.iter().filter_map(|s| s.get(c)).sum();
                *o = v - sum / shown.len() as f32;
            }
            Some(out)
        };
        let mut any = false;
        for s in streaks {
            let ends = [
                back(&there, f64::from(s.a.0), f64::from(s.a.1)),
                back(&there, f64::from(s.b.0), f64::from(s.b.1)),
            ];
            let [Some(a), Some(b)] = ends else {
                placed.outside += 1;
                continue;
            };
            let half = f64::from(s.half) + 1.5;
            let soft = half + 3.0;
            // What the sky beside the trail differs by (a cloud, the glow): taken off, so no patch shows.
            let l = f64::from(s.length()).max(1.0);
            let d = (f64::from(s.b.0 - s.a.0) / l, f64::from(s.b.1 - s.a.1) / l);
            let mut ground = [0.0f32; 3];
            // How far the light beside it scatters.
            let mut scatter = 0.0f32;
            for (c, g) in ground.iter_mut().enumerate() {
                let mut v: Vec<f32> = Vec::new();
                for off in [-(soft + 3.0), -(soft + 1.0), soft + 1.0, soft + 3.0] {
                    for t in 0..(l as usize) {
                        let t = t as f64;
                        if let Some(e) = over(
                            f64::from(s.a.0) + t * d.0 - off * d.1,
                            f64::from(s.a.1) + t * d.1 + off * d.0,
                        ) {
                            v.extend(e.get(c));
                        }
                    }
                }
                v.sort_by(f32::total_cmp);
                *g = v.get(v.len() / 2).copied().unwrap_or(0.0);
                let at = |q: usize| v.get(v.len() * q / 100).copied().unwrap_or(0.0);
                scatter += (at(84) - at(16)) / 6.0;
            }
            let reach = soft + 2.0;
            let x0 = ((a.0.min(b.0) - reach) * k).max(0.0) as usize;
            let y0 = ((a.1.min(b.1) - reach) * k).max(0.0) as usize;
            let x1 = (((a.0.max(b.0) + reach) * k).max(0.0) as usize).min(w);
            let y1 = (((a.1.max(b.1) + reach) * k).max(0.0) as usize).min(h);
            let (mut in_view, mut of) = (0usize, 0usize);
            for y in y0..y1 {
                for x in x0..x1 {
                    let (px, py) = (x as f64 / k, y as f64 / k);
                    let (qx, qy) = there(px, py);
                    let (rx, ry) = (qx - f64::from(s.a.0), qy - f64::from(s.a.1));
                    let (t, side) = (rx * d.0 + ry * d.1, ry * d.0 - rx * d.1);
                    let off = (-t).max(t - l).max(0.0).hypot(side);
                    if off >= soft {
                        continue;
                    }
                    of += 1;
                    let mut weight = (((soft - off) / (soft - half)).min(1.0)) as f32;
                    if want.follow
                        && let Some(sky) = &found.sky
                    {
                        // Behind the land.
                        weight *= lapsewerk_core::astro::sky_at(sky, px as usize, py as usize);
                    }
                    if weight <= 0.0 {
                        continue;
                    }
                    in_view += 1;
                    // Only where the trail is brighter than the noise, as a mean along it: around it and
                    // past its ends no second photo's noise is added.
                    let (mut mean, mut count) = (0.0f32, 0.0f32);
                    for step in -4..=4i32 {
                        let s = f64::from(step);
                        if let Some(e) = over(qx + s * d.0, qy + s * d.1) {
                            mean += e.iter().zip(&ground).map(|(e, g)| e - g).sum::<f32>() / 3.0;
                            count += 1.0;
                        }
                    }
                    let noise = (scatter / 3.0).max(1e-6);
                    weight *= ((mean / count.max(1.0) - 0.7 * noise) / (1.3 * noise)).clamp(0.0, 1.0);
                    if weight <= 0.0 {
                        continue;
                    }
                    let Some(e) = over(qx, qy) else { continue };
                    let i = (y * w + x) * 3;
                    for ((o, e), g) in out.iter_mut().skip(i).take(3).zip(e).zip(ground) {
                        *o += weight * (e - g);
                    }
                }
            }
            if of > 0 && in_view * 5 >= of {
                placed.shown += 1;
                any = true;
            } else {
                placed.outside += 1;
            }
        }
        placed.photos += usize::from(any);
    }
    if placed.shown == 0 {
        return Err(
            "none of the chosen shooting stars is in the sky of the base photo: choose another base photo"
                .into(),
        );
    }
    let rgb: Vec<u16> = out.iter().map(|v| shade(*v)).collect();
    let words = format!(
        "Composite image: {} possible shooting star(s) from {} photo(s) of a time-lapse on one photo{}. Made with Lapsewerk.",
        placed.shown,
        placed.photos,
        if want.follow {
            ", each at its place among the stars"
        } else {
            ", each where it was in its photo"
        }
    );
    let xmp = lapsewerk_video::picture::composite_xmp(&words);
    if let Some(d) = tiff.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
    }
    let small: Vec<u8> = rgb.iter().map(|v| ((u32::from(*v) + 128) / 257) as u8).collect();
    lapsewerk_video::picture::write_tiff(&tiff, w, h, &rgb, &xmp).map_err(|e| e.to_string())?;
    lapsewerk_video::picture::write_jpeg(&jpeg, w, h, &small, Some(&xmp)).map_err(|e| e.to_string())?;
    rep.progress(Step::Meteors, total, total);
    Ok(placed)
}

/// The table's file.
const LIST: &str = "possible_meteors.csv";

/// The list as a table (CSV) and a small picture of each, into `dir`, or into the first free one of
/// `DIR-2`, `DIR-3` … when a list lies there already (its remarks are someone's). Where it went.
///
/// # Errors
/// When one cannot be written.
pub fn write_list(found: &Found, names: &[PathBuf], dir: &Path) -> Result<PathBuf, String> {
    let free = crate::auto::free_name(dir, |d| d.join(LIST).exists());
    let dir = free.as_path();
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let real = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
    let here = real(dir);
    if names.iter().filter_map(|p| p.parent()).any(|d| real(d) == here) {
        return Err(format!(
            "{} is the photos' folder: choose a folder of its own for the list",
            dir.display()
        ));
    }
    let mut text = String::from("number,photo,file,time,rating,chance,x1,y1,x2,y2,picture\n");
    for (i, m) in found.list.iter().enumerate() {
        let picture = format!("possible_meteor_{:03}_photo_{:05}.jpg", i + 1, m.frame + 1);
        let file = names
            .get(m.frame)
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().replace('"', "\"\""))
            .unwrap_or_default();
        text += &format!(
            "{},{},\"{file}\",{},{},{:.2},{:.0},{:.0},{:.0},{:.0},{picture}\n",
            i + 1,
            m.frame + 1,
            m.clock().unwrap_or_default(),
            rating_word(m.rating()),
            m.chance,
            m.streak.a.0,
            m.streak.a.1,
            m.streak.b.0,
            m.streak.b.1,
        );
        lapsewerk_video::picture::write_jpeg(
            &dir.join(&picture),
            m.crop.width,
            m.crop.height,
            &m.crop.rgb,
            None,
        )
        .map_err(|e| e.to_string())?;
    }
    let path = dir.join(LIST);
    lapsewerk_video::frames::write_whole(&path, &text).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(free)
}

#[must_use]
pub fn rating_word(c: Chance) -> &'static str {
    match c {
        Chance::Likely => "likely",
        Chance::Possible => "possible",
        Chance::Unsure => "unsure",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_earlier_list_stays() {
        let base = std::env::temp_dir().join(format!("lapsewerk-meteor-list-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let found = Found {
            list: Vec::new(),
            size: (0, 0),
            no_sky: false,
            looked: 0,
            flying: 0,
            left_out: Sorted::default(),
            stars: Vec::new(),
            sky: None,
        };
        let dir = base.join("list");
        assert_eq!(write_list(&found, &[], &dir).unwrap(), dir);
        std::fs::write(dir.join(LIST), "mine").unwrap();
        assert_eq!(write_list(&found, &[], &dir).unwrap(), base.join("list-2"));
        assert_eq!(std::fs::read_to_string(dir.join(LIST)).unwrap(), "mine");
        let _ = std::fs::remove_dir_all(&base);
    }
}
