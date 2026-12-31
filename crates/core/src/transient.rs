//! What is in the sky for a moment only: light trails at night (aircraft, satellites) and small dark
//! things by day (birds, insects), found by comparing a frame with the ones before and after, and
//! replaced there, and only there, by what the neighbouring frames show behind them.
//!
//! - **Stars move** from frame to frame. Their motion is measured from the stars themselves
//!   ([`Motion`]) and taken into account when comparing and when filling in, so a star behind a trail
//!   comes out once and in its place.
//! - **A trail** is thin, straight and in no neighbouring frame at that place ([`find_streaks`]). One that
//!   goes on along its own line in a frame before or after is something flying ([`continues`]); one seen in
//!   a single frame may be a meteor and is told apart.
//! - **A bird** is small, dark, with a sharp edge, and in no neighbouring frame at that place
//!   ([`find_spots`]).
//!
//! Everything keeps to the sky (a [`SkyMatte`]): cars, waves, trees and lit windows are never touched.

use crate::astro::{self, StarParams};
use crate::skymask::SkyMatte;
use crate::temporal::Image16;

/// Which light trails are taken out of the night sky.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LightTrails {
    /// None.
    #[default]
    Keep,
    /// Those that go on in a neighbouring frame (aircraft, satellites); one seen in a single frame,
    /// possibly a meteor, stays.
    Moving,
    /// Every one, meteors too.
    All,
}

/// What is taken out ([`crate::transient`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TransientParams {
    pub trails: LightTrails,
    /// Small dark things in a bright sky (birds, insects).
    pub birds: bool,
}

impl TransientParams {
    #[must_use]
    pub fn is_off(&self) -> bool {
        *self == Self::default()
    }
}

/// A plane of brightness (encoded luma, 0..1).
#[derive(Clone, Debug)]
struct Plane {
    w: usize,
    h: usize,
    p: Vec<f32>,
}

impl Plane {
    fn at(&self, x: isize, y: isize) -> f32 {
        let x = x.clamp(0, self.w as isize - 1) as usize;
        let y = y.clamp(0, self.h as isize - 1) as usize;
        self.p.get(y * self.w + x).copied().unwrap_or(0.0)
    }

    /// Made row by row on all cores.
    fn make(w: usize, h: usize, f: impl Fn(usize, usize) -> f32 + Sync) -> Self {
        let mut p = vec![0.0f32; w * h];
        let threads = std::thread::available_parallelism().map_or(4, std::num::NonZero::get);
        let per = h.div_ceil(threads).max(1);
        let f = &f;
        std::thread::scope(|s| {
            for (k, band) in p.chunks_mut((per * w).max(1)).enumerate() {
                s.spawn(move || {
                    for (i, v) in band.iter_mut().enumerate() {
                        *v = f(i % w, k * per + i / w);
                    }
                });
            }
        });
        Self { w, h, p }
    }

    /// The largest (or smallest) value within `r` pixels each way.
    fn extreme(&self, r: usize, largest: bool) -> Self {
        let r = r as isize;
        let pick = move |a: f32, b: f32| if largest { a.max(b) } else { a.min(b) };
        let across = Self::make(self.w, self.h, |x, y| {
            (-r..=r).fold(self.at(x as isize, y as isize), |m, d| {
                pick(m, self.at(x as isize + d, y as isize))
            })
        });
        Self::make(self.w, self.h, |x, y| {
            (-r..=r).fold(across.at(x as isize, y as isize), |m, d| {
                pick(m, across.at(x as isize, y as isize + d))
            })
        })
    }

    /// The mean over `2 r + 1` pixels each way.
    fn mean(&self, r: usize) -> Self {
        let mut sums = vec![0.0f64; (self.w + 1) * (self.h + 1)];
        for y in 0..self.h {
            let mut row = 0.0f64;
            for x in 0..self.w {
                row += f64::from(self.at(x as isize, y as isize));
                let above = sums.get(y * (self.w + 1) + x + 1).copied().unwrap_or(0.0);
                if let Some(s) = sums.get_mut((y + 1) * (self.w + 1) + x + 1) {
                    *s = above + row;
                }
            }
        }
        let sum = |x: usize, y: usize| sums.get(y * (self.w + 1) + x).copied().unwrap_or(0.0);
        Self::make(self.w, self.h, |x, y| {
            let (x0, x1) = (x.saturating_sub(r), (x + r + 1).min(self.w));
            let (y0, y1) = (y.saturating_sub(r), (y + r + 1).min(self.h));
            let n = ((x1 - x0) * (y1 - y0)).max(1) as f64;
            ((sum(x1, y1) - sum(x0, y1) - sum(x1, y0) + sum(x0, y0)) / n) as f32
        })
    }
}

/// Encoded luma, each pixel the mean of the 3 × 3 around it.
fn soft_luma(img: &Image16) -> Plane {
    let raw = Plane::make(img.width, img.height, |x, y| {
        let i = (y * img.width + x) * 3;
        match img.data.get(i..i + 3) {
            Some(&[r, g, b]) => {
                (0.2126 * f32::from(r) + 0.7152 * f32::from(g) + 0.0722 * f32::from(b)) / 65535.0
            }
            _ => 0.0,
        }
    });
    Plane::make(img.width, img.height, |x, y| {
        let mut s = 0.0;
        for dy in -1..=1 {
            for dx in -1..=1 {
                s += raw.at(x as isize + dx, y as isize + dy);
            }
        }
        s / 9.0
    })
}

/// A star's place here and there.
type Pair = ((f64, f64), (f64, f64));

/// How the stars move from one frame to another: a position in the one to the position in the other,
/// a polynomial of second degree (a turning sky through a lens, over a part of a degree).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Motion {
    /// Normalisation: centre and scale.
    cx: f64,
    cy: f64,
    s: f64,
    x: [f64; 6],
    y: [f64; 6],
}

impl Motion {
    /// The position in the other frame.
    #[must_use]
    pub fn at(&self, x: f64, y: f64) -> (f64, f64) {
        let b = self.basis(x, y);
        let dot = |c: &[f64; 6]| c.iter().zip(&b).map(|(c, b)| c * b).sum::<f64>();
        (x + dot(&self.x), y + dot(&self.y))
    }

    fn basis(&self, x: f64, y: f64) -> [f64; 6] {
        let (u, v) = ((x - self.cx) / self.s, (y - self.cy) / self.s);
        [1.0, u, v, u * u, u * v, v * v]
    }

    /// Fitted to pairs (here, there), with the first `terms` of the polynomial (1, 3 or 6).
    fn fit(pairs: &[Pair], w: usize, h: usize, terms: usize) -> Option<Self> {
        let mut m = Self {
            cx: w as f64 / 2.0,
            cy: h as f64 / 2.0,
            s: w.max(h) as f64 / 2.0,
            x: [0.0; 6],
            y: [0.0; 6],
        };
        if pairs.len() < terms.max(1) {
            return None;
        }
        // Normal equations, both axes beside each other.
        let mut a = [[0.0f64; 8]; 6];
        for ((px, py), (qx, qy)) in pairs {
            let b = m.basis(*px, *py);
            for (row, bi) in a.iter_mut().zip(&b).take(terms) {
                for (c, bj) in row.iter_mut().zip(&b).take(terms) {
                    *c += bi * bj;
                }
                row[6] += bi * (qx - px);
                row[7] += bi * (qy - py);
            }
        }
        for i in 0..terms {
            let p = (i..terms).max_by(|&j, &k| {
                let v = |r: usize| a.get(r).and_then(|r| r.get(i)).map_or(0.0, |v| v.abs());
                v(j).total_cmp(&v(k))
            })?;
            a.swap(i, p);
            let pivot = *a.get(i)?;
            let d = *pivot.get(i)?;
            if d.abs() < 1e-9 {
                return None;
            }
            for (r, row) in a.iter_mut().enumerate().take(terms) {
                if r != i {
                    let f = row.get(i).copied()? / d;
                    for (c, p) in row.iter_mut().zip(&pivot) {
                        *c -= f * p;
                    }
                }
            }
        }
        for i in 0..terms {
            let row = a.get(i)?;
            let d = row.get(i)?;
            *m.x.get_mut(i)? = row[6] / d;
            *m.y.get_mut(i)? = row[7] / d;
        }
        Some(m)
    }

    fn miss(&self, p: &Pair) -> f64 {
        let (x, y) = self.at(p.0.0, p.0.1);
        (x - p.1.0).hypot(y - p.1.1)
    }
}

/// How the stars of `a` moved in `b` (both the brightest, frames `w × h`): `None` with too few that agree
/// (clouds, twilight).
#[must_use]
pub fn star_motion(a: &[(f64, f64)], b: &[(f64, f64)], w: usize, h: usize) -> Option<Motion> {
    let reach = 24.0 * (w as f64 / 1920.0).max(0.5);
    // Every pair near enough votes for its shift; the shift most agree on (within 2 pixels, the
    // turning of the sky allowed for by looking in parts of the frame) starts the fit.
    let mut pairs: Vec<Pair> = Vec::new();
    for p in a {
        for q in b {
            if (p.0 - q.0).abs() <= reach && (p.1 - q.1).abs() <= reach {
                pairs.push((*p, *q));
            }
        }
    }
    let votes = |p: &Pair| {
        let d = (p.1.0 - p.0.0, p.1.1 - p.0.1);
        pairs
            .iter()
            .filter(|q| {
                let near = (q.0.0 - p.0.0).hypot(q.0.1 - p.0.1) < w as f64 / 3.0;
                near && (q.1.0 - q.0.0 - d.0).hypot(q.1.1 - q.0.1 - d.1) < 1.5
            })
            .count()
    };
    let mut good: Vec<Pair> = Vec::new();
    for p in a {
        // For each star, the partner most others around it agree with.
        let best = pairs
            .iter()
            .filter(|q| q.0 == *p)
            .map(|q| (votes(q), q))
            .max_by_key(|(n, _)| *n);
        if let Some((n, q)) = best
            && n >= 6
        {
            good.push(*q);
        }
    }
    if good.len() < 8 {
        return None;
    }
    let mut m = Motion::fit(&good, w, h, 3)?;
    for (tolerance, terms) in [(4.0, 3), (2.0, 3), (1.5, 6), (1.0, 6), (0.8, 6)] {
        let near: Vec<_> = good.iter().copied().filter(|p| m.miss(p) < tolerance).collect();
        if near.len() < 8 {
            return None;
        }
        m = Motion::fit(&near, w, h, if near.len() >= 30 { terms } else { 3 })?;
    }
    let fits = good.iter().filter(|p| m.miss(p) < 1.0).count();
    (fits * 2 >= good.len()).then_some(m)
}

/// A frame with what is worked out of it once.
pub struct Look {
    pub image: Image16,
    luma: Plane,
    /// The stars in the sky, brightest first.
    pub found: Vec<astro::Star>,
    stars: Vec<(f64, f64)>,
}

impl Look {
    /// `sky`: where stars are looked for; `night`: whether they are.
    #[must_use]
    pub fn new(image: Image16, sky: &SkyMatte, night: bool) -> Self {
        let luma = soft_luma(&image);
        let mut found = if night {
            astro::find_stars(&image, &StarParams::default())
        } else {
            Vec::new()
        };
        found.retain(|s| astro::sky_at(sky, s.x.max(0.0) as usize, s.y.max(0.0) as usize) >= 0.5);
        let stars = found
            .iter()
            .take(500)
            .map(|s| (f64::from(s.x), f64::from(s.y)))
            .collect();
        Self {
            image,
            luma,
            found,
            stars,
        }
    }

    /// How much brighter the place is than in the frame `by` (encoded); `None` outside the frame.
    #[must_use]
    pub fn excess(&self, x: f32, y: f32, by: Beside<'_>) -> Option<f32> {
        if x < 0.0 || y < 0.0 || x >= self.luma.w as f32 || y >= self.luma.h as f32 {
            return None;
        }
        let (nx, ny) = by.place(f64::from(x), f64::from(y));
        Some(
            self.luma.at(x.round() as isize, y.round() as isize)
                - by.look.luma.at(nx.round() as isize, ny.round() as isize),
        )
    }

    /// A frame nothing is looked for in.
    #[must_use]
    pub fn plain(image: Image16) -> Self {
        Self {
            luma: Plane {
                w: 0,
                h: 0,
                p: Vec::new(),
            },
            stars: Vec::new(),
            found: Vec::new(),
            image,
        }
    }

    /// How the stars moved from this frame to `other`.
    #[must_use]
    pub fn motion_to(&self, other: &Self) -> Option<Motion> {
        star_motion(&self.stars, &other.stars, self.image.width, self.image.height)
    }

    /// The sky's middle brightness (encoded, 0..1).
    #[must_use]
    pub fn sky_level(&self, sky: &SkyMatte) -> f32 {
        let mut v: Vec<f32> = self
            .luma
            .p
            .iter()
            .zip(&sky.data)
            .step_by(37)
            .filter(|(_, s)| **s > 200)
            .map(|(l, _)| *l)
            .collect();
        median(&mut v)
    }
}

fn median(v: &mut [f32]) -> f32 {
    if v.is_empty() {
        return 0.0;
    }
    let mid = v.len() / 2;
    v.select_nth_unstable_by(mid, f32::total_cmp);
    v.get(mid).copied().unwrap_or(0.0)
}

/// A neighbouring frame and how the stars moved to it.
#[derive(Clone, Copy)]
pub struct Beside<'a> {
    pub look: &'a Look,
    pub motion: Option<&'a Motion>,
}

impl Beside<'_> {
    fn place(&self, x: f64, y: f64) -> (f64, f64) {
        self.motion.map_or((x, y), |m| m.at(x, y))
    }
}

/// A thin straight trail: its ends and half its width (pixels), and how far it stands out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Streak {
    pub a: (f32, f32),
    pub b: (f32, f32),
    pub half: f32,
    pub peak: f32,
}

impl Streak {
    #[must_use]
    pub fn length(&self) -> f32 {
        (self.b.0 - self.a.0).hypot(self.b.1 - self.a.1)
    }

    fn middle(&self) -> (f32, f32) {
        ((self.a.0 + self.b.0) / 2.0, (self.a.1 + self.b.1) / 2.0)
    }

    fn direction(&self) -> (f32, f32) {
        let l = self.length().max(1e-3);
        ((self.b.0 - self.a.0) / l, (self.b.1 - self.a.1) / l)
    }

    /// Along the trail from its start, and beside it.
    fn along(&self, x: f32, y: f32) -> (f32, f32) {
        let d = self.direction();
        let (px, py) = (x - self.a.0, y - self.a.1);
        (px * d.0 + py * d.1, py * d.0 - px * d.1)
    }

    /// How far a point is from the trail.
    fn distance(&self, x: f32, y: f32) -> f32 {
        let (t, side) = self.along(x, y);
        let past = (-t).max(t - self.length()).max(0.0);
        past.hypot(side)
    }
}

/// Pixels at 1920 across to pixels of this frame.
fn scale_of(w: usize) -> f32 {
    (w as f32 / 1920.0).clamp(0.4, 4.0)
}

/// The noise of `cur` against its neighbour `by`, per tile of 64 pixels: how much still sky differs.
fn noise_tiles(cur: &Look, by: Beside<'_>, tile: usize) -> Plane {
    let (w, h) = (cur.luma.w, cur.luma.h);
    Plane::make(w.div_ceil(tile), h.div_ceil(tile), |tx, ty| {
        let mut d: Vec<f32> = Vec::with_capacity(tile * tile / 9 + 1);
        for y in (ty * tile..((ty + 1) * tile).min(h)).step_by(3) {
            for x in (tx * tile..((tx + 1) * tile).min(w)).step_by(3) {
                let (nx, ny) = by.place(x as f64, y as f64);
                d.push(
                    cur.luma.at(x as isize, y as isize)
                        - by.look.luma.at(nx.round() as isize, ny.round() as isize),
                );
            }
        }
        let m = median(&mut d);
        let mut a: Vec<f32> = d.iter().map(|v| (v - m).abs()).collect();
        (median(&mut a) * 1.4826 / std::f32::consts::SQRT_2).max(0.0005)
    })
}

/// A connected group of marked pixels, as an ellipse and its extent.
struct Group {
    pixels: Vec<(usize, usize)>,
    peak: f32,
}

/// The pixels where `v` is over `low`, joined where at most a pixel lies between them, with one at least
/// over `high`; groups of more than `most` pixels are left out.
fn groups(
    v: &Plane,
    low: impl Fn(usize, usize) -> f32 + Sync,
    high: impl Fn(usize, usize) -> f32,
    most: usize,
) -> Vec<Group> {
    let (w, h) = (v.w, v.h);
    let on = Plane::make(w, h, |x, y| f32::from(v.at(x as isize, y as isize) > low(x, y)));
    let mut seen = vec![false; w * h];
    let mut out = Vec::new();
    for start in 0..w * h {
        if on.p.get(start).copied().unwrap_or(0.0) == 0.0 || seen.get(start).copied().unwrap_or(true) {
            continue;
        }
        let mut stack = vec![start];
        if let Some(s) = seen.get_mut(start) {
            *s = true;
        }
        let (mut pixels, mut peak, mut strong) = (Vec::new(), 0.0f32, false);
        while let Some(i) = stack.pop() {
            let (x, y) = (i % w, i / w);
            let value = v.p.get(i).copied().unwrap_or(0.0);
            peak = peak.max(value);
            strong |= value > high(x, y);
            pixels.push((x, y));
            for ny in y.saturating_sub(2)..(y + 3).min(h) {
                for nx in x.saturating_sub(2)..(x + 3).min(w) {
                    let j = ny * w + nx;
                    if on.p.get(j).copied().unwrap_or(0.0) > 0.0
                        && let Some(s) = seen.get_mut(j)
                        && !*s
                    {
                        *s = true;
                        stack.push(j);
                    }
                }
            }
        }
        if strong && pixels.len() <= most {
            out.push(Group { pixels, peak });
        }
    }
    out
}

/// A group as a straight piece: its ends and the spread of its pixels beside the line.
fn straight(g: &Group) -> Option<(Streak, f32)> {
    let n = g.pixels.len() as f32;
    if g.pixels.len() < 4 {
        return None;
    }
    let (sx, sy) = g
        .pixels
        .iter()
        .fold((0.0f32, 0.0f32), |s, p| (s.0 + p.0 as f32, s.1 + p.1 as f32));
    let (mx, my) = (sx / n, sy / n);
    let (mut xx, mut xy, mut yy) = (0.0f32, 0.0f32, 0.0f32);
    for p in &g.pixels {
        let (dx, dy) = (p.0 as f32 - mx, p.1 as f32 - my);
        xx += dx * dx;
        xy += dx * dy;
        yy += dy * dy;
    }
    let angle = 0.5 * (2.0 * xy).atan2(xx - yy);
    let d = (angle.cos(), angle.sin());
    let (mut lo, mut hi, mut side) = (f32::MAX, f32::MIN, 0.0f32);
    for p in &g.pixels {
        let (dx, dy) = (p.0 as f32 - mx, p.1 as f32 - my);
        let t = dx * d.0 + dy * d.1;
        lo = lo.min(t);
        hi = hi.max(t);
        side += (dy * d.0 - dx * d.1).powi(2);
    }
    Some((
        Streak {
            a: (mx + lo * d.0, my + lo * d.1),
            b: (mx + hi * d.0, my + hi * d.1),
            half: ((side / n).sqrt() * 1.8).max(0.5),
            peak: g.peak,
        },
        (side / n).sqrt(),
    ))
}

/// Rows of dots (an aircraft's flashing lights): five and more in a straight line, about evenly spaced and
/// about as bright; four when they stand out clearly.
fn dotted(found: &[Group], s: f32) -> Vec<Streak> {
    let dots: Vec<(f32, f32, f32)> = found
        .iter()
        .filter(|g| g.pixels.len() >= 3)
        .filter_map(|g| {
            let n = g.pixels.len() as f32;
            let (sx, sy) = g
                .pixels
                .iter()
                .fold((0.0f32, 0.0f32), |s, p| (s.0 + p.0 as f32, s.1 + p.1 as f32));
            let b = (sx / n, sy / n);
            let wide = g
                .pixels
                .iter()
                .map(|p| (p.0 as f32 - b.0).hypot(p.1 as f32 - b.1))
                .fold(0.0, f32::max);
            (wide <= 6.5 * s + 1.0).then_some((b.0, b.1, g.peak))
        })
        .collect();
    // So many that rows come about by themselves: no telling.
    if dots.len() > 500 {
        return Vec::new();
    }
    let reach = 24.0 * s;
    let mut used = vec![false; dots.len()];
    let mut out: Vec<Streak> = Vec::new();
    for (i, p) in dots.iter().enumerate() {
        let mut best: Vec<(f32, usize)> = Vec::new();
        if used.get(i).copied().unwrap_or(true) {
            continue;
        }
        for (j, q) in dots.iter().enumerate() {
            let l = (q.0 - p.0).hypot(q.1 - p.1);
            if i == j || l > reach || l < 1.0 || used.get(j).copied().unwrap_or(true) {
                continue;
            }
            let d = ((q.0 - p.0) / l, (q.1 - p.1) / l);
            // Those on the line through both, in order, without a long gap around the first.
            let mut on: Vec<(f32, usize)> = dots
                .iter()
                .enumerate()
                .filter(|(k, _)| !used.get(*k).copied().unwrap_or(true))
                .filter(|(_, r)| r.2 >= 0.35 * p.2.max(q.2))
                .filter_map(|(k, r)| {
                    let (x, y) = (r.0 - p.0, r.1 - p.1);
                    let t = x * d.0 + y * d.1;
                    let side = (y * d.0 - x * d.1).abs();
                    (side <= 0.8 * s + 0.5 + 0.01 * t.abs()).then_some((t, k))
                })
                .collect();
            on.sort_by(|a, b| a.0.total_cmp(&b.0));
            let at = on.iter().position(|(_, k)| *k == i).unwrap_or(0);
            let near = |a: usize, b: usize| {
                on.get(a)
                    .zip(on.get(b))
                    .is_some_and(|(a, b)| (a.0 - b.0).abs() <= reach)
            };
            let (mut lo, mut hi) = (at, at);
            while lo > 0 && near(lo - 1, lo) {
                lo -= 1;
            }
            while near(hi, hi + 1) {
                hi += 1;
            }
            let row = on.get(lo..=hi).unwrap_or_default();
            let gaps = || row.windows(2).filter_map(|w| Some(w.last()?.0 - w.first()?.0));
            let even = gaps().fold(0.0, f32::max) <= 2.6 * gaps().fold(f32::MAX, f32::min);
            if even && row.len() > best.len() {
                best = row.to_vec();
            }
        }
        let clear = best.iter().filter_map(|(_, k)| dots.get(*k)).all(|d| d.2 > 0.05);
        if best.len() < if clear { 4 } else { 5 } {
            continue;
        }
        let end = |k: Option<&(f32, usize)>| k.and_then(|k| dots.get(k.1));
        if let (Some(a), Some(b)) = (end(best.first()), end(best.last())) {
            out.push(Streak {
                a: (a.0, a.1),
                b: (b.0, b.1),
                half: 1.5 * s,
                peak: a.2.max(b.2),
            });
        }
        for (_, k) in best {
            if let Some(u) = used.get_mut(k) {
                *u = true;
            }
        }
    }
    out
}

/// Two pieces of one line joined, when they lie on it: `None` otherwise.
fn joined(p: &Streak, q: &Streak, s: f32) -> Option<Streak> {
    let (long, short) = if p.length() >= q.length() { (p, q) } else { (q, p) };
    let l = long.length();
    let (ta, sa) = long.along(short.a.0, short.a.1);
    let (tb, sb) = long.along(short.b.0, short.b.1);
    let gap = (ta.min(tb) - l).max(-ta.max(tb)).max(0.0);
    let far = ta.abs().max(tb.abs()).max((ta - l).abs()).max((tb - l).abs());
    let off = 1.5 * s + 1.0 + 0.03 * far.min(4.0 * l);
    if gap > (l + short.length()).max(12.0 * s) || sa.abs() > off || sb.abs() > off {
        return None;
    }
    // The two ends farthest apart.
    let ends = [long.a, long.b, short.a, short.b];
    let mut best = (long.a, long.b, l);
    for (i, e) in ends.iter().enumerate() {
        for f in ends.iter().skip(i + 1) {
            let d = (e.0 - f.0).hypot(e.1 - f.1);
            if d > best.2 {
                best = (*e, *f, d);
            }
        }
    }
    Some(Streak {
        a: best.0,
        b: best.1,
        half: long.half.max(short.half),
        peak: long.peak.max(short.peak),
    })
}

/// The light trails of `cur`: thin, straight, brighter than anything the frames `beside` it show there
/// (the stars' motion taken into account), in the sky.
#[must_use]
pub fn find_streaks(cur: &Look, beside: &[Beside<'_>], sky: &SkyMatte) -> Vec<Streak> {
    let (w, h) = (cur.luma.w, cur.luma.h);
    let Some(first) = beside.first() else {
        return Vec::new();
    };
    if sky.width != w || sky.height != h || w < 64 || h < 64 {
        return Vec::new();
    }
    let s = scale_of(w);
    // The brightest near each place in the neighbours: a star a pixel off, twinkling or badly
    // matched, does not stand out.
    let lifted: Vec<(Plane, Option<&Motion>)> = beside
        .iter()
        .map(|b| {
            let r = if b.motion.is_some() { 1.5 * s } else { 3.0 * s };
            (b.look.luma.extreme((r.round() as usize).max(1), true), b.motion)
        })
        .collect();
    let tile = 64;
    let noise = noise_tiles(cur, *first, tile);
    let around = cur.luma.mean((9.0 * s).round() as usize);
    let over = Plane::make(w, h, |x, y| {
        if sky.data.get(y * w + x).copied().unwrap_or(0) < 128 {
            return 0.0;
        }
        let l = cur.luma.at(x as isize, y as isize);
        // Where the stars went, and at the place itself: the edge of a mast stands still.
        let there = lifted
            .iter()
            .map(|(p, m)| {
                let still = p.at(x as isize, y as isize);
                m.map_or(still, |m| {
                    let (nx, ny) = m.at(x as f64, y as f64);
                    still.max(p.at(nx.round() as isize, ny.round() as isize))
                })
            })
            .fold(0.0f32, f32::max);
        // Thin: also brighter than its surroundings (a cloud's edge is not).
        (l - there).min(l - around.at(x as isize, y as isize)).max(0.0)
    });
    let sigma = |x: usize, y: usize| noise.at((x / tile) as isize, (y / tile) as isize);
    let found = groups(
        &over,
        |x, y| 1.2 * sigma(x, y) + 0.0015,
        |x, y| 3.0 * sigma(x, y) + 0.004,
        w * h / 50,
    );
    let mut pieces: Vec<(Streak, f32)> = found
        .iter()
        .filter_map(straight)
        .filter(|(p, spread)| {
            let l = p.length();
            l >= 5.0 * s && l >= 4.0 * spread * 1.8 && *spread <= 3.0 * s + 1.0
        })
        // each with the length it covers by itself
        .map(|(p, _)| (p, p.length()))
        .collect();
    pieces.extend(dotted(&found, s).into_iter().map(|p| (p, p.length())));
    pieces.sort_by(|a, b| b.1.total_cmp(&a.1));
    pieces.truncate(400);
    // Pieces of one trail (a star or a dimmer stretch between them) joined.
    let mut i = 0;
    while i < pieces.len() {
        let mut j = i + 1;
        let mut grew = false;
        while let (Some(&(p, cp)), Some(&(q, cq))) = (pieces.get(i), pieces.get(j)) {
            if let Some(whole) = joined(&p, &q, s)
                && cp + cq >= 0.5 * whole.length()
            {
                if let Some(slot) = pieces.get_mut(i) {
                    *slot = (whole, cp + cq);
                }
                pieces.remove(j);
                grew = true;
            } else {
                j += 1;
            }
        }
        if !grew {
            i += 1;
        }
    }
    pieces
        .into_iter()
        .map(|(p, _)| p)
        .filter(|p| p.length() >= 14.0 * s && p.length() >= 7.0 * p.half)
        .map(|p| measured(p, cur, *first, sky, s))
        .filter(|p| in_the_open(p, sky, s))
        .collect()
}

/// Whether there is sky on both sides of the trail: a strip right over the horizon or along a wall is the
/// sky itself, seen again after somebody stood before it.
fn in_the_open(p: &Streak, sky: &SkyMatte, s: f32) -> bool {
    let d = p.direction();
    let off = p.half + 5.0 * s + 2.0;
    let n = p.length().max(1.0) as usize;
    [off, -off].iter().all(|o| {
        let (mut inside, mut open) = (0usize, 0usize);
        for k in 0..=n {
            let (x, y) = (p.a.0 + k as f32 * d.0 - o * d.1, p.a.1 + k as f32 * d.1 + o * d.0);
            if x < 0.0 || y < 0.0 || x >= sky.width as f32 || y >= sky.height as f32 {
                continue;
            }
            inside += 1;
            open += usize::from(astro::sky_at(sky, x as usize, y as usize) >= 0.5);
        }
        open * 4 >= inside * 3
    })
}

/// Whether the trail lies mostly in the `inner` sky ([`inner_sky`]): one seen in a single frame close to
/// trees or a roof is a twig in the wind or a lit edge sooner than a meteor.
#[must_use]
pub fn well_up(p: &Streak, inner: &SkyMatte) -> bool {
    let d = p.direction();
    let n = p.length().max(1.0) as usize;
    let up = (0..=n)
        .filter(|k| {
            let (x, y) = (p.a.0 + *k as f32 * d.0, p.a.1 + *k as f32 * d.1);
            astro::sky_at(inner, x.max(0.0) as usize, y.max(0.0) as usize) >= 0.5
        })
        .count();
    up * 2 > n
}

/// The trail's ends and width followed on where it fades, below what a single pixel shows: the mean
/// along it against the neighbouring frame.
fn measured(mut p: Streak, cur: &Look, by: Beside<'_>, sky: &SkyMatte, s: f32) -> Streak {
    let excess = |x: f32, y: f32| -> Option<f32> {
        if x < 0.0 || y < 0.0 || astro::sky_at(sky, x as usize, y as usize) < 0.5 {
            return None;
        }
        let (nx, ny) = by.place(f64::from(x), f64::from(y));
        Some(
            cur.luma.at(x.round() as isize, y.round() as isize)
                - by.look.luma.at(nx.round() as isize, ny.round() as isize),
        )
    };
    // The middle value along a line beside the trail, `off` from it.
    let level = |p: &Streak, from: f32, to: f32, off: f32| -> Option<f32> {
        let d = p.direction();
        let n = ((to - from).abs().max(1.0)) as usize;
        let mut v: Vec<f32> = (0..=n)
            .filter_map(|k| {
                let t = from + (to - from) * k as f32 / n as f32;
                excess(p.a.0 + t * d.0 - off * d.1, p.a.1 + t * d.1 + off * d.0)
            })
            .collect();
        (v.len() * 2 > n).then(|| median(&mut v))
    };
    let l = p.length();
    let far = 14.0 * s + 6.0;
    let ground = |from: f32, to: f32, p: &Streak| {
        let a = level(p, from, to, far).unwrap_or(0.0);
        let b = level(p, from, to, -far).unwrap_or(0.0);
        0.5 * (a + b)
    };
    let base = ground(0.0, l, &p);
    let top = level(&p, 0.0, l, 0.0).unwrap_or(0.0) - base;
    let least = (0.08 * top).max(0.0012);
    let mut half = 0.0f32;
    while half < far - 2.0 {
        let next = half + 1.0;
        let beside = [next, -next]
            .iter()
            .filter_map(|o| level(&p, 0.0, l, *o))
            .fold(f32::MIN, f32::max);
        if beside - base < least {
            break;
        }
        half = next;
    }
    p.half = p.half.max(half);
    // Followed on past its ends, a stretch at a time.
    let step = 8.0 * s + 2.0;
    let least = (0.12 * top).max(0.0025);
    for _ in 0..2 {
        for _ in 0..60 {
            let l = p.length();
            let here = level(&p, l, l + step, 0.0);
            let base = ground(l, l + step, &p);
            if !here.is_some_and(|v| v - base > least) {
                break;
            }
            let d = p.direction();
            p.b = (p.b.0 + step * d.0, p.b.1 + step * d.1);
        }
        std::mem::swap(&mut p.a, &mut p.b);
    }
    p
}

/// Whether `q` (in a frame one or two on) goes on along the line of `p`: the same thing flying on.
#[must_use]
pub fn continues(p: &Streak, q: &Streak, w: usize) -> bool {
    let s = scale_of(w);
    let (dp, dq) = (p.direction(), q.direction());
    let turn = (dp.0 * dq.1 - dp.1 * dq.0).abs();
    let (lp, lq) = (p.length(), q.length());
    let (long, short) = (lp.max(lq), lp.min(lq));
    let (m, n) = (p.middle(), q.middle());
    let apart = (m.0 - n.0).hypot(m.1 - n.1);
    // Beside the line, seen from the longer of the two.
    let off = if lp >= lq {
        p.along(n.0, n.1).1
    } else {
        q.along(m.0, m.1).1
    }
    .abs();
    // At least about its own length on (it is not the same place), not further than ten times.
    turn < 0.10 + 1.5 * s / short.max(1.0)
        && apart > 0.4 * short
        && apart < 10.0 * long + 20.0 * s
        && off < 2.5 * s + 1.0 + 0.09 * apart
}

/// Whether the trail `p` of `cur` goes on in `other` (a frame before or after) though none was found
/// there by itself, too faint: looked for along its line, as the middle brightness over its length.
#[must_use]
pub fn goes_on(p: &Streak, cur: &Look, other: &Look) -> bool {
    let l = p.length();
    if other.luma.p.len() != cur.luma.p.len() || l < 8.0 {
        return false;
    }
    let d = p.direction();
    let far = 8.0 + 3.0 * p.half;
    // The middle excess of one frame over the other along a piece of the line, `off` beside it at
    // its middle and turned by `turn`.
    let level = |a: &Look, b: &Look, from: f32, off: f32, turn: f32| -> Option<f32> {
        let n = l.max(1.0) as usize;
        let mut v: Vec<f32> = (0..=n)
            .filter_map(|k| {
                let t = from + k as f32;
                let o = off + turn * (k as f32 - l / 2.0);
                let (x, y) = (p.a.0 + t * d.0 - o * d.1, p.a.1 + t * d.1 + o * d.0);
                let inside = x >= 0.0 && y >= 0.0 && x < a.luma.w as f32 && y < a.luma.h as f32;
                inside.then(|| {
                    a.luma.at(x.round() as isize, y.round() as isize)
                        - b.luma.at(x.round() as isize, y.round() as isize)
                })
            })
            .collect();
        (v.len() * 5 > n * 4).then(|| median(&mut v))
    };
    let clear = |a: &Look, b: &Look, from: f32, off: f32, turn: f32| -> Option<f32> {
        let side = 0.5 * (level(a, b, from, off + far, turn)? + level(a, b, from, off - far, turn)?);
        Some(level(a, b, from, off, turn)? - side)
    };
    let Some(top) = clear(cur, other, 0.0, 0.0, 0.0) else {
        return false;
    };
    // What such a line finds where there is nothing: lines well beside.
    let mut empty: Vec<f32> = (-12..=12)
        .filter(|k: &i32| k.abs() >= 3)
        .flat_map(|k| [-2.0 * l, -l, l, 2.0 * l].map(|t| (t, k as f32 * far)))
        .filter_map(|(t, off)| clear(other, cur, t, off, 0.0))
        .map(f32::abs)
        .collect();
    if empty.len() < 12 {
        return false;
    }
    let spread = median(&mut empty) * 1.4826;
    let least = (0.4 * top).max(5.0 * spread);
    let mut t = 0.6 * l;
    while t <= 6.0 * l {
        for from in [t, -t] {
            let reach = (2.0 + 0.04 * t).round() as i32;
            for off in -reach..=reach {
                for turn in [-2.0, 0.0, 2.0] {
                    if clear(other, cur, from, off as f32, turn / l).is_some_and(|v| v > least) {
                        return true;
                    }
                }
            }
        }
        t += (l / 4.0).max(3.0);
    }
    false
}

/// A small dark thing: its pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct Spot {
    pub pixels: Vec<(usize, usize)>,
}

impl Spot {
    fn bounds(&self) -> (usize, usize, usize, usize) {
        self.pixels.iter().fold((usize::MAX, usize::MAX, 0, 0), |b, p| {
            (b.0.min(p.0), b.1.min(p.1), b.2.max(p.0), b.3.max(p.1))
        })
    }
}

/// The sky drawn in from its edge (treetops, roofs, a swaying branch): where birds are looked for.
#[must_use]
pub fn inner_sky(sky: &SkyMatte) -> SkyMatte {
    let r = (sky.height / 60).max(2);
    let p = Plane {
        w: sky.width,
        h: sky.height,
        p: sky.data.iter().map(|v| f32::from(*v)).collect(),
    };
    // In steps: a window this wide in one go would look at hundreds of pixels for each.
    let mut p = p;
    let mut left = r;
    while left > 0 {
        let k = left.min(4);
        p = p.extreme(k, false);
        left -= k;
    }
    SkyMatte {
        width: sky.width,
        height: sky.height,
        data: p.p.iter().map(|v| *v as u8).collect(),
    }
}

/// The small dark things of `cur` that the frames `beside` it do not show there, in the bright sky
/// `inner` ([`inner_sky`]). None when they cover more than a hundredth of it: that is no bird but a change of
/// the picture (a flash, a jolt, clouds racing).
#[must_use]
pub fn find_spots(cur: &Look, beside: &[Beside<'_>], inner: &SkyMatte) -> Vec<Spot> {
    let (w, h) = (cur.luma.w, cur.luma.h);
    let Some(first) = beside.first() else {
        return Vec::new();
    };
    if inner.width != w || inner.height != h || w < 64 || h < 64 {
        return Vec::new();
    }
    let s = scale_of(w);
    let lowered: Vec<Plane> = beside
        .iter()
        .map(|b| b.look.luma.extreme(((2.0 * s).round() as usize).max(1), false))
        .collect();
    let tile = 64;
    let noise = noise_tiles(
        cur,
        Beside {
            look: first.look,
            motion: None,
        },
        tile,
    );
    let around = cur.luma.mean((14.0 * s).round() as usize);
    let under = Plane::make(w, h, |x, y| {
        if inner.data.get(y * w + x).copied().unwrap_or(0) < 230 {
            return 0.0;
        }
        let l = cur.luma.at(x as isize, y as isize);
        let there = lowered
            .iter()
            .map(|p| p.at(x as isize, y as isize))
            .fold(1.0f32, f32::min);
        (there - l).min(around.at(x as isize, y as isize) - l).max(0.0)
    });
    let sigma = |x: usize, y: usize| noise.at((x / tile) as isize, (y / tile) as isize);
    let area = inner.data.iter().filter(|v| **v >= 230).count();
    let spots: Vec<Spot> = groups(
        &under,
        |x, y| 2.0 * sigma(x, y) + 0.008,
        |x, y| 5.0 * sigma(x, y) + 0.03,
        w * h / 400,
    )
    .into_iter()
    .filter(|g| {
        let spot = (g.pixels.len(), g.peak);
        let b = g.pixels.iter().fold((usize::MAX, usize::MAX, 0, 0), |b, p| {
            (b.0.min(p.0), b.1.min(p.1), b.2.max(p.0), b.3.max(p.1))
        });
        let size = ((b.2 - b.0).max(b.3 - b.1) + 1) as f32;
        // A sharp edge: the darkness is gone a few pixels outside; a cloud's shade fades slowly.
        let edge = (3.0 * s).round() as isize + 1;
        let ring: f32 = {
            let (x0, y0, x1, y1) = (b.0 as isize, b.1 as isize, b.2 as isize, b.3 as isize);
            let (cx, cy) = ((x0 + x1) / 2, (y0 + y1) / 2);
            let at = [
                (x0 - edge, cy),
                (x1 + edge, cy),
                (cx, y0 - edge),
                (cx, y1 + edge),
                (x0 - edge, y0 - edge),
                (x1 + edge, y0 - edge),
                (x0 - edge, y1 + edge),
                (x1 + edge, y1 + edge),
            ];
            let dark = |x: isize, y: isize| {
                lowered.iter().map(|p| p.at(x, y)).fold(1.0f32, f32::min) - cur.luma.at(x, y)
            };
            at.iter().map(|p| dark(p.0, p.1)).fold(0.0, f32::max)
        };
        spot.0 >= 3 && size <= 70.0 * s && ring < 0.3 * spot.1
    })
    .map(|g| Spot { pixels: g.pixels })
    .collect();
    if spots.iter().map(|s| s.pixels.len()).sum::<usize>() * 100 > area {
        return Vec::new();
    }
    spots
}

/// A sample between the pixels (Catmull-Rom), per channel.
fn sample(img: &Image16, x: f64, y: f64) -> [f32; 3] {
    let (x0, y0) = (x.floor(), y.floor());
    let cubic = |t: f32| {
        let (t2, t3) = (t * t, t * t * t);
        [
            0.5 * (-t3 + 2.0 * t2 - t),
            0.5 * (3.0 * t3 - 5.0 * t2 + 2.0),
            0.5 * (-3.0 * t3 + 4.0 * t2 + t),
            0.5 * (t3 - t2),
        ]
    };
    let (kx, ky) = (cubic((x - x0) as f32), cubic((y - y0) as f32));
    let mut out = [0.0f32; 3];
    for (j, wy) in ky.iter().enumerate() {
        let yy = (y0 as isize + j as isize - 1).clamp(0, img.height as isize - 1) as usize;
        for (i, wx) in kx.iter().enumerate() {
            let xx = (x0 as isize + i as isize - 1).clamp(0, img.width as isize - 1) as usize;
            let k = (yy * img.width + xx) * 3;
            if let Some(px) = img.data.get(k..k + 3) {
                for (o, v) in out.iter_mut().zip(px) {
                    *o += wx * wy * f32::from(*v);
                }
            }
        }
    }
    out
}

/// A neighbouring frame to fill from, with what stands in its own way there.
#[derive(Clone, Copy)]
pub struct Source<'a> {
    pub beside: Beside<'a>,
    pub streaks: &'a [Streak],
    pub spots: &'a [Spot],
}

impl Source<'_> {
    /// What it shows behind (x, y) of the frame filled, and whether the view is clear there.
    fn behind(&self, x: usize, y: usize, s: f32) -> ([f32; 3], bool) {
        let (nx, ny) = self.beside.place(x as f64, y as f64);
        let clear = self
            .streaks
            .iter()
            .all(|t| t.distance(nx as f32, ny as f32) > t.half + 2.0 * s + 1.0)
            && self.spots.iter().all(|p| {
                let b = p.bounds();
                let m = 3.0 * s + 1.0;
                (nx as f32) < b.0 as f32 - m
                    || (nx as f32) > b.2 as f32 + m
                    || (ny as f32) < b.1 as f32 - m
                    || (ny as f32) > b.3 as f32 + m
            });
        (sample(&self.beside.look.image, nx, ny), clear)
    }
}

/// A place to fill: its box, how much of each pixel is replaced (0..1), and where the sky beside it
/// is compared, as a share along it (0..1).
struct Patch<'a> {
    x0: usize,
    y0: usize,
    x1: usize,
    y1: usize,
    /// Parts along it the brightness is matched in.
    parts: usize,
    /// (how much, place along it, whether it lies beside: compared, not replaced)
    at: &'a dyn Fn(usize, usize) -> (f32, f32, bool),
}

/// Fills `patch` of `out` (a copy of `cur`) from the source whose sky beside it fits best, its brightness
/// matched to `cur`'s there; where that one's view is blocked, from another. Returns whether it could.
///
/// What is much darker than the sky beside it is something standing before the sky (somebody walking by, a
/// branch): never put in from another frame, and with `light` (a trail only ever makes brighter) never
/// painted over either.
fn fill(
    cur: &Image16,
    out: &mut Image16,
    patch: &Patch<'_>,
    sources: &[Source<'_>],
    s: f32,
    light: bool,
) -> bool {
    let w = cur.width;
    let own = |x: usize, y: usize| -> [f32; 3] {
        let k = (y * w + x) * 3;
        match cur.data.get(k..k + 3) {
            Some(&[r, g, b]) => [f32::from(r), f32::from(g), f32::from(b)],
            _ => [0.0; 3],
        }
    };
    // Per source: how much brighter the frame is beside the patch, per part and channel, and how
    // badly the two agree there.
    let mut ranked: Vec<(f32, usize, Vec<[f32; 3]>)> = Vec::new();
    // The brightness of the sky beside each part: below `dark` of it nothing is sky.
    let mut sides: Vec<Vec<f32>> = vec![Vec::new(); patch.parts];
    for y in patch.y0..=patch.y1 {
        for x in patch.x0..=patch.x1 {
            let (_, t, beside) = (patch.at)(x, y);
            if beside && let Some(v) = sides.get_mut(((t * patch.parts as f32) as usize).min(patch.parts - 1))
            {
                v.push(own(x, y).iter().sum());
            }
        }
    }
    let floors: Vec<(f32, f32)> = sides
        .iter_mut()
        .map(|v| {
            let m = median(v);
            let mut off: Vec<f32> = v.iter().map(|x| (x - m).abs()).collect();
            let noise = 1.4826 * median(&mut off);
            (0.88 * m - 4.0 * noise - 600.0, 0.88 * m - 1.5 * noise - 600.0)
        })
        .collect();
    // Looked at over a few pixels: a single dark one is noise.
    let dark = |img: &dyn Fn(isize, isize) -> f32, t: f32| -> bool {
        let (one, five) = floors
            .get(((t * patch.parts as f32) as usize).min(patch.parts - 1))
            .copied()
            .unwrap_or_default();
        let r = (1.5 * s).round().max(1.0) as isize;
        let mean = (img(0, 0) + img(r, 0) + img(-r, 0) + img(0, r) + img(0, -r)) / 5.0;
        img(0, 0) < one || mean < five
    };
    let grey = |img: &Image16, x: f64, y: f64| sample(img, x, y).iter().sum::<f32>();
    for (k, src) in sources.iter().enumerate() {
        let mut diffs: Vec<[Vec<f32>; 3]> = (0..patch.parts).map(|_| [vec![], vec![], vec![]]).collect();
        for y in patch.y0..=patch.y1 {
            for x in patch.x0..=patch.x1 {
                let (_, t, beside) = (patch.at)(x, y);
                if !beside {
                    continue;
                }
                let (v, clear) = src.behind(x, y, s);
                if !clear {
                    continue;
                }
                let part = ((t * patch.parts as f32) as usize).min(patch.parts - 1);
                if let Some(d) = diffs.get_mut(part) {
                    for ((d, a), b) in d.iter_mut().zip(own(x, y)).zip(v) {
                        d.push(a - b);
                    }
                }
            }
        }
        let mut miss = 0.0f32;
        let mut offsets: Vec<Option<[f32; 3]>> = Vec::with_capacity(patch.parts);
        for d in &mut diffs {
            let enough = d.iter().all(|c| c.len() >= 8);
            let mut o = [0.0f32; 3];
            for (o, c) in o.iter_mut().zip(d.iter_mut()) {
                *o = median(c);
                let m = *o;
                let mut a: Vec<f32> = c.iter().map(|v| (v - m).abs()).collect();
                miss += median(&mut a) + 0.5 * m.abs();
            }
            offsets.push(enough.then_some(o));
        }
        if offsets.iter().all(Option::is_none) {
            continue;
        }
        // Parts with nothing to compare take the nearest one's.
        let filled: Vec<[f32; 3]> = (0..offsets.len())
            .map(|i| {
                offsets
                    .iter()
                    .enumerate()
                    .filter_map(|(j, o)| o.map(|o| (i.abs_diff(j), o)))
                    .min_by_key(|(d, _)| *d)
                    .map_or([0.0; 3], |(_, o)| o)
            })
            .collect();
        ranked.push((miss, k, filled));
    }
    ranked.sort_by(|a, b| a.0.total_cmp(&b.0));
    if ranked.is_empty() {
        return false;
    }
    for y in patch.y0..=patch.y1 {
        for x in patch.x0..=patch.x1 {
            let (amount, t, _) = (patch.at)(x, y);
            if amount <= 0.0 {
                continue;
            }
            if light
                && dark(
                    &|dx, dy| grey(cur, (x as isize + dx) as f64, (y as isize + dy) as f64),
                    t,
                )
            {
                continue;
            }
            let mut value: Option<[f32; 3]> = None;
            let mut blocked: Option<[f32; 3]> = None;
            for (_, k, offsets) in &ranked {
                let Some(src) = sources.get(*k) else { continue };
                let (v, clear) = src.behind(x, y, s);
                // The offset between the parts' middles, straight in between.
                let p = (t * patch.parts as f32 - 0.5).clamp(0.0, patch.parts as f32 - 1.0);
                let (i, f) = (p.floor() as usize, p.fract());
                let a = offsets.get(i).copied().unwrap_or([0.0; 3]);
                let b = offsets.get(i + 1).copied().unwrap_or(a);
                let mut o = [0.0f32; 3];
                for (((o, v), a), b) in o.iter_mut().zip(v).zip(a).zip(b) {
                    *o = v + a + (b - a) * f;
                }
                let (nx, ny) = src.beside.place(x as f64, y as f64);
                let lift = o.iter().sum::<f32>() - v.iter().sum::<f32>();
                if dark(
                    &|dx, dy| grey(&src.beside.look.image, nx + dx as f64, ny + dy as f64) + lift,
                    t,
                ) {
                    continue;
                }
                if clear {
                    value = Some(o);
                    break;
                }
                // Both blocked: the darker of the two views.
                blocked = Some(match blocked {
                    Some(b) if b.iter().sum::<f32>() <= o.iter().sum::<f32>() => b,
                    _ => o,
                });
            }
            let Some(v) = value.or(blocked) else { continue };
            let k = (y * w + x) * 3;
            if let Some(px) = out.data.get_mut(k..k + 3) {
                for (p, v) in px.iter_mut().zip(v) {
                    let mixed = f32::from(*p) * (1.0 - amount) + v * amount;
                    *p = mixed.round().clamp(0.0, 65535.0) as u16;
                }
            }
        }
    }
    true
}

/// 1 inside `inner`, falling smoothly to 0 at `outer`.
fn soft(d: f32, inner: f32, outer: f32) -> f32 {
    let t = ((outer - d) / (outer - inner).max(1e-3)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// `cur` without `streaks` and `spots`, filled from `sources` (the frames around it as they were), and how many
/// were taken out.
#[must_use]
pub fn remove(
    cur: &Image16,
    streaks: &[Streak],
    spots: &[Spot],
    sources: &[Source<'_>],
    sky: &SkyMatte,
) -> (Image16, usize) {
    let mut out = cur.clone();
    let (w, h) = (cur.width, cur.height);
    let s = scale_of(w);
    let mut done = 0;
    let within = |lo: f32, hi: f32, most: usize| {
        (
            lo.max(0.0) as usize,
            (hi.max(0.0).ceil() as usize).min(most.saturating_sub(1)),
        )
    };
    for t in streaks {
        let inner = t.half + 1.0 * s + 1.0;
        let outer = inner + 2.0 * s + 1.0;
        let beside = outer + 7.0 * s + 2.0;
        // A little past the ends, where it fades.
        let d = t.direction();
        let past = 3.0 * s + 1.0;
        let long = Streak {
            a: (t.a.0 - past * d.0, t.a.1 - past * d.1),
            b: (t.b.0 + past * d.0, t.b.1 + past * d.1),
            ..*t
        };
        let (x0, x1) = within(
            long.a.0.min(long.b.0) - beside,
            long.a.0.max(long.b.0) + beside,
            w,
        );
        let (y0, y1) = within(
            long.a.1.min(long.b.1) - beside,
            long.a.1.max(long.b.1) + beside,
            h,
        );
        let l = long.length().max(1.0);
        let at = |x: usize, y: usize| {
            let (px, py) = (x as f32, y as f32);
            let dist = long.distance(px, py);
            let share = (long.along(px, py).0 / l).clamp(0.0, 1.0);
            let sky = astro::sky_at(sky, x, y);
            let others = streaks
                .iter()
                .any(|o| o != t && o.distance(px, py) < o.half + 2.0 * s + 2.0);
            (
                soft(dist, inner, outer) * sky,
                share,
                dist > outer && dist < beside && sky > 0.9 && !others,
            )
        };
        let patch = Patch {
            x0,
            y0,
            x1,
            y1,
            parts: ((l / (24.0 * s)).round() as usize).clamp(1, 64),
            at: &at,
        };
        done += usize::from(fill(cur, &mut out, &patch, sources, s, true));
    }
    for p in spots {
        let b = p.bounds();
        let inner = 1.5 * s + 1.0;
        let outer = inner + 2.0 * s + 1.0;
        let beside = outer + 6.0 * s + 2.0;
        let m = beside.ceil() as usize;
        let (x0, y0) = (b.0.saturating_sub(m), b.1.saturating_sub(m));
        let (x1, y1) = ((b.2 + m).min(w - 1), (b.3 + m).min(h - 1));
        // Each pixel's distance from the thing.
        let (bw, bh) = (x1 - x0 + 1, y1 - y0 + 1);
        let mut far = vec![f32::MAX; bw * bh];
        for &(px, py) in &p.pixels {
            for y in py.saturating_sub(m).max(y0)..=(py + m).min(y1) {
                for x in px.saturating_sub(m).max(x0)..=(px + m).min(x1) {
                    let d = (x as f32 - px as f32).hypot(y as f32 - py as f32);
                    if let Some(f) = far.get_mut((y - y0) * bw + x - x0) {
                        *f = f.min(d);
                    }
                }
            }
        }
        let at = |x: usize, y: usize| {
            let d = far.get((y - y0) * bw + x - x0).copied().unwrap_or(f32::MAX);
            (soft(d, inner, outer), 0.0, d > outer && d < beside)
        };
        let patch = Patch {
            x0,
            y0,
            x1,
            y1,
            parts: 1,
            at: &at,
        };
        done += usize::from(fill(cur, &mut out, &patch, sources, s, false));
    }
    (out, done)
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: usize = 480;
    const H: usize = 320;

    /// A pseudo-random number 0..1 (the same for the same seed).
    fn rnd(seed: &mut u64) -> f32 {
        *seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((*seed >> 40) as f32) / 16_777_216.0
    }

    /// Frame `t` of a night: 150 stars moving by (1.3, 0.6) pixels a frame, noise, no land.
    fn night(t: usize) -> Vec<f32> {
        let mut v = vec![0.12f32; W * H];
        let mut noise = 99 + t as u64;
        for p in &mut v {
            *p += (rnd(&mut noise) + rnd(&mut noise) + rnd(&mut noise) - 1.5) * 0.012;
        }
        let mut place = 7u64;
        for _ in 0..150 {
            let (x, y) = (rnd(&mut place) * W as f32, rnd(&mut place) * H as f32);
            let bright = 0.15 + 0.5 * rnd(&mut place);
            let (x, y) = (x + 1.3 * t as f32, y + 0.6 * t as f32);
            dot(&mut v, x, y, bright, 0.9);
        }
        v
    }

    fn dot(v: &mut [f32], x: f32, y: f32, bright: f32, r: f32) {
        for yy in (y as isize - 5).max(0)..(y as isize + 6).min(H as isize) {
            for xx in (x as isize - 5).max(0)..(x as isize + 6).min(W as isize) {
                let d = (xx as f32 - x).powi(2) + (yy as f32 - y).powi(2);
                v[yy as usize * W + xx as usize] += bright * (-d / (2.0 * r * r)).exp();
            }
        }
    }

    fn trail(v: &mut [f32], a: (f32, f32), b: (f32, f32), bright: f32) {
        let s = Streak {
            a,
            b,
            half: 1.0,
            peak: 1.0,
        };
        for (i, p) in v.iter_mut().enumerate() {
            let d = s.distance((i % W) as f32, (i / W) as f32);
            *p += bright * (-d * d / 1.6).exp();
        }
    }

    fn image(v: &[f32]) -> Image16 {
        let data = v
            .iter()
            .flat_map(|p| [(p.clamp(0.0, 1.0) * 65535.0) as u16; 3])
            .collect();
        Image16::new(W, H, data).unwrap()
    }

    fn all_sky() -> SkyMatte {
        SkyMatte {
            width: W,
            height: H,
            data: vec![255; W * H],
        }
    }

    fn found(frames: &[Vec<f32>], sky: &SkyMatte) -> (Vec<Look>, Vec<Streak>, Vec<Option<Motion>>) {
        let looks: Vec<Look> = frames.iter().map(|f| Look::new(image(f), sky, true)).collect();
        let m: Vec<Option<Motion>> = [0, 2].iter().map(|i| looks[1].motion_to(&looks[*i])).collect();
        let beside = [
            Beside {
                look: &looks[0],
                motion: m[0].as_ref(),
            },
            Beside {
                look: &looks[2],
                motion: m[1].as_ref(),
            },
        ];
        let s = find_streaks(&looks[1], &beside, sky);
        (looks, s, m)
    }

    #[test]
    fn the_stars_motion_is_measured() {
        let sky = all_sky();
        let (a, b) = (
            Look::new(image(&night(0)), &sky, true),
            Look::new(image(&night(1)), &sky, true),
        );
        let m = a.motion_to(&b).unwrap();
        let (x, y) = m.at(200.0, 150.0);
        assert!((x - 201.3).abs() < 0.2 && (y - 150.6).abs() < 0.2, "{x} {y}");
    }

    #[test]
    fn a_sky_of_stars_alone_has_no_trails() {
        let (_, s, _) = found(&[night(0), night(1), night(2)], &all_sky());
        assert!(s.is_empty(), "{s:?}");
    }

    #[test]
    fn a_trail_is_found_and_the_stars_behind_it_come_back() {
        let sky = all_sky();
        let clean = night(1);
        let mut with = clean.clone();
        let (a, b) = ((100.0, 80.0), (220.0, 130.0));
        trail(&mut with, a, b, 0.2);
        let (looks, s, m) = found(&[night(0), with.clone(), night(2)], &sky);
        assert_eq!(s.len(), 1, "{s:?}");
        assert!((s[0].length() - 130.0).abs() < 20.0, "{s:?}");
        let sources = [
            Source {
                beside: Beside {
                    look: &looks[0],
                    motion: m[0].as_ref(),
                },
                streaks: &[],
                spots: &[],
            },
            Source {
                beside: Beside {
                    look: &looks[2],
                    motion: m[1].as_ref(),
                },
                streaks: &[],
                spots: &[],
            },
        ];
        let (out, n) = remove(&looks[1].image, &s, &[], &sources, &sky);
        assert_eq!(n, 1);
        let far = |o: &Image16, only: bool| -> f32 {
            let line = Streak {
                a,
                b,
                half: 0.0,
                peak: 0.0,
            };
            let v: Vec<f32> = (0..W * H)
                .filter(|i| (line.distance((i % W) as f32, (i / W) as f32) < 3.0) == only)
                .map(|i| (f32::from(o.data[i * 3]) / 65535.0 - clean[i].clamp(0.0, 1.0)).powi(2))
                .collect();
            (v.iter().sum::<f32>() / v.len() as f32).sqrt()
        };
        // In the trail: back to about the noise; everywhere else: untouched.
        assert!(far(&image(&with), true) > 0.08);
        assert!(far(&out, true) < 0.02, "{}", far(&out, true));
        let touched = (0..W * H)
            .filter(|i| {
                let line = Streak {
                    a,
                    b,
                    half: 0.0,
                    peak: 0.0,
                };
                line.distance((i % W) as f32, (i / W) as f32) > 20.0
                    && out.data[i * 3] != looks[1].image.data[i * 3]
            })
            .count();
        assert_eq!(touched, 0);
    }

    /// Somebody walks by on the horizon: dark before the sky in the frames beside, gone in this one.
    #[test]
    fn who_walks_by_on_the_horizon_is_not_put_into_another_frame() {
        let ground = 250;
        let mut sky = all_sky();
        sky.data[ground * W..].fill(0);
        let land = |t: usize, walker: Option<usize>| {
            let mut v = night(t);
            for y in 0..H {
                for x in 0..W {
                    let i = y * W + x;
                    let by = walker.is_some_and(|w| (w..w + 60).contains(&x) && y >= ground - 9);
                    if y >= ground || by {
                        v[i] = 0.05 + (v[i] - 0.12) * 0.1;
                    } else {
                        // Bright over the horizon, as a town makes it.
                        v[i] += 0.2 * (-((ground - y) as f32) / 40.0).exp();
                    }
                }
            }
            v
        };
        let (_, s, _) = found(&[land(0, Some(200)), land(1, None), land(2, Some(205))], &sky);
        assert!(s.is_empty(), "{s:?}");
        // A trail over the place where he stood in the frames beside: he is not what is behind it.
        let mut with = land(1, None);
        let (a, b) = ((180.0, 215.0), (290.0, 247.0));
        trail(&mut with, a, b, 0.15);
        let (looks, _, m) = found(&[land(0, Some(200)), with.clone(), land(2, Some(205))], &sky);
        let source = |k: usize, i: usize| Source {
            beside: Beside {
                look: &looks[i],
                motion: m[k].as_ref(),
            },
            streaks: &[],
            spots: &[],
        };
        let t = Streak {
            a,
            b,
            half: 2.0,
            peak: 0.15,
        };
        let (out, _) = remove(&looks[1].image, &[t], &[], &[source(0, 0), source(1, 2)], &sky);
        let dark = (0..ground * W)
            .filter(|i| f32::from(out.data[i * 3]) / 65535.0 < with[*i] - 0.2)
            .count();
        assert!(dark < 5, "{dark}");
    }

    #[test]
    fn a_twig_beside_the_trees_is_no_meteor() {
        let mut sky = all_sky();
        for y in 0..H {
            sky.data[y * W + 400..(y + 1) * W].fill(0);
        }
        let inner = inner_sky(&sky);
        let at = |a, b| Streak {
            a,
            b,
            half: 1.0,
            peak: 0.1,
        };
        assert!(!well_up(&at((396.0, 60.0), (398.0, 100.0)), &inner));
        assert!(well_up(&at((300.0, 60.0), (360.0, 100.0)), &inner));
    }

    #[test]
    fn what_flies_on_is_told_from_a_meteor() {
        let at = |x: f32, y: f32| Streak {
            a: (x, y),
            b: (x + 60.0, y + 20.0),
            half: 1.0,
            peak: 0.1,
        };
        assert!(continues(&at(100.0, 100.0), &at(175.0, 125.0), W));
        assert!(
            !continues(&at(100.0, 100.0), &at(100.0, 100.0), W),
            "the same place"
        );
        assert!(!continues(&at(100.0, 100.0), &at(100.0, 160.0), W), "beside it");
        let across = Streak {
            a: (175.0, 125.0),
            b: (190.0, 60.0),
            half: 1.0,
            peak: 0.1,
        };
        assert!(!continues(&at(100.0, 100.0), &across, W), "another way");
        // Too faint there to be found by itself, and nothing at all there.
        let sky = all_sky();
        let (mut one, mut two) = (night(1), night(2));
        trail(&mut one, (100.0, 100.0), (180.0, 125.0), 0.06);
        let single = Look::new(image(&one), &sky, true);
        let without = Look::new(image(&two), &sky, true);
        trail(&mut two, (200.0, 131.3), (280.0, 156.3), 0.035);
        let with = Look::new(image(&two), &sky, true);
        let p = Streak {
            a: (100.0, 100.0),
            b: (180.0, 125.0),
            half: 1.0,
            peak: 0.06,
        };
        assert!(goes_on(&p, &single, &with));
        assert!(!goes_on(&p, &single, &without));
    }

    #[test]
    fn a_bird_goes_and_a_cloud_stays() {
        let sky = all_sky();
        let day = |t: usize| -> Vec<f32> {
            let mut noise = 5 + t as u64;
            (0..W * H)
                .map(|i| {
                    let (x, y) = ((i % W) as f32, (i / W) as f32);
                    // A soft cloud drifting by 2 pixels a frame.
                    let d = (x - 300.0 - 2.0 * t as f32).hypot(y - 200.0);
                    0.7 - 0.15 * (-d * d / 1800.0).exp() + (rnd(&mut noise) - 0.5) * 0.01
                })
                .collect()
        };
        let mut with = day(1);
        dot(&mut with, 120.0, 90.0, -0.35, 1.8);
        let looks: Vec<Look> = [day(0), with, day(2)]
            .iter()
            .map(|f| Look::new(image(f), &sky, false))
            .collect();
        let beside: Vec<Beside<'_>> = [0, 2]
            .iter()
            .map(|i| Beside {
                look: &looks[*i],
                motion: None,
            })
            .collect();
        let spots = find_spots(&looks[1], &beside, &inner_sky(&sky));
        assert_eq!(spots.len(), 1);
        let sources: Vec<Source<'_>> = beside
            .iter()
            .map(|b| Source {
                beside: *b,
                streaks: &[],
                spots: &[],
            })
            .collect();
        let (out, n) = remove(&looks[1].image, &[], &spots, &sources, &sky);
        assert_eq!(n, 1);
        let at = f32::from(out.data[(90 * W + 120) * 3]) / 65535.0;
        assert!((at - 0.7).abs() < 0.02, "{at}");
    }
}
