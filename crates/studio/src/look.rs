//! The lively look of the automatic video: the usual look opens the shadows and holds the highlights and leaves
//! it at that, which is safe and flat. Here depth and colour come back, by the light of the scene (day, dusk, a lit
//! night, a starry sky) and by what the finished frames show, so that a movie can be shared as it is.
//!
//! How it acts: masks over the whole frame, the sky and the land. A mask's tone changes the light alone, all three
//! channels by one factor, and its colour the chroma alone, so a deep blue night sky keeps its red channel (the
//! controls of the same name bend every channel by itself: up to 58 % of a night sky lost its red to them).
//!
//! When: after the corrections are worked out, so deflicker and brightness are those of the usual look. What a
//! frame gets is measured at frames spread over the series, evened over time and blended between them: it
//! changes with the light, never from frame to frame.

use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use lapsewerk_develop::masks::{Area, look_mask};
use lapsewerk_develop::{DevelopPlan, FrameLook, Sequence};

use serde_json::{Value, json};

use crate::{CANCELLED, Corrected, Reporter};

/// Parts of one a recipe's values are kept to.
const FINE: f64 = 10_000.0;

/// What the look adds to every frame of a series.
#[derive(Clone, Debug, Default)]
pub struct Lively {
    recipes: Vec<Recipe>,
    /// Sky and land are told apart.
    sky: bool,
    /// For the development ([`DevelopPlan::with_frame_looks`]).
    pub looks: std::sync::Arc<Vec<FrameLook>>,
    /// How much the colour of the finished frame is smoothed ([`lapsewerk_core::chroma::calm`]).
    pub calm: Vec<f64>,
}

impl Lively {
    fn of(recipes: &[Recipe], sky: bool) -> Self {
        // To ten-thousandths, so that what is read back is what was made.
        let recipes: Vec<Recipe> = recipes
            .iter()
            .map(|r| r.map(|p| p.map(|v| (v * FINE).round() / FINE)))
            .collect();
        Self {
            looks: std::sync::Arc::new(recipes.iter().map(|r| frame_look(r, sky)).collect()),
            calm: recipes.iter().map(|[all, _, _]| all[CALM]).collect(),
            recipes,
            sky,
        }
    }

    /// For the file it is kept in.
    pub(crate) fn to_json(&self) -> Value {
        let frames: Vec<Vec<i64>> = self
            .recipes
            .iter()
            .map(|r| r.iter().flatten().map(|v| (v * FINE).round() as i64).collect())
            .collect();
        json!({ "sky": self.sky, "frames": frames })
    }

    /// The look of `n` frames as [`Self::to_json`] wrote it.
    pub(crate) fn from_json(v: &Value, n: usize) -> Option<Self> {
        let sky = v.get("sky")?.as_bool()?;
        let frames = v.get("frames")?.as_array()?;
        let recipes: Option<Vec<Recipe>> = frames
            .iter()
            .map(|f| {
                let f = f.as_array()?;
                let mut r = NOTHING;
                if f.len() != FIELDS * r.len() {
                    return None;
                }
                for (o, v) in r.iter_mut().flatten().zip(f) {
                    *o = v.as_i64().filter(|v| v.abs() <= 1_500_000)? as f64 / FINE;
                }
                Some(r)
            })
            .collect();
        recipes.filter(|r| r.len() == n).map(|r| Self::of(&r, sky))
    }

    /// `plan` with it.
    #[must_use]
    pub fn on(&self, plan: DevelopPlan) -> DevelopPlan {
        plan.with_frame_looks(self.looks.clone())
    }
}

/// Adjustments of a [`Part`]: those a mask has, then the frame's own controls (only the whole frame has those).
const FIELDS: usize = 18;
const NAMES: [&str; FIELDS] = [
    "exposure",
    "contrast",
    "highlights",
    "shadows",
    "whites",
    "blacks",
    "texture",
    "clarity",
    "dehaze",
    "saturation",
    "temp",
    "tint",
    "color.vibrance",
    "mixer.aqua.sat",
    "mixer.aqua.hue",
    "mixer.green.sat",
    "mixer.yellow.hue",
    "calm",
];
const EXPOSURE: usize = 0;
const CONTRAST: usize = 1;
const HIGHLIGHTS: usize = 2;
const SHADOWS: usize = 3;
const WHITES: usize = 4;
const BLACKS: usize = 5;
const SATURATION: usize = 9;
const TEMP: usize = 10;
const TINT: usize = 11;
const VIBRANCE: usize = 12;
const AQUA: usize = 13;
const AQUA_HUE: usize = 14;
const GREEN: usize = 15;
const YELLOW_HUE: usize = 16;
/// (No control: how much of [`lapsewerk_core::chroma::calm`] the finished frame gets, 0..1.)
const CALM: usize = 17;

/// Values by [`NAMES`].
type Part = [f64; FIELDS];

/// What a frame gets: everywhere, on the sky on top, on the land on top.
type Recipe = [Part; 3];
const NOTHING: Recipe = [[0.0; FIELDS]; 3];

/// The look of a kind of light: the scene light it is for (EV at ISO 100, [`crate::scene_ev`]), its values
/// (exposure to tint of [`NAMES`], then vibrance), and the middle brightness (encoded) a frame should have at least.
struct Scene {
    ev: f64,
    all: [f64; 13],
    sky: [f64; 13],
    land: [f64; 13],
    middle: f64,
    /// How much deeper the sky gets (stops).
    deeper: f64,
    /// The land's middle brightness (encoded) below which it is opened, so that something is to be seen in it.
    open: f64,
}

/// From a starry sky to daylight; between two of them their values blend.
#[rustfmt::skip]
const SCENES: [Scene; 4] = [
    //            exposure, contrast, highlights, shadows, whites, blacks, texture, clarity, dehaze, saturation, temp, tint, vibrance
    // Stars, moonlight, northern lights: a dark clear sky, no detail pulled out of noise.
    Scene { ev: -2.0, middle: 0.26, deeper: 0.0, open: 0.055,
        all:  [0.0, 55.0,  20.0, -10.0, 45.0, -35.0,  0.0,  8.0, 0.0, 18.0, 0.0, 0.0, 25.0],
        sky:  [0.0, 30.0,  10.0,   0.0,  0.0,   0.0,  0.0,  8.0, 0.0,  6.0, 0.0, 0.0,  0.0],
        land: [0.0,  0.0,   0.0,   0.0,  0.0,   0.0,  0.0,  0.0, 0.0,  0.0, 0.0, 0.0,  0.0] },
    // A lit city: deep blacks, lamps that shine without burning, a sky that stays dark.
    Scene { ev: 3.0, middle: 0.18, deeper: 0.15, open: 0.08,
        all:  [0.0, 46.0,   0.0, -15.0, 28.0, -55.0,  6.0, 20.0, 12.0, 14.0, 0.0, 0.0, 14.0],
        sky:  [0.0, 12.0,   0.0,   0.0,  0.0,   0.0,  0.0,  0.0, 0.0,  0.0, 0.0, 0.0,  0.0],
        land: [0.0,  0.0,   0.0,   5.0,  0.0,   0.0,  0.0,  8.0, 0.0,  5.0, 0.0, 0.0,  0.0] },
    // Dusk and dawn: the colours of the sky.
    Scene { ev: 6.5, middle: 0.38, deeper: 0.10, open: 0.13,
        all:  [0.0, 65.0,   0.0, -28.0, 28.0, -45.0, 10.0, 20.0, 8.0,  8.0, 0.0, 0.0, 26.0],
        sky:  [0.0, 30.0, -10.0,   0.0,  0.0,   0.0,  0.0, 14.0, 0.0,  6.0, 0.0, 0.0,  0.0],
        land: [0.0,  0.0,   0.0,  10.0,  0.0,   0.0,  0.0,  8.0, 0.0,  5.0, 0.0, 0.0,  0.0] },
    // Day: clouds with shape, a deeper sky, clear land.
    Scene { ev: 11.0, middle: 0.42, deeper: 0.12, open: 0.20,
        all:  [0.0, 60.0,   0.0, -30.0, 25.0, -42.0, 12.0, 20.0, 7.0,  8.0, 0.0, 0.0, 28.0],
        sky:  [0.0, 30.0, -15.0,   0.0,  0.0,   0.0,  0.0, 16.0, 0.0,  6.0, 0.0, 0.0,  0.0],
        land: [0.0,  0.0,   0.0,   6.0,  0.0,   0.0,  0.0,  8.0, 0.0,  5.0, 0.0, 0.0,  0.0] },
];

/// Frames measured for what they get, at most.
const SAMPLES: usize = 24;
/// Their long edge.
const EDGE: usize = 480;
/// Memory for their decoded photos (bytes): some 500 frames.
const KEPT: usize = 1_500_000_000;
/// The most a frame's sky or land is made brighter or darker (stops).
const LIGHT_MOST: f64 = 2.4;
/// How often the frames are looked at again with the look on, to hold it to what was meant.
const ROUNDS: usize = 3;

/// What a finished frame shows.
#[derive(Clone, Debug)]
struct Seen {
    /// Encoded brightness: the darkest half percent, the middle, the brightest half percent.
    low: f64,
    middle: f64,
    high: f64,
    /// What a fifth of the frame is brighter than: the bright sky, found as such or not.
    upper: f64,
    /// The middle brightness of the sky and of the land.
    sky_middle: f64,
    land: f64,
    /// Mean chroma (OkLab) of the sky and the land, and what a tenth of all pixels is above.
    sky_chroma: f64,
    land_chroma: f64,
    chroma_top: f64,
    /// Mean green to red and blue to yellow (OkLab a, b) of the frame and the sky.
    cast: (f64, f64),
    sky_cast: (f64, f64),
    /// Mean encoded colour of the sky (of the frame without one).
    sky_colour: [f64; 3],
    /// Mean brightness (stops) and colour (OkLab a, b) of every tile that is sky (of all without one).
    tiles: Vec<Option<[f64; 3]>>,
    /// Share of the pixels with a channel at 0 that are no black and rather blue, and share with one at white.
    empty: f64,
    full: f64,
    /// Share of the pixels that are strongly turquoise.
    turquoise: f64,
    /// Share of the frame that is sky; `None` when no sky was found.
    sky: Option<f64>,
    /// How far sky and land differ in brightness along their edge (stops, a third of it by less).
    apart: f64,
}

/// The brightness meant for a frame (encoded).
#[derive(Clone, Copy, Debug, Default)]
struct Meant {
    sky: f64,
    land: f64,
    /// Of what is bright, where sky and land are not told apart.
    upper: f64,
    /// How far sky and land may go apart (0: both the same), and at most (stops).
    apart: f64,
    most: f64,
    /// Share of a starry sky.
    stars: f64,
}

/// A frame measured, what it gets and what is meant with it.
type Point = (usize, Recipe, Meant);

fn smooth(lo: f64, hi: f64, x: f64) -> f64 {
    let t = ((x - lo) / (hi - lo)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn mix(x: f64, y: f64, w: f64) -> f64 {
    x + (y - x) * w
}

/// Stops from encoded brightness `a` to `b`.
fn stops(a: f64, b: f64) -> f64 {
    2.2 * (b.max(0.01) / a.max(0.01)).log2()
}

fn mixed(x: &Recipe, y: &Recipe, w: f64) -> Recipe {
    let mut out = *x;
    for (o, v) in out.iter_mut().flatten().zip(y.iter().flatten()) {
        *o = mix(*o, *v, w);
    }
    out
}

/// The blend of [`SCENES`] for a scene light of `ev`: its values, and middle brightness, deeper sky, open land.
fn scene_at(ev: f64) -> (Recipe, [f64; 3]) {
    let last = SCENES.len() - 1;
    let k = SCENES.iter().rposition(|s| s.ev <= ev).unwrap_or(0).min(last);
    let (Some(a), Some(b)) = (SCENES.get(k), SCENES.get((k + 1).min(last))) else {
        return (NOTHING, [0.0; 3]);
    };
    let w = if b.ev > a.ev { smooth(a.ev, b.ev, ev) } else { 0.0 };
    let full = |s: &Scene| {
        let mut r = NOTHING;
        for (part, from) in r.iter_mut().zip([&s.all, &s.sky, &s.land]) {
            for (v, x) in part.iter_mut().zip(from) {
                *v = *x;
            }
        }
        r
    };
    (
        mixed(&full(a), &full(b), w),
        [
            mix(a.middle, b.middle, w),
            mix(a.deeper, b.deeper, w),
            mix(a.open, b.open, w),
        ],
    )
}

/// What a frame of scene light `ev` that looks as `seen` gets, and the brightness meant.
fn recipe(ev: f64, seen: &Seen) -> (Recipe, Meant) {
    // Lamps in the picture: a town, however dark the sky.
    let ev = mix(ev, ev.max(3.0), smooth(0.6, 0.85, seen.high));
    let (mut r, [middle, deeper, open]) = scene_at(ev);
    let [all, sky, land] = &mut r;
    // Black where there is nearly black already needs no more of it.
    all[BLACKS] *= smooth(0.0, 0.07, seen.low);
    // Land in the dark is not pushed further down: it would drown.
    let lit = smooth(0.02, 0.16, seen.land);
    all[SHADOWS] *= lit;
    all[CONTRAST] *= mix(0.6, 1.0, lit);
    // Whites only while there is room.
    all[WHITES] *= 1.0 - smooth(0.85, 0.97, seen.high);
    // Strong colours need no help: what is vivid already gets less, in the end nothing. Pale stars get more.
    let calm = 1.0 - smooth(0.10, 0.20, seen.chroma_top);
    let stars = 1.0 - smooth(-2.0, 1.0, ev);
    let day = smooth(4.0, 7.0, ev);
    let town = (1.0 - day) * (1.0 - stars);
    let pale = stars * (1.0 - smooth(0.015, 0.05, seen.chroma_top));
    all[SATURATION] = (all[SATURATION] + 36.0 * pale) * calm;
    all[VIBRANCE] = (all[VIBRANCE] + 20.0 * pale) * calm;
    sky[SATURATION] *= 1.0 - smooth(0.06, 0.12, seen.sky_chroma);
    land[SATURATION] *= 1.0 - smooth(0.07, 0.14, seen.land_chroma);
    // More colour and light would bring out the coloured noise of a night: smoothed away first.
    all[CALM] = 1.0 - smooth(-0.5, 2.5, ev);
    // By day and at dusk a blue cast over everything is taken back in part (one white balance for a whole series
    // is often too cool for its shade, haze and blue hour); warm light stays.
    let warmer = day * (4.0 + 16.0 * smooth(0.0, 0.06, -seen.cast.1));
    all[TEMP] += warmer;
    all[TINT] -= 0.3 * warmer;
    // A night sky grey-green or olive from town lights: towards a neutral, faintly blue dark. Only the greens and
    // yellow-greens are turned, so lamps and walls stay warm. Coloured clouds and northern lights keep their colour.
    let grey = 1.0 - smooth(0.03, 0.06, seen.sky_chroma);
    let green = smooth(-0.002, 0.012, -seen.sky_cast.0);
    all[TINT] += town * grey * 30.0 * green;
    all[GREEN] -= town * grey * 45.0;
    all[YELLOW_HUE] -= town * grey * 25.0;
    let cooler = (town + stars) * grey * 24.0 * smooth(-0.012, 0.012, seen.sky_cast.1);
    all[TEMP] -= cooler;
    all[TINT] += 0.45 * cooler;
    // Where the land melts into the sky (haze, fog, a hill in the dark) nothing sets them apart: both get the same,
    // or the edge of the mask would show.
    let apart = smooth(0.3, 1.1, seen.apart);
    for (s, l) in sky.iter_mut().zip(land.iter_mut()) {
        let both = (*s + *l) / 2.0;
        (*s, *l) = (mix(both, *s, apart), mix(both, *l, apart));
    }
    // The light meant. Too dark to share: most of the way to where such a scene is looked at with pleasure, a night
    // sky with its land, by day the land alone: a bright sky is not made brighter.
    let lift = 0.7 * stops(seen.middle, middle.max(seen.middle)).min(LIGHT_MOST);
    let opened = 0.8 * stops(seen.land, open.max(seen.land)).min(1.6);
    let up = |v: f64, by: f64| v * (by / 2.2).exp2();
    let sky_up = mix(-deeper, lift, stars);
    let meant = Meant {
        sky: up(seen.sky_middle, sky_up),
        land: up(
            seen.land,
            mix(1.0, stars, town) * lift.max(opened) + town * opened,
        ),
        upper: up(seen.upper, sky_up * (1.0 - day)),
        apart,
        most: 0.25 + 0.5 * smooth(1.2, 3.0, seen.apart),
        stars,
    };
    (r, meant)
}

/// `r` corrected by what the frame shows with it (`now`; `before`: without) towards what is `meant`.
fn held(r: &mut Recipe, before: &Seen, now: &Seen, meant: &Meant) {
    let [all, sky, land] = r;
    // The light of the sky decides for the frame; the land is opened by its shadows, and where the two are told
    // apart by its light too, as far as their edge bears it.
    let bright = mix(
        stops(now.upper, meant.upper),
        stops(now.sky_middle, meant.sky),
        meant.apart,
    );
    let dark = stops(now.land, meant.land) - bright;
    let half = meant.most / 2.0;
    let own = (land[EXPOSURE] + meant.apart * dark / 2.0).clamp(-half, half);
    // (The sky ends up `bright` brighter, whatever the land gets.)
    all[EXPOSURE] = (all[EXPOSURE] + bright + own - land[EXPOSURE]).clamp(-LIGHT_MOST, LIGHT_MOST);
    (land[EXPOSURE], sky[EXPOSURE]) = (own, -own);
    // Opening the shadows everywhere takes the depth out of a sky as dark as they are: only as far as it is brighter.
    let wanted = 60.0 * dark.clamp(-0.4, 1.0);
    let room = 5.0 + 60.0 * smooth(0.35, 0.65, before.upper);
    all[SHADOWS] = (all[SHADOWS] + wanted * (1.0 - meant.apart)).clamp(-35.0, room);
    land[SHADOWS] = (land[SHADOWS] + wanted * meant.apart).clamp(-20.0, 70.0);
    // Burnt out by the look (clouds, lamps, streets): back, as far as it takes.
    let burnt = smooth(0.0002, 0.005, now.full - before.full);
    all[WHITES] = (all[WHITES] - 34.0 * burnt).max(-65.0);
    all[HIGHLIGHTS] = (all[HIGHLIGHTS] - 36.0 * burnt).max(-90.0);
    // Colours at the edge of what the video can show (a deep blue without any red looks petrol), a blue sky turning
    // to candy, a blue hour that is nothing but blue: some of it given up, the hue kept.
    let blue = smooth(0.05, 0.10, -now.sky_cast.1) * smooth(0.09, 0.125, now.sky_chroma);
    // (Of a blue with hardly any red less: paler it would turn to petrol.)
    let room = 6.0 + 8.0 * smooth(0.12, 0.30, now.sky_colour[0]);
    let less = 8.0 * smooth(0.0, 0.05, now.empty - before.empty) + room * blue;
    all[VIBRANCE] *= 1.0 - 0.02 * less;
    sky[SATURATION] = (sky[SATURATION] - meant.apart * less).max(-40.0);
    all[SATURATION] = (all[SATURATION] - (1.0 - meant.apart) * less).max(-40.0);
    // A starry sky without a colour of its own: a faint, natural blue, all night long the same (green light of
    // the air and brown town light would come out petrol or olive). Northern lights and coloured clouds stay.
    let plain = meant.stars
        * (1.0 - smooth(0.012, 0.022, before.sky_chroma))
        * (1.0 - smooth(0.16, 0.26, before.sky_middle));
    let (green, yellow) = (-0.0005 - now.sky_cast.0, now.sky_cast.1 + 0.010);
    all[TEMP] = (all[TEMP] - plain * (1800.0 * yellow).clamp(-14.0, 14.0)).clamp(-60.0, 60.0);
    all[TINT] = (all[TINT] + plain * (2200.0 * green).clamp(-15.0, 15.0)).clamp(-45.0, 45.0);
    let turquoise = (1.0 - meant.stars) * smooth(0.01, 0.10, now.turquoise);
    all[AQUA] = (all[AQUA] - 16.0 * turquoise).max(-45.0);
    all[AQUA_HUE] = (all[AQUA_HUE] + 9.0 * turquoise).min(25.0);
}

/// The look of each of `c`'s frames, developed with `plan` (as the video shows it, [`crate::framed_plan`]; `scene`:
/// their light, [`crate::Analysis::scene`]). Empty for a series without photos that open.
///
/// # Errors
/// When a frame cannot be rendered, or [`CANCELLED`].
pub fn fit(
    seq: &mut Sequence,
    plan: &DevelopPlan,
    c: &Corrected,
    scene: &[f64],
    rep: &dyn Reporter,
) -> Result<Lively, String> {
    let n = seq.len();
    if n == 0 {
        return Ok(Lively::default());
    }
    let light = crate::light_shares(scene);
    // Every frame is looked at several times.
    let kept = lapsewerk_develop::shared::Kept::new(n, KEPT);
    let count = n.min(SAMPLES);
    let mut picked: Vec<usize> = (0..count).map(|k| k * (n - 1) / (count - 1).max(1)).collect();
    picked.dedup();
    let seen: Vec<(usize, Seen)> = picked
        .iter()
        .copied()
        .zip(look_at(seq, plan, c, None, &light, &picked, &kept, rep)?)
        .filter_map(|(i, s)| Some((i, s?)))
        .collect();
    if seen.is_empty() {
        return Ok(Lively::default());
    }
    let picked: Vec<usize> = seen.iter().map(|(i, _)| *i).collect();
    // A sky to rely on: found in nearly all of them, and neither a strip nor all of the picture.
    let skies: Vec<f64> = seen.iter().filter_map(|(_, s)| s.sky).collect();
    let share = skies.iter().sum::<f64>() / skies.len().max(1) as f64;
    let sky = skies.len() * 20 >= seen.len() * 19 && (0.06..=0.97).contains(&share);
    let ev = scene_light(seq);
    let ev_at = |i: usize| ev.get(i).copied().unwrap_or(12.0);
    let mut points: Vec<Point> = seen
        .iter()
        .map(|(i, s)| {
            let (r, meant) = recipe(ev_at(*i), s);
            (*i, r, meant)
        })
        .collect();
    for _ in 0..ROUNDS {
        let trial = Lively::of(&blended(&points, n), sky);
        let now = look_at(seq, plan, c, Some(&trial), &light, &picked, &kept, rep)?;
        for (((_, before), (_, r, meant)), now) in seen.iter().zip(&mut points).zip(&now) {
            if let Some(now) = now {
                held(r, before, now, meant);
            }
        }
    }
    rep.note(&format!(
        "lively look:   scene light {:.1} to {:.1} EV, {}",
        ev_at(0),
        ev_at(n - 1),
        if sky {
            format!("sky ({:.0} % of the frame) and land apart", share * 100.0)
        } else {
            "no sky to rely on: the whole frame alike".into()
        }
    ));
    // More contrast and colour also make more of what is left of the flicker: taken out frame by frame.
    let mut recipes = blended(&points, n);
    if n >= STEADY_FROM {
        let every: Vec<usize> = (0..n).collect();
        // Photos far apart in time: what changes between them is mostly the light itself, so only what the
        // look adds to it is taken out.
        let own = if interval(seq).is_some_and(|s| s > STEADY_INTERVAL) {
            Some(look_at(seq, plan, c, None, &light, &every, &kept, rep)?)
        } else {
            None
        };
        let mut before: Option<(Vec<Recipe>, Vec<[f64; 2]>)> = None;
        let mut doing = vec![[1.0; 2]; n];
        for _ in 0..STEADY_ROUNDS {
            let trial = Lively::of(&recipes, sky);
            let shown = look_at(seq, plan, c, Some(&trial), &light, &every, &kept, rep)?;
            let now = restless(&shown, own.as_deref());
            // Kept only where it made the sky calmer: clouds on the move can look like flicker, and taking
            // that out would make some.
            if let Some((old, was)) = &before {
                for (on, (now, was)) in doing.iter_mut().zip(now.iter().zip(was)) {
                    for (on, (now, was)) in on.iter_mut().zip(now.iter().zip(was)) {
                        *on = 1.0 - smooth(0.8, 0.95, now / was.max(1e-9));
                    }
                }
                for (([all, _, _], [old, _, _]), [light, colour]) in recipes.iter_mut().zip(old).zip(&doing) {
                    all[EXPOSURE] = mix(old[EXPOSURE], all[EXPOSURE], *light);
                    all[TEMP] = mix(old[TEMP], all[TEMP], *colour);
                    all[TINT] = mix(old[TINT], all[TINT], *colour);
                }
            }
            before = Some((recipes.clone(), now));
            steady(&mut recipes, &shown, own.as_deref(), &doing);
        }
    }
    Ok(Lively::of(&recipes, sky))
}

/// Series shorter than this have no flicker to speak of (and few neighbours to tell it by).
const STEADY_FROM: usize = 12;
const STEADY_ROUNDS: usize = 2;
/// Longest interval (seconds, the middle one of the series) with flicker to take out as it is.
const STEADY_INTERVAL: f64 = 75.0;
/// The most a frame is corrected in one round: stops, and points of temp and tint.
const STEADY_MOST: (f64, f64) = (0.12, 16.0);

/// Seconds from photo to photo, the middle of all; `None` without times.
fn interval(seq: &Sequence) -> Option<f64> {
    let taken: Vec<i64> = seq.frames().iter().filter_map(|f| f.captured_ms).collect();
    let mut apart: Vec<f64> = taken
        .iter()
        .zip(taken.iter().skip(1))
        .map(|(a, b)| b.abs_diff(*a) as f64 / 1000.0)
        .collect();
    at(&mut apart, 0.5)
}

/// Takes out of `recipes` how far each frame's sky (or the frame) is off the run of its neighbours, by what was
/// `shown` with them: brightness and colour, each frame as much as `doing` says (0..1). With `own` (what they show without the look) only what the look adds.
fn steady(recipes: &mut [Recipe], shown: &[Option<Seen>], own: Option<&[Option<Seen>]>, doing: &[[f64; 2]]) {
    let count = shown.iter().flatten().map(|s| s.tiles.len()).max().unwrap_or(0);
    let off = |k: usize| -> Vec<f64> {
        // Flicker is what all tiles have in common; a cloud passing is in some of them.
        let of_tiles: Vec<Vec<Option<f64>>> = (0..count)
            .map(|t| {
                let of = |s: &Option<Seen>| s.as_ref()?.tiles.get(t).copied().flatten()?.get(k).copied();
                let v: Vec<Option<f64>> = shown
                    .iter()
                    .enumerate()
                    .map(|(i, s)| match own {
                        Some(own) => Some(of(s)? - of(own.get(i)?)?),
                        None => of(s),
                    })
                    .collect();
                (0..v.len()).map(|i| off_line(&v, i)).collect()
            })
            .collect();
        (0..shown.len())
            .map(|i| {
                common(
                    of_tiles
                        .iter()
                        .filter_map(|t| t.get(i).copied().flatten())
                        .collect(),
                )
            })
            .collect()
    };
    let (light, a, b) = (off(0), off(1), off(2));
    for (i, ([all, _, _], s)) in recipes.iter_mut().zip(shown).enumerate() {
        let Some(s) = s else { continue };
        let of = |v: &[f64]| v.get(i).copied().unwrap_or(0.0);
        let [much_light, much_colour] = doing.get(i).copied().unwrap_or([0.0; 2]);
        all[EXPOSURE] -= much_light * (0.8 * of(&light)).clamp(-STEADY_MOST.0, STEADY_MOST.0);
        // What a point of temp and of tint does to this colour: two equations for the two.
        let gain = (1.0 + (all[SATURATION] + 0.6 * all[VIBRANCE]) / 100.0).max(0.5);
        let by = |f: [f64; 3]| {
            let (x, y) = colour_of(s.sky_colour);
            let (u, v) = {
                let [r, g, b] = s.sky_colour.map(linear);
                lab_ab([r * f[0], g * f[1], b * f[2]])
            };
            ((u - x) * gain, (v - y) * gain)
        };
        let (warm, tint) = (by([1.003, 1.0, 0.997]), by([1.0, 0.9978, 1.0]));
        let det = warm.0 * tint.1 - tint.0 * warm.1;
        if det.abs() < 1e-9 {
            continue;
        }
        let (da, db) = (0.8 * of(&a), 0.8 * of(&b));
        let (x, y) = (
            (da * tint.1 - tint.0 * db) / det,
            (warm.0 * db - da * warm.1) / det,
        );
        all[TEMP] -= much_colour * x.clamp(-STEADY_MOST.1, STEADY_MOST.1);
        all[TINT] -= much_colour * y.clamp(-STEADY_MOST.1, STEADY_MOST.1);
    }
}

/// How much the sky (or the frame) as a whole jumps from frame to frame around each frame, in brightness (stops) and
/// colour; with `own` only what the look adds to it.
fn restless(shown: &[Option<Seen>], own: Option<&[Option<Seen>]>) -> Vec<[f64; 2]> {
    let at = |i: usize, t: usize| -> Option<[f64; 3]> {
        let of = |s: &[Option<Seen>]| s.get(i)?.as_ref()?.tiles.get(t).copied().flatten();
        let mut v = of(shown)?;
        if let Some(own) = own {
            v.iter_mut().zip(of(own)?).for_each(|(v, o)| *v -= o);
        }
        Some(v)
    };
    let count = shown.iter().flatten().map(|s| s.tiles.len()).max().unwrap_or(0);
    let mut jumps = vec![[0.0f64; 2]; shown.len()];
    for i in 1..shown.len().saturating_sub(1) {
        let (mut sum, mut n) = ([0.0; 3], 0.0f64);
        for t in 0..count {
            if let (Some(a), Some(b), Some(c)) = (at(i - 1, t), at(i, t), at(i + 1, t)) {
                for (s, (a, (b, c))) in sum.iter_mut().zip(a.iter().zip(b.iter().zip(c))) {
                    *s += b - (a + c) / 2.0;
                }
                n += 1.0;
            }
        }
        let [l, a, b] = sum.map(|s| s / n.max(1.0));
        if let Some(j) = jumps.get_mut(i) {
            *j = [l * l, a * a + b * b];
        }
    }
    (0..jumps.len())
        .map(|i| {
            let (mut sum, mut weight) = ([0.0; 2], 0.0);
            for (j, v) in jumps.iter().enumerate() {
                let d = i.abs_diff(j) as f64 / 10.0;
                let w = (-0.5 * d * d).exp();
                sum.iter_mut().zip(v).for_each(|(s, v)| *s += w * v);
                weight += w;
            }
            sum.map(|s| (s / f64::max(weight, 1e-9)).sqrt())
        })
        .collect()
}

/// How far `v[i]` is off the straight line through its neighbours (near ones count more).
fn off_line(v: &[Option<f64>], i: usize) -> Option<f64> {
    let own = v.get(i).copied().flatten()?;
    let (mut s0, mut s1, mut s2, mut t0, mut t1) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for j in i.saturating_sub(6)..(i + 7).min(v.len()) {
        if let Some(y) = v.get(j).copied().flatten() {
            let x = j as f64 - i as f64;
            let w = (-0.5 * (x / 2.5) * (x / 2.5)).exp();
            s0 += w;
            s1 += w * x;
            s2 += w * x * x;
            t0 += w * y;
            t1 += w * x * y;
        }
    }
    let det = s0 * s2 - s1 * s1;
    (det.abs() >= 1e-9).then_some(own - (t0 * s2 - s1 * t1) / det)
}

/// What the values have in common: their middle, less what it could be by chance.
fn common(mut v: Vec<f64>) -> f64 {
    let n = v.len() as f64;
    let Some(middle) = at(&mut v, 0.5) else {
        return 0.0;
    };
    let mut apart: Vec<f64> = v.iter().map(|x| (x - middle).abs()).collect();
    let chance = 3.0 * 1.86 * at(&mut apart, 0.5).unwrap_or(0.0) / n.sqrt();
    middle.signum() * (middle.abs() - chance).max(0.0)
}

/// Every frame's scene light (EV at ISO 100), evened over the camera's steps; without exposure data: day.
fn scene_light(seq: &Sequence) -> Vec<f64> {
    let own: Vec<Option<f64>> = seq
        .frames()
        .iter()
        .map(|f| f.exposure.map(|e| crate::scene_ev(&e)).filter(|v| v.is_finite()))
        .collect();
    let known = |i: usize| own.get(i).copied().flatten();
    // Half a second, in a short series less (a day to night shot in a few photos).
    let sigma = (own.len() as f64 / 12.0).clamp(1.0, 12.0);
    (0..own.len())
        .map(|i| {
            let (mut sum, mut weight) = (0.0, 0.0);
            for j in i.saturating_sub(36)..=(i + 36).min(own.len().saturating_sub(1)) {
                if let Some(v) = known(j) {
                    let d = i.abs_diff(j) as f64 / sigma;
                    let w = (-0.5 * d * d).exp();
                    sum += v * w;
                    weight += w;
                }
            }
            if weight > 0.0 { sum / weight } else { 12.0 }
        })
        .collect()
}

/// The recipe of each of `n` frames from those at `points`: each evened with its neighbours, blended between, held
/// beyond, and all of it a smooth course (half a second, less in a short series): a kink would flicker.
fn blended(points: &[Point], n: usize) -> Vec<Recipe> {
    let sigma = (n as f64 / 48.0).clamp(0.2, 12.0);
    let reach = (3.0 * sigma).ceil() as usize;
    let rough = joined(points, n);
    (0..n)
        .map(|i| {
            let (mut sum, mut weight) = (NOTHING, 0.0);
            // (Beyond the ends the course goes on as it is there.)
            for d in 0..=2 * reach {
                let at = (i + d).saturating_sub(reach).min(n - 1);
                let x = (d as f64 - reach as f64) / sigma;
                let w = (-0.5 * x * x).exp();
                if let Some(r) = rough.get(at) {
                    for (s, v) in sum.iter_mut().flatten().zip(r.iter().flatten()) {
                        *s += w * v;
                    }
                    weight += w;
                }
            }
            sum.map(|p| p.map(|v| v / f64::max(weight, 1e-9)))
        })
        .collect()
}

/// [`blended`] before it is smoothed: straight lines from point to point.
fn joined(points: &[Point], n: usize) -> Vec<Recipe> {
    let even: Vec<(usize, Recipe)> = (0..points.len())
        .filter_map(|k| {
            let own = points.get(k)?;
            let beside = |j: Option<usize>| j.and_then(|j| points.get(j)).map_or(&own.1, |p| &p.1);
            let around = mixed(beside(k.checked_sub(1)), beside(k.checked_add(1)), 0.5);
            Some((own.0, mixed(&own.1, &around, 0.5)))
        })
        .collect();
    (0..n)
        .map(|i| {
            let after = even.iter().find(|(f, _)| *f >= i).or(even.last());
            let before = even.iter().rfind(|(f, _)| *f <= i).or(even.first());
            match (before, after) {
                (Some((a, x)), Some((b, y))) if b > a => {
                    mixed(x, y, (i as f64 - *a as f64) / (*b as f64 - *a as f64))
                }
                (Some((_, x)), _) => *x,
                _ => NOTHING,
            }
        })
        .collect()
}

/// `r` as masks and controls: sky and land apart with a `sky`, else what they have in common everywhere.
fn frame_look(r: &Recipe, sky: bool) -> FrameLook {
    let named = |p: &Part, mask: bool| -> Vec<(&'static str, f64)> {
        NAMES
            .into_iter()
            .zip(*p)
            .filter(|(name, v)| *name != "calm" && name.contains('.') != mask && *v != 0.0)
            .collect()
    };
    let [all, up, down] = r;
    let mut masks = vec![look_mask(Area::All, "look", &named(all, true))];
    if sky {
        masks.push(look_mask(Area::Sky, "look: sky", &named(up, true)));
        masks.push(look_mask(Area::Ground, "look: land", &named(down, true)));
    } else {
        let mut both = *up;
        for (b, d) in both.iter_mut().zip(down) {
            *b = (*b + d) / 2.0;
        }
        masks.push(look_mask(Area::All, "look: both", &named(&both, true)));
    }
    FrameLook {
        values: named(all, false)
            .into_iter()
            .map(|(id, v)| (id.to_owned(), v))
            .collect(),
        masks,
    }
}

/// The `frames` as `c` finishes them (with the look `with`), small, and what they show, on several threads; `None` for one that cannot
/// be rendered.
#[allow(clippy::too_many_arguments)]
fn look_at(
    seq: &mut Sequence,
    plan: &DevelopPlan,
    c: &Corrected,
    with: Option<&Lively>,
    light: &[f64],
    frames: &[usize],
    kept: &lapsewerk_develop::shared::Kept,
    rep: &dyn Reporter,
) -> Result<Vec<Option<Seen>>, String> {
    let plan = &with.map_or_else(|| plan.clone(), |l| l.on(plan.clone()));
    let mut queue = Vec::with_capacity(frames.len());
    for &i in frames {
        let settings = plan.settings(i, c.offsets.get(i).copied().unwrap_or(0.0));
        // The part of the photo the video shows: the sky is known for the whole of it.
        let r = settings.crop.geometry.rect;
        let part = [r.x0, r.y0, r.x1, r.y1];
        let sky = seq.sky_grid(plan, i);
        let job = seq
            .render_job(
                i,
                settings,
                EDGE,
                EDGE,
                lapsewerk_develop::Output::Display16(lapsewerk_develop::OutputSpace::Srgb),
            )
            .map_err(|e| e.to_string())?;
        queue.push((i, part, sky, Mutex::new(Some(job))));
    }
    let next = AtomicUsize::new(0);
    let out: Vec<Mutex<Option<Seen>>> = frames.iter().map(|_| Mutex::new(None)).collect();
    std::thread::scope(|scope| {
        // (Small pictures: reading the photo is most of it, one thread each.)
        let threads = std::thread::available_parallelism().map_or(1, usize::from);
        for _ in 0..c
            .render
            .jobs
            .max(threads.saturating_sub(2))
            .clamp(1, 8)
            .min(frames.len())
        {
            scope.spawn(|| {
                while !rep.cancelled() {
                    let k = next.fetch_add(1, Ordering::Relaxed);
                    let Some((i, part, sky, job)) = queue.get(k) else {
                        break;
                    };
                    let Some(mut job) = job.lock().ok().and_then(|mut j| j.take()) else {
                        continue;
                    };
                    let run = || {
                        kept.load(*i, &mut job);
                        job.run()
                    };
                    let seen = std::panic::catch_unwind(std::panic::AssertUnwindSafe(run))
                        .ok()
                        .and_then(|done| done.rendered.ok())
                        .and_then(|r| r.deep)
                        .and_then(|deep| {
                            let (w, h) = (deep.width, deep.height);
                            let lapsewerk_develop::DeepSamples::U16(mut rgb) = deep.samples else {
                                return None;
                            };
                            finished(&mut rgb, w, c, light.get(*i).copied(), *i);
                            if let Some(&much) = with.and_then(|l| l.calm.get(*i)) {
                                lapsewerk_core::chroma::calm(&mut rgb, w, much);
                            }
                            see(&rgb, w, h, sky.as_deref().map(|m| (m, *part)))
                        });
                    if let Some(Ok(mut slot)) = out.get(k).map(Mutex::lock) {
                        *slot = seen;
                    }
                }
            });
        }
    });
    if rep.cancelled() {
        return Err(CANCELLED.into());
    }
    Ok(out.into_iter().map(|m| m.into_inner().ok().flatten()).collect())
}

/// Frame `i` as rendered, finished as the export does it.
fn finished(rgb: &mut [u16], w: usize, c: &Corrected, light: Option<f64>, i: usize) {
    if c.render.hold_blacks {
        let up = c.brightening.get(i).copied().unwrap_or(0.0);
        let dark = lapsewerk_core::blacks::darkest(rgb, w);
        lapsewerk_core::blacks::hold(rgb, lapsewerk_core::blacks::pedestal(up, dark), 1.0);
    }
    if let Some(l) = light.filter(|_| c.render.base_look) {
        lapsewerk_core::blacks::deepen(rgb, lapsewerk_core::blacks::night_share(l));
    }
}

/// Tiles across and down a frame is looked at in for its flicker.
const TILES: (usize, usize) = (16, 12);

/// What a 16-bit sRGB frame shows; `sky`: of the whole photo, and the part of it (left, top, right, bottom, 0..1)
/// the frame is.
fn see(
    rgb: &[u16],
    w: usize,
    h: usize,
    sky: Option<(&lapsewerk_core::skymask::SkyMatte, [f64; 4])>,
) -> Option<Seen> {
    let (w, h) = (w.max(1), h.max(1));
    // Each pixel's sky, 0..255.
    let ups: Option<Vec<u8>> = sky.map(|(m, [x0, y0, x1, y1])| {
        let place = |k: usize, of: usize, lo: f64, hi: f64, cells: usize| {
            let at = lo + (k as f64 + 0.5) / of as f64 * (hi - lo);
            ((at * cells as f64) as usize).min(cells.saturating_sub(1))
        };
        let cols: Vec<usize> = (0..w).map(|x| place(x, w, x0, x1, m.width)).collect();
        (0..h)
            .flat_map(|y| {
                let row = place(y, h, y0, y1, m.height) * m.width;
                cols.iter()
                    .map(move |c| m.data.get(row + c).copied().unwrap_or(0))
            })
            .collect()
    });
    let is_sky = |x: usize, y: usize| ups.as_ref().and_then(|u| u.get(y * w + x)).copied();
    let mut luma: Vec<f64> = Vec::with_capacity(w * h);
    let mut chroma = Vec::with_capacity(w * h);
    let (mut up, mut down) = (Vec::new(), Vec::new());
    let (mut mean, mut up_mean) = ((0.0, 0.0), (0.0, 0.0, 0.0));
    let (mut colours, mut up_colours) = ([0.0; 3], [0.0; 3]);
    let mut tiles = vec![([0.0; 3], 0usize, 0usize); TILES.0 * TILES.1];
    let (mut down_chroma, mut empty, mut full, mut turquoise) = (0.0, 0usize, 0usize, 0usize);
    for (k, p) in rgb.as_chunks::<3>().0.iter().enumerate() {
        let c = p.map(|v| f64::from(v) / 65535.0);
        let y = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
        let (a, b) = colour_of(c);
        let ch = a.hypot(b);
        let of_sky = is_sky(k % w, k / w);
        let add = |to: &mut [f64; 3], v: [f64; 3]| to.iter_mut().zip(v).for_each(|(t, v)| *t += v);
        add(&mut colours, c);
        if let Some(t) = tiles.get_mut((k / w * TILES.1 / h).min(TILES.1 - 1) * TILES.0 + k % w * TILES.0 / w)
        {
            add(&mut t.0, [2.2 * y.max(0.02).log2(), a, b]);
            t.1 += 1;
            t.2 += usize::from(of_sky.is_some_and(|s| s > 200));
        }
        luma.push(y);
        chroma.push(ch);
        mean = (mean.0 + a, mean.1 + b);
        let (lo, hi) = (c[0].min(c[1]).min(c[2]), c[0].max(c[1]).max(c[2]));
        // Told by the colour: the sky's own mask can miss a part of it. Grass without any blue is no fault.
        empty += usize::from(y > 0.06 && lo < 0.012 && c[0] <= c[2]);
        full += usize::from(hi > 0.99);
        turquoise += usize::from(ch > 0.06 && a < 0.0 && b < 0.0 && b > 0.95 * a);
        match of_sky {
            Some(s) if s > 200 => {
                up_mean = (up_mean.0 + a, up_mean.1 + b, up_mean.2 + ch);
                add(&mut up_colours, c);
                up.push(y);
            }
            Some(s) if s < 55 => {
                down.push(y);
                down_chroma += ch;
            }
            _ => {}
        }
    }
    // Down every column, where the sky first ends: the light just above against just below.
    let mut steps: Vec<f64> = (0..w)
        .filter_map(|x| {
            let edge = (1..h).find(|&y| is_sky(x, y).is_some_and(|s| s < 128))?;
            let over = |from: usize| -> Option<f64> {
                let sum: Option<f64> = (from..from + 5).map(|y| luma.get(y * w + x)).sum();
                Some((sum? / 5.0).max(0.004))
            };
            (edge > 8 && edge + 8 < h).then_some(())?;
            Some(stops(over(edge - 7)?, over(edge + 3)?).abs())
        })
        .collect();
    let n = luma.len().max(1) as f64;
    let ups = up.len().max(1) as f64;
    let down_n = down.len().max(1) as f64;
    // Without enough sky the whole frame stands for it.
    let enough = up.len() * 20 >= luma.len();
    let middle = at(&mut luma, 0.5)?;
    let (of, count, up_mean) = if enough {
        (up_colours, ups, up_mean)
    } else {
        let all: f64 = chroma.iter().sum();
        (colours, n, (mean.0 * ups / n, mean.1 * ups / n, all * ups / n))
    };
    Some(Seen {
        low: at(&mut luma, 0.005)?,
        middle,
        high: at(&mut luma, 0.995)?,
        upper: at(&mut luma, 0.8)?,
        sky_middle: at(&mut up, 0.5).filter(|_| enough).unwrap_or(middle),
        land: at(&mut down, 0.5).unwrap_or(middle),
        sky_chroma: up_mean.2 / ups,
        land_chroma: down_chroma / down_n,
        chroma_top: at(&mut chroma, 0.9)?,
        cast: (mean.0 / n, mean.1 / n),
        sky_cast: (up_mean.0 / ups, up_mean.1 / ups),
        sky_colour: of.map(|v| v / count),
        tiles: tiles
            .iter()
            .map(|(sum, n, up)| (*n > 0 && (!enough || up * 10 >= n * 9)).then(|| sum.map(|v| v / *n as f64)))
            .collect(),
        empty: empty as f64 / n,
        full: full as f64 / n,
        turquoise: turquoise as f64 / n,
        sky: sky.map(|_| ups / n),
        apart: at(&mut steps, 0.33).unwrap_or(0.0),
    })
}

/// The value a share `q` of `v` is below.
fn at(v: &mut [f64], q: f64) -> Option<f64> {
    let k = (v.len().checked_sub(1)? as f64 * q).round() as usize;
    Some(*v.select_nth_unstable_by(k, f64::total_cmp).1)
}

/// OkLab a (green to red) and b (blue to yellow) of an encoded sRGB colour.
fn colour_of(c: [f64; 3]) -> (f64, f64) {
    lab_ab(c.map(linear))
}

fn linear(e: f64) -> f64 {
    if e <= 0.040_45 {
        e / 12.92
    } else {
        ((e + 0.055) / 1.055).powf(2.4)
    }
}

/// OkLab a and b of a linear sRGB colour.
fn lab_ab([r, g, b]: [f64; 3]) -> (f64, f64) {
    let l = (0.412_221_47 * r + 0.536_332_54 * g + 0.051_445_99 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_55 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_84 * g + 0.629_978_7 * b).cbrt();
    let a = 1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s;
    let b = 0.025_904_04 * l + 0.782_771_77 * m - 0.808_675_77 * s;
    (a, b)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn some_seen() -> Seen {
        Seen {
            low: 0.05,
            middle: 0.4,
            high: 0.55,
            upper: 0.5,
            sky_middle: 0.5,
            land: 0.3,
            sky_chroma: 0.04,
            land_chroma: 0.04,
            chroma_top: 0.07,
            cast: (0.0, 0.0),
            sky_cast: (0.0, -0.02),
            sky_colour: [0.4, 0.45, 0.5],
            tiles: Vec::new(),
            empty: 0.0,
            full: 0.0,
            turquoise: 0.0,
            sky: Some(0.5),
            apart: 2.0,
        }
    }

    #[test]
    fn the_look_changes_softly_with_the_light() {
        let mut last = recipe(-6.0, &some_seen()).0;
        for k in -59..160 {
            let now = recipe(f64::from(k) / 10.0, &some_seen()).0;
            for (a, b) in last.iter().flatten().zip(now.iter().flatten()) {
                assert!((a - b).abs() < 4.0, "a jump at {k}: {a} to {b}");
            }
            last = now;
        }
    }

    #[test]
    fn without_an_edge_sky_and_land_get_the_same() {
        let hazy = Seen {
            apart: 0.1,
            ..some_seen()
        };
        let [_, sky, land] = recipe(10.0, &hazy).0;
        assert_eq!(sky, land);
    }

    /// By day a sky is never meant brighter than it was, and clouds the look burnt out are taken back.
    #[test]
    fn a_day_keeps_its_sky_and_its_clouds() {
        let before = some_seen();
        let (mut r, meant) = recipe(12.0, &before);
        assert!(meant.sky <= before.sky_middle && meant.upper <= before.upper);
        let burnt = Seen {
            full: 0.02,
            sky_middle: 0.6,
            upper: 0.6,
            ..some_seen()
        };
        let was = r[0];
        held(&mut r, &before, &burnt, &meant);
        assert!(r[0][EXPOSURE] < was[EXPOSURE]);
        assert!(r[0][WHITES] < was[WHITES] && r[0][HIGHLIGHTS] < was[HIGHLIGHTS]);
        // The two never drift far apart, or their edge would show.
        for _ in 0..10 {
            held(&mut r, &before, &burnt, &meant);
        }
        assert!((r[2][EXPOSURE] - r[1][EXPOSURE]).abs() <= meant.most + 1e-9);
    }

    #[test]
    fn a_dark_starry_sky_is_shown_brighter_and_its_colour_calmed() {
        let night = Seen {
            low: 0.0,
            middle: 0.1,
            high: 0.2,
            upper: 0.12,
            sky_middle: 0.11,
            land: 0.02,
            sky_chroma: 0.004,
            chroma_top: 0.01,
            ..some_seen()
        };
        let (r, meant) = recipe(-4.0, &night);
        assert!(meant.sky > 1.3 * night.sky_middle);
        assert!((r[0][CALM] - 1.0).abs() < 1e-9);
        assert_eq!(recipe(10.0, &some_seen()).0[0][CALM], 0.0);
    }

    #[test]
    fn a_kept_look_is_read_back_as_it_was() {
        let recipes: Vec<Recipe> = (0..5)
            .map(|k| recipe(f64::from(k) * 3.1 - 3.0, &some_seen()).0)
            .collect();
        let look = Lively::of(&recipes, true);
        let text = look.to_json().to_string();
        let v: Value = serde_json::from_str(&text).unwrap();
        let back = Lively::from_json(&v, 5).unwrap();
        assert_eq!(format!("{back:?}"), format!("{look:?}"));
        assert!(Lively::from_json(&v, 6).is_none());
    }

    #[test]
    fn a_ramp_is_no_flicker_and_a_blink_is() {
        let mut v: Vec<Option<f64>> = (0..20).map(|k| Some(f64::from(k) * 0.1)).collect();
        assert!(off_line(&v, 10).unwrap().abs() < 1e-9);
        v[10] = Some(1.3);
        assert!(off_line(&v, 10).unwrap() > 0.2);
    }

    #[test]
    fn a_cloud_in_some_tiles_is_not_common() {
        let mut v = vec![0.0; 40];
        v[..12].fill(0.5);
        assert!(common(v).abs() < 1e-9);
        assert!((common(vec![0.1; 40]) - 0.1).abs() < 1e-9);
    }

    /// A blink of the whole sky is taken out, in brightness and in colour.
    #[test]
    fn steadying_makes_the_sky_calmer() {
        let blink = |i: usize| if i == 10 { 0.08 } else { 0.0 };
        let of = |recipes: &[Recipe]| -> Vec<Option<Seen>> {
            (0..20)
                .map(|i| {
                    let light = -2.0 + blink(i) + recipes[i][0][EXPOSURE];
                    Some(Seen {
                        tiles: vec![Some([light, 0.0, -0.02]); 30],
                        ..some_seen()
                    })
                })
                .collect()
        };
        let mut recipes = vec![NOTHING; 20];
        let shown = of(&recipes);
        let before = restless(&shown, None);
        steady(&mut recipes, &shown, None, &[[1.0; 2]; 20]);
        assert!(restless(&of(&recipes), None)[10][0] < 0.5 * before[10][0]);
        let mut kept = vec![NOTHING; 20];
        steady(&mut kept, &shown, None, &[[0.0, 1.0]; 20]);
        assert!(kept[10][0][EXPOSURE].abs() < 1e-9);
    }
}
