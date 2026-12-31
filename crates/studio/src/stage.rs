//! The frame stage between rendering and encoding: sliding windows over the rendered frames for the
//! processing that needs neighbouring frames, in this order:
//!
//! 0. repairs ([`Repair`]): odd frames replaced by their neighbours blended, frames put into gaps; then what is in
//!    the sky for a moment only ([`Transients`]: light trails, birds) filled from the frames around it;
//! 1. temporal noise reduction ([`Denoise`]): `radius` frames on each side, in the sky along the stars when
//!    asked for ([`Follow`]);
//! 2. light pollution taken out ([`Gradient`]): fitted per frame, averaged over neighbours;
//! 3. stars reduced ([`lapsewerk_core::astro::reduce_stars`]), frame by frame;
//! 4. star trails ([`lapsewerk_core::astro::Trails`]);
//!
//! 2 to 4 work in the sky found in the first frame ([`astro::sky_matte`]), down to a horizon that
//! is not straight; where none is found, in the sky area given (`--sky`, the app's sky share).
//! Star trails keep to the sky found; where it moves in the frame (a panning camera), to the area
//! given too.
//! 5. frame blending ([`Blend`]): motion blur over `count` frames.
//!
//! Frames go in in order and come out in order, each window delaying them by the frames it looks
//! ahead; a window holds only the frames it needs.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;
use std::time::{Duration, Instant};

use lapsewerk_core::astro::{self, SkyGradient, StarParams, Trails};
use lapsewerk_core::deflicker::Rect;
use lapsewerk_core::meteor;
use lapsewerk_core::skymask::SkyMatte;
use lapsewerk_core::starfield::{self, SkyMap, Wide};
use lapsewerk_core::temporal::{self, DenoiseParams, Image16, NoiseProfile};
use lapsewerk_core::transient::{
    self, Beside, LightTrails, Look, Motion, Source, Spot, Streak, TransientParams,
};

/// The night sky work of the stage.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AstroParams {
    /// Light pollution: the sky area (of the video frame) and how much to take out (0..1).
    pub light_pollution: Option<(Rect, f32)>,
    /// Fraction of the stars' light taken out (0..1).
    pub reduce_stars: Option<f32>,
    /// Star trails fading over this many frames (0: endless).
    pub trails: Option<usize>,
    /// Where trails form (`--sky`); `None`: the whole frame.
    pub trails_area: Option<Rect>,
}

/// Frames to replace and gaps to fill.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RepairParams {
    /// Frames replaced by their neighbours blended (a flash, headlights, a bird).
    pub replace: Vec<usize>,
    /// (before which frame, how many): frames put in, blended between the two around the gap.
    pub fill: Vec<(usize, usize)>,
}

impl RepairParams {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.replace.is_empty() && self.fill.is_empty()
    }
}

pub struct Stage {
    /// The sky found in the first frame, for the night sky work (`None` inside: none found);
    /// `None`: not looked for yet.
    sky: Option<Option<SkyMatte>>,
    /// The sky found again in a later frame lies elsewhere (a panning or tracked camera): the
    /// first frame's sky no longer fits the foreground.
    sky_moved: bool,
    /// Later frames the sky was looked for again in (a few, spread).
    sky_checks: usize,
    repair: Option<Repair>,
    transients: Option<Transients>,
    denoise: Option<Denoise>,
    gradient: Option<Gradient>,
    reduce_stars: Option<f32>,
    trails: Option<Trails>,
    blend: Option<Blend>,
    tween: Option<Tween>,
    /// Stars reduced, over all frames.
    pub stars: usize,
    /// Frames whose light pollution could not be fitted (left as they were).
    pub unfitted: usize,
    /// Time spent in the stage.
    pub time: Duration,
}

impl Stage {
    /// A stage with temporal noise reduction (`denoise`) and frame blending over `blend` frames
    /// (1: none). Without either, frames pass straight through.
    pub fn new(
        denoise: Option<DenoiseParams>,
        blend: usize,
        astro: AstroParams,
        repair: &RepairParams,
        tween: usize,
    ) -> Self {
        Self {
            sky: None,
            sky_moved: false,
            sky_checks: 0,
            repair: (!repair.is_empty()).then(|| Repair::new(repair)),
            transients: None,
            denoise: denoise.filter(|d| d.radius > 0).map(Denoise::new),
            gradient: astro
                .light_pollution
                .map(|(area, amount)| Gradient::new(area, amount)),
            reduce_stars: astro.reduce_stars.filter(|a| *a > 0.0),
            trails: astro.trails.map(|n| {
                let t = Trails::new(n);
                match astro.trails_area {
                    Some(area) => t.in_area(area),
                    None => t,
                }
            }),
            blend: (blend > 1).then(|| Blend::new(blend)),
            tween: (tween > 0).then_some(Tween { n: tween, prev: None }),
            stars: 0,
            unfitted: 0,
            time: Duration::ZERO,
        }
    }

    /// Light trails and birds taken out of `sky` (none found: nothing is). `moving`: the sky moves in
    /// the frame (a pan), so it is looked for in every frame.
    pub fn set_transients(&mut self, params: TransientParams, sky: Option<SkyMatte>, moving: bool) {
        self.transients = (!params.is_off()).then(|| Transients::new(params, sky, moving));
    }

    /// Only looks through the frames for trails, taking none out: what comes out of the stage is empty
    /// ([`TransientsDone::looking`]).
    pub fn set_looking(&mut self) {
        if let Some(t) = &mut self.transients {
            t.done.looking = Some(Looked::default());
        }
    }

    /// The noise reduction follows the stars in `sky` (none found: the sky is left as it is). `moving`: the
    /// sky moves in the frame (a pan), so it is looked for in every frame.
    pub fn set_follow_stars(&mut self, sky: Option<SkyMatte>, moving: bool) {
        if let Some(d) = &mut self.denoise {
            d.follow = Some(Follow::new(sky, moving));
        }
    }

    /// How the noise reduction followed the stars, when asked for.
    #[must_use]
    pub fn followed(&self) -> Option<&FollowDone> {
        self.denoise.as_ref()?.follow.as_ref().map(|f| &f.done)
    }

    /// What was taken out of the sky, when asked for.
    #[must_use]
    pub fn transients(&self) -> Option<&TransientsDone> {
        self.transients.as_ref().map(|t| &t.done)
    }

    /// Whether the night sky work is asked for (it then wants a sky: [`Self::set_sky`]).
    #[must_use]
    pub fn wants_sky(&self) -> bool {
        self.gradient.is_some() || self.reduce_stars.is_some() || self.trails.is_some()
    }

    /// The sky for the night sky work, found beforehand (in the first frame, or a later one where
    /// the first shows none: city light over a dark land); not looked for in the first frame then.
    pub fn set_sky(&mut self, sky: Option<SkyMatte>) {
        if let (Some(m), Some(t)) = (&sky, &mut self.trails) {
            t.set_sky(m.clone());
        }
        if let (Some(m), Some(g)) = (&sky, &mut self.gradient) {
            g.sky = Some(m.clone());
        }
        self.sky = Some(sky);
    }

    /// Says whether the sky moves in the frame, as found before the render
    /// ([`crate::export::sky_moves`]): with a sky found that stays, trails form in all of it (the
    /// area given is for a sky not found); with one that moves, they keep within the area too, so
    /// foreground lights moving into the first frame's sky leave none.
    pub fn set_sky_moving(&mut self, moving: bool) {
        self.sky_moved = moving;
        if !moving
            && matches!(&self.sky, Some(Some(_)))
            && let Some(t) = &mut self.trails
        {
            t.set_area(None);
        }
    }

    /// Whether the sky found again in a later frame lies elsewhere than in the first (a camera
    /// that pans or tracks the stars).
    #[must_use]
    pub fn sky_moved(&self) -> bool {
        self.sky_moved
    }

    /// The share of the frame the night sky work found to be sky (0..1); `None` when none was found
    /// (it then works in the area given) or it was not looked for.
    #[must_use]
    pub fn sky_share(&self) -> Option<f64> {
        self.sky.as_ref()?.as_ref().map(SkyMatte::coverage)
    }

    /// Takes frame `index` (frames must come in order) and returns the frames now ready, in order.
    pub fn push(&mut self, index: usize, image: Image16) -> Vec<Image16> {
        let started = Instant::now();
        // The sky, once, from the first frame (the night sky work only).
        if self.sky.is_none() && self.wants_sky() {
            self.set_sky(astro::sky_matte(&image));
        }
        // Every 40 frames (8 times at most), the sky looked for again: where it lies elsewhere by
        // more than a twentieth of the frame, the camera moves and is said to (the trails keep the
        // first frame's sky; `--sky` keeps the foreground out).
        if index > 0
            && index.is_multiple_of(40)
            && self.sky_checks < 8
            && !self.sky_moved
            && self.trails.is_some()
            && let Some(Some(first)) = &self.sky
        {
            self.sky_checks += 1;
            if let Some(now) = astro::sky_matte(&image) {
                self.sky_moved = lapsewerk_core::skymask::differ(first, &now);
            }
        }
        let repaired = match &mut self.repair {
            Some(r) => r.push(index, image),
            None => vec![(index, image)],
        };
        let repaired = match &mut self.transients {
            Some(t) => repaired.into_iter().flat_map(|(i, f)| t.push(i, f)).collect(),
            None => repaired,
        };
        let mut denoised = Vec::new();
        for (i, img) in repaired {
            match &mut self.denoise {
                Some(d) => denoised.extend(d.push(i, img)),
                None => denoised.push((i, img)),
            }
        }
        let out = self.pass_on(denoised);
        let out = self.tweened(out);
        self.time += started.elapsed();
        out
    }

    /// In-between frames before each frame, when asked for.
    fn tweened(&mut self, frames: Vec<Image16>) -> Vec<Image16> {
        match &mut self.tween {
            Some(t) => frames.into_iter().flat_map(|f| t.push(f)).collect(),
            None => frames,
        }
    }

    /// The frames still held, once the last frame is in.
    pub fn finish(&mut self) -> Vec<Image16> {
        let started = Instant::now();
        let mut rest = Vec::new();
        let mut last = self.repair.as_mut().map(Repair::finish).unwrap_or_default();
        if let Some(t) = &mut self.transients {
            last = last.into_iter().flat_map(|(i, f)| t.push(i, f)).collect();
            last.extend(t.finish());
        }
        for (i, img) in last {
            match &mut self.denoise {
                Some(d) => rest.extend(d.push(i, img)),
                None => rest.push((i, img)),
            }
        }
        rest.extend(self.denoise.as_mut().map(Denoise::finish).unwrap_or_default());
        let mut out = self.pass_on(rest);
        if let Some(g) = &mut self.gradient {
            let rest = g.finish();
            self.unfitted = g.unfitted;
            out.extend(self.after_gradient(rest));
        }
        if let Some(b) = &mut self.blend {
            out.extend(b.finish());
        }
        let out = self.tweened(out);
        self.time += started.elapsed();
        out
    }

    /// Frames out of the noise reduction, through the rest of the stage.
    fn pass_on(&mut self, frames: Vec<(usize, Image16)>) -> Vec<Image16> {
        let frames = match &mut self.gradient {
            Some(g) => {
                let out: Vec<(usize, Image16)> = frames.into_iter().flat_map(|(i, f)| g.push(i, f)).collect();
                self.unfitted = g.unfitted;
                out
            }
            None => frames,
        };
        self.after_gradient(frames)
    }

    /// Stars, trails and blending, frame by frame.
    fn after_gradient(&mut self, frames: Vec<(usize, Image16)>) -> Vec<Image16> {
        let frames: Vec<(usize, Image16)> = frames
            .into_iter()
            .map(|(i, mut f)| {
                if let Some(amount) = self.reduce_stars {
                    let mut stars = astro::find_stars(&f, &StarParams::default());
                    // Only stars in the sky: lamps and lit windows on the land stay as they are.
                    if let Some(Some(m)) = &self.sky
                        && m.width == f.width
                        && m.height == f.height
                    {
                        stars.retain(|s| {
                            astro::sky_at(m, s.x.round().max(0.0) as usize, s.y.round().max(0.0) as usize)
                                >= 0.5
                        });
                    }
                    self.stars += astro::reduce_stars(&mut f, &stars, amount);
                }
                if let Some(t) = &mut self.trails {
                    f = t.push(&f);
                }
                (i, f)
            })
            .collect();
        self.pass_to_blend(frames)
    }

    fn pass_to_blend(&mut self, frames: Vec<(usize, Image16)>) -> Vec<Image16> {
        match &mut self.blend {
            Some(b) => frames.into_iter().flat_map(|(i, f)| b.push(i, f)).collect(),
            None => frames.into_iter().map(|(_, f)| f).collect(),
        }
    }
}

/// In-between frames along the motion: `n` before every frame but the first.
struct Tween {
    n: usize,
    prev: Option<Image16>,
}

impl Tween {
    fn push(&mut self, f: Image16) -> Vec<Image16> {
        let mut out = match &self.prev {
            Some(p) => lapsewerk_core::tween::frames_between(p, &f, self.n),
            None => Vec::new(),
        };
        self.prev = Some(f.clone());
        out.push(f);
        out
    }
}

/// Repairs: odd frames replaced, gaps filled. Frames come out numbered anew (gaps add frames).
struct Repair {
    replace: HashSet<usize>,
    fill: HashMap<usize, usize>,
    /// The last good frame.
    prev: Option<Image16>,
    /// Odd frames waiting for the next good one.
    held: usize,
    next_out: usize,
}

impl Repair {
    fn new(p: &RepairParams) -> Self {
        Self {
            replace: p.replace.iter().copied().collect(),
            fill: p.fill.iter().copied().collect(),
            prev: None,
            held: 0,
            next_out: 0,
        }
    }

    fn emit(&mut self, out: &mut Vec<(usize, Image16)>, img: Image16) {
        out.push((self.next_out, img));
        self.next_out += 1;
    }

    /// `m` frames between `a` and `b`: along their motion (optical flow), else blended in linear
    /// light (`k / (m + 1)` of the way).
    fn between(a: Option<&Image16>, b: &Image16, m: usize) -> Vec<Image16> {
        if let Some(a) = a {
            let moved = lapsewerk_core::tween::frames_between(a, b, m);
            if moved.len() == m {
                return moved;
            }
        }
        (1..=m)
            .map(|k| {
                let w = k as f32 / (m + 1) as f32;
                a.and_then(|a| temporal::blend(&[a, b], &[1.0 - w, w]))
                    .unwrap_or_else(|| b.clone())
            })
            .collect()
    }

    fn push(&mut self, index: usize, image: Image16) -> Vec<(usize, Image16)> {
        let mut out = Vec::new();
        if self.replace.contains(&index) {
            self.held += 1;
            return out;
        }
        // Odd frames before this one: blended from the good frames on either side.
        let held = std::mem::take(&mut self.held);
        for f in Self::between(self.prev.as_ref(), &image, held) {
            self.emit(&mut out, f);
        }
        if let Some(&m) = self.fill.get(&index)
            && self.prev.is_some()
        {
            for f in Self::between(self.prev.as_ref(), &image, m) {
                self.emit(&mut out, f);
            }
        }
        self.prev = Some(image.clone());
        self.emit(&mut out, image);
        out
    }

    fn finish(&mut self) -> Vec<(usize, Image16)> {
        let mut out = Vec::new();
        let held = std::mem::take(&mut self.held);
        if let Some(last) = self.prev.clone() {
            for _ in 0..held {
                self.emit(&mut out, last.clone());
            }
        }
        out
    }
}

/// What was taken out of the sky, for the log. Frames count from 0 as they pass here (a photo each,
/// frames put into gaps included, in-between frames not).
#[derive(Debug, Default, Clone)]
pub struct TransientsDone {
    /// No sky was found: nothing was looked for.
    pub no_sky: bool,
    /// Frames with trails taken out, and which.
    pub trails: Vec<(usize, Vec<Streak>)>,
    /// Frames with birds or insects taken out, and how many in each.
    pub birds: Vec<(usize, usize)>,
    /// Frames with trails seen in that frame only, left in (possibly meteors), and which.
    pub single: Vec<(usize, Vec<Streak>)>,
    /// Frames dark enough to look for trails in, and bright enough to look for birds in.
    pub looked: (usize, usize),
    pub time: Duration,
    /// When the frames are only looked through ([`Stage::set_looking`]).
    pub looking: Option<Looked>,
}

/// What looking through the frames kept, for the shooting stars ([`crate::meteors`]).
#[derive(Debug, Default, Clone)]
pub struct Looked {
    /// The trails seen in one frame only, each with a small picture of its place.
    pub singles: Vec<(meteor::Single, Crop)>,
    /// The stars of every frame, brightest first.
    pub stars: Vec<Vec<astro::Star>>,
}

/// A small picture, 8-bit sRGB.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Crop {
    pub width: usize,
    pub height: usize,
    pub rgb: Vec<u8>,
}

/// The place of a trail with some sky around it, brightened so a faint one is seen.
fn crop_of(img: &Image16, s: &Streak) -> Crop {
    let margin = 24.0 + 0.25 * s.length();
    let (cx, cy) = ((s.a.0 + s.b.0) / 2.0, (s.a.1 + s.b.1) / 2.0);
    let half_h = ((s.a.1 - s.b.1).abs() / 2.0 + margin).max(((s.a.0 - s.b.0).abs() / 2.0 + margin) / 1.5);
    let half_w = 1.5 * half_h;
    let (width, height) = (
        ((2.0 * half_w) as usize).clamp(16, img.width.max(16)),
        ((2.0 * half_h) as usize).clamp(16, img.height.max(16)),
    );
    let left = ((cx - half_w).max(0.0) as usize).min(img.width.saturating_sub(width));
    let top = ((cy - half_h).max(0.0) as usize).min(img.height.saturating_sub(height));
    let mut px: Vec<u16> = Vec::with_capacity(width * height * 3);
    for y in top..(top + height).min(img.height) {
        px.extend_from_slice(
            img.data
                .get((y * img.width + left) * 3..(y * img.width + (left + width).min(img.width)) * 3)
                .unwrap_or_default(),
        );
    }
    let mut sorted: Vec<u16> = px.iter().copied().step_by(7).collect();
    sorted.sort_unstable();
    let at = |q: f64| {
        let i = (sorted.len().saturating_sub(1) as f64 * q) as usize;
        f32::from(sorted.get(i).copied().unwrap_or(0))
    };
    let (lo, hi) = (0.8 * at(0.05), at(0.998));
    let gain = 235.0 / (hi - lo).max(9000.0);
    Crop {
        width: width.min(img.width),
        height: height.min(img.height),
        rgb: px
            .iter()
            .map(|v| ((f32::from(*v) - lo) * gain).clamp(0.0, 255.0) as u8)
            .collect(),
    }
}

struct TransientSlot {
    look: Look,
    streaks: Option<Vec<Streak>>,
    spots: Vec<Spot>,
    sky: Option<Arc<(SkyMatte, SkyMatte)>>,
}

/// Light trails and birds taken out of the sky ([`lapsewerk_core::transient`]): a frame goes out once
/// the two after it are looked through (a trail that goes on there is something flying).
struct Transients {
    params: TransientParams,
    /// The sky and the sky drawn in from its edge; found in each frame where it moves.
    sky: Option<Arc<(SkyMatte, SkyMatte)>>,
    moving: bool,
    window: Window<TransientSlot>,
    done: TransientsDone,
}

/// Above this middle brightness of the sky (encoded) no light trails are looked for; above the second,
/// birds are. Dusk, between the two: both.
const NIGHT_SKY: f32 = 0.42;
const DAY_SKY: f32 = 0.30;

impl Transients {
    fn new(params: TransientParams, sky: Option<SkyMatte>, moving: bool) -> Self {
        Self {
            params,
            done: TransientsDone {
                no_sky: sky.is_none() && !moving,
                ..TransientsDone::default()
            },
            sky: sky.map(|s| {
                let inner = transient::inner_sky(&s);
                Arc::new((s, inner))
            }),
            moving,
            window: Window::new(),
        }
    }

    fn push(&mut self, index: usize, image: Image16) -> Vec<(usize, Image16)> {
        let started = Instant::now();
        let sky = if self.moving {
            astro::sky_matte(&image).map(|s| {
                let inner = transient::inner_sky(&s);
                Arc::new((s, inner))
            })
        } else {
            self.sky.clone()
        };
        let look = match &sky {
            Some(s) => Look::new(image, &s.0, self.params.trails != LightTrails::Keep),
            None => Look::plain(image),
        };
        self.window.slots.push_back((
            index,
            TransientSlot {
                look,
                streaks: None,
                spots: Vec::new(),
                sky,
            },
        ));
        if index == 2 {
            self.look_through(0);
        }
        if index > 1 {
            self.look_through(index - 1);
        }
        let mut out = Vec::new();
        while self.window.next_out + 3 <= index {
            out.extend(self.emit());
        }
        self.done.time += started.elapsed();
        out
    }

    fn finish(&mut self) -> Vec<(usize, Image16)> {
        let started = Instant::now();
        let left: Vec<usize> = self.window.slots.iter().map(|(i, _)| *i).collect();
        for i in left {
            self.look_through(i);
        }
        let mut out = Vec::new();
        while self.window.holds_from(self.window.next_out) {
            out.extend(self.emit());
        }
        self.done.time += started.elapsed();
        out
    }

    fn slot(&self, index: usize) -> Option<&TransientSlot> {
        self.window
            .slots
            .iter()
            .find(|(i, _)| *i == index)
            .map(|(_, s)| s)
    }

    /// The two frames next to `index` that are there, with the stars' motion to them.
    fn beside(&self, index: usize) -> Vec<(usize, Option<Motion>)> {
        let Some(cur) = self.slot(index) else {
            return Vec::new();
        };
        // The first and the last frame have a neighbour on one side only: the one after it too.
        let next = match index.checked_sub(1).filter(|i| self.slot(*i).is_some()) {
            None => [Some(index + 1), Some(index + 2)],
            Some(before) if self.slot(index + 1).is_none() => [Some(before), index.checked_sub(2)],
            before => [before, Some(index + 1)],
        };
        next.into_iter()
            .flatten()
            .filter_map(|i| self.slot(i).map(|s| (i, cur.look.motion_to(&s.look))))
            .collect()
    }

    /// Finds what is in frame `index` only.
    fn look_through(&mut self, index: usize) {
        let Some(cur) = self.slot(index) else { return };
        if cur.streaks.is_some() {
            return;
        }
        let mut streaks = Vec::new();
        let mut spots = Vec::new();
        if let Some(sky) = cur.sky.clone() {
            let level = cur.look.sky_level(&sky.0);
            let night = self.params.trails != LightTrails::Keep && level < NIGHT_SKY;
            let day = self.params.birds && level > DAY_SKY;
            let motions = self.beside(index);
            let beside: Vec<Beside<'_>> = motions
                .iter()
                .filter_map(|(i, m)| {
                    Some(Beside {
                        look: &self.slot(*i)?.look,
                        motion: m.as_ref(),
                    })
                })
                .collect();
            if night {
                streaks = transient::find_streaks(&cur.look, &beside, &sky.0);
            }
            // The first and the last frame have none on one side: a cloud's change looks like a bird.
            let between = motions.iter().any(|(i, _)| *i < index) && motions.iter().any(|(i, _)| *i > index);
            if day && between {
                spots = transient::find_spots(&cur.look, &beside, &sky.1);
            }
            self.done.looked.0 += usize::from(night);
            self.done.looked.1 += usize::from(day);
        }
        if let Some((_, s)) = self.window.slots.iter_mut().find(|(i, _)| *i == index) {
            s.streaks = Some(streaks);
            s.spots = spots;
        }
    }

    fn emit(&mut self) -> Option<(usize, Image16)> {
        let t = self.window.next_out;
        self.window.next_out += 1;
        let cur = self.slot(t)?;
        let width = cur.look.image.width;
        let streaks: &[Streak] = cur.streaks.as_deref().unwrap_or_default();
        // Something flying goes on along its line one or two frames before or after.
        let flies = |s: &Streak| {
            [t.checked_sub(2), t.checked_sub(1), Some(t + 1), Some(t + 2)]
                .into_iter()
                .flatten()
                .filter_map(|i| self.slot(i))
                .filter_map(|o| o.streaks.as_deref())
                .flatten()
                .any(|o| transient::continues(s, o, width))
                || [t.checked_sub(1), Some(t + 1)]
                    .into_iter()
                    .flatten()
                    .filter_map(|i| self.slot(i))
                    .any(|o| transient::goes_on(s, &cur.look, &o.look))
        };
        // One seen in a single frame only counts (as a possible meteor) well up in the sky.
        let known: Vec<(Streak, bool)> = streaks
            .iter()
            .map(|s| (*s, flies(s)))
            .filter(|(s, on)| *on || cur.sky.as_ref().is_some_and(|sky| transient::well_up(s, &sky.1)))
            .collect();
        if self.done.looking.is_some() {
            let motions = self.beside(t);
            let by = motions.iter().find_map(|(i, m)| {
                Some(Beside {
                    look: &self.slot(*i)?.look,
                    motion: m.as_ref(),
                })
            });
            let singles: Vec<(meteor::Single, Crop)> = known
                .iter()
                .filter(|(_, on)| !on)
                .filter_map(|(s, _)| {
                    let one = meteor::Single {
                        frame: t,
                        streak: *s,
                        profile: meteor::profile(s, &cur.look, by?),
                        cut: motions.iter().all(|(i, _)| *i > t)
                            || motions.iter().all(|(i, _)| *i < t)
                            || cur.sky.as_ref().is_some_and(|sky| meteor::cut_off(s, &sky.0)),
                    };
                    Some((one, crop_of(&cur.look.image, s)))
                })
                .collect();
            let flying: Vec<Streak> = known.iter().filter(|(_, on)| *on).map(|(s, _)| *s).collect();
            let stars = cur.look.found.clone();
            let size = (cur.look.image.width, cur.look.image.height);
            if !flying.is_empty() {
                self.done.trails.push((t, flying));
            }
            if let Some(l) = &mut self.done.looking {
                l.singles.extend(singles);
                l.stars.resize(t, Vec::new());
                l.stars.push(stars);
            }
            self.window.drop_before((t + 1).saturating_sub(2));
            // Only looked at: nothing to go on with.
            return Image16::new(size.0, size.1, vec![0; size.0 * size.1 * 3]).map(|i| (t, i));
        }
        let all = self.params.trails == LightTrails::All;
        let of = |go: bool| -> Vec<Streak> {
            known
                .iter()
                .filter(|(_, on)| (all || *on) == go)
                .map(|(s, _)| *s)
                .collect()
        };
        let (out, stay) = (of(true), of(false));
        let result = if out.is_empty() && cur.spots.is_empty() {
            cur.look.image.clone()
        } else {
            let motions = self.beside(t);
            let sources: Vec<Source<'_>> = motions
                .iter()
                .filter_map(|(i, m)| {
                    let o = self.slot(*i)?;
                    Some(Source {
                        beside: Beside {
                            look: &o.look,
                            motion: m.as_ref(),
                        },
                        streaks: o.streaks.as_deref().unwrap_or_default(),
                        spots: &o.spots,
                    })
                })
                .collect();
            let sky = cur.sky.clone()?;
            let mut img = cur.look.image.clone();
            let mut n = 0;
            if !out.is_empty() {
                (img, n) = transient::remove(&img, &out, &[], &sources, &sky.0);
            }
            let mut m = 0;
            if !cur.spots.is_empty() {
                (img, m) = transient::remove(&img, &[], &cur.spots, &sources, &sky.0);
            }
            if n > 0 {
                self.done.trails.push((t, out));
            }
            if m > 0 {
                self.done.birds.push((t, m));
            }
            img
        };
        if !stay.is_empty() {
            self.done.single.push((t, stay));
        }
        self.window.drop_before((t + 1).saturating_sub(2));
        Some((t, result))
    }
}

/// A window of frames by sequence index.
struct Window<T> {
    slots: VecDeque<(usize, T)>,
    next_out: usize,
}

impl<T> Window<T> {
    fn new() -> Self {
        Self {
            slots: VecDeque::new(),
            next_out: 0,
        }
    }

    /// The frames from `lo` to `hi` (inclusive) that are held, and the position of `center` among them.
    fn around(&self, lo: usize, hi: usize, center: usize) -> (Vec<&T>, Option<usize>) {
        let held: Vec<&(usize, T)> = self.slots.iter().filter(|(i, _)| (lo..=hi).contains(i)).collect();
        let pos = held.iter().position(|(i, _)| *i == center);
        (held.into_iter().map(|(_, t)| t).collect(), pos)
    }

    /// Forgets frames before `first`.
    fn drop_before(&mut self, first: usize) {
        while self.slots.front().is_some_and(|(i, _)| *i < first) {
            self.slots.pop_front();
        }
    }

    fn holds_from(&self, index: usize) -> bool {
        self.slots.iter().any(|(i, _)| *i >= index)
    }
}

/// How the noise reduction followed the stars, for the log. Frames count from 0 as they pass here.
#[derive(Debug, Default, Clone)]
pub struct FollowDone {
    /// No sky was found: only what stands still was averaged.
    pub no_sky: bool,
    /// Frames whose sky was averaged along the stars, with how many frames in all (their sum) and the stars
    /// found again (their sum).
    pub frames: usize,
    pub neighbours: usize,
    pub stars: usize,
    /// Frames whose sky stayed as it is: too few stars.
    pub left: Vec<usize>,
    pub time: Duration,
}

/// The sky of a frame for following its stars.
struct Night {
    /// The sky, and the sky drawn in from its edge.
    sky: Arc<(SkyMatte, SkyMatte)>,
    wide: Wide,
    stars: Vec<astro::Star>,
    /// The way of the stars from the frame before to this one, and back.
    from_before: Option<Motion>,
    to_before: Option<Motion>,
}

/// Following the stars in the noise reduction ([`lapsewerk_core::starfield`]).
struct Follow {
    sky: Option<Arc<(SkyMatte, SkyMatte)>>,
    moving: bool,
    done: FollowDone,
}

/// The brightest stars, as places, to find how the sky moved from one frame to the next.
fn brightest(stars: &[astro::Star]) -> Vec<(f64, f64)> {
    stars
        .iter()
        .take(400)
        .map(|s| (f64::from(s.x), f64::from(s.y)))
        .collect()
}

/// Above this middle brightness of the sky (encoded) no stars are looked for to follow.
const STARRY_SKY: f32 = 0.60;

impl Follow {
    fn new(sky: Option<SkyMatte>, moving: bool) -> Self {
        Self {
            done: FollowDone {
                no_sky: sky.is_none() && !moving,
                ..FollowDone::default()
            },
            sky: sky.map(|s| {
                let inner = transient::inner_sky(&s);
                Arc::new((s, inner))
            }),
            moving,
        }
    }

    fn look(&mut self, image: &Image16, before: Option<&Night>) -> Option<Night> {
        let sky = if self.moving {
            astro::sky_matte(image).map(|s| {
                let inner = transient::inner_sky(&s);
                Arc::new((s, inner))
            })?
        } else {
            self.sky.clone()?
        };
        if sky.0.width != image.width || sky.0.height != image.height {
            return None;
        }
        let wide = Wide::new(image, &sky.1);
        // A bright sky shows no stars; what looks like them there is cloud and noise.
        if wide.level() > STARRY_SKY {
            return None;
        }
        let mut stars = astro::find_stars(image, &StarParams::default());
        stars.retain(|s| astro::sky_at(&sky.1, s.x.max(0.0) as usize, s.y.max(0.0) as usize) >= 0.5);
        let step = |a: &[astro::Star], b: &[astro::Star]| {
            transient::star_motion(&brightest(a), &brightest(b), image.width, image.height)
        };
        Some(Night {
            wide,
            from_before: before.and_then(|b| step(&b.stars, &stars)),
            to_before: before.and_then(|b| step(&stars, &b.stars)),
            sky,
            stars,
        })
    }
}

struct DenoiseSlot {
    image: Image16,
    means: Vec<u16>,
    /// Noise measured between this frame and the one before it.
    pair: Option<NoiseProfile>,
    /// When the stars are followed and there is a sky.
    night: Option<Night>,
}

/// Temporal noise reduction over `radius` frames on each side ([`temporal::denoise`]).
struct Denoise {
    params: DenoiseParams,
    window: Window<DenoiseSlot>,
    follow: Option<Follow>,
}

impl Denoise {
    fn new(params: DenoiseParams) -> Self {
        Self {
            params,
            window: Window::new(),
            follow: None,
        }
    }

    fn push(&mut self, index: usize, image: Image16) -> Vec<(usize, Image16)> {
        let night = self.follow.as_mut().and_then(|f| {
            let started = Instant::now();
            let before = self.window.slots.back().filter(|(i, _)| i + 1 == index);
            let night = f.look(&image, before.and_then(|(_, s)| s.night.as_ref()));
            f.done.time += started.elapsed();
            night
        });
        let means = temporal::box_means(&image);
        let pair = self
            .window
            .slots
            .back()
            .filter(|(i, _)| i + 1 == index)
            .and_then(|(_, prev)| temporal::estimate_noise(&prev.image, &image));
        self.window.slots.push_back((
            index,
            DenoiseSlot {
                image,
                means,
                pair,
                night,
            },
        ));
        let mut out = Vec::new();
        while self.window.next_out + self.params.radius <= index {
            out.extend(self.emit());
        }
        out
    }

    fn finish(&mut self) -> Vec<(usize, Image16)> {
        let mut out = Vec::new();
        while self.window.holds_from(self.window.next_out) {
            out.extend(self.emit());
        }
        out
    }

    fn emit(&mut self) -> Option<(usize, Image16)> {
        let t = self.window.next_out;
        self.window.next_out += 1;
        let r = self.params.radius;
        let (slots, center) = self.window.around(t.saturating_sub(r), t + r, t);
        let center = center?;
        let pairs: Vec<NoiseProfile> = slots.iter().filter_map(|s| s.pair).collect();
        let result = match temporal::median_profile(&pairs) {
            Some(noise) => {
                let frames: Vec<&Image16> = slots.iter().map(|s| &s.image).collect();
                let means: Vec<&[u16]> = slots.iter().map(|s| s.means.as_slice()).collect();
                temporal::denoise(&frames, &means, center, &noise, &self.params)
            }
            // One frame alone: nothing to average with.
            None => slots.get(center).map(|s| s.image.clone()),
        };
        let result = match (&mut self.follow, result) {
            (Some(f), Some(land)) => {
                let started = Instant::now();
                let out = along_the_stars(
                    &slots,
                    center,
                    land,
                    self.params.tolerance,
                    t,
                    f.moving,
                    &mut f.done,
                );
                f.done.time += started.elapsed();
                Some(out)
            }
            (_, result) => result,
        };
        self.window.drop_before((t + 1).saturating_sub(r));
        result.map(|f| (t, f))
    }
}

/// `land` (the frame in the middle, averaged standing still) with its sky averaged along the stars instead; its
/// sky as it was where too few stars are found again.
fn along_the_stars(
    slots: &[&DenoiseSlot],
    center: usize,
    land: Image16,
    tolerance: f32,
    frame: usize,
    moving: bool,
    done: &mut FollowDone,
) -> Image16 {
    let Some(me) = slots.get(center) else { return land };
    let Some(night) = &me.night else {
        if !done.no_sky {
            done.left.push(frame);
        }
        return land;
    };
    let (w, h) = (me.image.width, me.image.height);
    let mut maps: Vec<(usize, SkyMap)> = Vec::new();
    // Outwards from the frame, each one's way through those between.
    let mut to = |k: usize, steps: &[Motion]| {
        if let Some(o) = slots.get(k).and_then(|s| s.night.as_ref())
            && let Some(m) = starfield::sky_map(&night.stars, &o.stars, w, h, &|x, y| {
                starfield::along(steps, x, y)
            })
        {
            maps.push((k, m));
        }
    };
    let mut steps = Vec::new();
    for k in center + 1..slots.len() {
        let Some(step) = slots.get(k).and_then(|s| s.night.as_ref()?.from_before) else {
            break;
        };
        steps.push(step);
        to(k, &steps);
    }
    steps.clear();
    for k in (0..center).rev() {
        let Some(step) = slots.get(k + 1).and_then(|s| s.night.as_ref()?.to_before) else {
            break;
        };
        steps.push(step);
        to(k, &steps);
    }
    let beside: Vec<starfield::Beside<'_>> = maps
        .iter()
        .filter_map(|(k, map)| {
            let s = slots.get(*k)?;
            let n = s.night.as_ref()?;
            Some(starfield::Beside {
                image: &s.image,
                map: *map,
                sky: moving.then_some(&n.sky.1),
                wide: &n.wide,
            })
        })
        .collect();
    // The sky's brightness as a whole evened out over all of them, star on star or not.
    let others: Vec<(f32, &Wide)> = slots
        .iter()
        .enumerate()
        .filter(|(k, _)| *k != center)
        .filter_map(|(k, s)| Some((k as f32 - center as f32, &s.night.as_ref()?.wide)))
        .collect();
    let lift = starfield::evened(&night.wide, &others);
    if beside.is_empty() {
        done.left.push(frame);
    } else {
        done.frames += 1;
        done.neighbours += beside.len();
        done.stars += maps.iter().map(|(_, m)| m.stars).sum::<usize>() / maps.len().max(1);
    }
    starfield::denoise(
        &me.image,
        &land,
        &night.sky.0,
        &night.wide,
        &beside,
        tolerance,
        lift,
    )
    .unwrap_or(land)
}

/// Frames whose light pollution fits are averaged with frame t's (Gaussian, σ 3 frames).
const GRADIENT_RADIUS: usize = 6;

/// Light pollution taken out: each frame's fit ([`astro::fit_gradient`]) averaged with its
/// neighbours' (the correction follows the moon rising or the dusk, not each frame's noise).
struct Gradient {
    area: Rect,
    amount: f32,
    /// The sky the correction reaches into, in place of the area's soft edge.
    sky: Option<SkyMatte>,
    window: Window<(Option<Image16>, Option<SkyGradient>)>,
    unfitted: usize,
}

impl Gradient {
    fn new(area: Rect, amount: f32) -> Self {
        Self {
            area,
            amount,
            sky: None,
            window: Window::new(),
            unfitted: 0,
        }
    }

    fn push(&mut self, index: usize, image: Image16) -> Vec<(usize, Image16)> {
        let fit = astro::fit_gradient(&image, self.area);
        self.window.slots.push_back((index, (Some(image), fit)));
        let mut out = Vec::new();
        while self.window.next_out + GRADIENT_RADIUS <= index {
            out.extend(self.emit());
        }
        out
    }

    fn finish(&mut self) -> Vec<(usize, Image16)> {
        let mut out = Vec::new();
        while self.window.holds_from(self.window.next_out) {
            out.extend(self.emit());
        }
        out
    }

    fn emit(&mut self) -> Option<(usize, Image16)> {
        let t = self.window.next_out;
        self.window.next_out += 1;
        let fits: Vec<(SkyGradient, f64)> = self
            .window
            .slots
            .iter()
            .filter(|(i, _)| i.abs_diff(t) <= GRADIENT_RADIUS)
            .filter_map(|(i, (_, fit))| {
                let d = i.abs_diff(t) as f64;
                fit.map(|g| (g, (-d * d / 18.0).exp()))
            })
            .collect();
        let mut image = self
            .window
            .slots
            .iter_mut()
            .find(|(i, _)| *i == t)
            .and_then(|(_, (img, _))| img.take());
        if let Some(img) = image.as_mut() {
            match SkyGradient::mean(&fits) {
                Some(g) => g.apply_in(img, self.amount, self.sky.as_ref()),
                None => self.unfitted += 1,
            }
        }
        self.window.drop_before((t + 1).saturating_sub(GRADIENT_RADIUS));
        image.map(|f| (t, f))
    }
}

/// Frame blending over `count` frames ([`temporal::blend`]): frame t is the blend of frames
/// t − (count − 1)/2 … t + count/2, with triangle weights; at the ends of the sequence, of those there.
struct Blend {
    count: usize,
    window: Window<Image16>,
}

impl Blend {
    fn new(count: usize) -> Self {
        Self {
            count,
            window: Window::new(),
        }
    }

    fn behind(&self) -> usize {
        (self.count - 1) / 2
    }

    fn ahead(&self) -> usize {
        self.count / 2
    }

    fn push(&mut self, index: usize, image: Image16) -> Vec<Image16> {
        self.window.slots.push_back((index, image));
        let mut out = Vec::new();
        while self.window.next_out + self.ahead() <= index {
            out.extend(self.emit());
        }
        out
    }

    fn finish(&mut self) -> Vec<Image16> {
        let mut out = Vec::new();
        while self.window.holds_from(self.window.next_out) {
            out.extend(self.emit());
        }
        out
    }

    fn emit(&mut self) -> Option<Image16> {
        let t = self.window.next_out;
        self.window.next_out += 1;
        let lo = t.saturating_sub(self.behind());
        let (frames, center) = self.window.around(lo, t + self.ahead(), t);
        center?;
        // Weights of the full window, cut to the frames there are (the sequence's ends).
        let all = temporal::blend_weights(self.count);
        let first = self.behind() - (t - lo);
        let weights: Vec<f32> = all.iter().skip(first).take(frames.len()).copied().collect();
        let result = temporal::blend(&frames, &weights);
        self.window.drop_before((t + 1).saturating_sub(self.behind()));
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(v: u16) -> Image16 {
        Image16::new(2, 2, vec![v; 12]).unwrap()
    }

    #[test]
    fn passes_frames_through_in_order() {
        let mut s = Stage::new(None, 1, AstroParams::default(), &RepairParams::default(), 0);
        let out: Vec<u16> = (0..5u16)
            .flat_map(|i| s.push(usize::from(i), flat(i * 1000)))
            .map(|f| f.data[0])
            .collect();
        assert_eq!(out, vec![0, 1000, 2000, 3000, 4000]);
        assert!(s.finish().is_empty());
    }

    #[test]
    fn every_frame_comes_out_once_with_both_windows() {
        let params = DenoiseParams {
            radius: 2,
            tolerance: 1.0,
        };
        for blend in [1, 2, 3, 4] {
            let mut s = Stage::new(
                Some(params),
                blend,
                AstroParams::default(),
                &RepairParams::default(),
                0,
            );
            let mut n = 0;
            for i in 0..9 {
                n += s.push(i, flat(20_000)).len();
            }
            n += s.finish().len();
            assert_eq!(n, 9, "blend {blend}");
        }
    }

    #[test]
    fn every_frame_comes_out_once_and_unchanged_with_nothing_in_the_sky() {
        let params = TransientParams {
            trails: LightTrails::Moving,
            birds: true,
        };
        let sky = SkyMatte {
            width: 80,
            height: 70,
            data: vec![255; 80 * 70],
        };
        for sky in [Some(sky), None] {
            for frames in [1usize, 2, 3, 9] {
                let mut s = Stage::new(None, 1, AstroParams::default(), &RepairParams::default(), 0);
                s.set_transients(params, sky.clone(), false);
                let mut out = Vec::new();
                for i in 0..frames {
                    let v = 9000 + 50 * i as u16;
                    out.extend(s.push(i, Image16::new(80, 70, vec![v; 80 * 70 * 3]).unwrap()));
                }
                out.extend(s.finish());
                assert_eq!(out.len(), frames);
                assert!(
                    out.iter()
                        .enumerate()
                        .all(|(i, f)| f.data[0] == 9000 + 50 * i as u16)
                );
                assert_eq!(s.transients().unwrap().no_sky, sky.is_none());
            }
        }
    }

    #[test]
    fn in_between_frames_are_added() {
        let mut s = Stage::new(None, 1, AstroParams::default(), &RepairParams::default(), 2);
        let mut n = 0;
        for i in 0..4 {
            n += s.push(i, flat(20_000 + 1000 * i as u16)).len();
        }
        n += s.finish().len();
        // Two between each pair: 4 + 3 × 2.
        assert_eq!(n, 10);
    }

    #[test]
    fn every_frame_comes_out_once_with_the_night_sky_work() {
        let astro = AstroParams {
            light_pollution: Rect::new(0.0, 0.0, 1.0, 1.0).map(|r| (r, 1.0)),
            reduce_stars: Some(0.5),
            trails: Some(0),
            trails_area: None,
        };
        let big = |v: u16| Image16::new(64, 48, vec![v; 64 * 48 * 3]).unwrap();
        for blend in [1, 3] {
            let mut s = Stage::new(None, blend, astro, &RepairParams::default(), 0);
            let mut out = Vec::new();
            for i in 0..15 {
                out.extend(s.push(i, big(9000 + i as u16 * 10)));
            }
            out.extend(s.finish());
            assert_eq!(out.len(), 15, "blend {blend}");
            assert_eq!(s.unfitted, 0);
        }
    }

    #[test]
    fn odd_frames_are_replaced_and_gaps_filled() {
        // Frames 0..6 at 10 000 steps; frame 2 is a flash; two frames are missing before frame 4.
        let repair = RepairParams {
            replace: vec![2],
            fill: vec![(4, 2)],
        };
        let mut s = Stage::new(None, 1, AstroParams::default(), &repair, 0);
        let mut out = Vec::new();
        for i in 0..6usize {
            let v = if i == 2 { 65_000 } else { 10_000 * i as u16 };
            out.extend(s.push(i, flat(v)));
        }
        out.extend(s.finish());
        let first: Vec<u16> = out.iter().map(|f| f.data[0]).collect();
        // 6 frames, the flash replaced by a blend of 1 and 3, two put in between 3 and 4.
        assert_eq!(first.len(), 8);
        assert!(first.iter().all(|&v| v < 60_000), "the flash is gone: {first:?}");
        assert!(first[2] > first[1] && first[2] < first[3], "blended: {first:?}");
        assert!(
            first[4] > first[3] && first[5] > first[4] && first[5] < first[6],
            "filled: {first:?}"
        );
    }

    #[test]
    fn blending_a_steady_scene_changes_nothing() {
        let mut s = Stage::new(None, 3, AstroParams::default(), &RepairParams::default(), 0);
        let mut out = Vec::new();
        for i in 0..6 {
            out.extend(s.push(i, flat(30_000)));
        }
        out.extend(s.finish());
        assert_eq!(out.len(), 6);
        assert!(out.iter().all(|f| f.data.iter().all(|v| v.abs_diff(30_000) <= 1)));
    }
}
