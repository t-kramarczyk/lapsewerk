//! Temporal noise reduction of a night sky: the neighbouring frames laid over the frame star on star
//! before they are averaged.
//!
//! [`crate::temporal::denoise`] averages what stands still. In a night sky nothing does: the stars turn a few
//! pixels a frame, so there it either keeps the noise or mixes a faint star with the sky beside it. Here
//! the way of the stars from one frame to the other is measured from the stars themselves ([`SkyMap`]: a
//! polynomial of up to third degree, so the bending of a wide lens is in it), the neighbours are sampled along
//! it, and averaged where they show the same:
//!
//! - **The land** and everything before the sky stays with the averaging of what stands still; a neighbour
//!   counts in the sky only where it shows sky itself, so no roof or branch is carried into the sky.
//! - **Clouds** and anything else that does not turn with the stars (aircraft, a meteor, a twinkling star)
//!   differ from the frame by more than the noise, over a few pixels or a few more, and count less or not.
//! - **The glow** of a town or the moon stands still while the stars turn: the frame keeps its own brightness
//!   over wide areas, only what is finer is averaged. So no edge glows and no brightness moves.
//! - **Flicker** of the whole sky, all of it a little brighter or darker from one frame to the next, is evened out
//!   over the same frames, each colour for itself ([`evened`]).

use crate::astro::Star;
use crate::skymask::SkyMatte;
use crate::temporal::Image16;
use crate::transient::Motion;

/// A star's place here and there.
type Pair = ((f64, f64), (f64, f64));

const TERMS: usize = 10;

/// Where a place of one frame's sky is in another frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SkyMap {
    cx: f64,
    cy: f64,
    s: f64,
    x: [f64; TERMS],
    y: [f64; TERMS],
    /// Stars it was fitted to, and how far they lie from it (root mean square, pixels).
    pub stars: usize,
    pub miss: f64,
}

impl SkyMap {
    /// The position in the other frame.
    #[must_use]
    pub fn at(&self, x: f64, y: f64) -> (f64, f64) {
        let b = self.basis(x, y);
        let dot = |c: &[f64; TERMS]| c.iter().zip(&b).map(|(c, b)| c * b).sum::<f64>();
        (x + dot(&self.x), y + dot(&self.y))
    }

    fn basis(&self, x: f64, y: f64) -> [f64; TERMS] {
        let (u, v) = ((x - self.cx) / self.s, (y - self.cy) / self.s);
        [
            1.0,
            u,
            v,
            u * u,
            u * v,
            v * v,
            u * u * u,
            u * u * v,
            u * v * v,
            v * v * v,
        ]
    }

    /// Fitted to pairs (here, there) with the first `terms` of the polynomial (3, 6 or 10); the higher ones are
    /// held small where the stars do not ask for them.
    fn fit(pairs: &[Pair], w: usize, h: usize, terms: usize) -> Option<Self> {
        let mut m = Self {
            cx: w as f64 / 2.0,
            cy: h as f64 / 2.0,
            s: w.max(h) as f64 / 2.0,
            x: [0.0; TERMS],
            y: [0.0; TERMS],
            stars: pairs.len(),
            miss: 0.0,
        };
        if pairs.len() < terms * 2 {
            return None;
        }
        let mut a = [[0.0f64; TERMS + 2]; TERMS];
        for ((px, py), (qx, qy)) in pairs {
            let b = m.basis(*px, *py);
            for (row, bi) in a.iter_mut().zip(&b).take(terms) {
                for (c, bj) in row.iter_mut().zip(&b).take(terms) {
                    *c += bi * bj;
                }
                row[TERMS] += bi * (qx - px);
                row[TERMS + 1] += bi * (qy - py);
            }
        }
        let hold = pairs.len() as f64 * 1e-4;
        for (i, row) in a.iter_mut().enumerate().take(terms).skip(3) {
            if let Some(d) = row.get_mut(i) {
                *d += hold;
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
            *m.x.get_mut(i)? = row[TERMS] / d;
            *m.y.get_mut(i)? = row[TERMS + 1] / d;
        }
        let sum: f64 = pairs.iter().map(|p| m.off(p).powi(2)).sum();
        m.miss = (sum / pairs.len() as f64).sqrt();
        Some(m)
    }

    fn off(&self, p: &Pair) -> f64 {
        let (x, y) = self.at(p.0.0, p.0.1);
        (x - p.1.0).hypot(y - p.1.1)
    }
}

/// Stars by place, to find the one nearest a point.
struct Places<'a> {
    cell: f64,
    cols: usize,
    rows: usize,
    cells: Vec<Vec<&'a Star>>,
}

impl<'a> Places<'a> {
    fn new(stars: &'a [Star], w: usize, h: usize) -> Self {
        let cell = 16.0;
        let (cols, rows) = (w / 16 + 1, h / 16 + 1);
        let mut cells = vec![Vec::new(); cols * rows];
        for s in stars {
            let (c, r) = ((s.x.max(0.0) / 16.0) as usize, (s.y.max(0.0) / 16.0) as usize);
            if let Some(v) = cells.get_mut(r.min(rows - 1) * cols + c.min(cols - 1)) {
                v.push(s);
            }
        }
        Self {
            cell,
            cols,
            rows,
            cells,
        }
    }

    /// The star nearest (x, y), at most `reach` away (up to a cell), about as bright as `flux`.
    fn near(&self, x: f64, y: f64, reach: f64, flux: f32) -> Option<(f64, f64)> {
        let (c, r) = ((x / self.cell).floor() as isize, (y / self.cell).floor() as isize);
        let mut best: Option<(f64, (f64, f64))> = None;
        for rr in r - 1..=r + 1 {
            for cc in c - 1..=c + 1 {
                if rr < 0 || cc < 0 || rr >= self.rows as isize || cc >= self.cols as isize {
                    continue;
                }
                for s in self
                    .cells
                    .get(rr as usize * self.cols + cc as usize)
                    .into_iter()
                    .flatten()
                {
                    let d = (f64::from(s.x) - x).hypot(f64::from(s.y) - y);
                    if d <= reach
                        && s.flux < 3.0 * flux
                        && flux < 3.0 * s.flux
                        && best.is_none_or(|b| d < b.0)
                    {
                        best = Some((d, (f64::from(s.x), f64::from(s.y))));
                    }
                }
            }
        }
        best.map(|b| b.1)
    }
}

/// Fewest stars found again that tell how the sky moved.
const FEWEST: usize = 24;

/// How many of the brightest are looked at for whether most are found again.
const BRIGHT: usize = 80;

/// The way of the stars from frame `a` to frame `b` (both brightest first, frames `w × h`), followed from
/// `guess` (where a place of `a` is about in `b`). `None` where too few stars are found again (clouds, twilight).
#[must_use]
pub fn sky_map(
    a: &[Star],
    b: &[Star],
    w: usize,
    h: usize,
    guess: &dyn Fn(f64, f64) -> (f64, f64),
) -> Option<SkyMap> {
    let scale = (w.max(h) as f64 / 1920.0).max(0.5);
    let places = Places::new(b.get(..b.len().min(4000)).unwrap_or(b), w, h);
    let mut map: Option<SkyMap> = None;
    let (mut bright, mut chance) = (0, 0.0);
    for (reach, most) in [(5.0, 6), (2.5, 6), (1.5, 10), (1.0, 10), (0.8, 10)] {
        let reach = (reach * scale).min(15.0);
        let (mut pairs, mut asked) = (Vec::new(), 0usize);
        bright = 0;
        for (i, s) in a.iter().take(2000).enumerate() {
            let here = (f64::from(s.x), f64::from(s.y));
            let there = map.map_or_else(|| guess(here.0, here.1), |m| m.at(here.0, here.1));
            if there.0 < 4.0 || there.1 < 4.0 || there.0 > w as f64 - 5.0 || there.1 > h as f64 - 5.0 {
                continue;
            }
            asked += 1;
            if let Some(q) = places.near(there.0, there.1, reach, s.flux) {
                pairs.push((here, q));
                bright += usize::from(i < BRIGHT);
            }
        }
        if pairs.len() < FEWEST {
            return None;
        }
        let terms = if pairs.len() >= 150 {
            most
        } else if pairs.len() >= 40 {
            6
        } else {
            3
        };
        // Partners there would be for places at random.
        let crowd = b.len().min(4000) as f64 / (w * h).max(1) as f64;
        chance = asked as f64 * crowd * std::f64::consts::PI * reach * reach;
        map = Some(SkyMap::fit(&pairs, w, h, terms)?);
    }
    // Many more than by chance, a good part of the brightest among them (the faint ones are half noise), and near.
    let few = a.len().min(BRIGHT);
    map.filter(|m| m.stars as f64 > 5.0 * chance && bright * 5 >= few * 2 && m.miss < 0.45 * scale)
}

/// The place a chain of steps from frame to frame leads to: the guess for frames further apart.
#[must_use]
pub fn along(steps: &[Motion], x: f64, y: f64) -> (f64, f64) {
    steps.iter().fold((x, y), |p, m| m.at(p.0, p.1))
}

/// Runs `f(y, row)` over the rows of `out` on all cores.
fn rows<T: Send>(out: &mut [T], row_len: usize, f: impl Fn(usize, &mut [T]) + Sync) {
    if row_len == 0 || out.is_empty() {
        return;
    }
    let threads = std::thread::available_parallelism().map_or(4, std::num::NonZero::get);
    let per = (out.len() / row_len).div_ceil(threads).max(1);
    let f = &f;
    std::thread::scope(|s| {
        for (k, band) in out.chunks_mut(per * row_len).enumerate() {
            s.spawn(move || {
                for (i, row) in band.chunks_mut(row_len).enumerate() {
                    f(k * per + i, row);
                }
            });
        }
    });
}

/// The brightness of the sky over wide areas, without the land: block means, then means of the blocks around.
pub struct Wide {
    block: usize,
    cols: usize,
    rows: usize,
    /// Mean per channel, and how much sky it is of (0: none near).
    cells: Vec<[f32; 4]>,
}

impl Wide {
    /// `sky`: the frame's sky, drawn in from its edge ([`crate::transient::inner_sky`]).
    #[must_use]
    pub fn new(img: &Image16, sky: &SkyMatte) -> Self {
        let (w, h) = (img.width, img.height);
        let block = (w.max(h) / 240).max(4);
        let (cols, rows_n) = (w.div_ceil(block), h.div_ceil(block));
        let mut sums = vec![[0.0f32; 4]; cols * rows_n];
        rows(&mut sums, cols, |r, row| {
            for y in r * block..((r + 1) * block).min(h) {
                let line = img.data.get(y * w * 3..(y + 1) * w * 3).unwrap_or_default();
                let matte = sky.data.get(y * w..(y + 1) * w).unwrap_or_default();
                for (cell, (px, m)) in row
                    .iter_mut()
                    .zip(line.chunks(block * 3).zip(matte.chunks(block)))
                {
                    for (p, m) in px.as_chunks::<3>().0.iter().zip(m) {
                        if *m >= 230 {
                            for (c, v) in cell.iter_mut().zip(p) {
                                *c += f32::from(*v);
                            }
                            cell[3] += 1.0;
                        }
                    }
                }
            }
        });
        // Means over 7 × 7 blocks, across then down.
        let near = |src: &[[f32; 4]], across: bool| -> Vec<[f32; 4]> {
            (0..cols * rows_n)
                .map(|i| {
                    let (x, y) = (i % cols, i / cols);
                    let mut s = [0.0f32; 4];
                    let (at, end) = if across { (x, cols) } else { (y, rows_n) };
                    for k in at.saturating_sub(3)..(at + 4).min(end) {
                        let j = if across { y * cols + k } else { k * cols + x };
                        if let Some(c) = src.get(j) {
                            for (s, c) in s.iter_mut().zip(c) {
                                *s += c;
                            }
                        }
                    }
                    s
                })
                .collect()
        };
        let mut cells = near(&near(&sums, true), false);
        for c in &mut cells {
            if c[3] > 0.0 {
                let n = c[3];
                for v in c.iter_mut().take(3) {
                    *v /= n;
                }
            }
        }
        Self {
            block,
            cols,
            rows: rows_n,
            cells,
        }
    }

    /// The sky's middle brightness (encoded, 0..1).
    #[must_use]
    pub fn level(&self) -> f32 {
        let mut v: Vec<f32> = self
            .cells
            .iter()
            .filter(|c| c[3] > 0.0)
            .map(|c| (0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]) / 65535.0)
            .collect();
        median(&mut v)
    }

    /// The mean around (x, y), `None` without sky near.
    fn at(&self, x: f64, y: f64) -> Option<[f32; 3]> {
        let b = self.block as f64;
        let (fx, fy) = (((x + 0.5) / b - 0.5).max(0.0), ((y + 0.5) / b - 0.5).max(0.0));
        let (x0, y0) = (fx as usize, fy as usize);
        let (tx, ty) = ((fx - x0 as f64) as f32, (fy - y0 as f64) as f32);
        let mut out = [0.0f32; 3];
        let mut total = 0.0f32;
        for (dy, wy) in [(0, 1.0 - ty), (1, ty)] {
            for (dx, wx) in [(0, 1.0 - tx), (1, tx)] {
                let i = (y0 + dy).min(self.rows - 1) * self.cols + (x0 + dx).min(self.cols - 1);
                if let Some(c) = self.cells.get(i).filter(|c| c[3] > 0.0) {
                    let k = wx * wy;
                    total += k;
                    for (o, v) in out.iter_mut().zip(c) {
                        *o += k * v;
                    }
                }
            }
        }
        (total > 1e-3).then(|| out.map(|v| v / total))
    }
}

/// Up to about here (encoded, 65535 for white; four of 255 levels) the brightness of the whole sky going up and down
/// from frame to frame is flicker; what changes it by more is there (lightning, headlights, an aurora flaring up).
const FLICKER: f32 = 1000.0;

/// What of the parts' going apart a common change has to exceed to be taken for flicker.
const APART: f32 = 0.4;

/// What to add to the sky of a frame, per channel, so its brightness as a whole runs on evenly through the frames
/// `beside` it (how many frames away, and its wide brightness): a straight line through them all, so dusk goes on
/// as it does. Taken from the middle of what the sky's parts say, so a cloud passing through some of it counts for
/// nothing.
#[must_use]
pub fn evened(wide: &Wide, beside: &[(f32, &Wide)]) -> [f32; 3] {
    let mut points: [Vec<(f32, f32)>; 3] = [const { Vec::new() }; 3];
    // How far the parts of the sky go apart (the least over the frames beside): flicker moves all alike,
    // an aurora or clouds each part for itself.
    let mut apart = [f32::INFINITY; 3];
    for (away, other) in beside {
        if other.cells.len() != wide.cells.len() {
            continue;
        }
        let both: Vec<(&[f32; 4], &[f32; 4])> = wide
            .cells
            .iter()
            .zip(&other.cells)
            .filter(|(a, b)| a[3] > 0.0 && b[3] > 0.0)
            .collect();
        if both.len() < 50 {
            continue;
        }
        for (c, (p, apart)) in points.iter_mut().zip(&mut apart).enumerate() {
            let mut d: Vec<f32> = both
                .iter()
                .filter_map(|(a, b)| Some(b.get(c)? - a.get(c)?))
                .collect();
            let middle = median(&mut d);
            p.push((*away, middle));
            let mut off: Vec<f32> = d.iter().map(|d| (d - middle).abs()).collect();
            *apart = apart.min(median(&mut off));
        }
    }
    let mut apart = apart.into_iter();
    points.map(|mut p| {
        let doubt = APART * apart.next().unwrap_or(0.0);
        if p.len() < 2 {
            return 0.0;
        }
        p.push((0.0, 0.0));
        // On one side only (the first and the last frames) a slope is mostly guessed from the flicker itself:
        // it counts there as far as it stands out of it (a dusk does).
        let two_sided = p.iter().any(|p| p.0 < 0.0) && p.iter().any(|p| p.0 > 0.0);
        let mut weights = vec![1.0f32; p.len()];
        let mut here = 0.0;
        for _ in 0..4 {
            let sum =
                |f: &dyn Fn(&(f32, f32)) -> f32| p.iter().zip(&weights).map(|(p, w)| w * f(p)).sum::<f32>();
            let n = sum(&|_| 1.0).max(1e-6);
            let (mx, my) = (sum(&|p| p.0) / n, sum(&|p| p.1) / n);
            let xx = sum(&|p| (p.0 - mx).powi(2));
            let mut slope = if xx > 1e-6 {
                sum(&|p| (p.0 - mx) * (p.1 - my)) / xx
            } else {
                0.0
            };
            if !two_sided {
                let left = sum(&|p| (p.1 - my - slope * (p.0 - mx)).powi(2)) / (n - 2.0).max(1.0);
                let clear = slope * slope * xx;
                slope *= clear / (clear + 16.0 * left + 1e-6);
            }
            here = my - slope * mx;
            for (w, p) in weights.iter_mut().zip(&p) {
                let off = (p.1 - here - slope * p.0) / FLICKER;
                *w = 1.0 / (1.0 + off.powi(4));
            }
        }
        let sure = here * here / (here * here + doubt * doubt + 1.0);
        sure * here / (1.0 + (here / FLICKER).powi(4))
    })
}

/// Weights of six pixels in a row for a place between the third and the fourth (Lanczos), by 256ths.
fn lanczos() -> Vec<[f32; 6]> {
    let sinc = |x: f64| {
        if x.abs() < 1e-9 {
            1.0
        } else {
            let p = std::f64::consts::PI * x;
            p.sin() / p
        }
    };
    (0..=256)
        .map(|i| {
            let t = f64::from(i) / 256.0;
            let mut k = [0.0f64; 6];
            for (j, v) in k.iter_mut().enumerate() {
                let d = j as f64 - 2.0 - t;
                *v = if d.abs() < 3.0 {
                    sinc(d) * sinc(d / 3.0)
                } else {
                    0.0
                };
            }
            let sum: f64 = k.iter().sum();
            k.map(|v| (v / sum) as f32)
        })
        .collect()
}

/// A neighbouring frame, and where the frame's sky is in it.
pub struct Beside<'a> {
    pub image: &'a Image16,
    pub map: SkyMap,
    /// Its sky; `None`: where the frame's own is (a still camera).
    pub sky: Option<&'a SkyMatte>,
    pub wide: &'a Wide,
}

/// The sky without what stands thin and dark before it (branches, wires, a mast), which no matte shows: darker
/// than its surroundings in `land`, the frame as averaged standing still, by more than the noise left there.
fn open_sky(land: &Image16, sky: &SkyMatte) -> Vec<u8> {
    let (w, h) = (land.width, land.height);
    let mut luma = vec![[0.0f32; 4]; w * h];
    rows(&mut luma, w, |y, row| {
        let line = land
            .data
            .get(y * w * 3..(y + 1) * w * 3)
            .unwrap_or_default()
            .as_chunks::<3>()
            .0;
        for (o, p) in row.iter_mut().zip(line) {
            *o = [f32::from(p[0]), f32::from(p[1]), f32::from(p[2]), 1.0];
        }
    });
    let fine = means(&luma, w, h, 1);
    let around = means(&luma, w, h, if w.max(h) > 2600 { 11 } else { 7 });
    // The noise in tiles, from what is brighter and darker alike (the quarter of the darker side).
    let (cols, rows_n) = (w.div_ceil(TILE), h.div_ceil(TILE));
    let mut noise = vec![f32::NAN; cols * rows_n];
    rows(&mut noise, 1, |i, out| {
        let (tx, ty) = (i % cols, i / cols);
        let mut v = Vec::new();
        for y in (ty * TILE..((ty + 1) * TILE).min(h)).step_by(3) {
            for x in (tx * TILE..((tx + 1) * TILE).min(w)).step_by(2) {
                let k = y * w + x;
                if sky.data.get(k).is_some_and(|m| *m >= 200)
                    && let (Some(a), Some(b)) = (fine.get(k), around.get(k))
                {
                    v.push((a - b).abs());
                }
            }
        }
        if v.len() >= 100
            && let Some(o) = out.first_mut()
        {
            *o = median(&mut v) / 0.6745;
        }
    });
    let mut all: Vec<f32> = noise.iter().copied().filter(|v| v.is_finite()).collect();
    let usual = median(&mut all).max(1.0);
    let mut dark = vec![0u8; w * h];
    rows(&mut dark, w, |y, row| {
        for (x, o) in row.iter_mut().enumerate() {
            let k = y * w + x;
            let s = noise
                .get(y / TILE * cols + x / TILE)
                .copied()
                .filter(|v| v.is_finite())
                .map_or(usual, |v| v.clamp(0.5 * usual, 1.5 * usual));
            if let (Some(a), Some(b)) = (fine.get(k), around.get(k)) {
                *o = u8::from(b - a > 4.5 * s);
            }
        }
    });
    let mut out = vec![0u8; w * h];
    rows(&mut out, w, |y, row| {
        for (x, o) in row.iter_mut().enumerate() {
            let near = (y.saturating_sub(1)..(y + 2).min(h)).any(|yy| {
                dark.get(yy * w + x.saturating_sub(1)..yy * w + (x + 2).min(w))
                    .is_some_and(|v| v.contains(&1))
            });
            *o = if near {
                0
            } else {
                sky.data.get(y * w + x).copied().unwrap_or(0)
            };
        }
    });
    out
}

/// The neighbour laid over the frame, as its difference to it (encoded units of 65535), and where it has
/// something to say (1) or not (0). `open`: the frame's open sky.
fn difference(me: &Image16, wide: &Wide, open: &[u8], by: &Beside<'_>, kernel: &[[f32; 6]]) -> Vec<[f32; 4]> {
    let (w, h) = (me.width, me.height);
    let theirs = by.sky.map_or(open, |s| s.data.as_slice());
    let mut out = vec![[0.0f32; 4]; w * h];
    rows(&mut out, w, |y, row| {
        let mine = me
            .data
            .get(y * w * 3..(y + 1) * w * 3)
            .unwrap_or_default()
            .as_chunks::<3>()
            .0;
        let matte = open.get(y * w..(y + 1) * w).unwrap_or_default();
        for (x, ((o, p), m)) in row.iter_mut().zip(mine).zip(matte).enumerate() {
            if *m == 0 {
                continue;
            }
            let (nx, ny) = by.map.at(x as f64, y as f64);
            if !(nx >= 3.0 && ny >= 3.0 && nx < w as f64 - 4.0 && ny < h as f64 - 4.0) {
                continue;
            }
            let (x0, y0) = (nx as usize, ny as usize);
            // Sky all around where it is taken from.
            let clear = [(0, 0), (3, 0), (0, 3), (3, 3)].iter().all(|(dx, dy)| {
                theirs
                    .get((y0 + dy - 1) * w + x0 + dx - 1)
                    .is_some_and(|v| *v >= 230)
            });
            if !clear {
                continue;
            }
            let (Some(kx), Some(ky)) = (
                kernel.get(((nx - x0 as f64) * 256.0).round() as usize),
                kernel.get(((ny - y0 as f64) * 256.0).round() as usize),
            ) else {
                continue;
            };
            let mut v = [0.0f32; 3];
            for (j, wy) in ky.iter().enumerate() {
                let from = ((y0 + j - 2) * w + x0 - 2) * 3;
                let Some(line) = by.image.data.get(from..from + 18) else {
                    continue;
                };
                let mut s = [0.0f32; 3];
                for (px, wx) in line.as_chunks::<3>().0.iter().zip(kx) {
                    s[0] += wx * f32::from(px[0]);
                    s[1] += wx * f32::from(px[1]);
                    s[2] += wx * f32::from(px[2]);
                }
                v[0] += wy * s[0];
                v[1] += wy * s[1];
                v[2] += wy * s[2];
            }
            // Its brightness over a wide area as the frame's own.
            let (Some(here), Some(there)) = (wide.at(x as f64, y as f64), by.wide.at(nx, ny)) else {
                continue;
            };
            for (((o, v), p), (a, b)) in o.iter_mut().zip(v).zip(p).zip(here.iter().zip(&there)) {
                *o = v - b + a - f32::from(*p);
            }
            o[3] = 1.0;
        }
    });
    out
}

/// Means of the brightness difference over `2 r + 1` pixels each way (of the places that have one).
fn means(d: &[[f32; 4]], w: usize, h: usize, r: usize) -> Vec<f32> {
    // [sum, count] across, then down.
    let mut across = vec![[0.0f32; 2]; w * h];
    rows(&mut across, w, |y, row| {
        let line = d.get(y * w..(y + 1) * w).unwrap_or_default();
        let value = |i: usize| -> [f32; 2] {
            line.get(i)
                .map_or([0.0; 2], |v| [0.25 * v[0] + 0.5 * v[1] + 0.25 * v[2], v[3]])
        };
        let mut s = [0.0f32; 2];
        for i in 0..r.min(w) {
            let v = value(i);
            s = [s[0] + v[0], s[1] + v[1]];
        }
        for (x, o) in row.iter_mut().enumerate() {
            let v = value(x + r);
            s = [s[0] + v[0], s[1] + v[1]];
            *o = s;
            if x >= r {
                let v = value(x - r);
                s = [s[0] - v[0], s[1] - v[1]];
            }
        }
    });
    let mut out = vec![0.0f32; w * h];
    rows(&mut out, w, |y, row| {
        let mut sums = vec![[0.0f32; 2]; w];
        for yy in y.saturating_sub(r)..(y + r + 1).min(h) {
            for (s, v) in sums
                .iter_mut()
                .zip(across.get(yy * w..(yy + 1) * w).unwrap_or_default())
            {
                s[0] += v[0];
                s[1] += v[1];
            }
        }
        for (o, s) in row.iter_mut().zip(&sums) {
            *o = if s[1] > 0.5 { s[0] / s[1] } else { 0.0 };
        }
    });
    out
}

/// Side of the tiles the noise is measured in.
const TILE: usize = 64;

/// The noise of the difference in tiles: the middle of its size, single pixels and means over two widths.
struct Spread {
    cols: usize,
    rows: usize,
    /// Variance of the difference of single pixels, smooth between the tiles.
    tiles: Vec<f32>,
    /// Variance of the finer and the wider means, as a share of it.
    fine: f32,
    wide: f32,
}

impl Spread {
    fn new(d: &[[f32; 4]], fine: &[f32], wide: &[f32], w: usize, h: usize) -> Option<Self> {
        let (cols, rows_n) = (w.div_ceil(TILE), h.div_ceil(TILE));
        let mut found = vec![[f32::NAN; 3]; cols * rows_n];
        rows(&mut found, 1, |i, out| {
            let (tx, ty) = (i % cols, i / cols);
            let mut v = [const { Vec::new() }; 3];
            for y in (ty * TILE..((ty + 1) * TILE).min(h)).step_by(2) {
                for x in (tx * TILE + y / 2 % 2..((tx + 1) * TILE).min(w)).step_by(2) {
                    let k = y * w + x;
                    if let (Some(p), Some(a), Some(b)) = (d.get(k), fine.get(k), wide.get(k))
                        && p[3] > 0.0
                    {
                        v[0].push((0.25 * p[0] + 0.5 * p[1] + 0.25 * p[2]).abs());
                        v[1].push(a.abs());
                        v[2].push(b.abs());
                    }
                }
            }
            if v[0].len() >= 200
                && let Some(o) = out.first_mut()
            {
                *o = v.map(|mut v| (median(&mut v) / 0.6745).powi(2).max(1e-3));
            }
        });
        // How much of the noise is left in a mean, in the quieter tiles: the pipeline's, not a cloud's.
        let share = |k: usize| -> Option<f32> {
            let mut v: Vec<f32> = found
                .iter()
                .filter_map(|t| Some(t.get(k)? / t[0]))
                .filter(|v| v.is_finite())
                .collect();
            let at = v.len() / 4;
            (!v.is_empty()).then(|| *v.select_nth_unstable_by(at, f32::total_cmp).1)
        };
        let (fine, wide) = (share(1)?.clamp(0.05, 0.6), share(2)?.clamp(0.006, 0.12));
        // A tile full of cloud has no noise of its own to tell: no more than the usual of all.
        let mut all: Vec<f32> = found.iter().map(|t| t[0]).filter(|v| v.is_finite()).collect();
        let usual = median(&mut all);
        let tiles: Vec<f32> = found
            .iter()
            .map(|t| {
                if t[0].is_finite() {
                    t[0].min(4.0 * usual)
                } else {
                    usual
                }
            })
            .collect();
        Some(Self {
            cols,
            rows: rows_n,
            tiles,
            fine,
            wide,
        })
    }

    fn at(&self, x: usize, y: usize) -> f32 {
        let f = |v: usize| ((v as f32 + 0.5) / TILE as f32 - 0.5).max(0.0);
        let (fx, fy) = (f(x), f(y));
        let (x0, y0) = (fx as usize, fy as usize);
        let (tx, ty) = (fx - x0 as f32, fy - y0 as f32);
        let t = |c: usize, r: usize| {
            self.tiles
                .get(r.min(self.rows - 1) * self.cols + c.min(self.cols - 1))
                .copied()
                .unwrap_or(1e-3)
        };
        (1.0 - ty) * ((1.0 - tx) * t(x0, y0) + tx * t(x0 + 1, y0))
            + ty * ((1.0 - tx) * t(x0, y0 + 1) + tx * t(x0 + 1, y0 + 1))
    }
}

fn median(v: &mut [f32]) -> f32 {
    if v.is_empty() {
        return 0.0;
    }
    let mid = v.len() / 2;
    *v.select_nth_unstable_by(mid, f32::total_cmp).1
}

/// How much a neighbour counts whose mean difference is `d2` (squared) where noise alone gives `var`: fully up to
/// two standard deviations, hardly past three and a half.
fn weight(d2: f32, var: f32, tolerance: f32) -> f32 {
    let over = d2 / (var * tolerance * tolerance) - 4.0;
    if over <= 0.0 { 1.0 } else { (-0.45 * over).exp() }
}

/// The frame with its sky averaged with that of the frames `beside` it, star on star; elsewhere `land` (the
/// frame as averaged standing still), and near the land and thin things before the sky, where few others show the
/// same sky, partly. `sky`: its sky with the soft edge; `wide`: of the frame; `lift`: added to its sky ([`evened`]).
#[must_use]
pub fn denoise(
    me: &Image16,
    land: &Image16,
    sky: &SkyMatte,
    wide: &Wide,
    beside: &[Beside<'_>],
    tolerance: f32,
    lift: [f32; 3],
) -> Option<Image16> {
    let (w, h) = (me.width, me.height);
    let n = w * h;
    if sky.data.len() != n
        || land.data.len() != me.data.len()
        || beside
            .iter()
            .any(|b| b.image.data.len() != me.data.len() || b.sky.is_some_and(|s| s.data.len() != n))
    {
        return None;
    }
    let tolerance = tolerance.clamp(0.3, 3.0);
    if beside.is_empty() {
        return Some(over(me, land, sky, lift));
    }
    let kernel = lanczos();
    let open = open_sky(land, sky);
    let broad = if w.max(h) > 2600 { 7 } else { 4 };
    // Sum of the weighted differences, of the weights, and how many frames show sky there.
    let mut sum = vec![[0.0f32; 5]; n];
    for b in beside {
        let d = difference(me, wide, &open, b, &kernel);
        let (fine, far) = (means(&d, w, h, 1), means(&d, w, h, broad));
        let Some(spread) = Spread::new(&d, &fine, &far, w, h) else {
            continue;
        };
        rows(&mut sum, w, |y, row| {
            let at = y * w..(y + 1) * w;
            let (d, fine, far) = (
                d.get(at.clone()).unwrap_or_default(),
                fine.get(at.clone()).unwrap_or_default(),
                far.get(at).unwrap_or_default(),
            );
            for (x, (((s, d), a), b)) in row.iter_mut().zip(d).zip(fine).zip(far).enumerate() {
                if d[3] == 0.0 {
                    continue;
                }
                s[4] += 1.0;
                let var = spread.at(x, y);
                let k =
                    weight(a * a, var * spread.fine, tolerance) * weight(b * b, var * spread.wide, tolerance);
                if k < 1e-3 {
                    continue;
                }
                s[0] += k * d[0];
                s[1] += k * d[1];
                s[2] += k * d[2];
                s[3] += k;
            }
        });
    }
    let mut out = land.clone();
    crate::temporal::parallel_rows(&mut out.data, w * 3, |y, row| {
        let at = y * w..(y + 1) * w;
        let mine = me
            .data
            .get(y * w * 3..(y + 1) * w * 3)
            .unwrap_or_default()
            .as_chunks::<3>()
            .0;
        let sums = sum.get(at.clone()).unwrap_or_default();
        let matte = sky.data.get(at).unwrap_or_default();
        for (((o, p), s), m) in row
            .as_chunks_mut::<3>()
            .0
            .iter_mut()
            .zip(mine)
            .zip(sums)
            .zip(matte)
        {
            if *m == 0 {
                continue;
            }
            // Fully where more than half of the others show sky too.
            let share = f32::from(*m) / 255.0 * (1.8 * s[4] / beside.len() as f32).min(1.0);
            for (((o, p), d), lift) in o.iter_mut().zip(p).zip(s).zip(lift) {
                let v = f32::from(*p) + d / (1.0 + s[3]) + lift;
                *o = (share * v + (1.0 - share) * f32::from(*o))
                    .round()
                    .clamp(0.0, 65535.0) as u16;
            }
        }
    });
    Some(out)
}

/// `land` with the sky of `me` over it, untouched but for `lift`.
fn over(me: &Image16, land: &Image16, sky: &SkyMatte, lift: [f32; 3]) -> Image16 {
    let w = me.width;
    let mut out = land.clone();
    crate::temporal::parallel_rows(&mut out.data, w * 3, |y, row| {
        let mine = me
            .data
            .get(y * w * 3..(y + 1) * w * 3)
            .unwrap_or_default()
            .as_chunks::<3>()
            .0;
        let matte = sky.data.get(y * w..(y + 1) * w).unwrap_or_default();
        for ((o, p), m) in row.as_chunks_mut::<3>().0.iter_mut().zip(mine).zip(matte) {
            let share = f32::from(*m) / 255.0;
            for ((o, p), lift) in o.iter_mut().zip(p).zip(lift) {
                *o = (share * (f32::from(*p) + lift) + (1.0 - share) * f32::from(*o))
                    .round()
                    .clamp(0.0, 65535.0) as u16;
            }
        }
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::astro::{StarParams, find_stars};

    const W: usize = 720;
    const H: usize = 480;

    fn rnd(seed: &mut u64) -> f32 {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 7;
        *seed ^= *seed << 17;
        (*seed >> 40) as f32 / (1u64 << 24) as f32
    }

    /// Where the star at (x, y) of frame 0 is in frame `t`: a turning sky through a bending lens.
    fn turned(x: f64, y: f64, t: f64) -> (f64, f64) {
        let (cx, cy) = (250.0, 700.0);
        let a = 0.006 * t;
        let (dx, dy) = (x - cx, y - cy);
        let (x, y) = (cx + dx * a.cos() - dy * a.sin(), cy + dx * a.sin() + dy * a.cos());
        let (u, v) = ((x - 360.0) / 360.0, (y - 240.0) / 360.0);
        let k = 1.0 - 0.03 * (u * u + v * v);
        (360.0 + 360.0 * u * k, 240.0 + 360.0 * v * k)
    }

    /// A night with `noise`: stars, a glow over the land, land from row 400, a wire before the sky.
    fn night(t: usize, noise: f32) -> Image16 {
        let mut v = vec![0.0f32; W * H];
        for (i, p) in v.iter_mut().enumerate() {
            let (x, y) = (i % W, i / W);
            *p = if y >= 400 || (y == 250 && x > 300) {
                0.05
            } else {
                0.20 + 0.10 * (y as f32 / 400.0).powi(2)
            };
        }
        let mut seed = 99u64;
        for _ in 0..700 {
            let (x, y) = (
                f64::from(rnd(&mut seed)) * W as f64,
                f64::from(rnd(&mut seed)) * 400.0,
            );
            let bright = 0.05 + 0.5 * rnd(&mut seed).powi(4);
            let (x, y) = turned(x, y, t as f64);
            for yy in (y as usize).saturating_sub(3)..(y as usize + 4).min(400) {
                for xx in (x as usize).saturating_sub(3)..(x as usize + 4).min(W) {
                    if yy == 250 && xx > 300 {
                        continue;
                    }
                    let d = (xx as f64 - x).powi(2) + (yy as f64 - y).powi(2);
                    v[yy * W + xx] += bright * (-d / 1.6).exp() as f32;
                }
            }
        }
        let mut seed = 1000 + 77 * t as u64;
        let data = v
            .iter()
            .flat_map(|l| {
                [0; 3].map(|_| {
                    let n: f32 = (0..6).map(|_| rnd(&mut seed) - 0.5).sum::<f32>() * 1.414;
                    ((l + noise * n).clamp(0.0, 1.0) * 65535.0) as u16
                })
            })
            .collect();
        Image16::new(W, H, data).unwrap()
    }

    fn sky() -> SkyMatte {
        SkyMatte {
            width: W,
            height: H,
            data: (0..W * H).map(|i| if i / W < 398 { 255 } else { 0 }).collect(),
        }
    }

    fn maps(frames: &[Image16], center: usize) -> Vec<Option<SkyMap>> {
        let stars: Vec<_> = frames
            .iter()
            .map(|f| {
                let mut s = find_stars(f, &StarParams::default());
                s.retain(|s| s.y < 395.0);
                s
            })
            .collect();
        (0..frames.len())
            .map(|k| {
                // The guess a pixel off: as good as a chain of steps.
                sky_map(&stars[center], &stars[k], W, H, &|x, y| {
                    let (a, b) = (
                        turned(360.0, 200.0, center as f64),
                        turned(360.0, 200.0, k as f64),
                    );
                    (x + b.0 - a.0 + 1.0, y + b.1 - a.1)
                })
            })
            .collect()
    }

    fn rms(a: &Image16, b: &Image16, of: impl Fn(usize, usize) -> bool) -> f64 {
        let (mut s, mut n) = (0.0, 0usize);
        for (i, (p, q)) in a.data.iter().zip(&b.data).enumerate() {
            if of(i / 3 % W, i / 3 / W) {
                s += ((f64::from(*p) - f64::from(*q)) / 65535.0).powi(2);
                n += 1;
            }
        }
        (s / n as f64).sqrt()
    }

    #[test]
    fn the_way_of_the_stars_is_found_to_a_fraction_of_a_pixel() {
        let frames: Vec<Image16> = (0..5).map(|t| night(t, 0.012)).collect();
        let maps = maps(&frames, 2);
        let mut seed = 5u64;
        for (k, m) in maps.iter().enumerate() {
            let m = m.expect("found");
            for _ in 0..50 {
                let p = (
                    f64::from(rnd(&mut seed)) * 720.0,
                    f64::from(rnd(&mut seed)) * 390.0,
                );
                let (here, there) = (turned(p.0, p.1, 2.0), turned(p.0, p.1, k as f64));
                let got = m.at(here.0, here.1);
                let off = (got.0 - there.0).hypot(got.1 - there.1);
                assert!(off < 0.35, "frame {k}: {off} off at {here:?}");
            }
        }
    }

    #[test]
    fn the_sky_loses_its_noise_and_keeps_its_stars_and_what_is_before_it() {
        let mut frames: Vec<Image16> = (0..5).map(|t| night(t, 0.02)).collect();
        let clean = night(2, 0.0);
        // Something flies by in one of the others.
        for x in 100..180 {
            for c in 0..3 {
                frames[3].data[(100 * W + x) * 3 + c] = 40_000;
            }
        }
        let maps = maps(&frames, 2);
        let matte = sky();
        let wides: Vec<Wide> = frames.iter().map(|f| Wide::new(f, &matte)).collect();
        // Averaged standing still, as the stage does.
        let refs: Vec<&Image16> = frames.iter().collect();
        let means: Vec<Vec<u16>> = frames.iter().map(crate::temporal::box_means).collect();
        let means: Vec<&[u16]> = means.iter().map(Vec::as_slice).collect();
        let noise = crate::temporal::estimate_noise(&frames[1], &frames[2]).unwrap();
        let still = crate::temporal::denoise(
            &refs,
            &means,
            2,
            &noise,
            &crate::temporal::DenoiseParams::default(),
        )
        .unwrap();
        let beside: Vec<Beside<'_>> = [0usize, 1, 3, 4]
            .iter()
            .map(|&k| Beside {
                image: &frames[k],
                map: maps[k].unwrap(),
                sky: None,
                wide: &wides[k],
            })
            .collect();
        let out = denoise(&frames[2], &still, &matte, &wides[2], &beside, 1.0, [0.0; 3]).unwrap();
        let open =
            |x: usize, y: usize| (20..380).contains(&y) && y.abs_diff(250) > 14 && (20..700).contains(&x);
        let (before, after, old) = (
            rms(&frames[2], &clean, open),
            rms(&out, &clean, open),
            rms(&still, &clean, open),
        );
        assert!(after < 0.52 * before, "{before} to {after}");
        assert!(after < old, "standing still {old}, along the stars {after}");
        // Neither the one flying by nor a trace of it.
        let flown = |x: usize, y: usize| (100..180).contains(&x) && y.abs_diff(100) < 6;
        assert!(rms(&out, &clean, flown) < 0.8 * before);
        // The wire is as it was, not smeared.
        let wire = |x: usize, y: usize| y.abs_diff(250) <= 1 && x > 320 && x < 700;
        assert!(rms(&out, &clean, wire) < before, "{}", rms(&out, &clean, wire));
        // The faint stars keep their light.
        let light = |img: &Image16| -> f64 {
            let mut seed = 99u64;
            let mut sum = 0.0;
            for _ in 0..700 {
                let (x, y) = (
                    f64::from(rnd(&mut seed)) * W as f64,
                    f64::from(rnd(&mut seed)) * 400.0,
                );
                let bright = 0.05 + 0.5 * rnd(&mut seed).powi(4);
                let (x, y) = turned(x, y, 2.0);
                let (x, y) = (x.round() as usize, y.round() as usize);
                if bright < 0.09 && open(x, y) {
                    let at = |x: usize, y: usize| f64::from(img.data[(y * W + x) * 3 + 1]);
                    sum += at(x, y) - 0.5 * (at(x - 6, y) + at(x + 6, y));
                }
            }
            sum
        };
        let kept = light(&out) / light(&clean);
        assert!((0.9..1.1).contains(&kept), "faint stars at {kept} of their light");
    }

    #[test]
    fn the_sky_flickering_as_a_whole_is_evened_out_and_dusk_goes_on() {
        // Each colour up and down for itself, over a dusk; a cloud over a quarter of it in some frames.
        let flicker = [
            [300.0, -200.0, 100.0],
            [-400.0, 100.0, 0.0],
            [250.0, 300.0, -150.0],
        ];
        let frame = |t: usize, more: f32| {
            let mut img = night(0, 0.0);
            for (k, px) in img.data.as_chunks_mut::<3>().0.iter_mut().enumerate() {
                let cloud = if t % 2 == 1 && k % W < W / 4 { 5000.0 } else { 0.0 };
                for (c, v) in px.iter_mut().enumerate() {
                    *v =
                        (f32::from(*v) + 8000.0 - 200.0 * t as f32 + flicker[t % 3][c] + cloud + more) as u16;
                }
            }
            Wide::new(&img, &sky())
        };
        let wides: Vec<Wide> = (0..7).map(|t| frame(t, 0.0)).collect();
        let beside = |of: &[Wide], me: usize| -> [f32; 3] {
            let others: Vec<(f32, &Wide)> = of
                .iter()
                .enumerate()
                .filter(|(k, _)| *k != me)
                .map(|(k, w)| (k as f32 - me as f32, w))
                .collect();
            evened(&of[me], &others)
        };
        let lift = beside(&wides, 3);
        for (l, f) in lift.iter().zip(flicker[0]) {
            assert!((l + f).abs() < 110.0, "{l} for {f}");
        }
        // The first frame of a steady dusk is left where it is.
        let steady: Vec<Wide> = (0..5)
            .map(|t| {
                let mut img = night(0, 0.0);
                for v in &mut img.data {
                    *v = (f32::from(*v) + 8000.0 - 150.0 * t as f32) as u16;
                }
                Wide::new(&img, &sky())
            })
            .collect();
        assert!(
            beside(&steady, 0).iter().all(|l| l.abs() < 40.0),
            "{:?}",
            beside(&steady, 0)
        );
        // Lightning is no flicker: it stays, and does not reach into the frames beside it.
        let mut struck = wides;
        struck[3] = frame(3, 9000.0);
        assert!(beside(&struck, 3).iter().all(|l| l.abs() < 30.0));
        let calm = beside(&struck, 2);
        assert!((calm[0] + flicker[2][0]).abs() < 200.0, "{calm:?}");
    }

    #[test]
    fn clouds_alone_give_no_way_of_the_stars() {
        let mut seed = 3u64;
        let mut noise = || {
            let data = (0..W * H * 3)
                .map(|_| 15_000 + (rnd(&mut seed) * 4000.0) as u16)
                .collect();
            Image16::new(W, H, data).unwrap()
        };
        let frames = [noise(), noise()];
        let s = frames.each_ref().map(|f| find_stars(f, &StarParams::default()));
        assert!(sky_map(&s[0], &s[1], W, H, &|x, y| (x, y)).is_none());
    }
}
