//! What went wrong with the camera while a series was taken: a lens fogging up, the focus slipping, the
//! tripod knocked, single photos blurred. Only found and said; nothing is left out by itself.
//!
//! All of it is read from pairs of neighbouring photos, tile by tile, and only where the picture stands
//! still from one to the next: what both photos show alike (their product) is the scene, what differs is
//! noise. Of that common picture the fine detail (about a pixel) is compared with the middling detail
//! (some pixels). Light, haze, clouds, dusk and exposure change both alike and leave their ratio as it
//! is; a lens out of focus or fogged takes the fine detail first.

use crate::stabilize::{self, Thumb};

/// Length of the long edge the photos are looked at with.
pub const EDGE: u32 = 1616;
const COLS: usize = 8;
const ROWS: usize = 6;
const TILES: usize = COLS * ROWS;
/// Fewer photos say too little.
const LEAST_PHOTOS: usize = 12;
/// Photos looked at on either side of a place.
const AROUND: usize = 8;
/// Middling detail a tile needs to be compared (mean square, 0…1 grey).
const DETAIL: f32 = 1.5e-5;
/// Tiles that must have something to say.
const LEAST_TILES: usize = 4;
/// A knock moves the picture by at least this many pixels at [`EDGE`].
const KNOCK: f64 = 2.0;

type Tiles = [f32; TILES];

/// One photo, made ready to be compared with its neighbours.
#[derive(Debug, Clone)]
pub struct Look {
    width: usize,
    height: usize,
    fine: Vec<f32>,
    mid: Vec<f32>,
    thumb: Thumb,
    /// Brightness, and the strength of the fine and the middling detail, of every tile.
    mean: Tiles,
    fine_of: Tiles,
    mid_of: Tiles,
}

/// What two neighbouring photos have in common.
#[derive(Debug, Clone)]
pub struct Pair {
    fine: Tiles,
    mid: Tiles,
    /// How far the second photo's picture lies from the first's, in pixels at [`EDGE`].
    shift: (f64, f64),
    clear: f64,
    /// Tiles that moved along with it (known when it moved by a pixel or more).
    along: [bool; TILES],
}

/// What stays of a photo once its neighbours have been compared with it.
#[derive(Debug, Clone)]
pub struct Seen {
    mean: Tiles,
    fine: Tiles,
    mid: Tiles,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FlawKind {
    /// The lens fogs up: softer and flatter, slowly.
    Fogged,
    /// The focus slipped: softer from one photo to the next, and staying so.
    Focus,
    /// The tripod was knocked: the picture lies elsewhere from one photo to the next, and stays there.
    Knocked,
    /// A few photos are blurred (wind, a touch), the ones around them are not.
    Blurred,
}

/// Something wrong with the photos `from`…`to` (from 0, both included).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Flaw {
    pub kind: FlawKind,
    pub from: usize,
    pub to: usize,
}

fn kernel(sigma: f32) -> Vec<f32> {
    let r = (sigma * 3.0).ceil().max(1.0) as i32;
    let mut k: Vec<f32> = (-r..=r)
        .map(|x| (-(x * x) as f32 / (2.0 * sigma * sigma)).exp())
        .collect();
    let sum: f32 = k.iter().sum();
    k.iter_mut().for_each(|v| *v /= sum);
    k
}

/// `src` blurred by a Gaussian, the border held.
fn blur(src: &[f32], width: usize, sigma: f32) -> Vec<f32> {
    let k = kernel(sigma);
    let r = k.len() / 2;
    let mut across = vec![0.0f32; src.len()];
    let mut padded = vec![0.0f32; width + 2 * r];
    for (row, out) in src.chunks_exact(width).zip(across.chunks_exact_mut(width)) {
        let (first, last) = (
            row.first().copied().unwrap_or(0.0),
            row.last().copied().unwrap_or(0.0),
        );
        for (x, p) in padded.iter_mut().enumerate() {
            *p = if x < r {
                first
            } else {
                row.get(x - r).copied().unwrap_or(last)
            };
        }
        for (i, w) in k.iter().enumerate() {
            for (o, p) in out.iter_mut().zip(padded.iter().skip(i)) {
                *o += w * p;
            }
        }
    }
    let height = src.len() / width.max(1);
    let mut out = vec![0.0f32; src.len()];
    for (y, row) in out.chunks_exact_mut(width).enumerate() {
        for (i, w) in k.iter().enumerate() {
            let from = (y + i).saturating_sub(r).min(height.saturating_sub(1));
            if let Some(line) = across.get(from * width..(from + 1) * width) {
                for (o, p) in row.iter_mut().zip(line) {
                    *o += w * p;
                }
            }
        }
    }
    out
}

fn tile_of(at: usize, size: usize, tiles: usize) -> usize {
    (at * tiles / size.max(1)).min(tiles - 1)
}

/// The mean of `a · b` over every tile.
fn products(a: &[f32], b: &[f32], width: usize, height: usize) -> Tiles {
    let mut sum = [0.0f64; TILES];
    let mut n = [0usize; TILES];
    for (y, (ra, rb)) in a.chunks_exact(width).zip(b.chunks_exact(width)).enumerate() {
        let row = tile_of(y, height, ROWS);
        for c in 0..COLS {
            let (from, to) = (c * width / COLS, (c + 1) * width / COLS);
            let (Some(pa), Some(pb)) = (ra.get(from..to), rb.get(from..to)) else {
                continue;
            };
            let s: f32 = pa.iter().zip(pb).map(|(p, q)| p * q).sum();
            if let (Some(t), Some(m)) = (sum.get_mut(row * COLS + c), n.get_mut(row * COLS + c)) {
                *t += f64::from(s);
                *m += to - from;
            }
        }
    }
    let mut out = [0.0; TILES];
    for ((o, s), n) in out.iter_mut().zip(sum).zip(n) {
        *o = (s / n.max(1) as f64) as f32;
    }
    out
}

impl Look {
    /// Of a grey picture (0…1, as seen: with its tone curve); `None` for an empty or tiny one.
    #[must_use]
    pub fn new(grey: &[f32], width: usize, height: usize) -> Option<Self> {
        if width < 8 * COLS || height < 8 * ROWS || grey.len() != width * height {
            return None;
        }
        let less = |a: Vec<f32>, b: Vec<f32>| -> Vec<f32> { a.iter().zip(&b).map(|(p, q)| p - q).collect() };
        let fine = less(blur(grey, width, 0.6), blur(grey, width, 1.4));
        let mid = less(blur(grey, width, 2.5), blur(grey, width, 6.0));
        let ones = vec![1.0f32; grey.len()];
        let rgb: Vec<f32> = grey.iter().flat_map(|v| [v + 0.02, 0.0, 0.0]).collect();
        Some(Self {
            thumb: Thumb::from_linear_rgb(&rgb, width, height, [1.0, 0.0, 0.0])?,
            mean: products(grey, &ones, width, height),
            fine_of: products(&fine, &fine, width, height),
            mid_of: products(&mid, &mid, width, height),
            width,
            height,
            fine,
            mid,
        })
    }

    #[must_use]
    pub fn seen(&self) -> Seen {
        Seen {
            mean: self.mean,
            fine: self.fine_of,
            mid: self.mid_of,
        }
    }

    /// Compared with the photo after it; `None` when they are of different size.
    #[must_use]
    pub fn with_next(&self, next: &Self) -> Option<Pair> {
        if (self.width, self.height) != (next.width, next.height) {
            return None;
        }
        let (w, h) = (self.width, self.height);
        let (x, y, clear) = stabilize::shift(&self.thumb, &next.thumb)?;
        let side = stabilize::SIZE as f64;
        let shift = (x * w as f64 / side, y * h as f64 / side);
        let mid = products(&self.mid, &next.mid, w, h);
        let mut along = [false; TILES];
        if shift.0.hypot(shift.1) >= 1.0 {
            let moved = shifted(&next.mid, w, h, (shift.0.round() as i64, shift.1.round() as i64));
            let there = products(&self.mid, &moved, w, h);
            let own = products(&moved, &moved, w, h);
            for (i, a) in along.iter_mut().enumerate() {
                let g = |t: &Tiles| t.get(i).copied().unwrap_or(0.0);
                let at = |c: f32, o: f32| c / (g(&self.mid_of) * o).sqrt().max(1e-9);
                let with = at(g(&there), g(&own));
                *a = with > 0.6 && with > at(g(&mid), g(&next.mid_of)) + 0.05;
            }
        }
        Some(Pair {
            fine: products(&self.fine, &next.fine, w, h),
            mid,
            shift,
            clear,
            along,
        })
    }
}

/// `src` moved back by `by`: what lay `by` further on lies at its old place (nothing beyond the edge).
fn shifted(src: &[f32], width: usize, height: usize, by: (i64, i64)) -> Vec<f32> {
    let mut out = vec![0.0f32; src.len()];
    for (y, row) in out.chunks_exact_mut(width).enumerate() {
        let from = y as i64 + by.1;
        if from < 0 || from >= height as i64 {
            continue;
        }
        let start = from as usize * width;
        let Some(line) = src.get(start..start + width) else {
            continue;
        };
        for (x, o) in row.iter_mut().enumerate() {
            let at = x as i64 + by.0;
            if at >= 0 {
                *o = line.get(at as usize).copied().unwrap_or(0.0);
            }
        }
    }
    out
}

fn median(mut v: Vec<f32>) -> Option<f32> {
    v.retain(|x| x.is_finite());
    if v.is_empty() {
        return None;
    }
    v.sort_by(f32::total_cmp);
    let n = v.len();
    let (a, b) = (v.get((n - 1) / 2)?, v.get(n / 2)?);
    Some((a + b) / 2.0)
}

/// Half the spread of the middle two thirds.
fn spread(v: &[f32]) -> f32 {
    let mut v: Vec<f32> = v.iter().copied().filter(|x| x.is_finite()).collect();
    v.sort_by(f32::total_cmp);
    let at = |q: f32| {
        v.get(((v.len().saturating_sub(1)) as f32 * q).round() as usize)
            .copied()
            .unwrap_or(0.0)
    };
    (at(0.84) - at(0.16)) / 2.0
}

fn share(v: &[f32], below: f32) -> f32 {
    v.iter().filter(|x| **x < below).count() as f32 / v.len().max(1) as f32
}

/// The pairs of a series, tile by tile: sharpness as fine against middling detail (stops, `NaN` where the
/// tile says nothing), and contrast.
struct Table {
    sharp: Vec<Tiles>,
    contrast: Vec<Tiles>,
    /// Brightness (stops of the picture as seen).
    mean: Vec<Tiles>,
    still: Vec<[bool; TILES]>,
}

impl Table {
    fn new(seen: &[Option<Seen>], pairs: &[Option<Pair>]) -> Self {
        let mut t = Self {
            sharp: Vec::new(),
            contrast: Vec::new(),
            mean: Vec::new(),
            still: Vec::new(),
        };
        for (p, pair) in pairs.iter().enumerate() {
            let (mut sharp, mut contrast, mut still) = ([f32::NAN; TILES], [f32::NAN; TILES], [false; TILES]);
            let mut mean = [f32::NAN; TILES];
            if let Some(Some(a)) = seen.get(p) {
                mean = a.mean.map(|m| m.max(0.004).log2());
            }
            if let (Some(pair), Some(Some(a)), Some(Some(b))) = (pair, seen.get(p), seen.get(p + 1)) {
                for i in 0..TILES {
                    let g = |t: &Tiles| t.get(i).copied().unwrap_or(0.0);
                    let alike = g(&pair.mid) / (g(&a.mid) * g(&b.mid)).sqrt().max(1e-12);
                    if let Some(c) = contrast.get_mut(i) {
                        *c = 0.5 * (g(&pair.mid).max(1e-9) / g(&a.mean).max(0.01).powi(2)).log2();
                    }
                    if alike > 0.85 && g(&pair.mid) > DETAIL && g(&pair.fine) > 0.0 {
                        if let Some(s) = sharp.get_mut(i) {
                            *s = 0.5 * (g(&pair.fine) / g(&pair.mid)).log2();
                        }
                        if let Some(s) = still.get_mut(i) {
                            *s = true;
                        }
                    }
                }
            }
            t.sharp.push(sharp);
            t.contrast.push(contrast);
            t.mean.push(mean);
            t.still.push(still);
        }
        t
    }

    /// A tile's values over some pairs.
    fn over(rows: &[Tiles], pairs: impl Iterator<Item = usize>, tile: usize) -> Vec<f32> {
        pairs
            .filter_map(|p| rows.get(p)?.get(tile).copied())
            .filter(|v| v.is_finite())
            .collect()
    }

    /// For every tile known at both places (`least` values each): the change of sharpness, of contrast,
    /// and how unsteady it was.
    fn change(
        &self,
        before: std::ops::Range<usize>,
        after: std::ops::Range<usize>,
        least: usize,
    ) -> Vec<(f32, f32, f32)> {
        (0..TILES)
            .filter_map(|i| {
                let a = Self::over(&self.sharp, before.clone(), i);
                let b = Self::over(&self.sharp, after.clone(), i);
                if a.len() < least || b.len() < least {
                    return None;
                }
                let unsteady = (spread(&a) + spread(&b)) / 2.0;
                let c = median(Self::over(&self.contrast, after.clone(), i))?
                    - median(Self::over(&self.contrast, before.clone(), i))?;
                Some((median(b)? - median(a)?, c, unsteady))
            })
            .collect()
    }

    /// Whether `after` shows another scene than `before`, by its picture alone (the exposure may be
    /// unknown): much brighter or darker, or with detail in places that had none. A lens fogging up only
    /// takes detail away.
    fn another_scene(&self, before: Stretch, after: Stretch) -> bool {
        let known = |r: &Stretch, i: usize| Self::over(&self.sharp, r.clone(), i).len() >= 5;
        let (mut both, mut new) = (0, 0);
        for i in 0..TILES {
            match (known(&before, i), known(&after, i)) {
                (true, true) => both += 1,
                (false, true) => new += 1,
                _ => {}
            }
        }
        let brightness = |r: &Stretch, i: usize| median(Self::over(&self.mean, r.clone(), i));
        let moved: Vec<f32> = (0..TILES)
            .filter_map(|i| Some((brightness(&after, i)? - brightness(&before, i)?).abs()))
            .collect();
        new * 3 > both || median(moved).is_some_and(|m| m > 1.0)
    }
}

/// What is wrong with a series. `seen` holds its photos, `pairs` what each has in common with the next
/// (one fewer), `light` the light of the scene by the camera's settings (stops; empty when unknown),
/// `breaks` the pairs with something else between them that may change the picture: a long
/// pause, another aperture.
#[must_use]
pub fn flaws(seen: &[Option<Seen>], pairs: &[Option<Pair>], light: &[f64], breaks: &[usize]) -> Vec<Flaw> {
    if seen.len() < LEAST_PHOTOS {
        return Vec::new();
    }
    let t = Table::new(seen, pairs);
    let mut out = Vec::new();
    // Every stretch between breaks for itself.
    let mut from = 0;
    let mut ends: Vec<usize> = breaks.to_vec();
    ends.push(pairs.len());
    ends.sort_unstable();
    for end in ends {
        if end >= from + LEAST_PHOTOS - 1 {
            let slipped = focus(&t, from..end);
            let fogged = fog(&t, from..end, light, &slipped);
            out.extend(blurred(&t, seen, pairs, from..end));
            out.extend(knocked(&t, pairs, from..end));
            out.extend(slipped.into_iter().chain(fogged).map(|(kind, at, until)| Flaw {
                kind,
                from: at,
                to: until,
            }));
        }
        from = end + 1;
    }
    // A photo blurred by the knock itself, or by a hand at the lens, is part of that.
    let marks: Vec<usize> = out
        .iter()
        .filter(|f| matches!(f.kind, FlawKind::Focus | FlawKind::Knocked))
        .map(|f| f.from)
        .collect();
    out.retain(|f| f.kind != FlawKind::Blurred || !marks.iter().any(|m| m.abs_diff(f.from) <= 3));
    out.sort_by_key(|f| (f.from, f.to));
    out
}

type Stretch = std::ops::Range<usize>;

/// Softer from one photo to the next, and staying so.
fn focus(t: &Table, all: Stretch) -> Vec<(FlawKind, usize, usize)> {
    let mut found: Vec<(usize, f32)> = Vec::new();
    for b in all.start + 5..all.end.saturating_sub(5) {
        let before = b.saturating_sub(AROUND).max(all.start)..b;
        let after = b + 1..(b + 1 + AROUND).min(all.end);
        let c = t.change(before, after, 4);
        if c.len() < LEAST_TILES {
            continue;
        }
        let d: Vec<f32> = c.iter().map(|c| c.0).collect();
        let Some(drop) = median(d.clone()) else { continue };
        if drop > -0.35
            || share(&d, -0.2) < 0.8
            || median(c.iter().map(|c| c.2).collect()).unwrap_or(1.0) > 0.12
        {
            continue;
        }
        // At once: a lens fogging up, or the light going, takes its time.
        let near = t.change(
            b.saturating_sub(3).max(all.start)..b,
            b + 1..(b + 4).min(all.end),
            2,
        );
        let near = median(near.iter().map(|c| c.0).collect()).unwrap_or(0.0);
        if near > 0.8 * drop {
            continue;
        }
        let one = t.change(b - 1..b, b + 1..b + 2, 1);
        let one = median(one.iter().map(|c| c.0).collect()).unwrap_or(0.0);
        match found.last_mut() {
            Some((at, best)) if b - *at <= AROUND => {
                if one < *best {
                    (*at, *best) = (b, one);
                }
            }
            _ => found.push((b, one)),
        }
    }
    found
        .into_iter()
        .map(|(b, _)| {
            // Until it is as sharp as before again.
            let before = b.saturating_sub(AROUND).max(all.start)..b;
            let until = (b + 1 + AROUND..all.end.saturating_sub(AROUND))
                .find(|p| {
                    let c = t.change(before.clone(), *p..p + AROUND, 4);
                    c.len() >= LEAST_TILES
                        && median(c.iter().map(|c| c.0).collect()).is_some_and(|d| d > -0.15)
                })
                .unwrap_or(all.end);
            (FlawKind::Focus, b + 1, until)
        })
        .collect()
}

/// Softer and flatter, slowly.
fn fog(
    t: &Table,
    all: Stretch,
    light: &[f64],
    slipped: &[(FlawKind, usize, usize)],
) -> Vec<(FlawKind, usize, usize)> {
    for length in [20, 40, 80, 160] {
        for a in (all.start..all.end.saturating_sub(length + AROUND) + 1).step_by(2) {
            let late = a + length;
            // The jump of a slipped focus in between explains it.
            if late + AROUND > all.end || slipped.iter().any(|s| s.1 >= a && s.1 <= late + AROUND) {
                continue;
            }
            let c = t.change(a..a + AROUND, late..late + AROUND, 5);
            let sharp: Vec<f32> = c.iter().map(|c| c.0).collect();
            let flat: Vec<f32> = c.iter().map(|c| c.1).collect();
            let changed = light
                .get(a)
                .zip(light.get(late))
                .is_some_and(|(p, q)| (p - q).abs() > 1.5);
            // Day into night or back, lamps go on or out and other things are to be seen: nothing to compare.
            if changed || t.another_scene(a..a + AROUND, late..late + AROUND) {
                continue;
            }
            let least = -0.55;
            if c.len() < LEAST_TILES + 1
                || median(sharp.clone()).is_none_or(|d| d > least)
                || share(&sharp, -0.25) < 0.85
                || median(flat.clone()).is_none_or(|d| d > -0.25)
                || share(&flat, -0.12) < 0.8
            {
                continue;
            }
            return vec![(FlawKind::Fogged, a + length / 2, all.end)];
        }
    }
    Vec::new()
}

/// A few photos softer than those before and after.
fn blurred(t: &Table, seen: &[Option<Seen>], pairs: &[Option<Pair>], all: Stretch) -> Vec<Flaw> {
    let mut out: Vec<Flaw> = Vec::new();
    let at = |rows: Option<Tiles>, i: usize| rows.and_then(|r| r.get(i).copied()).unwrap_or(0.0);
    let own = |photo: usize| seen.get(photo).and_then(Option::as_ref);
    for photo in all.start + 1..all.end {
        let (first, second) = (photo - 1, photo);
        let before = photo.saturating_sub(5).max(all.start)..photo.saturating_sub(2).max(all.start);
        let after = photo + 2..(photo + 5).min(all.end);
        let (Some(me), Some(Some(p)), Some(Some(q))) = (own(photo), pairs.get(first), pairs.get(second))
        else {
            continue;
        };
        let mut drops = Vec::new();
        for i in 0..TILES {
            let (a, b) = (
                Table::over(&t.sharp, before.clone(), i),
                Table::over(&t.sharp, after.clone(), i),
            );
            // Both sides known, and alike: neither the focus slipping nor the light going.
            let (Some(a), Some(b)) = (
                median(a.clone()).filter(|_| a.len() >= 2),
                median(b.clone()).filter(|_| b.len() >= 2),
            ) else {
                continue;
            };
            if (a - b).abs() > 0.25 {
                continue;
            }
            let noise = median(
                before
                    .clone()
                    .chain(after.clone())
                    .filter_map(|n| {
                        Some(at(Some(own(n)?.fine), i) - at(Some(pairs.get(n)?.as_ref()?.fine), i))
                    })
                    .collect(),
            )
            .unwrap_or(0.0);
            let ratio = |fine: f32, mid: f32| 0.5 * (fine.max(1e-9) / mid.max(1e-9)).log2();
            let mine = ratio(at(Some(me.fine), i) - noise, at(Some(me.mid), i))
                .max(ratio(at(Some(p.fine), i), at(Some(p.mid), i)))
                .max(ratio(at(Some(q.fine), i), at(Some(q.mid), i)));
            drops.push(mine - a.min(b));
        }
        if drops.len() < LEAST_TILES
            || median(drops.clone()).is_none_or(|d| d > -0.4)
            || share(&drops, -0.25) < 0.7
        {
            continue;
        }
        match out.last_mut() {
            Some(f) if f.to + 1 == photo => f.to = photo,
            _ => out.push(Flaw {
                kind: FlawKind::Blurred,
                from: photo,
                to: photo,
            }),
        }
    }
    out
}

/// The picture elsewhere from one photo to the next, and staying there.
fn knocked(t: &Table, pairs: &[Option<Pair>], all: Stretch) -> Vec<Flaw> {
    let step = |p: usize| {
        pairs
            .get(p)
            .and_then(Option::as_ref)
            .filter(|p| p.clear >= 0.1)
            .map_or((0.0, 0.0), |p| p.shift)
    };
    let far = |s: (f64, f64)| s.0.hypot(s.1);
    let mut out: Vec<Flaw> = Vec::new();
    for p in all.start + 4..all.end.saturating_sub(4) {
        let Some(Some(pair)) = pairs.get(p) else { continue };
        if pair.clear < 0.1 || far(pair.shift) < KNOCK {
            continue;
        }
        // A pan, a slider or a tripod in the wind moves all the time.
        let others: Vec<f64> = (p.saturating_sub(8).max(all.start)..(p + 9).min(all.end))
            .filter(|q| q.abs_diff(p) > 1)
            .map(|q| far(step(q)))
            .collect();
        let most = others.iter().fold(0.0f64, |a, b| a.max(*b));
        if most > 0.3 * far(pair.shift) {
            continue;
        }
        // Still there eight photos on.
        // (however unclear a step is: the way back of a photo blurred by shaking is seldom clear).
        let raw = |q: usize| {
            pairs
                .get(q)
                .and_then(Option::as_ref)
                .map_or((0.0, 0.0), |p| p.shift)
        };
        let back = (pair.shift.0 + raw(p + 1).0, pair.shift.1 + raw(p + 1).1);
        let came = (pair.shift.0 + raw(p - 1).0, pair.shift.1 + raw(p - 1).1);
        if far(back).min(far(came)) < 0.4 * far(pair.shift) {
            continue;
        }
        let lies = (p.saturating_sub(1).max(all.start)..(p + 9).min(all.end)).fold((0.0, 0.0), |a, q| {
            let s = step(q);
            (a.0 + s.0, a.1 + s.1)
        });
        if far(lies) < KNOCK.max(0.6 * far(pair.shift)) {
            continue;
        }
        // What stood still before and after went along: not clouds moving in front of a still scene.
        let mut stood = 0;
        let mut went = 0;
        for i in 0..TILES {
            let still = |q: usize| t.still.get(q).and_then(|r| r.get(i)).copied().unwrap_or(false);
            if (1..=3).filter(|d| still(p - d)).count() >= 2 && (1..=3).filter(|d| still(p + d)).count() >= 2
            {
                stood += 1;
                // Beside the knock it stands still at once: a photo shaken by itself has moved from both.
                let steady = still(p - 1) && still(p + 1);
                went += usize::from(steady && pair.along.get(i).copied().unwrap_or(false));
            }
        }
        if stood < 3 || went * 10 < stood * 7 {
            continue;
        }
        match out.last() {
            Some(f) if p + 1 - f.from <= 2 => {}
            _ => out.push(Flaw {
                kind: FlawKind::Knocked,
                from: p + 1,
                to: all.end,
            }),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: usize = 480;
    const H: usize = 320;

    /// A scene of many blobs and edges, photo `i`: noise, light changing, clouds drifting at the top.
    fn scene(i: usize, seed: u32) -> Vec<f32> {
        let mut r = seed | 1;
        let mut next = move || {
            r ^= r << 13;
            r ^= r >> 17;
            r ^= r << 5;
            r as f32 / u32::MAX as f32
        };
        let mut v = vec![0.35f32; W * H];
        for _ in 0..1400 {
            let (x, y, s, l) = (
                next() * W as f32,
                100.0 + next() * 220.0,
                2.0 + next() * 9.0,
                next() * 0.5 - 0.25,
            );
            for yy in (y - s).max(0.0) as usize..((y + s) as usize).min(H) {
                for xx in (x - s).max(0.0) as usize..((x + s) as usize).min(W) {
                    v[yy * W + xx] += l;
                }
            }
        }
        let mut n = 77 + i as u32 * 7919;
        for (k, p) in v.iter_mut().enumerate() {
            n ^= n << 13;
            n ^= n >> 17;
            n ^= n << 5;
            let cloud = if k / W < 90 {
                0.1 * ((k % W) as f32 / 30.0 + i as f32 * 0.4).sin()
            } else {
                0.0
            };
            *p = (p.clamp(0.05, 0.9) + cloud) * (1.0 - 0.01 * i as f32)
                + (n as f32 / u32::MAX as f32 - 0.5) * 0.02;
        }
        v
    }

    fn found(photos: impl Fn(usize) -> Vec<f32>) -> Vec<Flaw> {
        let looks: Vec<Option<Look>> = (0..40).map(|i| Look::new(&photos(i), W, H)).collect();
        let pairs: Vec<Option<Pair>> = looks
            .windows(2)
            .map(|w| w[0].as_ref()?.with_next(w[1].as_ref()?))
            .collect();
        let seen: Vec<Option<Seen>> = looks.iter().map(|l| l.as_ref().map(Look::seen)).collect();
        flaws(&seen, &pairs, &[], &[])
    }

    #[test]
    fn a_series_with_nothing_wrong_is_left_in_peace() {
        assert_eq!(found(|i| scene(i, 5)), vec![]);
        // Haze coming in: flatter, not softer.
        assert_eq!(
            found(|i| {
                let k = 1.0 - i as f32 / 60.0;
                scene(0, 5).iter().map(|v| 0.5 + (v - 0.5) * k).collect()
            }),
            vec![]
        );
        // A slider: moving all the time.
        assert_eq!(found(|i| shifted(&scene(0, 5), W, H, (3 * i as i64, 0))), vec![]);
    }

    #[test]
    fn slipped_focus_a_knock_and_a_blurred_photo_are_told_apart() {
        let kinds = |f: &[Flaw]| f.iter().map(|f| (f.kind, f.from, f.to)).collect::<Vec<_>>();
        let f = found(|i| {
            let s = scene(i, 5);
            if i >= 20 { blur(&s, W, 1.5) } else { s }
        });
        assert_eq!(kinds(&f), vec![(FlawKind::Focus, 20, 39)]);
        let f = found(|i| {
            let s = scene(i, 5);
            if i == 17 { blur(&s, W, 1.5) } else { s }
        });
        assert_eq!(kinds(&f), vec![(FlawKind::Blurred, 17, 17)]);
        let f = found(|i| {
            let s = scene(i, 5);
            if i >= 22 { shifted(&s, W, H, (6, -3)) } else { s }
        });
        assert_eq!(kinds(&f), vec![(FlawKind::Knocked, 22, 39)]);
    }

    #[test]
    fn a_lens_fogging_up_is_found() {
        let f = found(|i| {
            let k = (i as f32 - 8.0).clamp(0.0, 22.0) / 22.0;
            let s = blur(&scene(i, 5), W, 0.3 + 1.6 * k);
            s.iter().map(|v| 0.4 + (v - 0.4) * (1.0 - 0.6 * k)).collect()
        });
        assert_eq!(f.len(), 1, "{f:?}");
        assert_eq!(f[0].kind, FlawKind::Fogged);
    }
}
