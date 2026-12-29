//! The sun's or the moon's disc, held still: where its middle is in every frame of a series, to a fraction
//! of a pixel, whether the disc is whole, partly covered, a thin crescent, or (a total eclipse) the dark
//! moon before the corona.
//!
//! A frame's sharp edges are found first ([`edges`]), each to a fraction of a pixel and with the direction
//! light lies in. The disc is the circle most of whose rim lies on such edges, light on the inside; in a
//! total eclipse it is the moon's, light on the outside. The disc's size does not change over a series,
//! so all frames together give it ([`track`]), and in each only the middle is left to find. Where neither
//! is seen (clouds) the path is bridged between the frames around.
//!
//! When the sun is covered whole, the moon's middle is not quite the sun's: how it passes over is taken
//! from the partly covered frames on either side, where both rims are seen.

/// A sharp edge: its place (pixels), the direction towards the light, and how sharp it is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Edge {
    pub x: f32,
    pub y: f32,
    pub nx: f32,
    pub ny: f32,
    pub strength: f32,
}

/// At most this many edges are kept of a frame, the sharpest.
const MOST_EDGES: usize = 3000;

/// Edges below this share of the sharpest are left out…
const FAINT: f32 = 0.12;

/// …and below this (in square roots of the brightest light): noise, a dark sky.
const FAINTEST: f32 = 0.02;

/// The brightest light is that of the pixel this many are brighter than (a lamp, a hot pixel).
const BRIGHTEST_RANK: usize = 120;

/// The sharp edges in a frame's linear luminance.
#[must_use]
pub fn edges(light: &[f32], w: usize, h: usize) -> Vec<Edge> {
    if w < 16 || h < 16 || light.len() < w * h {
        return Vec::new();
    }
    let mut ranked: Vec<f32> = light
        .iter()
        .take(w * h)
        .copied()
        .filter(|v| v.is_finite())
        .collect();
    if ranked.len() <= BRIGHTEST_RANK {
        return Vec::new();
    }
    let at = ranked.len() - 1 - BRIGHTEST_RANK;
    let (_, &mut brightest, _) = ranked.select_nth_unstable_by(at, f32::total_cmp);
    if brightest <= 1e-7 {
        return Vec::new();
    }
    // The square root evens out noise over dark and bright; what is burnt out has no edges inside.
    let mut soft: Vec<f32> = light
        .iter()
        .take(w * h)
        .map(|v| {
            if v.is_finite() {
                (v / brightest).clamp(0.0, 1.5).sqrt()
            } else {
                0.0
            }
        })
        .collect();
    blur(&mut soft, w, h);
    let v = |x: usize, y: usize| soft.get(y * w + x).copied().unwrap_or(0.0);
    let slope = |x: usize, y: usize| -> (f32, f32) {
        (
            (v(x + 1, y) - v(x - 1, y)) * 0.5,
            (v(x, y + 1) - v(x, y - 1)) * 0.5,
        )
    };
    let mut steep = vec![0.0f32; w * h];
    for y in 1..h - 1 {
        for x in 1..w - 1 {
            let (gx, gy) = slope(x, y);
            if let Some(s) = steep.get_mut(y * w + x) {
                *s = gx.hypot(gy);
            }
        }
    }
    let m = |x: usize, y: usize| steep.get(y * w + x).copied().unwrap_or(0.0);
    // Between four pixels.
    let between = |x: f32, y: f32| {
        let (x0, y0) = (x.floor().max(0.0), y.floor().max(0.0));
        let (fx, fy) = (x - x0, y - y0);
        let (xi, yi) = (x0 as usize, y0 as usize);
        (m(xi, yi) * (1.0 - fx) + m(xi + 1, yi) * fx) * (1.0 - fy)
            + (m(xi, yi + 1) * (1.0 - fx) + m(xi + 1, yi + 1) * fx) * fy
    };
    let mut out = Vec::new();
    for y in 2..h - 2 {
        for x in 2..w - 2 {
            let s = m(x, y);
            if s < FAINTEST {
                continue;
            }
            let (gx, gy) = slope(x, y);
            let (nx, ny) = (gx / s, gy / s);
            let (xf, yf) = (x as f32, y as f32);
            // The steepest along the slope, to a fraction of a pixel.
            let (before, after) = (between(xf - nx, yf - ny), between(xf + nx, yf + ny));
            if before > s || after >= s {
                continue;
            }
            let bend = before - 2.0 * s + after;
            let part = if bend < -1e-9 {
                (0.5 * (before - after) / bend).clamp(-0.5, 0.5)
            } else {
                0.0
            };
            out.push(Edge {
                x: xf + part * nx,
                y: yf + part * ny,
                nx,
                ny,
                strength: s,
            });
        }
    }
    out.sort_by(|a, b| b.strength.total_cmp(&a.strength));
    // Against a few of the sharpest, not the one.
    let sharp = out.get(out.len().min(40) / 2).map_or(0.0, |e| e.strength);
    out.truncate(MOST_EDGES);
    out.retain(|e| e.strength >= sharp * FAINT);
    out
}

/// A light blur (1 4 6 4 1 across and down).
fn blur(a: &mut [f32], w: usize, h: usize) {
    let tap = |s: &[f32; 5]| (s[0] + s[4] + 4.0 * (s[1] + s[3]) + 6.0 * s[2]) / 16.0;
    let mut b = a.to_vec();
    for (row, out) in a.chunks(w).zip(b.chunks_mut(w)) {
        for (win, o) in row.array_windows::<5>().zip(out.iter_mut().skip(2)) {
            *o = tap(win);
        }
    }
    a.copy_from_slice(&b);
    for y in 2..h.saturating_sub(2) {
        for x in 0..w {
            let v = |k: usize| b.get((y + k - 2) * w + x).copied().unwrap_or(0.0);
            if let Some(o) = a.get_mut(y * w + x) {
                *o = tap(&[v(0), v(1), v(2), v(3), v(4)]);
            }
        }
    }
}

/// A circle found in a frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Circle {
    pub x: f64,
    pub y: f64,
    pub r: f64,
    /// The share of its rim that lies on edges, 0 to 1.
    pub rim: f64,
}

/// Directions the rim is counted in.
const BINS: usize = 72;

/// Smallest disc (radius, pixels) that can be held.
pub const SMALLEST: f64 = 7.0;

/// Which side of the rim the light is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Light {
    Inside,
    Outside,
}

/// Even, repeatable picks.
struct Picks(u64);

impl Picks {
    fn next(&mut self, n: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 33) as usize) % n.max(1)
    }
}

/// How far (pixels) an edge may be off the rim to be on it.
fn play(r: f64) -> f64 {
    (r * 0.025).max(1.3)
}

/// The edges on the circle's rim with the light on the side asked for.
fn on_rim(edges: &[Edge], c: (f64, f64, f64), light: Light, play: f64) -> impl Iterator<Item = &Edge> {
    edges.iter().filter(move |e| {
        let (dx, dy) = (f64::from(e.x) - c.0, f64::from(e.y) - c.1);
        let d = dx.hypot(dy);
        if (d - c.2).abs() > play || d < 1e-6 {
            return false;
        }
        // Towards the middle: along the slope for light inside.
        let inward = -(dx * f64::from(e.nx) + dy * f64::from(e.ny)) / d;
        match light {
            Light::Inside => inward > 0.92,
            Light::Outside => inward < -0.92,
        }
    })
}

/// The share of the rim on edges.
fn rim(edges: &[Edge], c: (f64, f64, f64), light: Light, play: f64) -> f64 {
    let mut seen = [false; BINS];
    for e in on_rim(edges, c, light, play) {
        let a = (f64::from(e.y) - c.1).atan2(f64::from(e.x) - c.0) / std::f64::consts::TAU + 0.5;
        if let Some(s) = seen.get_mut(((a * BINS as f64) as usize).min(BINS - 1)) {
            *s = true;
        }
    }
    // A small circle has fewer pixels on its rim than there are directions.
    let most = (c.2 * std::f64::consts::TAU * 0.8).min(BINS as f64);
    (seen.iter().filter(|s| **s).count() as f64 / most).min(1.0)
}

/// The circle fitted to the edges on the rim of `c`, its size free, or held to `held` (`firm`: however
/// much of the rim is seen).
fn fit(edges: &[Edge], c: (f64, f64, f64), light: Light, held: Option<f64>, firm: bool) -> (f64, f64, f64) {
    let mut c = c;
    let short = firm || rim(edges, c, light, play(c.2)) < 0.45;
    for round in 0..12 {
        let near = play(c.2) * if round < 3 { 1.6 } else { 1.0 };
        // Gauss–Newton on the distance to the rim; far ones count less (Huber).
        let (mut a, mut b) = ([[0.0f64; 3]; 3], [0.0f64; 3]);
        let mut n = 0.0;
        for e in on_rim(edges, c, light, near) {
            let (dx, dy) = (f64::from(e.x) - c.0, f64::from(e.y) - c.1);
            let d = dx.hypot(dy);
            let off = d - c.2;
            let w = (0.35 / off.abs().max(0.35)) * f64::from(e.strength).sqrt();
            let j = [-dx / d, -dy / d, -1.0];
            for (row, (jr, br)) in a.iter_mut().zip(j.iter().zip(b.iter_mut())) {
                for (x, jc) in row.iter_mut().zip(&j) {
                    *x += w * jr * jc;
                }
                *br -= w * jr * off;
            }
            n += w;
        }
        if n <= 0.0 {
            return c;
        }
        // The size known from the whole series: it decides where only a short piece of the rim is seen; else
        // the frame's own does (burnt out or hazy, a disc looks a little larger).
        if let Some(r) = held {
            let weight = n * if short { 1.0 } else { 0.01 };
            a[2][2] += weight;
            b[2] += weight * (r - c.2);
        }
        let Some(s) = solve(a, b) else { return c };
        c = (c.0 + s[0], c.1 + s[1], c.2 + s[2]);
        if s.iter().all(|v| v.abs() < 1e-4) {
            break;
        }
    }
    c
}

fn solve(a: [[f64; 3]; 3], b: [f64; 3]) -> Option<[f64; 3]> {
    let det = |m: &[[f64; 3]; 3]| {
        m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1]) - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
            + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
    };
    let d = det(&a);
    if d.abs() < 1e-12 {
        return None;
    }
    let mut out = [0.0; 3];
    for (k, o) in out.iter_mut().enumerate() {
        let mut m = a;
        for (row, v) in m.iter_mut().zip(b) {
            if let Some(x) = row.get_mut(k) {
                *x = v;
            }
        }
        *o = det(&m) / d;
    }
    out.iter().all(|v| v.is_finite()).then_some(out)
}

/// How large a disc of known size may look: burnt out or hazy a little larger; the moon before the sun a
/// little smaller or larger than it.
const LOOKS: [f64; 6] = [1.0, 1.04, 0.96, 1.08, 0.92, 1.12];

/// The circle with the most of its rim on `edges`: of any size up to `largest`, or of the size known.
fn find(edges: &[Edge], light: Light, largest: f64, known: Option<f64>) -> Option<Circle> {
    if edges.len() < 12 {
        return None;
    }
    let mut picks = Picks(0x9e37_79b9_7f4a_7c15);
    // Tried on a part of them.
    let few: Vec<Edge> = if edges.len() > 700 {
        let step = edges.len() as f64 / 700.0;
        (0..700)
            .filter_map(|k| edges.get((k as f64 * step) as usize).copied())
            .collect()
    } else {
        edges.to_vec()
    };
    let side = match light {
        Light::Inside => 1.0,
        Light::Outside => -1.0,
    };
    let mut best: Vec<(f64, (f64, f64, f64))> = Vec::new();
    let tries = if known.is_some() {
        few.len() * LOOKS.len()
    } else {
        6000
    };
    for t in 0..tries {
        let c = if let Some(r) = known {
            // The middle lies the known radius along the slope.
            let (Some(e), Some(look)) = (few.get(t / LOOKS.len()), LOOKS.get(t % LOOKS.len())) else {
                break;
            };
            let r = r * look;
            (
                f64::from(e.x) + side * r * f64::from(e.nx),
                f64::from(e.y) + side * r * f64::from(e.ny),
                r,
            )
        } else {
            // Where two edges' slopes meet, as far from both.
            let (Some(a), Some(b)) = (few.get(picks.next(few.len())), few.get(picks.next(few.len()))) else {
                continue;
            };
            let (ax, ay, bx, by) = (f64::from(a.x), f64::from(a.y), f64::from(b.x), f64::from(b.y));
            let (anx, any, bnx, bny) = (f64::from(a.nx), f64::from(a.ny), f64::from(b.nx), f64::from(b.ny));
            let cross = anx * bny - any * bnx;
            if cross.abs() < 0.17 {
                continue;
            }
            let s = ((bx - ax) * bny - (by - ay) * bnx) / cross;
            let u = ((bx - ax) * any - (by - ay) * anx) / cross;
            let (ra, rb) = (s * side, u * side);
            if ra < SMALLEST || ra > largest || (ra - rb).abs() > 0.12 * ra {
                continue;
            }
            (ax + s * anx, ay + s * any, (ra + rb) / 2.0)
        };
        let score = rim(&few, c, light, play(c.2) * 1.5);
        if best.len() < 6 || best.last().is_some_and(|b| score > b.0) {
            best.push((score, c));
            best.sort_by(|a, b| b.0.total_cmp(&a.0));
            best.truncate(6);
        }
    }
    best.into_iter()
        .map(|(_, c)| {
            let c = fit(edges, c, light, known, false);
            Circle {
                x: c.0,
                y: c.1,
                r: c.2,
                rim: rim(edges, c, light, play(c.2)),
            }
        })
        .filter(|c| c.r >= SMALLEST && c.r <= largest * 1.05)
        .filter(|c| known.is_none_or(|r| (0.88..1.16).contains(&(c.r / r))))
        .max_by(|a, b| a.rim.total_cmp(&b.rim))
}

/// How a frame's disc was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Seen {
    /// By its own bright rim.
    Disc,
    /// The sun covered whole: by the moon before the corona.
    Covered,
    /// Not seen: bridged from the frames around.
    Bridged,
}

/// The disc's path over a series.
#[derive(Debug, Clone, PartialEq)]
pub struct Track {
    /// Its middle in every frame, pixels.
    pub middle: Vec<(f64, f64)>,
    pub seen: Vec<Seen>,
    /// Its radius, pixels.
    pub radius: f64,
    /// Whether the moon's way over the sun was seen before or after the frames [`Seen::Covered`], so the
    /// sun's middle is known there too; else the moon's stands for it.
    pub sun_known: bool,
}

/// So much of its rim shows a disc: of any size, of the size known, and the dark moon before the corona.
const RIM_FREE: f64 = 0.4;
const RIM_KNOWN: f64 = 0.3;
const RIM_COVERED: f64 = 0.55;

/// The disc's path from every frame's [`edges`] (frames of `w` × `h`, taken at `times`: any unit, rising).
/// `None` when too few frames show one.
#[must_use]
pub fn track(frames: &[Vec<Edge>], times: &[f64], w: usize, h: usize) -> Option<Track> {
    let n = frames.len();
    let largest = w.max(h) as f64 * 0.6;
    // The size, from up to 120 frames over the series.
    let step = n.div_ceil(120).max(1);
    let sizes = |light: Light, least: f64| -> Vec<f64> {
        frames
            .iter()
            .step_by(step)
            .filter_map(|e| find(e, light, largest, None))
            .filter(|c| c.rim >= least)
            .map(|c| c.r)
            .collect()
    };
    let bright = sizes(Light::Inside, RIM_FREE);
    let sun = common(&bright);
    // A dark disc of about the same size: the moon before the sun, for a few frames maybe.
    let moon = match sun {
        Some(s) => {
            let mut dark: Vec<f64> = frames
                .iter()
                .filter_map(|e| find(e, Light::Outside, largest, Some(s)))
                .filter(|c| c.rim >= RIM_COVERED)
                .map(|c| c.r)
                .collect();
            dark.sort_by(f64::total_cmp);
            dark.get(dark.len() / 2).copied()
        }
        None => common(&sizes(Light::Outside, RIM_COVERED)),
    };
    let radius = sun.or(moon)?;
    let own: Vec<Option<Circle>> = frames
        .iter()
        .map(|e| {
            let r = sun?;
            find(e, Light::Inside, largest, Some(r)).filter(|c| c.rim >= RIM_KNOWN)
        })
        .collect();
    let covering: Vec<Option<Circle>> = frames
        .iter()
        .map(|e| {
            let r = moon?;
            find(e, Light::Outside, largest, Some(r)).filter(|c| c.rim >= 0.12)
        })
        .collect();
    let at = |i: usize| times.get(i).copied().unwrap_or(i as f64);
    // Covered whole where the dark disc is seen round and the bright one is not.
    let covered = |i: usize| {
        let m = covering
            .get(i)
            .copied()
            .flatten()
            .filter(|m| m.rim >= RIM_COVERED)?;
        let s = own.get(i).copied().flatten();
        s.is_none_or(|s| s.rim < m.rim * 0.7).then_some(m)
    };
    let hidden: Vec<usize> = (0..n).filter(|&i| covered(i).is_some()).collect();
    let passing = match (hidden.first(), hidden.last(), sun) {
        (Some(&a), Some(&b), Some(r)) => {
            let pairs: Vec<(f64, f64, f64)> = own
                .iter()
                .zip(&covering)
                .enumerate()
                .filter(|(i, _)| *i < a || *i > b)
                .filter_map(|(i, (s, m))| {
                    let (s, m) = ((*s)?, (*m)?);
                    let (dx, dy) = (m.x - s.x, m.y - s.y);
                    (0.08 * r..1.3 * r)
                        .contains(&dx.hypot(dy))
                        .then_some((at(i), dx, dy))
                })
                .collect();
            way_over(&pairs, at(a), at(b), r)
        }
        _ => None,
    };
    let mut found: Vec<Option<((f64, f64), Seen)>> = (0..n)
        .map(|i| {
            if let Some(m) = covered(i) {
                let (dx, dy) = passing.map_or((0.0, 0.0), |p| p.at(at(i)));
                return Some((
                    (m.x - dx, m.y - dy),
                    if sun.is_some() { Seen::Covered } else { Seen::Disc },
                ));
            }
            // The thinnest crescent, or the last light at the rim: by the moon, its way known.
            let Some(s) = own.get(i).copied().flatten() else {
                let m = covering.get(i).copied().flatten().filter(|m| m.rim >= 0.2)?;
                let way = passing?;
                let (dx, dy) = way.at(at(i));
                // (Its rim is seen before that light only: smeared outwards, half of what both are.)
                let further = 1.0 + way.smear / 2.0 / dx.hypot(dy).max(0.1);
                return (dx.hypot(dy) < 0.2 * radius)
                    .then_some(((m.x - dx * further, m.y - dy * further), Seen::Disc));
            };
            // A thin crescent is smeared to both sides alike: what lies halfway between its two rims'
            // middles stays, and the moon's way tells how far from there the sun's is.
            if let (Some(way), Some(m)) = (passing, covering.get(i).copied().flatten()) {
                let (dx, dy) = way.at(at(i));
                let share = ((0.6 * radius - dx.hypot(dy)) / (0.3 * radius)).clamp(0.0, 1.0);
                if share > 0.0 && (m.x - s.x - dx).hypot(m.y - s.y - dy) < 0.12 * radius {
                    // Both at their known size: a smeared crescent fits a larger sun and a smaller moon.
                    let firm = |c: Circle, light: Light, r: Option<f64>| {
                        let (e, r) = (frames.get(i)?, r?);
                        let f = fit(e, (c.x, c.y, r), light, Some(r), true);
                        ((f.0 - c.x).hypot(f.1 - c.y) < 0.1 * r).then_some((f.0, f.1))
                    };
                    let s2 = firm(s, Light::Inside, sun).unwrap_or((s.x, s.y));
                    let m2 = firm(m, Light::Outside, moon).unwrap_or((m.x, m.y));
                    let half = ((s2.0 + m2.0 - dx) / 2.0, (s2.1 + m2.1 - dy) / 2.0);
                    let mix = |a: f64, b: f64| a + (b - a) * share;
                    return Some(((mix(s.x, half.0), mix(s.y, half.1)), Seen::Disc));
                }
            }
            Some(((s.x, s.y), Seen::Disc))
        })
        .collect();
    drop_strays(&mut found, times, radius);
    let there = found.iter().flatten().count();
    if there < 3 || there * 10 < n {
        return None;
    }
    let (middle, seen) = bridge(&found, times);
    Some(Track {
        middle,
        seen,
        radius,
        sun_known: passing.is_some(),
    })
}

/// Where in a frame its brightness is read: the disc's middle and radius (pixels), and whether it is
/// covered whole ([`Seen::Covered`]: then the corona around it is read).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spot {
    pub x: f64,
    pub y: f64,
    pub r: f64,
    pub covered: bool,
}

/// The brightness of a disc.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shown {
    /// Its lit part's, in stops (mean of log2).
    pub stops: f64,
    /// The same as it is seen: log2 of the mean on the sRGB curve.
    pub seen: f64,
    /// Whether most of it is one flat white: burnt out, its brightness not known.
    pub burnt: bool,
}

/// How bright the disc at `spot` is, by its lit part alone: neither the sky around it nor how much of it
/// is covered counts. `light` gives a pixel's linear luminance. `None` when nothing lit is there.
#[must_use]
pub fn shown(light: impl Fn(usize, usize) -> f32, w: usize, h: usize, spot: &Spot) -> Option<Shown> {
    let (from, to) = if spot.covered { (1.03, 1.35) } else { (0.0, 1.0) };
    let far = spot.r * to;
    if !(far.is_finite() && spot.x.is_finite() && spot.y.is_finite()) || spot.r < 1.0 {
        return None;
    }
    let within = |c: f64, most: usize| {
        (
            (c - far).floor().max(0.0) as usize,
            ((c + far).ceil().max(0.0) as usize + 1).min(most),
        )
    };
    let ((x0, x1), (y0, y1)) = (within(spot.x, w), within(spot.y, h));
    let mut v = Vec::new();
    for y in y0..y1 {
        for x in x0..x1 {
            let d = (x as f64 - spot.x).hypot(y as f64 - spot.y);
            let l = light(x, y);
            if d >= spot.r * from && d <= far && l.is_finite() && l > 1e-6 {
                v.push(l);
            }
        }
    }
    v.sort_by(|a, b| b.total_cmp(a));
    // The brightest but for a few (a hot pixel); lit is what is at least half as bright.
    let bright = *v.get(v.len() / 200 + 3)?;
    if !spot.covered {
        v.retain(|l| *l >= bright * 0.5);
    }
    if v.len() < 6 {
        return None;
    }
    let n = v.len() as f64;
    let flat = v.iter().filter(|l| **l >= bright * 0.985).count();
    Some(Shown {
        stops: v.iter().map(|l| f64::from(l.log2())).sum::<f64>() / n,
        seen: (v
            .iter()
            .map(|l| f64::from(crate::regional::linear_to_srgb(*l)))
            .sum::<f64>()
            / n)
            .log2(),
        burnt: !spot.covered && flat * 2 > v.len(),
    })
}

/// The value most of `v` lie around (within 3 %), when a good part does.
fn common(v: &[f64]) -> Option<f64> {
    let around = |c: f64| v.iter().filter(move |x| (*x / c - 1.0).abs() < 0.03).copied();
    let best = v
        .iter()
        .copied()
        .max_by_key(|c| (around(*c).count(), (*c * 1000.0) as i64))?;
    let mut near: Vec<f64> = around(best).collect();
    if near.len() < 3 || near.len() * 5 < v.len() {
        return None;
    }
    near.sort_by(f64::total_cmp);
    near.get(near.len() / 2).copied()
}

/// The moon's way over the sun: its middle from the sun's, straight and even.
#[derive(Debug, Clone, Copy)]
struct Way {
    /// How much further apart the two look when the crescent is thin.
    smear: f64,
    t0: f64,
    x: (f64, f64),
    y: (f64, f64),
}

impl Way {
    /// The straight way that fits the offsets (time, x, y) best.
    fn through(near: &[(f64, f64, f64)], t0: f64) -> Self {
        let line = |v: &dyn Fn(&(f64, f64, f64)) -> f64| {
            let n = near.len() as f64;
            let (mt, mv) = (
                near.iter().map(|p| p.0 - t0).sum::<f64>() / n,
                near.iter().map(v).sum::<f64>() / n,
            );
            let tt: f64 = near.iter().map(|p| (p.0 - t0 - mt).powi(2)).sum();
            let tv: f64 = near.iter().map(|p| (p.0 - t0 - mt) * (v(p) - mv)).sum();
            let slope = if tt > 0.0 { tv / tt } else { 0.0 };
            (mv - slope * mt, slope)
        };
        Self {
            smear: 0.0,
            t0,
            x: line(&|p| p.1),
            y: line(&|p| p.2),
        }
    }

    fn at(&self, t: f64) -> (f64, f64) {
        (
            self.x.0 + self.x.1 * (t - self.t0),
            self.y.0 + self.y.1 * (t - self.t0),
        )
    }
}

/// [`Way`] from the frames (time, offset) before `from` and after `to` that lie next to them.
fn way_over(pairs: &[(f64, f64, f64)], from: f64, to: f64, r: f64) -> Option<Way> {
    let beside = |least: f64| {
        let wide = |p: &&(f64, f64, f64)| p.1.hypot(p.2) >= least * r;
        let before: Vec<(f64, f64, f64)> = pairs
            .iter()
            .filter(|p| p.0 < from)
            .filter(wide)
            .rev()
            .take(40)
            .copied()
            .collect();
        let after: Vec<(f64, f64, f64)> = pairs
            .iter()
            .filter(|p| p.0 > to)
            .filter(wide)
            .take(40)
            .copied()
            .collect();
        (before, after)
    };
    // Thin crescents are smeared: both their rims look further apart. Left out while there are others on
    // both sides; else how much further is found along with the way (it is to the one side before, and to
    // the other after).
    let (mut before, mut after) = beside(0.3);
    let thin = before.len() < 4 || after.len() < 4;
    if thin {
        (before, after) = beside(0.0);
        if before.len() < 4 || after.len() < 4 {
            return None;
        }
    }
    let mut near = before;
    near.append(&mut after);
    let t0 = (from + to) / 2.0;
    if thin {
        let seen = near.clone();
        let mut smear = 0.0;
        for _ in 0..200 {
            for (p, s) in near.iter_mut().zip(&seen) {
                let d = s.1.hypot(s.2);
                (p.1, p.2) = (s.1 * (1.0 - smear / d), s.2 * (1.0 - smear / d));
            }
            let way = Way::through(&near, t0);
            // What is left over along the line between the two middles.
            let left: f64 = seen
                .iter()
                .map(|s| {
                    let (x, y) = way.at(s.0);
                    s.1.hypot(s.2) - (x * s.1 + y * s.2) / s.1.hypot(s.2)
                })
                .sum::<f64>()
                / seen.len() as f64;
            let next = left.clamp(0.0, 0.06 * r);
            if (next - smear).abs() < 1e-4 {
                break;
            }
            smear = next;
        }
    }
    for _ in 0..6 {
        if near.len() < 5 {
            return None;
        }
        let way = Way::through(&near, t0);
        let off = |p: &(f64, f64, f64)| {
            let (x, y) = way.at(p.0);
            (p.1 - x).hypot(p.2 - y)
        };
        let mut offs: Vec<f64> = near.iter().map(off).collect();
        offs.sort_by(f64::total_cmp);
        let middling = offs.get(offs.len() / 2).copied()?;
        let most = (3.0 * middling).max(0.02 * r);
        if offs.last().is_some_and(|o| *o <= most) {
            // On both sides at once, or close by on one: the moon must have covered the sun there.
            let (x, y) = way.at(t0);
            if middling >= 0.03 * r || x.hypot(y) >= 0.2 * r {
                return None;
            }
            let mut left: Vec<f64> = pairs
                .iter()
                .map(|p| (p, way.at(p.0)))
                .filter(|(_, w)| w.0.hypot(w.1) < 0.2 * r)
                .map(|(p, w)| p.1.hypot(p.2) - (w.0 * p.1 + w.1 * p.2) / p.1.hypot(p.2))
                .collect();
            left.sort_by(f64::total_cmp);
            let smear = left.get(left.len() / 2).map_or(0.0, |l| l.clamp(0.0, 0.06 * r));
            return Some(Way { smear, ..way });
        }
        near.retain(|p| off(p) <= most);
    }
    None
}

/// Takes out what is not the disc: a frame or a few whose middle jumps away from the ones around, which
/// agree with each other.
fn drop_strays(found: &mut [Option<((f64, f64), Seen)>], times: &[f64], r: f64) {
    let at = |i: usize| times.get(i).copied().unwrap_or(i as f64);
    let there: Vec<(usize, f64, (f64, f64))> = found
        .iter()
        .enumerate()
        .filter_map(|(i, f)| Some((i, at(i), (*f)?.0)))
        .collect();
    let mut out = Vec::new();
    for (k, &(i, t, p)) in there.iter().enumerate() {
        let around: Vec<&(usize, f64, (f64, f64))> = there
            .iter()
            .skip(k.saturating_sub(4))
            .take(9)
            .filter(|a| a.0 != i)
            .collect();
        // What the frames around say of this one: each pair of them, one before and one after, in line.
        let mut xs = Vec::new();
        let mut ys = Vec::new();
        for a in around.iter().filter(|a| a.1 <= t) {
            for b in around.iter().filter(|b| b.1 > t) {
                let s = (t - a.1) / (b.1 - a.1).max(1e-9);
                xs.push(a.2.0 + (b.2.0 - a.2.0) * s);
                ys.push(a.2.1 + (b.2.1 - a.2.1) * s);
            }
        }
        if xs.len() < 4 {
            continue;
        }
        xs.sort_by(f64::total_cmp);
        ys.sort_by(f64::total_cmp);
        let (Some(x), Some(y)) = (xs.get(xs.len() / 2), ys.get(ys.len() / 2)) else {
            continue;
        };
        // A camera set anew jumps too, but stays: then a neighbour is where this one is.
        let company = around
            .iter()
            .filter(|a| a.0.abs_diff(i) <= 2)
            .any(|a| (a.2.0 - p.0).hypot(a.2.1 - p.1) < 0.12 * r + 1.5);
        if (p.0 - x).hypot(p.1 - y) > 0.12 * r + 1.5 && !company {
            out.push(i);
        }
    }
    // Many of them: no strays, but a camera aimed anew for nearly every photo.
    if out.len() * 4 > there.len() {
        return;
    }
    for i in out {
        if let Some(f) = found.get_mut(i) {
            *f = None;
        }
    }
}

/// The path with the frames between those found put in a line with them, those before the first and
/// after the last going on as the path did there.
fn bridge(found: &[Option<((f64, f64), Seen)>], times: &[f64]) -> (Vec<(f64, f64)>, Vec<Seen>) {
    let at = |i: usize| times.get(i).copied().unwrap_or(i as f64);
    let there: Vec<(usize, (f64, f64))> = found
        .iter()
        .enumerate()
        .filter_map(|(i, f)| Some((i, (*f)?.0)))
        .collect();
    let line = |a: (usize, (f64, f64)), b: (usize, (f64, f64)), i: usize| {
        let s = if at(b.0) == at(a.0) {
            0.0
        } else {
            (at(i) - at(a.0)) / (at(b.0) - at(a.0))
        };
        (a.1.0 + (b.1.0 - a.1.0) * s, a.1.1 + (b.1.1 - a.1.1) * s)
    };
    found
        .iter()
        .enumerate()
        .map(|(i, f)| {
            if let Some((p, seen)) = f {
                return (*p, *seen);
            }
            let after = there.partition_point(|&(j, _)| j < i);
            let p = match (after.checked_sub(1).and_then(|k| there.get(k)), there.get(after)) {
                (Some(&a), Some(&b)) => line(a, b, i),
                // The ends: along the last ten found.
                (Some(&b), None) => {
                    let a = there.get(there.len().saturating_sub(10)).copied().unwrap_or(b);
                    line(a, b, i)
                }
                (None, Some(&a)) => {
                    let b = there.get(9.min(there.len() - 1)).copied().unwrap_or(a);
                    line(a, b, i)
                }
                (None, None) => (0.0, 0.0),
            };
            (p, Seen::Bridged)
        })
        .unzip()
}

/// The part of the photo the video shows, by shares of its width and height.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    pub left: f64,
    pub top: f64,
    pub width: f64,
    pub height: f64,
}

/// The least of the photo's width or height that is shown to hold the disc still: beyond that it drifts at
/// the ends of its way.
pub const LEAST_SHOWN: f64 = 1.0 / 3.0;

/// How a disc is held in the video ([`views`]).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Held {
    /// Where the video looks in every frame.
    pub views: Vec<View>,
    /// Where the disc's middle stands in the video, by shares of its width and height.
    pub at: (f64, f64),
    /// How much closer the video looks than it would with the whole photo.
    pub zoom: f64,
    /// The frames (from 0) the disc drifts in, though it is whole in the photo.
    pub drifts: Vec<usize>,
    /// The frames the photo's edge cuts the disc in, or that it is out of.
    pub cut: Vec<usize>,
}

impl Held {
    /// How many frames at the start and at the end do not show the disc whole: better left out.
    #[must_use]
    pub fn ends(&self) -> (usize, usize) {
        let n = self.views.len();
        let cut = |i: usize| self.cut.binary_search(&i).is_ok();
        let lead = (0..n).take_while(|i| cut(*i)).count();
        if lead == n {
            return (0, 0);
        }
        (lead, (0..n).rev().take_while(|i| cut(*i)).count())
    }
}

/// Where the video looks in every frame so the disc stays at one place of it, as much of the photo shown as
/// that allows. `middle` by shares of the photo (0 to 1), `photo` and `video` as width by height, `place`
/// where in the video the disc is wanted (0.5, 0.5: its middle), kept as nearly as its way allows, but
/// with the whole disc (`radius`, by shares of the photo's width) in the video. The frames the photo's edge cuts
/// the disc in do not count for where it is held, as long as it is whole in half of them.
#[must_use]
pub fn views(middle: &[(f64, f64)], radius: f64, photo: f64, video: f64, place: (f64, f64)) -> Held {
    // The largest view of the video's shape.
    let (w, h) = if photo > video {
        (video / photo, 1.0)
    } else {
        (1.0, photo / video)
    };
    let across = (radius, radius * photo);
    let inside = |v: f64, r: f64| (r..=1.0 - r).contains(&v);
    let whole: Vec<(f64, f64)> = middle
        .iter()
        .filter(|p| inside(p.0, across.0) && inside(p.1, across.1))
        .copied()
        .collect();
    let held = if whole.len() * 2 >= middle.len() {
        whole.as_slice()
    } else {
        middle
    };
    let range = |v: &dyn Fn(&(f64, f64)) -> f64| {
        held.iter()
            .map(v)
            .fold((f64::MAX, f64::MIN), |(lo, hi), x| (lo.min(x), hi.max(x)))
    };
    let (xs, ys) = (range(&|p| p.0), range(&|p| p.1));
    // Its way must fit beside the view on both sides.
    let zoom = ((1.0 - (xs.1 - xs.0)) / w)
        .min((1.0 - (ys.1 - ys.0)) / h)
        .clamp(LEAST_SHOWN, 1.0);
    let (w, h) = (w * zoom, h * zoom);
    let spot = |(lo, hi): (f64, f64), size: f64, wish: f64, r: f64| {
        let (least, most) = ((hi - 1.0 + size) / size, lo / size);
        let at = if least <= most {
            wish.clamp(least, most)
        } else {
            (least + most) / 2.0
        };
        // The whole disc in the video, a little air around it.
        let room = (1.1 * r / size).min(0.5);
        at.clamp(room, 1.0 - room)
    };
    let at = (spot(xs, w, place.0, across.0), spot(ys, h, place.1, across.1));
    let cut: Vec<usize> = middle
        .iter()
        .enumerate()
        .filter(|(_, p)| !(inside(p.0, across.0 * 0.98) && inside(p.1, across.1 * 0.98)))
        .map(|(i, _)| i)
        .collect();
    let mut drifts = Vec::new();
    let views = middle
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let (left, top) = (p.0 - at.0 * w, p.1 - at.1 * h);
            let (l, t) = (left.clamp(0.0, 1.0 - w), top.clamp(0.0, 1.0 - h));
            if ((l - left).abs() > 1e-6 || (t - top).abs() > 1e-6) && cut.binary_search(&i).is_err() {
                drifts.push(i);
            }
            View {
                left: l,
                top: t,
                width: w,
                height: h,
            }
        })
        .collect();
    Held {
        views,
        at,
        zoom: 1.0 / zoom,
        drifts,
        cut,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: usize = 480;
    const H: usize = 320;

    /// What is in the picture: a disc of light, a moon before it, and light around the moon.
    struct Sky {
        sun: (f64, f64),
        moon: Option<(f64, f64)>,
        r: f64,
        moon_r: f64,
        /// The sun's light; the corona's.
        sun_light: f64,
        corona: f64,
        /// How far the rim is smeared (pixels), and light over all of the picture.
        soft: f64,
        haze: f64,
        noise: f64,
    }

    impl Sky {
        fn new(x: f64, y: f64) -> Self {
            Self {
                sun: (x, y),
                moon: None,
                r: 40.0,
                moon_r: 41.5,
                sun_light: 1.0,
                corona: 0.0,
                soft: 0.8,
                haze: 0.0,
                noise: 0.003,
            }
        }

        fn draw(&self, seed: u64) -> Vec<Edge> {
            let mut picks = Picks(seed.wrapping_mul(7_919) + 1);
            // A rim is a soft step.
            let inside =
                |d: f64, r: f64| 1.0 / (1.0 + ((d - r) / (0.55 * self.soft)).clamp(-40.0, 40.0).exp());
            let light: Vec<f32> = (0..W * H)
                .map(|i| {
                    let (x, y) = ((i % W) as f64, (i / W) as f64);
                    let sun = inside((x - self.sun.0).hypot(y - self.sun.1), self.r);
                    let (open, glow) = self.moon.map_or((1.0, 0.0), |m| {
                        let d = (x - m.0).hypot(y - m.1);
                        let out = 1.0 - inside(d, self.moon_r);
                        (out, out * (-(d - self.moon_r).max(0.0) / 18.0).exp())
                    });
                    let noise = (picks.next(2001) as f64 / 1000.0 - 1.0) * self.noise;
                    // Burnt out above 1, as the camera has it.
                    (self.sun_light * sun * open + self.corona * glow + self.haze + noise).clamp(0.0, 1.0)
                        as f32
                })
                .collect();
            edges(&light, W, H)
        }
    }

    fn worst(track: &Track, truth: &[(f64, f64)]) -> f64 {
        track
            .middle
            .iter()
            .zip(truth)
            .map(|(a, b)| (a.0 - b.0).hypot(a.1 - b.1))
            .fold(0.0, f64::max)
    }

    fn times(n: usize) -> Vec<f64> {
        (0..n).map(|i| i as f64).collect()
    }

    #[test]
    fn a_whole_disc_is_found_to_a_fraction_of_a_pixel_at_any_exposure() {
        let truth: Vec<(f64, f64)> = (0..20)
            .map(|i| (130.0 + 7.37 * f64::from(i), 90.0 + 3.21 * f64::from(i)))
            .collect();
        let frames: Vec<Vec<Edge>> = truth
            .iter()
            .enumerate()
            .map(|(i, &(x, y))| {
                let mut s = Sky::new(x, y);
                // From dim to six stops burnt out, sharp and soft.
                s.sun_light = 0.05 * 2f64.powi(i as i32 % 11);
                s.soft = 0.7 + 0.1 * (i % 7) as f64;
                s.draw(i as u64)
            })
            .collect();
        let t = track(&frames, &times(20), W, H).unwrap();
        assert!(t.seen.iter().all(|s| *s == Seen::Disc));
        assert!((t.radius - 40.0).abs() < 1.6, "{}", t.radius);
        assert!(worst(&t, &truth) < 0.15, "{}", worst(&t, &truth));
    }

    /// A total eclipse: the moon passes over the sun, the camera changes its exposure on the way.
    fn eclipse(n: usize, whole_series: bool) -> (Vec<Vec<Edge>>, Vec<(f64, f64)>) {
        let mut truth = Vec::new();
        let frames = (0..n)
            .map(|i| {
                let t = i as f64 / (n - 1) as f64 * 2.0 - 1.0;
                let t = if whole_series { t } else { t * 0.012 };
                let (x, y) = (200.0 + 60.0 * t, 150.0 + 20.0 * t);
                let mut s = Sky::new(x, y);
                let moon = (x + 84.0 * t, y + 21.0 * t + 0.6);
                truth.push(if whole_series { (x, y) } else { moon });
                s.moon = Some(moon);
                let d = (84.0 * t).hypot(21.0 * t + 0.6);
                if d < s.moon_r - s.r {
                    s.sun_light = 0.0;
                    s.corona = [0.3, 0.8, 2.0][i % 3];
                }
                s.draw(i as u64)
            })
            .collect();
        (frames, truth)
    }

    #[test]
    fn the_sun_is_held_through_a_total_eclipse() {
        let (frames, truth) = eclipse(161, true);
        let t = track(&frames, &times(161), W, H).unwrap();
        let covered = t.seen.iter().filter(|s| **s == Seen::Covered).count();
        assert!(covered >= 2, "{covered}");
        assert!(t.sun_known);
        assert!(worst(&t, &truth) < 0.4, "{}", worst(&t, &truth));
        // From one frame to the next: what is seen as a jolt.
        let jolt = t
            .middle
            .windows(2)
            .zip(truth.windows(2))
            .map(|(a, b)| {
                ((a[1].0 - a[0].0) - (b[1].0 - b[0].0)).hypot((a[1].1 - a[0].1) - (b[1].1 - b[0].1))
            })
            .fold(0.0, f64::max);
        assert!(jolt < 0.4, "{jolt}");
        // Only the minutes of totality: the moon's own middle.
        let (frames, truth) = eclipse(30, false);
        let t = track(&frames, &times(30), W, H).unwrap();
        assert!(!t.sun_known);
        assert!(worst(&t, &truth) < 0.3, "{}", worst(&t, &truth));
    }

    #[test]
    fn clouds_are_bridged_and_nothing_is_made_up() {
        let truth: Vec<(f64, f64)> = (0..40)
            .map(|i| (120.0 + 5.0 * f64::from(i), 100.0 + 2.0 * f64::from(i)))
            .collect();
        let frames: Vec<Vec<Edge>> = truth
            .iter()
            .enumerate()
            .map(|(i, &(x, y))| {
                let mut s = Sky::new(x, y);
                if (12..20).contains(&i) {
                    s.sun_light = 0.0;
                    s.haze = 0.3;
                    s.noise = 0.05;
                } else if i == 30 {
                    // A round lamp, or a reflection, elsewhere.
                    s.sun = (400.0, 60.0);
                }
                s.draw(i as u64)
            })
            .collect();
        let t = track(&frames, &times(40), W, H).unwrap();
        let bridged: Vec<usize> = (0..40).filter(|&i| t.seen[i] == Seen::Bridged).collect();
        assert_eq!(bridged, [12, 13, 14, 15, 16, 17, 18, 19, 30]);
        assert!(worst(&t, &truth) < 0.3, "{}", worst(&t, &truth));
        // No disc at all: said so, nothing held.
        let none: Vec<Vec<Edge>> = (0..20)
            .map(|i| {
                let mut s = Sky::new(0.0, 0.0);
                (s.sun_light, s.haze, s.noise) = (0.0, 0.3, 0.05);
                s.draw(i)
            })
            .collect();
        assert!(track(&none, &times(20), W, H).is_none());
    }

    #[test]
    fn a_camera_set_anew_is_followed_not_smoothed_over() {
        let truth: Vec<(f64, f64)> = (0..30)
            .map(|i| {
                let i = f64::from(i);
                if i < 15.0 {
                    (300.0 + 6.0 * i, 200.0)
                } else {
                    (120.0 + 6.0 * (i - 15.0), 100.0)
                }
            })
            .collect();
        let frames: Vec<Vec<Edge>> = truth
            .iter()
            .enumerate()
            .map(|(i, &(x, y))| Sky::new(x, y).draw(i as u64))
            .collect();
        let t = track(&frames, &times(30), W, H).unwrap();
        assert!(t.seen.iter().all(|s| *s == Seen::Disc), "{:?}", t.seen);
        assert!(worst(&t, &truth) < 0.15);
    }

    #[test]
    fn the_discs_own_light_is_read_however_much_is_covered() {
        // A disc of 0.4, half covered or whole, in a black sky or a grey one: the same.
        let read = |covered: bool, sky: f32, exposed: f32| {
            let light = |x: usize, y: usize| {
                let d = (x as f64 - 100.0).hypot(y as f64 - 80.0);
                let l = if d < 30.0 && !(covered && x < 110) {
                    0.4 - 0.005 * d as f32
                } else {
                    sky
                };
                (l * exposed).min(1.0)
            };
            let spot = Spot {
                x: 100.0,
                y: 80.0,
                r: 30.0,
                covered: false,
            };
            shown(light, W, H, &spot).unwrap()
        };
        let whole = read(false, 0.0001, 1.0);
        assert!((read(true, 0.0001, 1.0).stops - whole.stops).abs() < 0.12);
        assert!((read(false, 0.1, 1.0).stops - whole.stops).abs() < 1e-6);
        // A camera's step of a stop is one here, though the sky stays black.
        assert!((read(false, 0.0, 2.0).stops - whole.stops - 1.0).abs() < 1e-6);
        assert!(!whole.burnt && read(false, 0.0, 6.0).burnt);
    }

    #[test]
    fn the_view_keeps_the_disc_in_place_and_shows_what_it_can() {
        let path: Vec<(f64, f64)> = (0..=10)
            .map(|i| (0.35 + 0.03 * f64::from(i), 0.5 - 0.01 * f64::from(i)))
            .collect();
        let h = views(&path, 0.05, 1.5, 16.0 / 9.0, (0.5, 0.5));
        assert!(h.drifts.is_empty() && h.cut.is_empty() && h.ends() == (0, 0));
        assert!((h.zoom - 1.0 / 0.7).abs() < 1e-9 && (h.at.0 - 0.5).abs() < 1e-9);
        let v = h.views;
        // 30 % of the width is its way: 70 % shown.
        assert!(
            (v[0].width - 0.7).abs() < 1e-9
                && v.iter().all(|x| x.left >= 0.0 && x.left + x.width <= 1.0 + 1e-9)
        );
        let place = |k: usize| {
            (
                (path[k].0 - v[k].left) / v[k].width,
                (path[k].1 - v[k].top) / v[k].height,
            )
        };
        for k in 0..path.len() {
            assert!((place(k).0 - place(0).0).abs() < 1e-9 && (place(k).1 - place(0).1).abs() < 1e-9);
        }
        // All across the picture: no more than three times nearer, and the rest said.
        let across: Vec<(f64, f64)> = (0..=10).map(|i| (0.05 + 0.09 * f64::from(i), 0.5)).collect();
        let h = views(&across, 0.04, 1.5, 1.5, (0.5, 0.5));
        assert!((h.views[0].width - LEAST_SHOWN).abs() < 1e-9 && h.drifts.contains(&0) && h.cut.is_empty());
        // It comes in at the photo's edge: held whole from where it is whole, not cut in half all along.
        let comes: Vec<(f64, f64)> = (0..=20).map(|i| (0.04 * f64::from(i) - 0.1, 0.5)).collect();
        let h = views(&comes, 0.08, 1.5, 0.75, (0.5, 0.5));
        // Out of the photo or cut by its edge until frame 5: said by number, and to leave out.
        assert_eq!((&h.cut[..], h.ends()), (&[0, 1, 2, 3, 4][..], (5, 0)));
        assert!(h.drifts.is_empty() && h.at.0 < 0.45, "{h:?}");
        let v = h.views;
        let x = |k: usize| (comes[k].0 - v[k].left) / v[k].width;
        let r = 0.08 / v[0].width;
        assert!(
            (8..18).all(|k| x(k) > r && x(k) < 1.0 - r),
            "{:?}",
            (0..21).map(x).collect::<Vec<_>>()
        );
    }
}
