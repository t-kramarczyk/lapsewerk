//! Which of the light trails seen in a single frame may be shooting stars, and how likely each is.
//!
//! [`crate::transient`] finds the trails and tells those that go on in a neighbouring frame (aircraft,
//! satellites). What is left is looked at here:
//!
//! - **Over a few frames** ([`sort_out`]): a trail on the line of another a few frames away is something slow
//!   flying behind clouds; one at the same place as another is an edge, a wire or the sensor.
//! - **By its light** ([`profile`]): a shooting star flares up and fades, a satellite's or an aircraft's trail
//!   starts and ends with the exposure at full light, and an aircraft's is often a row of dots.

use crate::skymask::SkyMatte;
use crate::transient::{Beside, Look, Streak, continues};

/// How the light runs along a trail.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Profile {
    /// The mean light at the ends against the brightest part (0: fades out, 1: ends at full light).
    pub ends: f32,
    /// How unsteady the light is between neighbouring parts (0: smooth; a row of dots is near 1).
    pub rough: f32,
    /// The trail's middle light against the noise beside it.
    pub clear: f32,
}

/// The light along the trail `s` of `cur` against the frame `by`.
#[must_use]
pub fn profile(s: &Streak, cur: &Look, by: Beside<'_>) -> Profile {
    const PARTS: usize = 16;
    let l = s.length().max(1.0);
    let d = ((s.b.0 - s.a.0) / l, (s.b.1 - s.a.1) / l);
    let side = 2.0 * s.half + 5.0;
    // Mean light over a part of the line, `off` beside it.
    let part = |k: isize, off: f32| -> f32 {
        let step = l / PARTS as f32;
        let n = (step * 1.5).ceil().max(3.0) as usize;
        let (mut sum, mut count) = (0.0f32, 0.0f32);
        for i in 0..n {
            let t = (k as f32 + (i as f32 + 0.5) / n as f32) * step;
            // The brightest across the line's middle: it may lie half a pixel off.
            let mut best = f32::MIN;
            for o in [-1.0f32, 0.0, 1.0] {
                let (x, y) = (
                    s.a.0 + t * d.0 - (off + o) * d.1,
                    s.a.1 + t * d.1 + (off + o) * d.0,
                );
                if let Some(v) = cur.excess(x, y, by) {
                    best = best.max(v);
                }
            }
            if best > f32::MIN {
                sum += best;
                count += 1.0;
            }
        }
        if count > 0.0 { sum / count } else { 0.0 }
    };
    let ground: Vec<f32> = (0..PARTS as isize)
        .flat_map(|k| [part(k, side), part(k, -side)])
        .collect();
    let mean = ground.iter().sum::<f32>() / ground.len().max(1) as f32;
    let noise = (ground.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / ground.len().max(1) as f32)
        .sqrt()
        .max(3e-4);
    let light: Vec<f32> = (0..PARTS as isize)
        .map(|k| (part(k, 0.0) - mean).max(0.0))
        .collect();
    let mut sorted = light.clone();
    sorted.sort_by(f32::total_cmp);
    let at = |q: usize| sorted.get(q).copied().unwrap_or(0.0);
    let top = 0.5 * (at(PARTS - 2) + at(PARTS - 3)).max(1e-6);
    let first = light.first().copied().unwrap_or(0.0);
    let last = light.last().copied().unwrap_or(0.0);
    // Unsteady: how far each part is from the middle of its neighbours, beyond the noise.
    let rough = light
        .windows(3)
        .filter_map(|w| match w {
            [a, b, c] => Some((b - 0.5 * (a + c)).abs()),
            _ => None,
        })
        .sum::<f32>()
        / (PARTS - 2) as f32;
    Profile {
        ends: (0.5 * (first + last) / top).clamp(0.0, 1.5),
        rough: ((rough - noise).max(0.0) / top).min(1.0),
        clear: at(PARTS / 2) / noise,
    }
}

/// A trail seen in one frame only.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Single {
    pub frame: usize,
    pub streak: Streak,
    pub profile: Profile,
    /// It ends at the frame's edge or at the land, or a frame before or after is missing: something flying
    /// may have come from there.
    pub cut: bool,
}

/// Whether the trail `s` ends at the edge of the frame or at the land.
#[must_use]
pub fn cut_off(s: &Streak, sky: &SkyMatte) -> bool {
    let l = s.length().max(1.0);
    let d = ((s.b.0 - s.a.0) / l, (s.b.1 - s.a.1) / l);
    let past = 0.02 * sky.width as f32 + 2.0;
    [
        (s.a.0 - past * d.0, s.a.1 - past * d.1),
        (s.b.0 + past * d.0, s.b.1 + past * d.1),
    ]
    .iter()
    .any(|(x, y)| {
        *x < 0.0
            || *y < 0.0
            || *x >= sky.width as f32
            || *y >= sky.height as f32
            || crate::astro::sky_at(sky, *x as usize, *y as usize) < 0.5
    })
}

/// How sure a possible shooting star is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Chance {
    Unsure,
    Possible,
    Likely,
}

/// What [`sort_out`] left out, and why.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sorted {
    /// On the line of another trail a few frames away.
    pub flying: usize,
    /// At the same place as another.
    pub same_place: usize,
    /// In a frame full of trails (clouds lit up, a lamp waved, twigs).
    pub crowd: usize,
    /// Too wide, too unsteady or too faint (a wisp of cloud, a lamp).
    pub shape: usize,
}

/// More trails than this seen in one frame only are not shooting stars.
const CROWD: usize = 6;

/// Less likely ones are not listed.
const LEAST: f32 = 0.2;

/// The possible shooting stars among `singles` (frames `w` across), with how likely each is (0..1), and what
/// was left out. `flying`: the trails known to go on, with their frames.
#[must_use]
pub fn sort_out(singles: &[Single], flying: &[(usize, Streak)], w: usize) -> (Vec<(Single, f32)>, Sorted) {
    let s = (w as f32 / 1920.0).clamp(0.4, 4.0);
    let mut out = Vec::new();
    let mut left = Sorted::default();
    let middle = |p: &Streak| ((p.a.0 + p.b.0) / 2.0, (p.a.1 + p.b.1) / 2.0);
    let along = |p: &Streak, q: &Streak| -> bool {
        let (lp, lq) = (p.length().max(1e-3), q.length().max(1e-3));
        let cross = ((p.b.0 - p.a.0) * (q.b.1 - q.a.1) - (p.b.1 - p.a.1) * (q.b.0 - q.a.0)) / lp / lq;
        cross.abs() < 0.12
    };
    for (i, c) in singles.iter().enumerate() {
        if singles.iter().filter(|o| o.frame == c.frame).count() > CROWD {
            left.crowd += 1;
            continue;
        }
        let others = || {
            singles
                .iter()
                .enumerate()
                .filter(move |(k, _)| *k != i)
                .map(|(_, o)| (o.frame, o.streak))
                .chain(flying.iter().copied())
        };
        // Slow flying at an even pace: about as long, and as far on as its length and the frames between tell.
        if others().any(|(f, o)| {
            let apart = f.abs_diff(c.frame) as f32;
            let (l, m) = (c.streak.length(), o.length());
            let (p, q) = (middle(&c.streak), middle(&o));
            let way = (p.0 - q.0).hypot(p.1 - q.1) / l.max(m).max(1.0);
            (1.0..=4.0).contains(&apart)
                && l.max(m) < 1.8 * l.min(m)
                && (0.7 * apart..3.0 * apart + 0.5).contains(&way)
                && continues(&c.streak, &o, w)
        }) {
            left.flying += 1;
            continue;
        }
        let here = middle(&c.streak);
        if others().any(|(f, o)| {
            let m = middle(&o);
            f != c.frame
                && along(&c.streak, &o)
                && (m.0 - here.0).hypot(m.1 - here.1) < 6.0 * s + 0.15 * c.streak.length()
        }) {
            left.same_place += 1;
            continue;
        }
        let mut chance = chance(&c.streak, &c.profile, s);
        if chance < LEAST {
            left.shape += 1;
            continue;
        }
        if c.cut {
            chance = chance.min(0.6);
        }
        out.push((*c, chance));
    }
    (out, left)
}

/// How likely a trail seen in one frame only is a shooting star (0..1).
fn chance(p: &Streak, light: &Profile, s: f32) -> f32 {
    // 0 at `a`, 1 at `b`.
    let ramp = |v: f32, a: f32, b: f32| ((v - a) / (b - a)).clamp(0.0, 1.0);
    let clear = ramp(light.clear, 1.5, 6.0);
    let fades = ramp(light.ends, 0.95, 0.45);
    let steady = ramp(light.rough, 0.45, 0.12);
    let long = ramp(p.length(), 14.0 * s, 45.0 * s);
    let thin = ramp(p.half, 9.0 * s, 4.0 * s).min(ramp(p.length() / p.half.max(1.0), 5.0, 12.0));
    clear.min(steady).min(thin) * (0.25 + 0.5 * fades + 0.25 * long)
}

impl Chance {
    #[must_use]
    pub fn of(v: f32) -> Self {
        if v >= 0.65 {
            Self::Likely
        } else if v >= 0.35 {
            Self::Possible
        } else {
            Self::Unsure
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn streak(x: f32, y: f32, l: f32) -> Streak {
        Streak {
            a: (x, y),
            b: (x + l, y + 0.3 * l),
            half: 1.5,
            peak: 0.1,
        }
    }

    fn single(frame: usize, streak: Streak) -> Single {
        Single {
            frame,
            streak,
            profile: Profile {
                ends: 0.1,
                rough: 0.0,
                clear: 20.0,
            },
            cut: false,
        }
    }

    #[test]
    fn what_flies_on_or_stands_still_is_no_shooting_star() {
        let met = single(3, streak(900.0, 200.0, 80.0));
        // The same line three frames on, and an edge seen twice at one place.
        let slow = [
            single(5, streak(100.0, 100.0, 60.0)),
            single(8, streak(260.0, 148.0, 60.0)),
        ];
        let edge = [
            single(1, streak(500.0, 600.0, 50.0)),
            single(40, streak(501.0, 601.0, 50.0)),
        ];
        let all = [met, slow[0], slow[1], edge[0], edge[1]];
        let (found, left) = sort_out(&all, &[], 1920);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].0.frame, 3);
        assert_eq!(Chance::of(found[0].1), Chance::Likely);
        assert_eq!((left.flying, left.same_place), (2, 2));
    }

    #[test]
    fn a_frame_full_of_trails_holds_none() {
        let all: Vec<Single> = (0..9)
            .map(|k| {
                single(
                    2,
                    streak(100.0 + 170.0 * k as f32, 90.0 + 13.0 * (k * k) as f32, 50.0),
                )
            })
            .collect();
        let (found, left) = sort_out(&all, &[], 1920);
        assert!(found.is_empty());
        assert_eq!(left.crowd, 9);
    }

    #[test]
    fn full_light_to_the_ends_and_dots_are_less_likely() {
        let s = streak(0.0, 0.0, 90.0);
        let c = |ends, rough| {
            chance(
                &s,
                &Profile {
                    ends,
                    rough,
                    clear: 20.0,
                },
                1.0,
            )
        };
        assert!(c(0.1, 0.05) > 0.9);
        assert!(Chance::of(c(1.0, 0.05)) == Chance::Possible);
        assert!(Chance::of(c(0.1, 0.45)) == Chance::Unsure);
    }
}
