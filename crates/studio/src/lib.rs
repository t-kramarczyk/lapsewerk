//! Lapsewerk's workflow, shared by the command line and the app: open a sequence, measure it,
//! work out the corrections and render the movie.
//!
//! Every long step reports through a [`Reporter`]: how far it is ([`Reporter::progress`], from
//! which [`Remaining`] estimates the time left), what it found ([`Reporter::note`], the lines the
//! command line prints), and whether to stop ([`Reporter::cancelled`]; the step then returns
//! [`CANCELLED`], and a movie being written is deleted).

pub mod auto;
pub mod cache;
pub mod check;
pub mod disc;
pub mod dust;
pub mod export;
pub mod film;
pub mod foreign;
pub mod look;
pub mod measure;
pub mod meteors;
pub mod outputs;
pub mod series;
pub mod stage;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub use foreign::SkipForeign;
use lapsewerk_core::deflicker::{self, DeflickerParams, Rect};
use lapsewerk_core::exposure::{self, StepCheck, StepGrid};
use lapsewerk_core::keyframes::Interpolation;
use lapsewerk_core::sequence;
pub use lapsewerk_core::whitebalance::WbSmooth;
use lapsewerk_develop::{DevelopPlan, OneLook, Sequence};
use lapsewerk_video::VideoSettings;

pub use measure::{Pass, PassConfig, jitter};

/// What a step returns when the reporter asked it to stop.
pub const CANCELLED: &str = "cancelled";

/// The long steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Step {
    /// Measuring every frame as shot.
    Measure,
    /// Measuring the frames as they will be rendered (the second deflicker pass).
    Check,
    /// Measuring the finished corrections.
    Verify,
    /// Looking for sensor dust.
    Dust,
    /// Rendering and writing the movie.
    Render,
    /// Reading photos for a camera profile.
    Calibrate,
    /// Looking for shooting stars, or making the picture of them.
    Meteors,
    /// Looking the photos over for what went wrong with the camera.
    Flaws,
}

impl Step {
    /// The word the command line prints for it.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Measure => "measured",
            Self::Check => "checked",
            Self::Verify => "verified",
            Self::Dust => "dust",
            Self::Render => "rendered",
            Self::Calibrate => "read",
            Self::Meteors => "looked through",
            Self::Flaws => "looked over",
        }
    }
}

/// Receives what a step does. Called from worker threads.
pub trait Reporter: Sync {
    /// `done` of `total` items of `step` are finished (0 when it starts).
    fn progress(&self, step: Step, done: usize, total: usize);
    /// A finding, as a line of text (what the command line prints).
    fn note(&self, line: &str);
    /// Whether to stop as soon as possible.
    fn cancelled(&self) -> bool {
        false
    }
}

/// A reporter that ignores everything (tests, quiet use).
pub struct Quiet;

impl Reporter for Quiet {
    fn progress(&self, _: Step, _: usize, _: usize) {}
    fn note(&self, _: &str) {}
}

/// Time left of a step, from how fast it has gone so far.
#[derive(Clone, Copy, Debug)]
pub struct Remaining {
    started: Instant,
}

impl Remaining {
    #[must_use]
    pub fn start() -> Self {
        Self {
            started: Instant::now(),
        }
    }

    /// Since the step started.
    #[must_use]
    pub fn elapsed(&self) -> Duration {
        self.started.elapsed()
    }

    /// Time left for `total - done` items at the rate so far; `None` before the first is done.
    #[must_use]
    pub fn left(&self, done: usize, total: usize) -> Option<Duration> {
        estimate(self.started.elapsed(), done, total)
    }
}

/// Time left after `elapsed` for `done` of `total` items, at the same rate.
#[must_use]
pub fn estimate(elapsed: Duration, done: usize, total: usize) -> Option<Duration> {
    if done == 0 || done > total {
        return None;
    }
    let per = elapsed.as_secs_f64() / done as f64;
    Duration::try_from_secs_f64(per * (total - done) as f64).ok()
}

/// A sequence's frames in a folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frames {
    pub files: Vec<PathBuf>,
    /// JPEG/TIFF/HEIC files left out because a raw of the same name is there (RAW+JPEG).
    pub beside_raws: usize,
}

/// File types treated as frames.
pub const EXTENSIONS: &[&str] = &[
    "arw", "cr2", "cr3", "nef", "nrw", "raf", "orf", "rw2", "pef", "dng", "srw", "3fr", "iiq", "jpg", "jpeg",
    "tif", "tiff", "png", "heic",
];

/// A slow swell (stops away from a smooth course, [`measure::slow_wave`]) that `--verify` names:
/// the synthetic series without one stay under 0.002, the ramp's end in HG reads 0.046.
pub const SLOW_WAVE_SAID: f64 = 0.03;

/// Which sensor dust is removed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Dust {
    #[default]
    Off,
    /// Only what is dust beyond doubt and plain to see in the video ([`lapsewerk_core::dust::Look::clear`]):
    /// the automatic video's choice.
    Clear,
    /// Every spot found.
    All,
}

/// What the movie is and how it is made.
#[derive(Clone, Debug)]
pub struct RenderArgs {
    pub out: PathBuf,
    /// Which photos the frames are made of ([`photos_words`]; empty: not said): a resume with
    /// other photos (test shots left out or taken back) is refused, not mixed.
    pub photos: String,
    /// A lens database's profile evens the vignetting too (`--lens-vignette`; in the fingerprint).
    pub lens_vignette: bool,
    /// The DCP camera profile the frames develop with (`--camera-profile`; in the fingerprint with
    /// its content); `None`: the camera look.
    pub camera_profile: Option<PathBuf>,
    pub video: VideoSettings,
    /// No `--size`: landscape or portrait UHD, following the frames.
    pub auto_size: bool,
    /// Crop position, 0..1 from the left and from the top.
    pub position: (f64, f64),
    /// Stabilize by the exact (sub-pixel) shift, resampled, instead of whole pixels.
    pub subpixel: bool,
    /// Output sharpening of the finished frame at the video's size (0: none; the app takes 0.3).
    pub sharpen: f64,
    /// Output sharpening at the darkest frame when it is to follow the light (`--sharpen-night`):
    /// [`Self::sharpen`] by day, this by night, along the scene's light between. `None`: the same
    /// throughout.
    pub sharpen_night: Option<f64>,
    /// Write a folder of frames (`out` is the folder) instead of a movie.
    pub sequence: bool,
    /// The frames' files: 16-bit TIFF, 10-bit DPX or OpenEXR.
    pub frame_format: lapsewerk_video::frames::FrameFormat,
    /// Keep the frames a stopped sequence render left and go on after them.
    pub resume: bool,
    /// In-between frames along the motion (optical flow) after every frame: 0 none, 1 doubles the
    /// frames (smoother, or twice as slow), up to 3.
    pub tween: usize,
    /// A camera move (crop and zoom changing over the sequence), in place of `position`.
    pub framing: Option<lapsewerk_core::framing::Move>,
    /// Deflicker smoothing in frames (larger: steadier, follows quick real changes less);
    /// `None`: no deflicker, only the exposure steps compensated.
    pub deflicker: Option<f64>,
    pub passes: u32,
    /// Regional deflicker grid.
    pub regional: Option<lapsewerk_core::regional::Grid>,
    /// Fraction of the scene's change of light the video keeps (day to night), `None`: as compensated.
    pub keep_light: Option<f64>,
    /// Keep black black where a frame is shown brighter than it was shot (day to night, the
    /// camera's steps undone): the gain's lift of the darkest parts is taken back.
    pub hold_blacks: bool,
    /// The video's brightness shaped by hand: (frame, stops) points, smooth in between, added
    /// last (after deflicker and day to night).
    pub brightness: Vec<(usize, f64)>,
    /// A dark sequence (a night as shot) lifted to a readable brightness, when no brightness is
    /// drawn by hand: see [`AUTO_FLOOR`].
    pub auto_brightness: bool,
    /// The base look ([`BASE_LOOK`]) on every frame: a sequence whose keyframes nobody edited.
    pub base_look: bool,
    /// With the base look, a livelier one on top: depth and colour by the light of the scene ([`look`]).
    pub lively: bool,
    /// Stabilize (render 4 % larger and move the crop against the shake).
    pub stabilize: bool,
    /// Hold the sun's or the moon's disc still ([`disc`]) at `position` of the video.
    pub hold_disc: bool,
    /// Find and remove sensor dust.
    pub dust: Dust,
    /// Frames blended into each frame (motion blur); 1: none.
    pub blend: usize,
    /// Temporal noise reduction.
    pub denoise: Option<lapsewerk_core::temporal::DenoiseParams>,
    /// With [`Self::denoise`]: the sky averaged along the stars instead of standing still.
    pub denoise_stars: bool,
    /// Night sky: light pollution, star reduction, star trails.
    pub astro: stage::AstroParams,
    /// Light trails and birds taken out of the sky.
    pub transients: lapsewerk_core::transient::TransientParams,
    /// A fade from black at the start and to black at the end of the video.
    pub fade: film::Fade,
    /// Odd frames to replace, gaps to fill.
    pub repair: stage::RepairParams,
    /// Command line: replace the odd frames the analysis finds (fills `repair`).
    pub replace_outliers: bool,
    /// Command line: fill the gaps the analysis finds (fills `repair`).
    pub fill_gaps: bool,
    /// Measure the frames once more with the final corrections, to report the flicker left.
    pub verify: bool,
    pub jobs: usize,
    pub overwrite: bool,
}

/// The photos of a render in words, for its fingerprint: how many, the first and the last.
#[must_use]
pub fn photos_words(files: &[PathBuf]) -> String {
    let name = |p: Option<&PathBuf>| {
        p.and_then(|p| p.file_name())
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
    };
    format!(
        "{}, {} to {}",
        files.len(),
        name(files.first()),
        name(files.last())
    )
}

/// File types that are developed from the sensor data; the others are already developed pictures.
pub const RAW_EXTENSIONS: &[&str] = &[
    "arw", "cr2", "cr3", "nef", "nrw", "raf", "orf", "rw2", "pef", "dng", "srw", "3fr", "iiq",
];

/// The frames of a sequence in `folder`, by file name.
///
/// Hidden files are left out (`._DSC0001.ARW`: macOS keeps a file's extra data so on SD cards and
/// network shares; not a photo). A camera set to RAW+JPEG writes two files a frame: the developed
/// picture beside its raw (same name, another extension) is left out, so every frame is there once
/// and is developed from the raw.
///
/// # Errors
/// When the folder cannot be read or holds no photos.
pub fn frame_files(folder: &Path) -> Result<Frames, String> {
    let entries = std::fs::read_dir(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    let found: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.is_file())
        .collect();
    let (files, beside_raws) = pick_frames(found);
    if files.is_empty() {
        return Err(format!("{}: no photos", folder.display()));
    }
    Ok(Frames { files, beside_raws })
}

/// The frames among `found` (see [`frame_files`]), sorted, and how many developed pictures beside
/// raws were left out.
pub fn pick_frames(found: Vec<PathBuf>) -> (Vec<PathBuf>, usize) {
    let ext = |p: &Path| {
        p.extension()
            .and_then(|e| e.to_str())
            .map(str::to_ascii_lowercase)
    };
    let stem = |p: &Path| p.file_stem().map(|s| s.to_string_lossy().to_lowercase());
    let mut photos: Vec<PathBuf> = found
        .into_iter()
        .filter(|p| {
            p.file_name()
                .is_some_and(|n| !n.to_string_lossy().starts_with('.'))
        })
        .filter(|p| ext(p).is_some_and(|e| EXTENSIONS.contains(&e.as_str())))
        .collect();
    let raw_stems: std::collections::BTreeSet<String> = photos
        .iter()
        .filter(|p| ext(p).is_some_and(|e| RAW_EXTENSIONS.contains(&e.as_str())))
        .filter_map(|p| stem(p))
        .collect();
    let before = photos.len();
    photos.retain(|p| {
        ext(p).is_some_and(|e| RAW_EXTENSIONS.contains(&e.as_str()))
            || stem(p).is_none_or(|s| !raw_stems.contains(&s))
    });
    let beside_raws = before - photos.len();
    photos.sort();
    (photos, beside_raws)
}

/// How a sequence is opened.
#[derive(Clone, Debug)]
pub struct OpenSettings {
    /// Frame whose camera look every frame is developed with; `None`: each frame's own.
    pub look: Option<usize>,
    /// Find and repair hot pixels.
    pub hot_pixels: bool,
    /// A lens database's profile corrects the vignetting too (`--lens-vignette`).
    pub lens_vignette: bool,
    /// Develop every frame with this DCP camera profile (`--camera-profile`) instead of the camera
    /// look; `None`: the camera look (the default).
    pub camera_profile: Option<PathBuf>,
    /// The camera look asked for by name (`--camera-profile camera-look`, over a project's
    /// profile): the log says so instead of "no profile chosen".
    pub camera_look_asked: bool,
    /// How the white balance is smoothed over the frames (`--wb-smooth`), and the video's frame rate
    /// (the smoothing reaches over about two seconds of it).
    pub wb_smooth: (WbSmooth, f64),
}

impl Default for OpenSettings {
    fn default() -> Self {
        Self {
            look: Some(0),
            hot_pixels: true,
            lens_vignette: false,
            camera_profile: None,
            camera_look_asked: false,
            wb_smooth: (WbSmooth::Auto, 25.0),
        }
    }
}

/// Opens `files` as a sequence: one look for every frame, hot pixels repaired, and the plan of every
/// frame's settings from the keyframes.
///
/// # Errors
/// When the files cannot be opened or the keyframes not interpolated.
pub fn open(
    files: &[PathBuf],
    opts: &OpenSettings,
    rep: &dyn Reporter,
) -> Result<(Sequence, DevelopPlan), String> {
    let mut seq = Sequence::open(files).map_err(|e| e.to_string())?;
    seq.set_lens_vignette(opts.lens_vignette);
    seq.set_wb_smooth(opts.wb_smooth.0, opts.wb_smooth.1);
    match &opts.camera_profile {
        Some(path) => {
            let p = seq.use_camera_profile(path).map_err(|e| e.to_string())?;
            let (make, model) = seq.camera();
            rep.note(&format!(
                "colour:        {} ({}){}",
                p.words(),
                p.path.display(),
                if p.fits(&make, &model) {
                    String::new()
                } else {
                    format!(
                        "; made for the {}, not for this camera ({})",
                        p.camera_model,
                        lapsewerk_develop::camera_profile::camera_words(&make, &model)
                    )
                }
            ));
            // After the line naming the profile, which it is about.
            if !lapsewerk_develop::camera_profile::brightness_matched(p.own_tone, &make, &model) {
                rep.note(&format!(
                    "colour:        the profile's brightness is not matched for the {} yet (it has no tone curve of its own, and no exposure offset is measured for this camera): it can look darker than the camera look",
                    lapsewerk_develop::camera_profile::camera_words(&make, &model)
                ));
            }
        }
        None if opts.camera_look_asked => rep.note(
            "colour:        camera look, asked for with --camera-profile camera-look (a profile the project had is left out on purpose)",
        ),
        None => rep.note("colour:        camera look (no DCP camera profile chosen)"),
    }
    if !seq.skipped().is_empty() {
        let names: Vec<String> = seq
            .skipped()
            .iter()
            .take(10)
            .map(|p| {
                p.file_name()
                    .map_or_else(|| p.display().to_string(), |n| n.to_string_lossy().into_owned())
            })
            .collect();
        // Inside the series a gap to fill; at its ends the video is just shorter.
        let inside: usize = seq.skipped_gaps().iter().map(|(_, m)| m).sum();
        let edge = seq.skipped().len().saturating_sub(inside);
        let mut what = Vec::new();
        if inside > 0 {
            what.push(format!(
                "{inside} inside the series: --fill-gaps fills their places"
            ));
        }
        if edge > 0 {
            what.push(format!(
                "{edge} at its start or end: the video is {edge} frame{} shorter",
                if edge == 1 { "" } else { "s" }
            ));
        }
        rep.note(&format!(
            "skipped:       {} unreadable file(s), left out (damaged or cut short): {}{}; {}",
            seq.skipped().len(),
            names.join(", "),
            if seq.skipped().len() > 10 { ", …" } else { "" },
            what.join("; ")
        ));
    }
    if let Some(frame) = opts.look {
        let chosen = seq.use_one_look(frame).map_err(|e| e.to_string())?;
        rep.note(&format!(
            "look:          {}",
            match chosen {
                _ if seq.camera_profile_black_and_white() => {
                    "the profile's black and white for every frame (keyframes add their edits on top)".into()
                }
                _ if seq.camera_profile().is_some_and(|p| p.base.is_some()) => {
                    "the profile's colours for every frame (keyframes add their edits on top)".into()
                }
                _ if seq.camera_profile().is_some() => {
                    "the DCP camera profile's colours for every frame (keyframes add their edits on top)".into()
                }
                OneLook::Fitted(i) => format!(
                    "the camera's colours, fitted on frame {} (from 1), for every frame (keyframes add their edits on top)",
                    i + 1
                ),
                OneLook::TooDark => {
                    "one for every frame: the raws' colour, no camera look fitted (the camera's JPEGs are too dark to fit to)".into()
                }
                OneLook::Unfitted => "one for every frame: the raws' colour, no camera look fitted".into(),
            }
        ));
    } else {
        rep.note("look:          each frame's own");
    }
    // How the lens is corrected (the first frame's: a series has one lens).
    let (lens, how) = seq.lens(0);
    let lens = if lens.is_empty() {
        "unnamed".to_owned()
    } else {
        lens
    };
    rep.note(&format!(
        "lens:          {lens}: {}",
        match how {
            Some(false) => "corrected by the file's own data (distortion as the camera records it)",
            Some(true) if opts.lens_vignette => "corrected by the lens database's profile (distortion and vignetting)",
            Some(true) => "corrected by the lens database's profile (distortion only; --lens-vignette evens the corners too)",
            None => "no correction known (with the lens database, downloaded in the app, many lenses are)",
        }
    ));
    if opts.hot_pixels && !seq.one_size() {
        rep.note(
            "hot pixels:    not repaired: the frames are not all the same size (a crop mode or another camera)",
        );
    } else if opts.hot_pixels {
        let t = Instant::now();
        let picks = hot_pixel_frames(seq.frames(), 12);
        let paths: Vec<&Path> = picks
            .iter()
            .filter_map(|&i| seq.frames().get(i).map(|f| f.path.as_path()))
            .collect();
        let (defects, checked) = lapsewerk_develop::hot_pixels(&paths, HOT_PIXEL_EXCESS);
        rep.note(&format!(
            "hot pixels:    {} found in {checked} raw frames checked, repaired in every frame ({:.1} s)",
            defects.len(),
            t.elapsed().as_secs_f64()
        ));
        seq.repair_samples(defects);
    }
    let plan = seq.plan(Interpolation::Smooth).map_err(|e| e.to_string())?;
    if let Some(line) = white_balance_words(&seq, &plan) {
        rep.note(&line);
    }
    Ok((seq, plan))
}

/// The log's `white balance:` line: what the smoothing did (see [`Sequence::set_wb_smooth`]), or,
/// switched off, that the white balance changes from frame to frame. `None` while it is steady.
#[must_use]
pub fn white_balance_words(seq: &Sequence, plan: &DevelopPlan) -> Option<String> {
    if let Some(w) = plan.wb_smoothed() {
        let unit = if w.kelvin { "mired" } else { "(relative)" };
        let grey = w.grey.map_or_else(String::new, |(a, b)| {
            format!("; a grey would flicker {a:.2} -> {b:.2} delta E from these values alone")
        });
        let anchors = if w.anchors > 0 {
            format!(", {} set by hand kept exactly", w.anchors)
        } else {
            String::new()
        };
        return Some(format!(
            "white balance: its own on each photo and changing from one to the next ({} keyframe(s) \"As Shot\" or \"Auto\"{anchors}): smoothed over about {:.0} s of video ({:.1} photos each side); frame-to-frame jitter {:.2} -> {:.2} {unit} in temperature, {:.2} -> {:.2} in tint{grey}; no photo moved more than {:.0}{} and {:.1} tint (--wb-smooth off keeps each photo's own)",
            w.frames_following,
            lapsewerk_core::whitebalance::WINDOW_SECONDS,
            2.0 * w.sigma,
            w.jitter_before.0,
            w.jitter_after.0,
            w.jitter_before.1,
            w.jitter_after.1,
            w.largest_change.0,
            if w.kelvin { " K" } else { "" },
            w.largest_change.1,
        ));
    }
    // Without sidecars the first photo's white balance develops every frame: said, so a series of
    // a camera on auto white balance is known not to flicker in colour.
    if seq.keyframe_frames().is_empty() {
        return Some(
            "white balance: the first photo's as shot on every frame (no sidecars set one): fixed, nothing to smooth"
                .to_owned(),
        );
    }
    if seq.wb_smooth() != WbSmooth::Off {
        return None;
    }
    let wb: Vec<(f64, f64)> = (0..seq.len())
        .map(|i| {
            let d = plan.settings(i, 0.0);
            (d.wb.temp, d.wb.tint)
        })
        .collect();
    let kelvin = wb.iter().all(|(t, _)| *t > 1000.0);
    let temp: Vec<f64> = wb
        .iter()
        .map(|(t, _)| {
            if kelvin {
                lapsewerk_core::whitebalance::mired(*t)
            } else {
                *t
            }
        })
        .collect();
    let tint: Vec<f64> = wb.iter().map(|(_, g)| *g).collect();
    let (jt, jg) = (
        lapsewerk_core::whitebalance::jitter(&temp),
        lapsewerk_core::whitebalance::jitter(&tint),
    );
    (jt >= lapsewerk_core::whitebalance::STEADY_MIRED || jg >= lapsewerk_core::whitebalance::STEADY_TINT).then(|| {
        format!(
            "white balance: changes from photo to photo (frame-to-frame jitter {jt:.2} {} in temperature, {jg:.2} in tint): not smoothed (--wb-smooth off), the video can flicker in colour",
            if kelvin { "mired" } else { "(relative)" }
        )
    })
}

/// How frames are measured.
#[derive(Clone, Copy, Debug)]
pub struct MeasureSettings {
    /// Long edge of the measuring renders (pixels).
    pub edge: usize,
    /// Frames measured at a time.
    pub jobs: usize,
    /// Measure brightness only in this area (`--reference`).
    pub reference: Option<Rect>,
    /// Keep thumbs to measure camera shake.
    pub stabilize: bool,
    /// Look for the sun's or the moon's disc.
    pub hold_disc: bool,
    /// Look for sensor dust plain to see while it is not to be removed, to say so ([`Corrected::dust_seen`]):
    /// the app does, so a spot the user has not noticed is pointed out.
    pub dust_hint: bool,
}

impl MeasureSettings {
    #[must_use]
    pub fn pass(&self) -> PassConfig {
        PassConfig {
            edge: self.edge,
            jobs: self.jobs,
        }
    }
}

impl Default for MeasureSettings {
    fn default() -> Self {
        let cores = std::thread::available_parallelism().map_or(2, std::num::NonZero::get);
        Self {
            edge: 768,
            // A measuring job holds one decoded raw at a time; four keep 16 GB machines comfortable.
            jobs: (cores / 2).clamp(1, 4),
            reference: None,
            stabilize: false,
            hold_disc: false,
            dust_hint: false,
        }
    }
}

/// The sequence measured as shot, the camera's exposure steps checked against the sensor, the
/// flicker that is left.
pub struct Analysis {
    pub exif_ramp: Vec<f64>,
    /// Compensation of the camera's steps that really happened, per frame (stops).
    pub ramp: Vec<f64>,
    pub checks: Vec<StepCheck>,
    pub as_shot: Pass,
    /// As shot plus `ramp`: the brightness the sequence has once the camera's steps are undone.
    pub compensated: Vec<Option<f64>>,
    /// Deflicker corrections on top of `ramp`.
    pub corrections: Vec<f64>,
    /// Stabilization: per-frame correction in thumb pixels, when asked for.
    pub motion: Option<Vec<(f64, f64)>>,
    /// The sun's or the moon's way through the photos, when asked for.
    pub disc: Option<disc::DiscPath>,
    /// The scene's brightness at constant exposure, smoothed (stops).
    pub scene: Vec<f64>,
    /// The video's brightness trend after ramp compensation, smoothed (stops).
    pub video_trend: Vec<f64>,
    /// How much brighter the keyframes' own settings make each frame (stops, against the first
    /// keyframe's settings; between keyframes interpolated): an exposure, a mask or a curve set
    /// on purpose. Taken out before deflickering, so the deflicker never undoes it.
    pub edits: Vec<f64>,
}

/// Measures every frame as shot and works out the camera's exposure steps, the flicker and the
/// scene's change of light.
///
/// # Errors
/// When a render job cannot be made, or [`CANCELLED`].
pub fn analyse(
    seq: &mut Sequence,
    plan: &DevelopPlan,
    opts: &MeasureSettings,
    rep: &dyn Reporter,
) -> Result<Analysis, String> {
    analyse_reusing(seq, plan, opts, rep, None)
}

/// Each frame's measuring offset (stops): the camera's steps evened out locally, less the room a
/// bright keyframe look needs. See [`analyse`].
pub(crate) fn measuring_offsets(seq: &Sequence, plan: &DevelopPlan) -> Vec<f64> {
    let n = seq.len();
    let exposures: Vec<_> = seq.frames().iter().map(|f| f.exposure).collect();
    let exif_ramp =
        exposure::ramp_compensation(&exposures, 0, StepGrid::Thirds).unwrap_or_else(|| vec![0.0; n]);
    let brightest = plan
        .keyframes()
        .iter()
        .map(|&k| plan.settings(k, 0.0).light.exposure)
        .filter(|e| e.is_finite())
        .fold(0.0_f64, f64::max);
    let headroom = measure_headroom(brightest);
    local_steps(&exif_ramp).iter().map(|o| o - headroom).collect()
}

/// [`measuring_offsets`] without the headroom all frames share: what tells one frame's measuring
/// from another's. Measurements are kept with their offset taken off, so a brighter keyframe that
/// only adds headroom for all leaves the others' measurements as they are.
pub(crate) fn measuring_steps(seq: &Sequence) -> Vec<f64> {
    let n = seq.len();
    let exposures: Vec<_> = seq.frames().iter().map(|f| f.exposure).collect();
    let exif_ramp =
        exposure::ramp_compensation(&exposures, 0, StepGrid::Thirds).unwrap_or_else(|| vec![0.0; n]);
    local_steps(&exif_ramp)
}

/// [`analyse`], keeping what `kept` (an earlier analysis's frames as shot) measured of the frames
/// not marked to be measured again.
pub(crate) fn analyse_reusing(
    seq: &mut Sequence,
    plan: &DevelopPlan,
    opts: &MeasureSettings,
    rep: &dyn Reporter,
    kept: Option<(&measure::Pass, &[bool])>,
) -> Result<Analysis, String> {
    let n = seq.len();
    let exposures: Vec<_> = seq.frames().iter().map(|f| f.exposure).collect();
    let exif_ramp =
        exposure::ramp_compensation(&exposures, 0, StepGrid::Thirds).unwrap_or_else(|| vec![0.0; n]);
    let steps = exposure::exposure_steps(&exif_ramp, 0.1);
    note_exif_steps(seq, rep);

    // The sun or the moon held still: its own brightness counts, not that of the (black) sky around it.
    let mut disc = if opts.hold_disc {
        Some(disc::find(seq, plan, opts.jobs, rep)?)
    } else {
        None
    };
    let mut spots = disc
        .as_ref()
        .filter(|d| !d.middle.is_empty() && opts.reference.is_none())
        .map(disc::DiscPath::all_spots);

    // Measure every frame as shot (keyframes, no offset): the camera exposed each frame usable,
    // whereas adding a ramp of many stops would clip whole frames. The ramp compensation is then
    // added in stops. The raw sensor brightness decides which EXIF steps really happened.
    let extras = measure::Extras {
        raw: true,
        thumbs: opts.stabilize,
        reference: opts.reference,
        // Without exposure data: tiles tell the camera's steps from changes of the light.
        grid: if exposures.iter().all(Option::is_none) {
            lapsewerk_core::regional::Grid::new(4, 3)
        } else {
            None
        },
        ..Default::default()
    };
    // The camera's steps, evened out locally: each frame is measured about as bright as its
    // neighbours (a few stops of the ramp would clip whole frames; a frame just past a step of
    // two stops, measured as shot under a bright look, burnt out and read darker than it is, and
    // the deflicker brightened it by a stop and more). What was added is taken off again.
    // And a stop and a half darker than shot: a bright or cool keyframe look burns out less while
    // measuring (a burnt-out frame no longer moves with its exposure, and taking the added
    // exposure off again then went wrong by a quarter stop).
    // As much room as the brightest keyframe look needs (a stop over its added exposure), at least
    // 1.5 stops: more than needed costs precision in the darkest frames. Up to 8 stops: a night
    // pushed by +6 in another raw editor still measures without a wave (with a cap of 4 it pumped by a stop).
    let local = measuring_offsets(seq, plan);
    // Kept frames as they were measured (their offset back on; it is the same, or they would be
    // measured again).
    let kept_raw = kept.map(|(k, again)| {
        let mut k = k.clone();
        for (s, o) in k.stops.iter_mut().zip(&local) {
            *s = s.map(|v| v + o);
        }
        for (s, o) in k.perceived.iter_mut().zip(&local) {
            *s = s.map(|v| v + o);
        }
        for (tiles, o) in k.tiles.iter_mut().zip(&local) {
            for t in tiles.iter_mut() {
                *t = t.map(|v| v + o);
            }
        }
        (k, again)
    });
    let extras = measure::Extras {
        kept: kept_raw.as_ref().map(|(k, again)| (k, *again)),
        ..extras
    };
    let mut as_shot = None;
    if let Some(at) = &spots {
        let by_disc = measure::Extras {
            disc: Some(at),
            raw: false,
            grid: None,
            ..extras
        };
        let p = measure::pass(seq, plan, &local, opts.pass(), by_disc, Step::Measure, rep)?;
        let (seen, read) = (at.iter().flatten().count(), p.stops.iter().flatten().count());
        if p.burnt.len() * 2 <= read && read * 2 > seen {
            rep.note(&format!(
                "hold disc:     its own brightness is evened, not the whole picture's{}",
                if p.burnt.is_empty() {
                    String::new()
                } else {
                    format!(
                        "; burnt out in {} (white: nothing to win back, it can still look brighter there)",
                        frames_said(&p.burnt)
                    )
                }
            ));
            as_shot = Some(p);
        } else if p.burnt.len() * 2 > read {
            rep.note(&format!(
                "warning:       the disc is burnt out in {} of {read} frames: its brightness cannot be told, the whole picture's is evened",
                p.burnt.len()
            ));
        }
    }
    if as_shot.is_none() {
        spots = None;
    }
    if let Some(d) = &mut disc {
        d.by_light = spots.is_some();
    }
    let mut as_shot = match as_shot {
        Some(p) => p,
        None => measure::pass(seq, plan, &local, opts.pass(), extras, Step::Measure, rep)?,
    };
    for (s, o) in as_shot.stops.iter_mut().zip(&local) {
        *s = s.map(|v| v - o);
    }
    for (s, o) in as_shot.perceived.iter_mut().zip(&local) {
        *s = s.map(|v| v - o);
    }
    for (tiles, o) in as_shot.tiles.iter_mut().zip(&local) {
        for t in tiles.iter_mut() {
            *t = t.map(|v| v - o);
        }
    }
    let motion = if extras.thumbs {
        let thumbs = std::mem::take(&mut as_shot.thumbs);
        Some(stabilization(&thumbs, rep))
    } else {
        None
    };
    let (mut ramp, mut checks) = if spots.is_some() {
        // The camera's steps are in the disc's brightness, whatever the photos say of them.
        (vec![0.0; n], Vec::new())
    } else {
        exposure::verified_compensation(n, &steps, &as_shot.raw, 10, 0.1)
    };
    let edits = measure::keyframe_edits(
        seq,
        plan,
        &as_shot.stops,
        &local,
        opts.pass(),
        opts.reference,
        spots.as_deref(),
    )?;
    if let Some(d) = disc.as_ref().filter(|d| d.by_light) {
        let exposed: Vec<f64> = exif_ramp.iter().map(|r| -r).collect();
        let known = exposures.iter().any(Option::is_some);
        d.fill_unseen(&mut as_shot.stops, known.then_some(&exposed));
        d.level(&mut as_shot.stops);
        d.level(&mut as_shot.perceived);
    }
    note_keyframe_brightness(&edits, rep);
    // What the light did, without what the keyframes do on purpose.
    let unedited: Vec<Option<f64>> = as_shot
        .stops
        .iter()
        .zip(&edits)
        .map(|(m, e)| m.map(|m| m - e))
        .collect();
    // No exposure data at all (exported JPEGs): the camera's larger steps (an aperture or ISO
    // change of half a stop and more) are found in the pictures and undone like EXIF steps; the
    // deflicker takes care of smaller ones.
    let mut scene_ramp = exif_ramp.clone();
    if exposures.iter().all(Option::is_none) && spots.is_none() {
        let seen = exposure::visible_steps(&unedited, &as_shot.tiles, 0.5);
        if !seen.is_empty() {
            let c = exposure::compensation_of(n, &seen);
            for ((r, s), c) in ramp.iter_mut().zip(scene_ramp.iter_mut()).zip(&c) {
                *r += c;
                *s += c;
            }
            checks.extend(seen.iter().map(|s| exposure::StepCheck {
                frame: s.frame,
                reported: 0.0,
                measured: Some(s.stops),
                used: s.stops,
            }));
            rep.note(&format!(
                "exposure steps: {} seen in the pictures (no EXIF data), at frame(s) {:?} (from 1): {}",
                seen.len(),
                seen.iter().map(|s| s.frame + 1).collect::<Vec<_>>(),
                seen.iter()
                    .map(|s| format!("{:+.2}", s.stops))
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
    }
    // The scene's own change of light (as if exposed the same throughout).
    let scene = lapsewerk_core::daynight::scene_brightness(&unedited, &scene_ramp);
    // The camera's steps are undone towards the frame where the scene is brightest (the day): a
    // sunset's first frame, a sunrise's last. Undone towards the first frame, a sunrise's day came
    // out the sum of all its steps brighter than shot: white.
    if let Some(anchor) = scene
        .iter()
        .enumerate()
        .filter(|(_, v)| v.is_finite())
        .max_by(|a, b| a.1.total_cmp(b.1))
        .map(|(i, _)| i)
        && let Some(&shift) = ramp.get(anchor)
        && shift != 0.0
    {
        for r in &mut ramp {
            *r -= shift;
        }
    }
    let compensated: Vec<Option<f64>> = unedited
        .iter()
        .zip(&ramp)
        .map(|(m, r)| m.map(|m| m + r))
        .collect();
    let corrections = deflicker::corrections(&compensated, &deflicker_for(disc.as_ref(), None));
    // The video's trend.
    let compensated_values: Vec<f64> = compensated.iter().map(|v| v.unwrap_or(f64::NAN)).collect();
    let video_trend = lapsewerk_core::smooth::robust_local_linear(
        &compensated_values,
        lapsewerk_core::daynight::SCENE_SMOOTHING,
        2,
    );
    let a = Analysis {
        scene,
        video_trend,
        exif_ramp,
        ramp,
        checks,
        as_shot,
        compensated,
        corrections,
        motion,
        disc,
        edits,
    };
    use_steady_hs_ranges(seq, plan, &a, rep);
    Ok(a)
}

/// Gives every frame of `seq` the tonal range its Highlights work in, evened over time from what the
/// analysis measured ([`lapsewerk_develop::steady_hs_ranges`]), and says so when a keyframe uses
/// Highlights (else the ranges change nothing).
pub(crate) fn use_steady_hs_ranges(seq: &mut Sequence, plan: &DevelopPlan, a: &Analysis, rep: &dyn Reporter) {
    let measured = &a.as_shot.ranges;
    if measured.len() != seq.len() {
        seq.use_hs_ranges(Vec::new());
        return;
    }
    let steady = lapsewerk_develop::steady_hs_ranges(measured, plan.keyframes());
    let used = plan
        .keyframes()
        .iter()
        .any(|&k| lapsewerk_develop::highlights_use_range(&plan.settings(k, 0.0)));
    if used {
        // how much the range's width moves from frame to frame (median), measured and evened
        let moves = |v: &[Option<lapsewerk_develop::FrameRange>]| {
            let mut d: Vec<f64> = v
                .windows(2)
                .filter_map(|w| match w {
                    [Some(a), Some(b)] => Some(f64::from(((b.hi - b.lo) - (a.hi - a.lo)).abs())),
                    _ => None,
                })
                .collect();
            d.sort_by(f64::total_cmp);
            d.get(d.len() / 2).copied().unwrap_or(0.0)
        };
        rep.note(&format!(
            "highlights:    in each frame's tonal range evened over {} frames (its width moves {:.3} stops a frame, evened {:.4}); keyframes keep their own",
            lapsewerk_develop::HS_RANGE_FRAMES,
            moves(measured),
            moves(&steady)
        ));
    }
    seq.use_hs_ranges(steady);
}

/// Deflicker parameters for a smoothing of `smoothing` frames (1..60; `None`: the default).
#[must_use]
pub fn deflicker_params(smoothing: Option<f64>) -> DeflickerParams {
    let d = DeflickerParams::default();
    DeflickerParams {
        smoothing_frames: smoothing
            .filter(|s| s.is_finite())
            .map_or(d.smoothing_frames, |s| s.clamp(1.0, 60.0)),
        ..d
    }
}

/// [`deflicker_params`]; for the brightness of a held disc with more room: an eclipse is exposed over
/// many stops.
fn deflicker_for(disc: Option<&disc::DiscPath>, smoothing: Option<f64>) -> DeflickerParams {
    let p = deflicker_params(smoothing);
    if disc.is_some_and(|d| d.by_light) {
        DeflickerParams {
            max_correction_stops: 4.0,
            ..p
        }
    } else {
        p
    }
}

/// Smoothing of the camera path for stabilization, in frames (Gaussian sigma): shake faster than
/// this goes, slower motion (a slider, a pan, a slowly settling tripod) stays.
const STABILIZE_FRAMES: f64 = 12.0;

/// Shifts between consecutive thumbs (on all cores), and the per-frame corrections they give.
fn stabilization(thumbs: &[Option<lapsewerk_core::stabilize::Thumb>], rep: &dyn Reporter) -> Vec<(f64, f64)> {
    use lapsewerk_core::stabilize;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};
    let t = Instant::now();
    let pairs = thumbs.len().saturating_sub(1);
    let steps: Vec<Mutex<Option<(f64, f64)>>> = (0..pairs).map(|_| Mutex::new(None)).collect();
    let next = AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(4, std::num::NonZero::get);
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    if i >= pairs {
                        break;
                    }
                    let (Some(Some(a)), Some(Some(b))) = (thumbs.get(i), thumbs.get(i + 1)) else {
                        continue;
                    };
                    // A weak peak: the frames do not agree on any motion (a flash, fog): count none.
                    // A step counts when the match is clear and the move plausible for shake on a
                    // tripod (under 2 % of the picture from one frame to the next): a structureless
                    // sky, a flash or something big moving through otherwise reads as tens of pixels.
                    let most = stabilize::SIZE as f64 * 0.02;
                    let step = stabilize::shift(a, b)
                        .filter(|s| s.2 >= 0.1 && s.0.hypot(s.1) <= most)
                        .map(|s| (s.0, s.1));
                    if let (Some(slot), Some(step)) = (steps.get(i), step)
                        && let Ok(mut slot) = slot.lock()
                    {
                        *slot = Some(step);
                    }
                }
            });
        }
    });
    let steps: Vec<Option<(f64, f64)>> = steps.into_iter().map(|m| m.into_inner().ok().flatten()).collect();
    let c = stabilize::corrections(&steps, STABILIZE_FRAMES);
    let rms = (c.iter().map(|(x, y)| x * x + y * y).sum::<f64>() / c.len().max(1) as f64).sqrt();
    let largest = c.iter().map(|(x, y)| x.hypot(*y)).fold(0.0, f64::max);
    // The frame is rendered 4 % larger: 2 % each side is all the crop can move. More than that is
    // seldom shake (a flash, something big moving through, a bumped tripod): held to the room and
    // said so.
    let room = stabilize::SIZE as f64 * 0.02;
    let held = c.iter().filter(|(x, y)| x.abs() > room || y.abs() > room).count();
    let c: Vec<(f64, f64)> = c
        .into_iter()
        .map(|(x, y)| (x.clamp(-room, room), y.clamp(-room, room)))
        .collect();
    if held > 0 {
        rep.note(&format!(
            "warning:       {held} frame(s) would need a larger correction than the 4 % margin allows (a flash, something big moving through, a bumped tripod?): held to the margin"
        ));
    }
    rep.note(&format!(
        "stabilize:     shake {rms:.2} px RMS, largest correction {largest:.2} px (of {} measured); {} of {pairs} steps measured ({:.1} s)",
        stabilize::SIZE,
        steps.iter().flatten().count(),
        t.elapsed().as_secs_f64()
    ));
    c
}

impl Analysis {
    /// Exposure offsets of the camera's steps undone and the flicker taken out (before the check
    /// pass and day-to-night).
    #[must_use]
    pub fn offsets(&self) -> Vec<f64> {
        self.ramp
            .iter()
            .zip(&self.corrections)
            .map(|(r, c)| r + c)
            .collect()
    }

    /// [`Self::offsets`] with the deflicker smoothing `smoothing` (frames), or none.
    #[must_use]
    pub fn offsets_with(&self, smoothing: Option<f64>) -> Vec<f64> {
        match smoothing {
            None => self.ramp.clone(),
            Some(s) if (s - DeflickerParams::default().smoothing_frames).abs() < 1e-9 => self.offsets(),
            Some(s) => {
                let c =
                    deflicker::corrections(&self.compensated, &deflicker_for(self.disc.as_ref(), Some(s)));
                self.ramp.iter().zip(&c).map(|(r, c)| r + c).collect()
            }
        }
    }

    /// The offsets the video will have before the check pass: [`Self::offsets_with`] plus the
    /// day-to-night brightness of `keep` (as [`correct`] adds it). What the curves show until the
    /// corrections are worked out.
    #[must_use]
    pub fn planned_offsets(
        &self,
        smoothing: Option<f64>,
        keep: Option<f64>,
        shape: &[(usize, f64)],
    ) -> Vec<f64> {
        let mut o = self.offsets_with(smoothing);
        for (o, s) in o
            .iter_mut()
            .zip(lapsewerk_core::daynight::shaped(shape, self.ramp.len()))
        {
            *o += s;
        }
        if let Some(keep) = keep {
            let base = self.offsets_with(smoothing);
            let trend = self.trend_after(&base, smoothing);
            let (extra, _) = lapsewerk_core::daynight::brightness_offsets(&trend, &self.scene, keep);
            for (o, e) in o.iter_mut().zip(&extra) {
                *o += e;
            }
        } else {
            // As the render does without --keep-light: the camera's smoothed course kept.
            for (o, t) in o.iter_mut().zip(self.ramp_trend()) {
                *o -= t;
            }
        }
        o
    }

    /// The video's brightness trend once `offsets` (ramp and deflicker) are applied, followed as
    /// closely as the deflicker follows it (a robust fit over a few frames, so a flash or a
    /// failed measurement does not count): what the day-to-night brightness works against. The
    /// wider [`Self::video_trend`] rounds a steep ramp's knees, and the difference came out as a
    /// dip and a bump of a quarter stop at each knee. Without a deflicker: [`Self::video_trend`].
    #[must_use]
    pub fn trend_after(&self, offsets: &[f64], smoothing: Option<f64>) -> Vec<f64> {
        let Some(s) = smoothing else {
            return self.video_trend.clone();
        };
        let shown: Vec<f64> = self
            .as_shot
            .stops
            .iter()
            .zip(&self.edits)
            .zip(offsets)
            .map(|((m, e), o)| m.map_or(f64::NAN, |m| m - e + o))
            .collect();
        // Narrow (a quarter of the smoothing, at least 2 frames): a steep ramp's knee bends faster
        // than a wide local line follows (it cut the corner by a fifth of a stop, which came out as
        // a bump before the drop); what is left after the deflicker is followed too, so the video
        // keeps to the day-to-night share more closely. The bisquare still drops a flash.
        let fit = lapsewerk_core::smooth::robust_local_linear(&shown, (s / 4.0).max(2.0), 2);
        fit.iter()
            .zip(&self.video_trend)
            .map(|(f, v)| if f.is_finite() { *f } else { *v })
            .collect()
    }

    /// The scene's and the video's change of light, in stops.
    #[must_use]
    pub fn light_ranges(&self) -> (f64, f64) {
        let ramp = self.ramp_trend();
        let exposed: Vec<f64> = self.video_trend.iter().zip(&ramp).map(|(v, r)| v - r).collect();
        (range(&self.scene), range(&exposed))
    }

    /// The camera's exposure steps as undone, smoothed (stops): how the pictures followed the
    /// light. Where they show the steps (a camera without smoothing, as in exported JPEGs), undoing
    /// them leaves the scene's whole change; without `--keep-light` ("as bright as the camera
    /// exposed") this is added back, so only the jumps go (a holy grail went black otherwise).
    #[must_use]
    pub fn ramp_trend(&self) -> Vec<f64> {
        if self.ramp.iter().all(|r| r.abs() < 1e-9) {
            return vec![0.0; self.ramp.len()];
        }
        lapsewerk_core::smooth::robust_local_linear(&self.ramp, lapsewerk_core::daynight::SCENE_SMOOTHING, 2)
    }

    /// Whether this is a day-to-night (or night-to-day) series, where keeping a share of the
    /// change of light is recommended: the light changes by more than 1.5 stops and the camera
    /// followed it by 3 stops or more, or it changes by more than 4 stops. A moonrise (over a
    /// fixed camera, or a bramper's few steps) is no such series: its change of light is the
    /// picture.
    #[must_use]
    pub fn day_to_night(&self) -> bool {
        let scene = range(&self.scene);
        scene > 4.0 || (scene > 1.5 && range(&self.ramp) >= 3.0)
    }

    /// Frames worth editing as keyframes: more where the scene's light changes.
    #[must_use]
    pub fn suggested_keyframes(&self) -> Vec<usize> {
        let count = ((range(&self.scene) / 1.5).ceil() as usize + 2).clamp(2, 8);
        lapsewerk_core::daynight::suggest_keyframes(&self.scene, count)
    }
}

/// The span of the finite values (max − min).
#[must_use]
pub fn range(v: &[f64]) -> f64 {
    let finite = v.iter().copied().filter(|x| x.is_finite());
    finite.clone().fold(f64::MIN, f64::max) - finite.fold(f64::MAX, f64::min)
}

/// Everything worked out for the movie.
#[derive(Clone)]
pub struct Corrected {
    /// Exposure offsets per frame (stops): steps, flicker, check pass, day to night.
    pub offsets: Vec<f64>,
    /// How much brighter each frame is shown than shot, smoothed over ±12 frames (stops): the
    /// camera's exposure steps make `offsets` a staircase, and the blacks held against it would
    /// jump at every step. The shape drawn by hand is not in it: a brightening asked for is left
    /// alone. What holding the blacks works with.
    pub brightening: Vec<f64>,
    /// The check pass and the corrections it added.
    pub second: Option<(Pass, Vec<f64>)>,
    /// Regional corrections per frame and tile.
    pub regional: Option<Vec<Vec<f64>>>,
    /// Brightness of the finished corrections (`verify`).
    pub verified: Option<Vec<Option<f64>>>,
    /// The same as seen (perceived brightness, what `verify` reports): what the app says.
    pub verified_seen: Option<Vec<Option<f64>>>,
    /// Sensor dust to remove.
    pub dust: Option<lapsewerk_core::dust::DustMap>,
    /// Dust spots plain to see found while their removal is off ([`MeasureSettings::dust_hint`]); `Some(0)`:
    /// looked for, none; `None`: not looked for.
    pub dust_seen: Option<usize>,
    /// The lively look of every frame ([`RenderArgs::lively`]).
    pub lively: Option<std::sync::Arc<look::Lively>>,
    /// With a sky mask: the parts of the series in which the camera moves (first and last frame, from 0), where
    /// each frame's sky is found in it alone and the mask should be looked at. Empty: still, or no sky mask.
    pub sky_moving: Vec<(usize, usize)>,
    /// The size the frames render at (aspect ratio) and the video settings, its orientation fitted.
    pub size: (usize, usize),
    pub render: RenderArgs,
}

/// Frames the hand-drawn shape's effect is measured at (at most).
const SHAPE_SAMPLES: usize = 12;

/// The least the hand-drawn shape is taken to act by: where it acts by less, the highlights are at
/// white, and a larger change would burn them out further rather than show.
const SHAPE_LEAST_GAIN: f64 = 0.7;

/// How strongly the hand-drawn `shape` acts on the finished look, frame by frame (1: fully):
/// measured at up to [`SHAPE_SAMPLES`] frames where it moves the brightness by more than 0.05
/// stops, each rendered as the export renders it, with and without it (light averaged linearly,
/// highlights at white included), interpolated between them and held beyond; at least [`SHAPE_LEAST_GAIN`]
/// (a measurement outside 0.2..1.5 is no tone curve at work and left out). `None` when nowhere to
/// measure, with how many frames it was measured at otherwise.
///
/// # Errors
/// When a render job cannot be made.
fn shape_gains(
    seq: &mut Sequence,
    plan: &DevelopPlan,
    base: &[f64],
    shape: &[f64],
    cfg: measure::PassConfig,
    rep: &dyn Reporter,
) -> Result<Option<(Vec<f64>, usize)>, String> {
    let n = base.len().min(shape.len());
    let acting: Vec<usize> = (0..n)
        .filter(|&i| shape.get(i).is_some_and(|s| s.abs() > 0.05))
        .collect();
    if acting.is_empty() {
        return Ok(None);
    }
    let step = acting.len().div_ceil(SHAPE_SAMPLES).max(1);
    let picked: Vec<usize> = acting.iter().copied().step_by(step).collect();
    // Each picked frame as the export renders it (16-bit display output), with and without the
    // shape: its brightness as the delivery has it, light averaged linearly with white as the most.
    let shown = |seq: &mut Sequence, i: usize, offset: f64| shown_stops(seq, plan, i, offset, cfg, rep);
    let mut points: Vec<(usize, f64)> = Vec::with_capacity(picked.len());
    for (k, &i) in picked.iter().enumerate() {
        rep.progress(Step::Verify, k, picked.len());
        let (Some(&b), Some(&s)) = (base.get(i), shape.get(i)) else {
            continue;
        };
        let (Some(plain), Some(with)) = (shown(seq, i, b)?, shown(seq, i, b + s)?) else {
            continue;
        };
        let g = (with - plain) / s;
        // Below 0.7 the highlights are at white: more would only burn them out further.
        if g.is_finite() && (0.2..=1.5).contains(&g) {
            points.push((i, g.max(SHAPE_LEAST_GAIN)));
        }
    }
    rep.progress(Step::Verify, picked.len(), picked.len());
    Ok(gains_between(&points, n).map(|g| (g, points.len())))
}

/// The look a sequence nobody edited gets (`--base-look`), on top of its keyframes: LightCraft's
/// Auto recipe (calibrated on the Auto of common raw editors) with the shadows opened further and less contrast
/// and vibrance, fitted to the author's film from their earlier time-lapse workflow of a city day to night (untouched Lapsewerk:
/// ground 1.9 stops darker; with this and the day lift 0.2). Exposure is not part of it:
/// `--auto-brightness` sets how bright. No contrast and no vibrance, not the +40/+15 the fit gave:
/// LightCraft's contrast and vibrance act on each channel, and a deep blue night sky shown brighter
/// (day to night, lifted) lost its red channel to 0 (the city series as the app renders it, upright, frame
/// 300: 58 % of the sky at contrast 25, 14 % at 10, 65 % at 10 with a lens profile's vignetting;
/// none without either). Testers also found the sky more saturated than the earlier workflow
/// (0.82 against 0.49) and the shadows darker: both go the right way without them.
pub const BASE_LOOK: [(&str, f64); 2] = [("light.highlights", -66.0), ("light.shadows", 80.0)];

/// `plan` with the base look when `on`.
#[must_use]
pub fn with_base_look(plan: &DevelopPlan, on: bool) -> std::borrow::Cow<'_, DevelopPlan> {
    if on {
        std::borrow::Cow::Owned(plan.clone().with_look(&BASE_LOOK))
    } else {
        std::borrow::Cow::Borrowed(plan)
    }
}

/// Turns the video upright for upright frames when its size follows the photos (`auto_size`, the
/// app's presets, `--fit-orientation`): a size given upright already stays as it is.
pub fn upright(r: &mut RenderArgs, frames: (usize, usize)) {
    if r.auto_size && frames.1 > frames.0 && r.video.width > r.video.height {
        std::mem::swap(&mut r.video.width, &mut r.video.height);
    }
}

/// Says so when upright frames become a landscape video: how much of their height is left, and how
/// to keep them whole (a landscape photo in an upright video is chosen so: the app's upright preset).
fn note_orientation(r: &RenderArgs, frames: (usize, usize), rep: &dyn Reporter) {
    let (fw, fh) = (frames.0 as f64, frames.1.max(1) as f64);
    let (vw, vh) = (r.video.width as f64, r.video.height.max(1) as f64);
    if r.framing.is_none() && fh > fw && vw > vh {
        rep.note(&format!(
            "orientation:   the photos are upright, the video is not: it shows {:.0} % of their height (--fit-orientation turns the video upright)",
            ((fw / fh) / (vw / vh)).min(1.0) * 100.0
        ));
    }
}

/// `plan` as a video of `video` (width, height) shows it: with the base look when `look`, and a
/// cropped sequence framed as established time-lapse tools frame it (every frame's crop cut to the video's shape
/// about its centre, [`DevelopPlan::with_crop_fit`]).
#[must_use]
pub fn framed_plan(seq: &Sequence, plan: &DevelopPlan, look: bool, video: (usize, usize)) -> DevelopPlan {
    let looked = with_base_look(plan, look).into_owned();
    match seq.source_size(0) {
        Some(photo) if video.0 > 0 && video.1 > 0 => {
            looked.with_crop_fit(video.0 as f64 / video.1 as f64, photo)
        }
        _ => looked,
    }
}

/// `plan` as the outputs of `c` show it: [`framed_plan`] with `c`'s lively look.
#[must_use]
pub fn looked_plan(seq: &Sequence, plan: &DevelopPlan, c: &Corrected) -> DevelopPlan {
    let r = &c.render;
    let framed = framed_plan(seq, plan, r.base_look, (r.video.width, r.video.height));
    match &c.lively {
        Some(l) => l.on(framed),
        None => framed,
    }
}

/// The size of frame `frame` as `plan` develops it, before any video framing: the photo turned
/// as shot and cut to its crop. Known before the analysis (from the catalog), so that the
/// previews of an upright cropped series are framed upright from the start.
#[must_use]
pub fn developed_size(seq: &Sequence, plan: &DevelopPlan, frame: usize) -> Option<(usize, usize)> {
    let (pw, ph) = seq.source_size(frame)?;
    let d = plan.settings(frame, 0.0);
    let (w, h) = if d.orientation.swaps_axes() {
        (ph, pw)
    } else {
        (pw, ph)
    };
    let r = d.crop.geometry.rect_px(w as f64, h as f64);
    let (rw, rh) = (r.width().round(), r.height().round());
    (rw >= 1.0 && rh >= 1.0).then_some((rw as usize, rh as usize))
}

/// The size frames of `measured` (as the analysis rendered them) have with `plan`'s crop: the
/// same width, the height of the video's shape when [`framed_plan`] cut them to it.
fn fitted_size(seq: &Sequence, plan: &DevelopPlan, measured: (usize, usize)) -> (usize, usize) {
    let Some(&first) = plan.keyframes().first() else {
        return measured;
    };
    let (Some((pw, ph)), Ok(own)) = (seq.source_size(first), seq.settings(first)) else {
        return measured;
    };
    let d = plan.settings(first, 0.0);
    let turned = |s: &lapsewerk_develop::DevelopSettings| {
        let (w, h) = if s.orientation.swaps_axes() {
            (ph, pw)
        } else {
            (pw, ph)
        };
        let r = s.crop.geometry.rect_px(w as f64, h as f64);
        r.width() / r.height()
    };
    // The analysis rendered the keyframe's own crop: only when the plan's is another shape.
    let (was, now) = (turned(&own), turned(&d));
    if !(was.is_finite() && now.is_finite() && now > 0.0) || (was / now - 1.0).abs() < 1e-3 {
        return measured;
    }
    (measured.0, ((measured.0 as f64 / now).round() as usize).max(1))
}

/// The brightness `--auto-brightness` lifts a dark sequence to (log2 of the linear mean of the
/// finished frames, white = 0). A starry night is mostly sky, so this is the sky's background: at
/// -6.2 about 30 of 255, dark as a night sky is (an astrophotographer's 25-35; -4.75, from a night
/// the author edited in another raw editor, showed it grey at 52). The same night as shot: -8.1 (11 of 255; the
/// camera's own JPEG 7). A sequence at least this bright is left alone; nothing is made darker.
pub const AUTO_FLOOR: f64 = -6.2;

/// Where a sequence's brightest frames start to count as day for the day lift ([`DAY_FROM`]).
const DAY_FADE_FROM: f64 = -4.75;

/// The most `--auto-brightness` lifts (stops).
const AUTO_MOST: f64 = 4.0;

/// Frames `--auto-brightness` measures, spread over the sequence.
const AUTO_SAMPLES: usize = 7;

/// How far to lift a dark sequence (stops), the median it measured and whether the day rule
/// lifted it (its brightest frames a day shown too dark; else the night rule), when its median frame
/// (rendered as the export renders it, at `base` offsets) is darker than [`AUTO_FLOOR`];
/// `None` when it is bright enough.
///
/// # Errors
/// When a render job cannot be made.
fn auto_lift(
    seq: &mut Sequence,
    plan: &DevelopPlan,
    base: &[f64],
    cfg: measure::PassConfig,
    rep: &dyn Reporter,
) -> Result<Option<(f64, f64, bool)>, String> {
    let n = base.len();
    if n == 0 {
        return Ok(None);
    }
    let mut seen = Vec::with_capacity(AUTO_SAMPLES);
    for k in 0..AUTO_SAMPLES {
        if rep.cancelled() {
            return Err(CANCELLED.into());
        }
        let i = (k * (n - 1)) / (AUTO_SAMPLES - 1).max(1);
        let offset = base.get(i).copied().unwrap_or(0.0);
        if let Some(stops) = shown_stops(seq, plan, i, offset, cfg, rep)? {
            seen.push((stops, i));
        }
    }
    if seen.is_empty() {
        return Ok(None);
    }
    seen.sort_by(|a, b| a.0.total_cmp(&b.0));
    let Some(&(median, _)) = seen.get(seen.len() / 2) else {
        return Ok(None);
    };
    let (top, top_at) = seen.last().copied().unwrap_or((median, 0));
    let night = (AUTO_FLOOR - median).min(AUTO_MOST);
    // A day under-shown: its brightest frames brought to DAY_TARGET, fully once they are clearly
    // day (DAY_FROM), not at all at night's level, so a night is never made a day.
    let day_share = ((top - DAY_FADE_FROM) / (DAY_FROM - DAY_FADE_FROM)).clamp(0.0, 1.0);
    // A night the camera exposed to look like day (a lit square, a light show in haze) shows as
    // bright as a day; its exposure says it is not one (no exposure data: taken as shown).
    let daylight = seq
        .frames()
        .get(top_at)
        .and_then(|f| f.exposure)
        .map_or(1.0, |e| daylight_share(scene_ev(&e)));
    let day = (DAY_TARGET - top).clamp(0.0, DAY_MOST) * day_share * daylight;
    let lift = night.max(day);
    Ok((lift > 0.1).then_some((lift, median, day > night)))
}

/// The light of the scene a frame was exposed for, as an exposure value at ISO 100 (EV100:
/// sunlit 15, overcast day 12, a lit street at night 0-5): larger is brighter.
fn scene_ev(e: &exposure::Exposure) -> f64 {
    -e.stops(StepGrid::Exact)
}

/// Below this scene light ([`scene_ev`]) a series counts as a night (a lit city 4-5, a starry
/// sky far below; dusk about 8).
const NIGHT_EV: f64 = 6.0;

/// Below this scene light ([`scene_ev`]) a night series is a dark night sky (stars, moonlight:
/// a starry sky -6 to -3), not dusk or a blue hour (a dawn at a lake 2-4) nor a lit city (4-5).
const NIGHT_SKY_EV: f64 = 0.0;

/// Whether `seq` is a night series by its exposures (the median frame's scene light below
/// [`NIGHT_EV`]): a starry sky has no change of light to tell it by. `false` without exposure data.
#[must_use]
pub fn night_series(seq: &Sequence) -> bool {
    median_scene_ev(seq).is_some_and(|m| m < NIGHT_EV)
}

/// Whether `seq` is a night under a dark sky by its exposures (most frames' scene light below
/// [`NIGHT_SKY_EV`]: stars, moonlight), not dusk, a blue hour or a lit city: where a colour
/// profile makes the night sky flicker more ([`night_look_hint`]). `false` without exposure data.
#[must_use]
pub fn night_sky_series(seq: &Sequence) -> bool {
    median_scene_ev(seq).is_some_and(|m| m < NIGHT_SKY_EV)
}

/// The median frame's scene light ([`scene_ev`]) of `seq`; `None` without exposure data.
fn median_scene_ev(seq: &Sequence) -> Option<f64> {
    let mut ev: Vec<f64> = seq
        .frames()
        .iter()
        .filter_map(|f| f.exposure)
        .map(|e| scene_ev(&e))
        .filter(|v| v.is_finite())
        .collect();
    ev.sort_by(f64::total_cmp);
    ev.get(ev.len() / 2).copied()
}

/// Below this scene light ([`scene_ev`]) a frame is not a day, however bright the camera made
/// it: no day lift (dusk and lit nights lie below, a dull day above: a city afternoon 12.3,
/// its dusk 7.9, its night 4-5).
const DAYLIGHT_EV_FROM: f64 = 8.0;

/// From this scene light up a frame is day and an under-shown one is lifted fully.
const DAYLIGHT_EV: f64 = 11.0;

/// How much of the day lift a frame exposed for `ev` ([`scene_ev`]) gets: none below
/// [`DAYLIGHT_EV_FROM`], all from [`DAYLIGHT_EV`].
fn daylight_share(ev: f64) -> f64 {
    ((ev - DAYLIGHT_EV_FROM) / (DAYLIGHT_EV - DAYLIGHT_EV_FROM)).clamp(0.0, 1.0)
}

/// The brightness `--auto-brightness` brings a sequence's brightest frames to when they show
/// darker (log2 of the linear mean, white = 0): the author's film from their earlier time-lapse workflow of a city day showed
/// -1.8 (a mean of about 129 of 255), the same frames untouched in Lapsewerk -2.7 (91).
pub const DAY_TARGET: f64 = -1.9;

/// From this brightness up the brightest frames are taken as day and lifted fully to
/// [`DAY_TARGET`]; between [`DAY_FADE_FROM`] and here, partly.
const DAY_FROM: f64 = -3.5;

/// The most a day is lifted (stops).
const DAY_MOST: f64 = 1.5;

/// The brightness of a 16-bit sRGB-encoded frame (3 samples a pixel) in stops: its luminance
/// decoded to linear light and averaged (white, 1, the most there is), as a delivery's frames
/// measure; `None` for an empty or black frame.
fn linear_mean_stops(rgb: &[u16]) -> Option<f64> {
    let decode = |v: u16| {
        let e = f64::from(v) / 65535.0;
        if e <= 0.040_45 {
            e / 12.92
        } else {
            ((e + 0.055) / 1.055).powf(2.4)
        }
    };
    let (px, _) = rgb.as_chunks::<3>();
    let sum: f64 = px
        .iter()
        .map(|[r, g, b]| 0.2126 * decode(*r) + 0.7152 * decode(*g) + 0.0722 * decode(*b))
        .sum();
    let mean = sum / px.len().max(1) as f64;
    (mean > 0.0 && mean.is_finite()).then(|| mean.log2())
}

/// A frame's brightness as the export shows it (16-bit sRGB display output, light averaged
/// linearly, white = 0) when developed at `offset`; `None` when it does not render.
///
/// # Errors
/// When a render job cannot be made, or [`CANCELLED`].
fn shown_stops(
    seq: &mut Sequence,
    plan: &DevelopPlan,
    i: usize,
    offset: f64,
    cfg: measure::PassConfig,
    rep: &dyn Reporter,
) -> Result<Option<f64>, String> {
    if rep.cancelled() {
        return Err(CANCELLED.into());
    }
    let job = seq
        .render_job(
            i,
            plan.settings(i, offset),
            cfg.edge,
            cfg.edge,
            lapsewerk_develop::Output::Display16(lapsewerk_develop::OutputSpace::Srgb),
        )
        .map_err(|e| e.to_string())?;
    Ok(
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| job.run()))
            .ok()
            .and_then(|done| done.rendered.ok())
            .and_then(|r| r.deep)
            .and_then(|d| match d.samples {
                lapsewerk_develop::DeepSamples::U16(data) => linear_mean_stops(&data),
                lapsewerk_develop::DeepSamples::F32(_) => None,
            }),
    )
}

/// Frames the day-to-night share is checked at in the finished look (besides its anchor).
const KEEP_SAMPLES: usize = 9;

/// The least and most a stop of exposure is taken to move the finished look in the keep-light
/// check: outside, the frame is at black or white and more would not show.
const KEEP_GAIN: (f64, f64) = (0.5, 2.0);

/// The most the keep-light check moves a frame (stops).
const KEEP_MOST: f64 = 3.0;

/// What the day-to-night share needs on top so the finished look keeps `keep` of the scene's
/// change, frame by frame: the tone curve's toe pushes dark frames down further than their exposure
/// (the city series, 30 % of 8.9 stops: 3.9 stops darker instead of 2.7). Measured at up to
/// [`KEEP_SAMPLES`] frames rendered as the export renders them at `base` (the anchor too), each
/// off target corrected by one secant step, interpolated between and held beyond. With the
/// change meant and as measured before (stops, from the anchor to the sample furthest from it),
/// `None` when nothing could be measured.
///
/// # Errors
/// When a render job cannot be made, or [`CANCELLED`].
#[allow(clippy::too_many_arguments)]
fn keep_light_fix(
    seq: &mut Sequence,
    plan: &DevelopPlan,
    base: &[f64],
    scene: &[f64],
    anchor: usize,
    keep: f64,
    cfg: measure::PassConfig,
    rep: &dyn Reporter,
) -> Result<Option<(Vec<f64>, f64, f64)>, String> {
    let n = base.len().min(scene.len());
    let (Some(&sa), Some(&ba)) = (scene.get(anchor), base.get(anchor)) else {
        return Ok(None);
    };
    if n < 2 || !sa.is_finite() {
        return Ok(None);
    }
    let Some(ya) = shown_stops(seq, plan, anchor, ba, cfg, rep)? else {
        return Ok(None);
    };
    let mut picked: Vec<usize> = (0..KEEP_SAMPLES)
        .map(|k| (k * (n - 1)) / (KEEP_SAMPLES - 1))
        .filter(|&i| i != anchor)
        .collect();
    picked.dedup();
    let mut points = vec![(anchor, 0.0)];
    // The change from the anchor meant and as measured, at the sample furthest from it.
    let (mut meant, mut seen) = (0.0_f64, 0.0_f64);
    for (k, &i) in picked.iter().enumerate() {
        rep.progress(Step::Verify, k, picked.len());
        let (Some(&b), Some(&s)) = (base.get(i), scene.get(i)) else {
            continue;
        };
        if !s.is_finite() {
            continue;
        }
        let Some(y) = shown_stops(seq, plan, i, b, cfg, rep)? else {
            continue;
        };
        let target = keep * (s - sa);
        let off = target - (y - ya);
        let mut fix = 0.0;
        if off.abs() > 0.03
            && let Some(y2) = shown_stops(seq, plan, i, b + off, cfg, rep)?
        {
            let g = (y2 - y) / off;
            if g.is_finite() {
                fix = (off / g.clamp(KEEP_GAIN.0, KEEP_GAIN.1)).clamp(-KEEP_MOST, KEEP_MOST);
            }
        }
        if target.abs() > meant.abs() {
            (meant, seen) = (target, y - ya);
        }
        points.push((i, fix));
    }
    rep.progress(Step::Verify, picked.len(), picked.len());
    points.sort_by_key(|p| p.0);
    Ok(gains_between(&points, n).map(|f| (f, meant, seen)))
}

/// Gains for `n` frames from those measured at `points` (frame, gain; in order): linear between
/// them, held before the first and after the last; `None` without any.
fn gains_between(points: &[(usize, f64)], n: usize) -> Option<Vec<f64>> {
    let (&(first, g0), &(last, g1)) = (points.first()?, points.last()?);
    Some(
        (0..n)
            .map(|i| {
                if i <= first {
                    return g0;
                }
                if i >= last {
                    return g1;
                }
                let k = points.partition_point(|(p, _)| *p <= i);
                match (points.get(k.wrapping_sub(1)), points.get(k)) {
                    (Some(&(a, ga)), Some(&(b, gb))) if b > a => {
                        ga + (gb - ga) * (i - a) as f64 / (b - a) as f64
                    }
                    (Some(&(_, ga)), _) => ga,
                    _ => 1.0,
                }
            })
            .collect(),
    )
}

/// How far either way the brightening that holding the blacks works with is smoothed (frames): a
/// camera step without EXIF moves the offsets by a whole stop at once, and smoothed over ±4 the
/// brightening fell through zero within two frames, the hold switched off and the ground jumped
/// 0.12 stops (HG without EXIF, frames 89-90).
const BRIGHTENING_RADIUS: usize = 12;

/// `values` averaged over `radius` frames either way with weights falling off linearly (fewer at
/// the ends): a step becomes an S over twice the radius, without a kink where it starts or ends.
fn smoothed_triangle(values: &[f64], radius: usize) -> Vec<f64> {
    (0..values.len())
        .map(|i| {
            let (mut sum, mut weights) = (0.0, 0.0);
            for j in i.saturating_sub(radius)..(i + radius + 1).min(values.len()) {
                let w = (radius + 1 - i.abs_diff(j)) as f64;
                if let Some(v) = values.get(j) {
                    sum += w * v;
                    weights += w;
                }
            }
            if weights > 0.0 { sum / weights } else { 0.0 }
        })
        .collect()
}

/// The log's `exposure steps:` line from the photos' EXIF (said by a fresh analysis and by one kept from
/// before alike, so the same series gives the same log).
pub(crate) fn note_exif_steps(seq: &Sequence, rep: &dyn Reporter) {
    let exposures: Vec<_> = seq.frames().iter().map(|f| f.exposure).collect();
    if exposures.iter().all(Option::is_none) {
        rep.note("exposure steps: no exposure data in the photos (EXIF): looked for in the pictures");
    } else {
        let ramp = exposure::ramp_compensation(&exposures, 0, StepGrid::Thirds)
            .unwrap_or_else(|| vec![0.0; exposures.len()]);
        rep.note(&format!(
            "exposure steps: {} (EXIF)",
            exposure::exposure_steps(&ramp, 0.1).len()
        ));
    }
}

/// The colour flicker as seen (RMS of each frame's mean a*/b* second differences, delta E) in the bright,
/// dim and dark third of the series' range of brightness as seen (`perceived`, stops), each frame's
/// jump counted where that frame lies; a part with fewer than 5 is NaN. `None` when the brightness
/// changes by less than [`COLOUR_PARTS_STOPS`] (one part only).
fn colour_by_light(colour: &[Option<(f64, f64)>], perceived: &[Option<f64>]) -> Option<[f64; 3]> {
    let seen: Vec<f64> = perceived
        .iter()
        .flatten()
        .copied()
        .filter(|p| p.is_finite())
        .collect();
    let lo = seen.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = seen.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    // Only finite values: with none, hi - lo is -inf.
    if hi - lo < COLOUR_PARTS_STOPS {
        return None;
    }
    let third = (hi - lo) / 3.0;
    let mut sums = [(0.0f64, 0.0f64, 0usize); 3];
    for i in 1..colour.len().saturating_sub(1) {
        let (Some(Some(a)), Some(Some(b)), Some(Some(c)), Some(Some(p))) = (
            colour.get(i - 1),
            colour.get(i),
            colour.get(i + 1),
            perceived.get(i),
        ) else {
            continue;
        };
        let part = if *p >= hi - third {
            0
        } else if *p > lo + third {
            1
        } else {
            2
        };
        if let Some(s) = sums.get_mut(part) {
            let (da, db) = (a.0 - 2.0 * b.0 + c.0, a.1 - 2.0 * b.1 + c.1);
            s.0 += da * da;
            s.1 += db * db;
            s.2 += 1;
        }
    }
    Some(sums.map(|(a, b, n)| {
        if n < 5 {
            f64::NAN
        } else {
            (a / n as f64).sqrt().hypot((b / n as f64).sqrt())
        }
    }))
}

/// The dark third of the light ([`colour_by_light`]): the frames (from 0) whose colour jumps away
/// from both neighbours far more than the typical frame's does (at most five, the largest first, then
/// in order), and whether they make most of that third's figure (`true`) or it is spread over its
/// frames (the colour wavering from frame to frame). Nothing when there are no parts.
fn dark_colour_jumps(colour: &[Option<(f64, f64)>], perceived: &[Option<f64>]) -> (Vec<usize>, bool) {
    let seen: Vec<f64> = perceived
        .iter()
        .flatten()
        .copied()
        .filter(|p| p.is_finite())
        .collect();
    let lo = seen.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = seen.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    if hi - lo < COLOUR_PARTS_STOPS {
        return (Vec::new(), false);
    }
    let top = lo + (hi - lo) / 3.0;
    // Each dark frame's second difference in a*/b* (as the figure counts it).
    let mut d: Vec<(usize, f64)> = Vec::new();
    for i in 1..colour.len().saturating_sub(1) {
        let (Some(Some(a)), Some(Some(b)), Some(Some(c)), Some(Some(p))) = (
            colour.get(i - 1),
            colour.get(i),
            colour.get(i + 1),
            perceived.get(i),
        ) else {
            continue;
        };
        if *p <= top {
            d.push((i, (a.0 - 2.0 * b.0 + c.0).hypot(a.1 - 2.0 * b.1 + c.1)));
        }
    }
    if d.len() < 5 {
        return (Vec::new(), false);
    }
    let mut sorted: Vec<f64> = d.iter().map(|x| x.1).collect();
    sorted.sort_by(f64::total_cmp);
    let median = sorted.get(sorted.len() / 2).copied().unwrap_or(0.0);
    let largest = sorted.last().copied().unwrap_or(0.0);
    let total: f64 = d.iter().map(|x| x.1 * x.1).sum();
    // A jump in one frame shows in its neighbours' differences too, at half: the frame itself is the
    // largest of the three.
    let at = |i: usize| d.iter().find(|x| x.0 == i).map_or(0.0, |x| x.1);
    let peaks = |bar: f64| -> Vec<(usize, f64)> {
        d.iter()
            .copied()
            .filter(|&(i, v)| v > bar && v >= at(i.wrapping_sub(1)) && v >= at(i + 1))
            .collect()
    };
    // Most of the figure: far above the typical frame and not far below the largest jump (noise has
    // its own peaks), with their neighbours' share (a quarter each of their own).
    let big = peaks((4.0 * median).max(0.3 * largest));
    let theirs: f64 = big.iter().map(|x| 1.5 * x.1 * x.1).sum();
    let most = total > 0.0 && theirs > 0.5 * total;
    let mut striking = if most { big } else { peaks(3.0 * median) };
    striking.sort_by(|a, b| b.1.total_cmp(&a.1));
    striking.truncate(5);
    let mut frames: Vec<usize> = striking.into_iter().map(|x| x.0).collect();
    frames.sort_unstable();
    let most = most && !frames.is_empty();
    (frames, most)
}

/// The change of brightness as seen (stops) from which the colour flicker is said in parts too.
const COLOUR_PARTS_STOPS: f64 = 3.0;

/// What the log says of sidecars that need a word before the photos are measured: those nothing can be read from
/// ([`Sequence::unreadable_sidecars`]), and white balances no photo can be set to
/// ([`Sequence::unusable_white_balance`]).
#[must_use]
pub fn sidecar_words(seq: &Sequence) -> Vec<String> {
    let mut out = Vec::new();
    let unreadable = seq.unreadable_sidecars();
    if !unreadable.is_empty() {
        out.push(format!(
            "keyframes:     the sidecar of frame(s) {} (from 1) holds no settings Lapsewerk can read (damaged, or without edits): not counted as a keyframe, the frame is blended from the keyframes beside it; the file is left as it is",
            frames_said(&unreadable)
        ));
    }
    // One line per value, with its frames (a whole series may have it).
    let mut values: Vec<(String, Vec<usize>)> = Vec::new();
    for (f, bad) in seq.unusable_white_balance() {
        let said = bad.join(", ");
        match values.iter_mut().find(|(s, _)| *s == said) {
            Some((_, frames)) => frames.push(f),
            None => values.push((said, vec![f])),
        }
    }
    for (said, frames) in values.iter().take(5) {
        out.push(format!(
            "keyframes:     the white balance in the sidecar of frame(s) {} (from 1) is unusable ({said}): not taken, the camera's stands in (--wb-smooth evens it with its neighbours)",
            frames_said(frames)
        ));
    }
    if values.len() > 5 {
        out.push(format!(
            "keyframes:     … and {} more unusable white balance values",
            values.len() - 5
        ));
    }
    out
}

/// What the command line says when a series was worked on before 0.4.4 ([`cache::colours_changed`]).
pub const COLOURS_CHANGED_WORDS: &str = "note:          this series was last worked on with an earlier Lapsewerk; since 0.4.4 keyframes from another raw editor look a little different (colours and shadows closer to that editor's picture): check a preview, and finish a delivery under way with 0.4.3";

/// Frames (counted from 0) as the log lists them, from 1: `[1, 5, 9]`; a long list in runs, `[1-83, 85-230]`,
/// and past a dozen runs cut short with how many there are in all.
#[must_use]
pub fn frames_said(frames: &[usize]) -> String {
    const SHORT: usize = 12;
    let mut sorted: Vec<usize> = frames.iter().map(|f| f + 1).collect();
    sorted.sort_unstable();
    sorted.dedup();
    if sorted.len() <= SHORT {
        return format!("{sorted:?}");
    }
    let mut runs: Vec<(usize, usize)> = Vec::new();
    for f in &sorted {
        match runs.last_mut() {
            Some((_, b)) if *b + 1 == *f => *b = *f,
            _ => runs.push((*f, *f)),
        }
    }
    let words: Vec<String> = runs
        .iter()
        .take(SHORT)
        .map(|&(a, b)| if a == b { a.to_string() } else { format!("{a}-{b}") })
        .collect();
    let more = if runs.len() > SHORT { ", …" } else { "" };
    format!("[{}{more}] ({} in all)", words.join(", "), sorted.len())
}

/// Says what of the keyframes' edits from another raw editor develops differently than its sliders
/// alone say: the deepest shadows lifted further ([`Sequence::deep_shadows`]), and their masks, which
/// of them develop and what is left out ([`Sequence::keyframe_masks`]), and how a sky mask finds the sky
/// ([`Sequence::sky_camera`]). The parts in which the camera moves under a sky mask.
pub(crate) fn note_keyframe_edits(
    seq: &mut Sequence,
    plan: &DevelopPlan,
    rep: &dyn Reporter,
) -> Vec<(usize, usize)> {
    let camera = seq.sky_camera(plan);
    if let Some(stops) = seq.deep_shadows() {
        rep.note(&format!(
            "shadows:       keyframes from another raw editor: their Shadows lift the deepest parts further, as there (up to {stops:+.1} stops at full Shadows), and darken less where negative"
        ));
    }
    if seq.deep_shadows().is_some()
        && let Some(ev) = seq.profile_exposure()
    {
        rep.note(&format!(
            "profile:       a camera profile with a tone curve of its own: {ev:+.2} stops, the exposure offset it counts on in this camera (keyframes from another raw editor)"
        ));
    }
    // One line per set of masks, with the keyframes that have it (a sequence whose every frame has a sidecar
    // says it once).
    let mut lines: Vec<(String, Vec<usize>)> = Vec::new();
    for (frame, masks) in seq.keyframe_masks() {
        let words = |what: &str| match what {
            // a landscape mask's other parts (mountains, plants, water …)
            "AI mask (0)" => "a landscape part other than the sky".to_owned(),
            "LocalPointColors" => "its point colours".to_owned(),
            other => other.to_owned(),
        };
        let named = mask_names(&masks);
        let (used, left): (Vec<_>, Vec<_>) = masks.iter().zip(&named).partition(|(m, _)| !m.kinds.is_empty());
        let used: Vec<String> = used
            .iter()
            .map(|(m, name)| {
                let kinds = m
                    .kinds
                    .iter()
                    .map(|k| if k == "sky" { "sky".to_owned() } else { k.clone() })
                    .collect::<Vec<_>>()
                    .join(", ");
                if m.left_out.is_empty() {
                    format!("{name} ({kinds})")
                } else {
                    let without: Vec<String> = m.left_out.iter().map(|w| words(w)).collect();
                    format!("{name} ({kinds}; without {})", without.join(", "))
                }
            })
            .collect();
        let left: Vec<String> = left
            .iter()
            .map(|(m, name)| {
                let why: Vec<String> = m.left_out.iter().map(|w| words(w)).collect();
                format!("{name} ({}: no counterpart here)", why.join(", "))
            })
            .collect();
        let mut parts = Vec::new();
        if !used.is_empty() {
            parts.push(format!("used {}", used.join(", ")));
        }
        if !left.is_empty() {
            parts.push(format!("left out {}", left.join(", ")));
        }
        let said = parts.join("; ");
        match lines.iter_mut().find(|(s, _)| *s == said) {
            Some((_, frames)) => frames.push(frame),
            None => lines.push((said, vec![frame])),
        }
    }
    for (said, frames) in lines {
        let mut at: Vec<String> = frames.iter().take(6).map(|f| (f + 1).to_string()).collect();
        if frames.len() > at.len() {
            at.push(format!("… ({} in all)", frames.len()));
        }
        rep.note(&format!(
            "masks:         keyframe{} {} (from 1): {said}",
            if frames.len() == 1 { "" } else { "s" },
            at.join(", ")
        ));
    }
    let Some(camera) = camera else {
        return Vec::new();
    };
    for line in sky_words(&camera) {
        rep.note(&line);
    }
    camera.moving
}

/// How a sky mask finds the sky, for the log: evened over time where the camera stands still, in each frame alone
/// where it moves, and there the advice to look at it.
fn sky_words(camera: &lapsewerk_develop::SkyCamera) -> Vec<String> {
    if camera.moving.is_empty() {
        return vec![
            "sky mask:      the camera stands still: the sky is found on every 4th photo and averaged over about 2 s of video"
                .to_owned(),
        ];
    }
    let at = photo_ranges(&camera.moving, 6, "parts");
    let how = if camera.still {
        format!(
            "the camera moves: in photos {at} the sky is found in each photo alone (that part reaches a little past the movement), elsewhere averaged over about 2 s of video, with a gradual change in between"
        )
    } else {
        "the camera moves: the sky is found in each photo alone".to_owned()
    };
    vec![
        format!("sky mask:      {how}"),
        format!(
            "hint:          a moving camera with a sky mask: look at the sky of photos {at} in the preview; where the mask has patches or jumps, use a gradient instead"
        ),
    ]
}

/// Parts of a series in words, counted from 1: "17–49, 80–96"; more than `most` of them are counted (`parts`: the
/// word for them).
#[must_use]
pub fn photo_ranges(ranges: &[(usize, usize)], most: usize, parts: &str) -> String {
    let mut at: Vec<String> = ranges
        .iter()
        .take(most)
        .map(|(a, b)| {
            if a == b {
                (a + 1).to_string()
            } else {
                format!("{}–{}", a + 1, b + 1)
            }
        })
        .collect();
    if ranges.len() > at.len() {
        at.push(format!("… ({} {parts})", ranges.len()));
    }
    at.join(", ")
}

/// Says how far the keyframes' own settings change the brightness (`edits`, stops per frame), when
/// they do: kept, not deflickered. Said by a fresh analysis and by one kept from before alike.
pub(crate) fn note_keyframe_brightness(edits: &[f64], rep: &dyn Reporter) {
    if edits.iter().any(|e| e.abs() > 0.05) {
        let (lo, hi) = edits
            .iter()
            .fold((f64::MAX, f64::MIN), |(lo, hi), e| (lo.min(*e), hi.max(*e)));
        rep.note(&format!(
            "keyframes:     their settings change the brightness by {lo:+.2} to {hi:+.2} stops; kept (not deflickered)"
        ));
    }
}

/// How the protocol names a keyframe's `masks` (one each): their name in quotes; one named like
/// another with its parts' names ("Maske 1 / Berge") or else a number ("Maske 1 (2)"); a time-lapse
/// tool's internal correction of the exposure alone (named "#… internal …") in plain words.
fn mask_names(masks: &[lapsewerk_develop::masks::Foreign]) -> Vec<String> {
    let internal = |m: &lapsewerk_develop::masks::Foreign| {
        m.exposure_only && m.name.starts_with('#') && m.name.to_lowercase().contains("internal")
    };
    let plain: Vec<String> = masks
        .iter()
        .map(|m| {
            let twin = masks.iter().filter(|o| o.name == m.name).count() > 1;
            if twin && !m.parts.is_empty() {
                format!("{} / {}", m.name, m.parts.join(", "))
            } else {
                m.name.clone()
            }
        })
        .collect();
    plain
        .iter()
        .enumerate()
        .zip(masks)
        .map(|((i, name), m)| {
            if internal(m) {
                return "the time-lapse tool's own exposure correction".to_owned();
            }
            if plain.iter().filter(|o| *o == name).count() > 1 {
                let n = plain.iter().take(i + 1).filter(|o| *o == name).count();
                format!("\"{name}\" ({n})")
            } else {
                format!("\"{name}\"")
            }
        })
        .collect()
}

/// A hint for a night throughout (a starry sky, [`night_sky_series`], not day into night) developed with a
/// camera profile: its colours strengthen the night's faint ones, so it flickers and is noisier than the
/// camera look (a starry night with the raw software's colour looks: 4-5 times the flicker, twice the
/// noise). `None` otherwise.
#[must_use]
pub fn night_look_hint(seq: &Sequence, a: &Analysis) -> Option<String> {
    (seq.camera_profile().is_some() && !a.day_to_night() && night_sky_series(seq)).then(|| {
        "hint:          a night series with a colour profile: the camera look is recommended here (with the profile, the night sky flickers more and is noisier; --camera-profile camera-look)".to_owned()
    })
}

/// The most the check pass moves a frame (stops): after the first pass, flicker left is a few
/// hundredths of a stop.
const CHECK_MOST: f64 = 0.1;

/// Works out the corrections for the movie: the check pass, regional deflicker, day to night,
/// verification and dust, as `render` asks.
///
/// # Errors
/// When a pass fails, the frames are of different shapes, or [`CANCELLED`].
pub fn correct(
    seq: &mut Sequence,
    plan: &DevelopPlan,
    a: &Analysis,
    opts: &MeasureSettings,
    render: &RenderArgs,
    rep: &dyn Reporter,
) -> Result<Corrected, String> {
    // The keyframes that set a look (a sidecar holding only the camera's white balance sets none):
    // where the check finds the flicker at them, it is their own change of look.
    let camera_only = seq.camera_only_keyframes();
    let looks: Vec<usize> = plan
        .keyframes()
        .iter()
        .copied()
        .filter(|k| !camera_only.contains(k))
        .collect();
    let mut offsets = a.offsets_with(render.deflicker);
    let mut second = None;
    // The check pass measured far more than the first pass left: something in the picture changes
    // on its own (clouds, light moving, bright parts burning out), said with the result.
    let mut scene_changes = false;
    let mut regional = None;
    let mut verified = None;
    let mut verified_seen = None;
    let size = frame_size(&a.as_shot.sizes)?;
    let mut r = render.clone();
    upright(&mut r, size);
    note_orientation(&r, size, rep);
    let looked = framed_plan(seq, plan, r.base_look, (r.video.width, r.video.height));
    let plan: &DevelopPlan = &looked;
    let size = fitted_size(seq, plan, size);
    rep.note(&format!(
        "video:         {}×{}, position {:.2},{:.2}",
        r.video.width, r.video.height, r.position.0, r.position.1
    ));
    note_upscale(seq, &r, rep);
    let sky_moving = note_keyframe_edits(seq, plan, rep);
    if let Some(hint) = night_look_hint(seq, a) {
        rep.note(&hint);
    }
    // How much brighter or darker each frame is shown than the light it had: the day-to-night
    // share and the shape drawn by hand.
    let mut brighten = vec![0.0; offsets.len()];
    // The shape drawn by hand on its own: a brightening asked for in so many words, which holding
    // the blacks leaves alone.
    let mut drawn = vec![0.0; offsets.len()];
    let mut keep_at = None;
    if let Some(keep) = r.keep_light {
        let trend = a.trend_after(&offsets, r.deflicker);
        let (extra, anchor) = lapsewerk_core::daynight::brightness_offsets(&trend, &a.scene, keep);
        for (o, e) in brighten.iter_mut().zip(&extra) {
            *o += e;
        }
        rep.note(&format!(
            "keep light:    {:.0} % of the scene's change ({:.1} stops in the video), as bright as shot at frame {} (from 1)",
            keep * 100.0,
            keep * range(&a.scene),
            anchor + 1
        ));
        keep_at = Some((keep, anchor));
    } else {
        // As bright as the camera exposed, only smoothed: the steps undone, their course kept.
        let ramp = a.ramp_trend();
        rep.note(&if range(&ramp) > 0.5 {
            format!(
                "exposure:      as the camera exposed it (no --keep-light): its steps smoothed, its {:.1} stops of following the light kept",
                range(&ramp)
            )
        } else {
            "exposure:      as the camera exposed it (no --keep-light): its steps smoothed".to_owned()
        });
        for (o, t) in brighten.iter_mut().zip(&ramp) {
            *o -= t;
        }
    }
    // A sequence shown too dark (a night as shot, a day under-shown) lifted to a readable
    // brightness, as one point drawn by hand (so the tone curve is made up for like any drawn
    // shape).
    let mut lifted = 0.0;
    if r.auto_brightness && r.brightness.is_empty() {
        let base: Vec<f64> = offsets.iter().zip(&brighten).map(|(o, b)| o + b).collect();
        if let Some((lift, median, by_day)) = auto_lift(seq, plan, &base, opts.pass(), rep)? {
            let why = if by_day {
                "its brightest frames are a day (by their exposure) shown darker than a day"
            } else {
                "a night shown darker than a night sky"
            };
            rep.note(&format!(
                "auto bright:   the frames' median brightness {median:+.2} stops (linear mean), {why}: lifted by {lift:+.2} stops"
            ));
            r.brightness = vec![(0, lift)];
            lifted = lift;
        } else {
            rep.note("auto bright:   bright enough as shot: left as it is");
        }
    }
    // The day-to-night share checked in the finished look (with the lift, which moves the dark
    // frames out of the tone curve's toe).
    if let Some((keep, anchor)) = keep_at {
        let base: Vec<f64> = offsets
            .iter()
            .zip(&brighten)
            .map(|(o, b)| o + b + lifted)
            .collect();
        if let Some((fix, meant, seen)) =
            keep_light_fix(seq, plan, &base, &a.scene, anchor, keep, opts.pass(), rep)?
        {
            let most = fix
                .iter()
                .fold(0.0_f64, |m, f| if f.abs() > m.abs() { *f } else { m });
            rep.note(&format!(
                "keep light:    in the finished look {seen:+.2} stops where {meant:+.2} were meant (the tone curve): made up for by up to {most:+.2}"
            ));
            for (o, f) in brighten.iter_mut().zip(&fix) {
                *o += f;
            }
        }
    }
    // The brightness shaped by hand, last: what the user drew is what the video does.
    if !r.brightness.is_empty() {
        let mut shape = lapsewerk_core::daynight::shaped(&r.brightness, offsets.len());
        // As drawn (said below), before it is made up for.
        let (lo, hi) = shape
            .iter()
            .fold((f64::MAX, f64::MIN), |(lo, hi), s| (lo.min(*s), hi.max(*s)));
        // The tone curve squeezes the highlights: in a bright frame a stop asked for showed as about
        // three quarters of one (0.24 of +0.30, -0.18 of -0.25). Measured in the finished look
        // where the shape acts, and made up for, so what is drawn is what the video shows.
        let base: Vec<f64> = offsets.iter().zip(&brighten).map(|(o, b)| o + b).collect();
        if let Some((gains, at)) = shape_gains(seq, plan, &base, &shape, opts.pass(), rep)? {
            for (s, g) in shape.iter_mut().zip(&gains) {
                *s /= g;
            }
            let (lo, hi) = gains
                .iter()
                .fold((f64::MAX, f64::MIN), |(lo, hi), g| (lo.min(*g), hi.max(*g)));
            rep.note(&format!(
                "brightness:    the {} acts by {:.0}-{:.0} % in the finished look (measured at {at} frame(s)): made up for, so it shows as {}",
                if lifted > 0.0 { "auto lift" } else { "hand-drawn shape" },
                lo * 100.0,
                hi * 100.0,
                if lifted > 0.0 { "meant" } else { "drawn" }
            ));
        }
        for ((o, d), s) in brighten.iter_mut().zip(drawn.iter_mut()).zip(&shape) {
            *o += s;
            *d = *s;
        }
        let beyond = r.brightness.iter().filter(|(f, _)| *f >= offsets.len()).count();
        let mut frames: Vec<usize> = r.brightness.iter().map(|(f, _)| *f).collect();
        frames.sort_unstable();
        let twice = frames.windows(2).filter(|w| w.first() == w.get(1)).count();
        // The auto lift is said above ("auto bright:"): nothing was drawn by hand.
        if lifted <= 0.0 {
            rep.note(&format!(
                "brightness:    shaped by hand at {} point(s), {lo:+.2} to {hi:+.2} stops{}{}",
                r.brightness.len(),
                if beyond > 0 {
                    format!(
                        "; {beyond} past the last frame ({}): they shape the curve towards them",
                        offsets.len()
                    )
                } else {
                    String::new()
                },
                if twice > 0 {
                    format!("; {twice} frame(s) given twice: the first point counts")
                } else {
                    String::new()
                }
            ));
        }
    }
    let spots = a.disc.as_ref().and_then(disc::DiscPath::spots);
    let level = |p: &mut measure::Pass| {
        if let Some(d) = a.disc.as_ref().filter(|d| d.by_light) {
            d.level(&mut p.stops);
            d.level(&mut p.perceived);
        }
    };
    if r.passes >= 2 && r.deflicker.is_some() {
        // Check pass: measure the frames as they will be rendered. The tone curve bends exposure
        // changes (a correction of x stops moves the result by more or less than x); what is
        // left is corrected once more, divided by how strongly corrections acted.
        let extras = measure::Extras {
            grid: r.regional,
            reference: opts.reference,
            disc: spots.as_deref(),
            ..Default::default()
        };
        // Each frame measured as bright as the series' brightest (its day), less the first
        // [`LIFT_FREE`] stops, which it is measured as it is: a deep holy grail's
        // night measured as compensated sits stops down in the tone curve's toe, where
        // measurements stop following exposure and the corrections came out several times too
        // large (a jump of a stop) - whatever the day-to-night share; and nothing is measured
        // brighter than the day, where a frame would clip.
        // The keyframes' own brightness changes count: a keyframe a stop brighter at the end
        // is already a stop up, and lifted by the whole night as well it burnt out (0.037 stops
        // of "flicker" read off a finished series that shows 0.001).
        let shown_trend: Vec<f64> = a
            .video_trend
            .iter()
            .zip(a.edits.iter().chain(std::iter::repeat(&0.0)))
            .map(|(v, e)| v + e)
            .collect();
        let top = shown_trend
            .iter()
            .copied()
            .filter(|v| v.is_finite())
            .fold(f64::MIN, f64::max);
        let lift: Vec<f64> = shown_trend
            .iter()
            .map(|v| {
                if v.is_finite() && top.is_finite() {
                    (top - v - LIFT_FREE).max(0.0)
                } else {
                    0.0
                }
            })
            .collect();
        let shown: Vec<f64> = offsets.iter().zip(&lift).map(|(o, b)| o + b).collect();
        let mut check = measure::pass(seq, plan, &shown, opts.pass(), extras, Step::Check, rep)?;
        level(&mut check);
        // The keyframes' own changes and the brightness are meant: out of what the check pass
        // smooths.
        for ((m, e), b) in check.stops.iter_mut().zip(&a.edits).zip(&lift) {
            if let Some(m) = m {
                *m -= e + b;
            }
        }
        let params = deflicker_params(r.deflicker);
        let residual = deflicker::corrections(&check.stops, &params);
        // How strongly corrections act, frame by frame (over about 30 frames): along a day-to-
        // night sequence the frames move along the tone curve, and corrections act differently.
        let gains = deflicker::correction_gains(&a.compensated, &check.stops, &a.corrections, 30.0);
        // The check pass refines: it never more than doubles what is left, and what it would move
        // a frame by more than [`CHECK_MOST`] is a measurement gone wrong (a channel burnt out in a
        // moonlit sky, a frame deep in the dark), not flicker the first pass left: that frame
        // stays as the first pass has it (a flash of a third of a stop otherwise).
        let gains: Vec<f64> = gains.iter().map(|g| g.max(0.5)).collect();
        // A check that measures far more flicker than the first pass leaves by its own
        // measurements (three times, and over 0.04 stops: a look's contrast or highlights alone
        // read 0.015 here and are real) measures something else: a
        // moon burning out as frames are lifted, pixels at white coming and going. Its corrections
        // would put flicker in, not take it out: none are made.
        let predicted: Vec<Option<f64>> = a
            .as_shot
            .stops
            .iter()
            .zip(&a.edits)
            .zip(&offsets)
            .map(|((m, e), o)| m.map(|m| m - e + o))
            .collect();
        let (expected, measured) = (jitter(&predicted), jitter(&check.stops));
        let trusted = measured <= (3.0 * expected).max(0.04);
        if !trusted {
            scene_changes = true;
            rep.note(&format!(
                "check pass:    left out: it measures {measured:.4} stops where the first pass left {expected:.4}, so something in the picture changes on its own (clouds or light moving, bright parts burning out); the first pass's corrections are kept"
            ));
        }
        let more: Vec<f64> = residual
            .iter()
            .zip(&gains)
            .map(|(c, g)| {
                let m = c / g;
                if trusted && m.is_finite() && m.abs() <= CHECK_MOST {
                    m
                } else {
                    0.0
                }
            })
            .collect();
        let (lo, hi) = gains
            .iter()
            .fold((f64::MAX, f64::MIN), |(lo, hi), g| (lo.min(*g), hi.max(*g)));
        let (lo, hi) = ((lo * 100.0).round(), (hi * 100.0).round());
        let how = if lo == hi && lo == 100.0 {
            "an exposure correction acts fully on the frames' brightness".to_owned()
        } else if lo == hi {
            format!(
                "an exposure correction moves the frames' brightness by {lo:.0} % of its size (tone curve and tonal settings), which the check pass allows for"
            )
        } else {
            format!(
                "an exposure correction moves the frames' brightness by {lo:.0}-{hi:.0} % of its size (tone curve and tonal settings), which the check pass allows for"
            )
        };
        // Not trusted: said once above, not again as flicker left.
        if trusted {
            rep.note(&format!(
            "check pass:    flicker {:.4} stops left by the first pass (measured on the frames without tone curve, contrast, shadows and highlights, before this pass corrects it; --verify measures the finished frames as seen); {how}",
            jitter(&check.stops)
        ));
        }
        // The check's corrections checked themselves: measured once more, lifted as before.
        // Where they do not make the flicker clearly smaller (steps of a few hundredths built into
        // a night by a measurement that was off), the first pass's offsets stay.
        let mut more = more;
        if trusted && more.iter().any(|m| *m != 0.0) {
            let after: Vec<f64> = offsets
                .iter()
                .zip(&more)
                .zip(&lift)
                .map(|((o, m), l)| o + m + l)
                .collect();
            let mut again = measure::pass(seq, plan, &after, opts.pass(), extras, Step::Check, rep)?;
            level(&mut again);
            for ((m, e), b) in again.stops.iter_mut().zip(&a.edits).zip(&lift) {
                if let Some(m) = m {
                    *m -= e + b;
                }
            }
            let (before, now) = (jitter(&check.stops), jitter(&again.stops));
            if now > 0.9 * before {
                rep.note(&format!(
                    "check pass:    its corrections would leave {now:.4} stops of flicker where there was {before:.4}{}: not used (the first pass's corrections stay; nothing gets worse)",
                    if now > before { ", more" } else { ", less than a tenth better" }
                ));
                more = vec![0.0; more.len()];
            }
        }
        for (o, m) in offsets.iter_mut().zip(&more) {
            *o += m;
        }
        if r.regional.is_some() {
            let c = lapsewerk_core::regional::corrections(&check.tiles, &check.stops, &params);
            let largest = c.iter().flatten().fold(0.0f64, |m, v| m.max(v.abs()));
            rep.note(&format!(
                "regional:      tile flicker {:.4} stops (mean over tiles); largest regional correction {largest:.3}",
                lapsewerk_core::regional::tile_jitter(&check.tiles)
            ));
            regional = Some(c);
        }
        second = Some((check, more));
    }
    // The day-to-night brightness and the hand-drawn shape go on top of everything else: flicker
    // is an error in the light that reached the sensor, so its correction holds however bright
    // the frame is shown.
    for (o, b) in offsets.iter_mut().zip(&brighten) {
        *o += b;
    }
    if r.verify {
        let extras = measure::Extras {
            grid: r.regional,
            regional: regional.as_deref(),
            reference: opts.reference,
            disc: spots.as_deref(),
            ..Default::default()
        };
        let mut v = measure::pass(seq, plan, &offsets, opts.pass(), extras, Step::Verify, rep)?;
        level(&mut v);
        for (m, e) in v
            .stops
            .iter_mut()
            .chain(v.perceived.iter_mut())
            .zip(a.edits.iter().chain(&a.edits))
        {
            if let Some(m) = m {
                *m -= e;
            }
        }
        // Photos the render replaces (a flash) and the jump across a gap it fills are not what the
        // video shows: left out (else a replaced flash read as 0.2 stops of flicker).
        for i in r
            .repair
            .replace
            .iter()
            .copied()
            .chain(r.repair.fill.iter().map(|(b, _)| *b))
        {
            for list in [&mut v.stops, &mut v.perceived] {
                if let Some(s) = list.get_mut(i) {
                    *s = None;
                }
            }
            if let Some(c) = v.colour.get_mut(i) {
                *c = None;
            }
        }
        // The flicker as seen only: the log-mean figure beside it read as too much flicker where
        // bright parts burn out, and said nothing more.
        // What averages neighbouring frames comes after what is measured here: said, not passed over.
        let after: Vec<&str> = [
            (r.denoise.is_some(), "noise reduction"),
            (r.blend > 1, "blending"),
            (r.tween > 0, "in-between frames"),
            (
                r.transients != lapsewerk_core::transient::TransientParams::default()
                    || r.astro != stage::AstroParams::default(),
                "the work on the sky",
            ),
        ]
        .into_iter()
        .filter_map(|(on, name)| on.then_some(name))
        .collect();
        if !after.is_empty() {
            rep.note(&format!(
                "verified:      measured without {}: how that changes the flicker is not in these figures",
                after.join(", ")
            ));
        }
        let mut line = format!("verified:      flicker as seen {:.4} stops", jitter(&v.perceived));
        // The colour flicker of the finished frames (each frame's colour as its pixels' mean a*/b*),
        // beside the white balance smoothing's line. Information only: nothing is changed by it.
        let colour = (
            jitter(&v.colour.iter().map(|c| c.map(|c| c.0)).collect::<Vec<_>>()),
            jitter(&v.colour.iter().map(|c| c.map(|c| c.1)).collect::<Vec<_>>()),
        );
        if v.colour.iter().any(Option::is_some) {
            // In a series from day into night the whole is mostly the night's noise: each part's said too.
            // Parted by the scene's light (day, dusk, night), not by the video's brightness: with only a
            // share of the light kept, the video's own brightness barely changes.
            let light: Vec<Option<f64>> = if a.scene.len() == v.colour.len() {
                a.scene.iter().map(|l| l.is_finite().then_some(*l)).collect()
            } else {
                v.perceived.clone()
            };
            let parts = colour_by_light(&v.colour, &light).map_or_else(String::new, |[bright, dim, dark]| {
                let said = |x: f64| {
                    if x.is_finite() {
                        format!("{x:.2}")
                    } else {
                        "-".to_owned()
                    }
                };
                // Said only where it could show (a hundredth of a delta E is no matter).
                let noise = if dark.is_finite() && dark > 0.5 && dark > 1.5 * bright.max(dim) {
                    // A few frames jumping in colour (a cloud lit by town lights), or the colour wavering
                    // over the frames: the mean over a picture averages noise mostly away, so not called so.
                    let (frames, most) = dark_colour_jumps(&v.colour, &light);
                    let named = frames.iter().map(|f| (f + 1).to_string()).collect::<Vec<_>>().join(", ");
                    match (most, frames.is_empty()) {
                        (true, _) => format!(
                            " (the dark part sets the whole, mostly through single frames that jump in colour: {named})"
                        ),
                        (false, true) => {
                            " (the dark part sets the whole: its colour wavers from frame to frame)".to_owned()
                        }
                        (false, false) => format!(
                            " (the dark part sets the whole: its colour wavers from frame to frame, most in frames {named})"
                        ),
                    }
                } else {
                    String::new()
                };
                format!(
                    "; by the scene's light: bright {}, dim {}, dark {}{noise}",
                    said(bright),
                    said(dim),
                    said(dark)
                )
            });
            rep.note(&format!(
                "verified:      colour flicker as seen {:.3} delta E (each frame's mean a*/b* over its pixels, RMS of second differences{}){parts}",
                colour.0.hypot(colour.1),
                if plan.wb_smoothed().is_some() {
                    "; white balance smoothed"
                } else {
                    ""
                }
            ));
        }
        if r.regional.is_some() {
            line.push_str(&format!(
                ", tile flicker {:.4}",
                lapsewerk_core::regional::tile_jitter(&v.tiles)
            ));
        }
        let whole = jitter(&v.perceived);
        // The roughest stretch of 25 frames, when it stands out (a night end the mean hides).
        let n = v.perceived.len();
        let worst = (0..n.saturating_sub(24))
            .step_by(5)
            .filter_map(|a| v.perceived.get(a..a + 25).map(|w| (a, jitter(w))))
            .max_by(|p, q| p.1.total_cmp(&q.1));
        if let Some((a, j)) = worst.filter(|(_, j)| *j > 2.0 * whole && *j > 0.004) {
            line.push_str(&format!("; roughest at frames {}-{}: {j:.4}", a + 1, a + 25));
        }
        // A slow swell or kink over 10-20 frames, which the frame-to-frame figure hardly counts
        // (a ramp's knee pumping, a moonrise pulled forward): said from 0.03 stops on.
        // Each knee of a day-to-night-to-day series can swell: every one named.
        let mut flash_said = false;
        let mut said_to = 0usize;
        for (at, a) in measure::slow_waves(&v.perceived, SLOW_WAVE_SAID) {
            let (from, to) = measure::wave_span(&v.perceived, at);
            let (from, to) = (from + 1, to + 1);
            // Overlapping the stretch said before: the same place, said once.
            if from <= said_to {
                continue;
            }
            said_to = to;
            // One frame far off its neighbours inside it (a flash, a car's lights): that frame,
            // not a swell, and what takes it out.
            let p = |i: usize| v.perceived.get(i).copied().flatten();
            let alone = (from.max(2) - 1..to.min(v.perceived.len().saturating_sub(1)))
                .filter_map(|i| Some((i, (p(i)? - (p(i - 1)? + p(i + 1)?) / 2.0).abs())))
                .filter(|(i, d)| *d > 0.3 && !r.repair.replace.contains(i))
                .max_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((i, d)) = alone {
                // The flicker without it, so the figures above are not taken for the series'.
                let without: Vec<Option<f64>> = v
                    .perceived
                    .iter()
                    .enumerate()
                    .map(|(j, x)| if j == i { None } else { *x })
                    .collect();
                line.push_str(&format!(
                    "; frame {} alone is {d:.2} stops off its neighbours (a flash?), the frames around it run smoothly (flicker {:.4} without it): --replace-outliers takes it out",
                    i + 1,
                    jitter(&without)
                ));
                flash_said = true;
                continue;
            }
            line.push_str(&format!(
                "; strays up to {a:.3} stops from a smooth course around frames {from}-{to} (a slow swell or kink over 10-20 frames)"
            ));
            // The hand-drawn brightness bends there itself: as drawn, not a fault.
            let drawn_there: Vec<Option<f64>> = drawn.iter().map(|d| Some(*d)).collect();
            let hand = (at.saturating_sub(5)..=at + 5)
                .filter_map(|i| measure::wave_at(&drawn_there, i))
                .fold(0.0f64, f64::max);
            if hand > SLOW_WAVE_SAID {
                line.push_str(", where the hand-drawn brightness bends (as drawn)");
            } else if let Some(k) = looks
                .iter()
                // Anywhere in the stretch said (overlapping ones are said once).
                .find(|k| (from.saturating_sub(1)..to).contains(*k) || k.abs_diff(at) <= 10)
            {
                line.push_str(&format!(", near keyframe {} (its change of look?)", k + 1));
            }
        }
        // Where frame-to-frame jumps are largest: at keyframes, it is their own change of look.
        let d2: Vec<(usize, f64)> = v
            .perceived
            .windows(3)
            .enumerate()
            .filter_map(|(i, w)| match w {
                [Some(a), Some(b), Some(c)] => Some((i + 1, (a - 2.0 * b + c).abs())),
                _ => None,
            })
            .collect();
        let mut top = d2.clone();
        top.sort_by(|p, q| q.1.total_cmp(&p.1));
        let at_keyframes = !top.is_empty()
            && top
                .iter()
                .take(3)
                .all(|(i, _)| looks.iter().any(|k| k.abs_diff(*i) <= 1));
        // A hundredth of a stop frame to frame is about what shows: say so, with what helps.
        // Frames the analysis found odd (a flash on part of the picture, headlights) and left in:
        // replacing them is what helps, not a longer smoothing.
        let odd: Vec<usize> = if r.repair.replace.is_empty() {
            quality(a, seq.frames()).outliers
        } else {
            Vec::new()
        };
        if flash_said {
            // The flash is the flicker counted: said above with what takes it out.
        } else if whole > 0.01 && !odd.is_empty() {
            line.push_str(&format!(
                "; the analysis found odd frame(s) {:?} (from 1), left in: --replace-outliers replaces them (a longer smoothing does not help there)",
                odd.iter().map(|i| i + 1).collect::<Vec<_>>()
            ));
        } else if whole > 0.01 && at_keyframes {
            let ks: Vec<String> = top.iter().take(3).map(|(i, _)| (i + 1).to_string()).collect();
            line.push_str(&format!(
                "; mostly at keyframe(s) {} (frames from 1): the keyframes' own change of look, as edited (a softer change there, or keyframes further apart, smooths it)",
                ks.join(", ")
            ));
        } else if whole > 0.01 && r.deflicker.is_none() {
            line.push_str("; warning: deflicker is off (--deflicker 8 takes the flicker out)");
        } else if whole > 0.01
            && let Some((i, j)) = top.first().filter(|_| !line.contains("roughest at"))
        {
            // No stretch stands out: the photo that stands out most, as the app names it.
            line.push_str(&format!(
                "; largest jump at frame {}: {j:.4} stops against its neighbours (look there: a camera step, something bright such as the moon? --reference may help)",
                i + 1
            ));
        } else if whole > 0.01 && scene_changes {
            // Not flicker the deflicker left, as far as can be told: the scene moving.
            line.push_str(
                "; most likely the scene itself (clouds or light moving, see the check pass): nothing to change unless the movie shows it",
            );
        } else if whole > 0.01 {
            line.push_str(if r.passes > 1 {
                "; warning: more than expected, look at the movie (a longer --deflicker smoothing, or --passes 1, may help)"
            } else {
                // Without the check pass, moving clouds or light cannot be told from flicker.
                "; more than expected: without the check pass the cause is not known (clouds or light moving, or flicker left): look at the movie, or --passes 2 tells"
            });
        }
        rep.note(&line);
        verified_seen = Some(v.perceived.clone());
        verified = Some(v.stops);
    }
    // Looked for while off (the app): said, not removed; a search that fails only says nothing.
    let dust_seen = if r.dust == Dust::Off && opts.dust_hint {
        dust_count(seq, plan, &offsets, &r, rep)
    } else {
        None
    };
    let undrawn: Vec<f64> = offsets.iter().zip(&drawn).map(|(o, d)| o - d).collect();
    let brightening = smoothed_triangle(&undrawn, BRIGHTENING_RADIUS);
    let mut c = Corrected {
        offsets,
        brightening,
        second,
        regional,
        verified,
        verified_seen,
        dust: None,
        dust_seen,
        lively: None,
        sky_moving,
        size,
        render: r,
    };
    if c.render.lively && c.render.base_look {
        c.lively = Some(std::sync::Arc::new(look::fit(seq, plan, &c, &a.scene, rep)?));
    }
    find_dust(seq, plan, &mut c, rep)?;
    Ok(c)
}

/// The dust `c` is to be without, looked for last of all, in frames as they will be rendered (a lively look makes
/// it plainer to see, and what is taken out has to match); `framed` is the plan without the look.
pub(crate) fn find_dust(
    seq: &mut Sequence,
    framed: &DevelopPlan,
    c: &mut Corrected,
    rep: &dyn Reporter,
) -> Result<(), String> {
    let r = &c.render;
    if r.dust == Dust::Off {
        return Ok(());
    }
    let looked = c.lively.as_ref().map(|l| l.on(framed.clone()));
    c.dust = dust::find(
        seq,
        looked.as_ref().unwrap_or(framed),
        &c.offsets,
        r.jobs,
        (r.video.width, r.video.height),
        r.dust,
        rep,
    )?;
    Ok(())
}

/// `c`'s corrections for the render arguments `render` (the movie after the preview, or a smaller
/// test video): the offsets, the check pass and regional deflicker carry over when what they were
/// worked out from is the same (passes, regional grid, light kept); dust is looked for when asked.
/// `None` when they do not carry over, or `render` asks for verification: then [`correct`] anew.
///
/// # Errors
/// When looking for dust fails, or [`CANCELLED`].
pub fn reuse(
    seq: &mut Sequence,
    plan: &DevelopPlan,
    c: &Corrected,
    render: &RenderArgs,
    rep: &dyn Reporter,
) -> Result<Option<Corrected>, String> {
    let old = &c.render;
    if render.verify
        || render.passes != old.passes
        || render.regional != old.regional
        || render.keep_light != old.keep_light
        || render.deflicker != old.deflicker
        || render.brightness != old.brightness
        || render.auto_brightness != old.auto_brightness
        || render.base_look != old.base_look
    {
        return Ok(None);
    }
    // The lively look was made for the frames as they were finished then.
    let lively = render.lively && render.base_look;
    if lively && (c.lively.is_none() || render.hold_blacks != old.hold_blacks) {
        return Ok(None);
    }
    let mut r = render.clone();
    upright(&mut r, c.size);
    // Another shape of video frames a wide crop otherwise (`framed_plan`): worked out anew.
    let aspect = |v: &lapsewerk_video::VideoSettings| v.width as f64 / v.height.max(1) as f64;
    if (aspect(&r.video) / aspect(&old.video) - 1.0).abs() > 1e-3 {
        return Ok(None);
    }
    rep.note(&format!(
        "video:         {}×{}, position {:.2},{:.2} (corrections of the preview)",
        r.video.width, r.video.height, r.position.0, r.position.1
    ));
    note_upscale(seq, &r, rep);
    let lively = c.lively.clone().filter(|_| lively);
    let looked = lively.as_ref().map(|l| {
        l.on(framed_plan(
            seq,
            plan,
            r.base_look,
            (r.video.width, r.video.height),
        ))
    });
    let dust = if r.dust != Dust::Off {
        dust::find(
            seq,
            looked.as_ref().unwrap_or(plan),
            &c.offsets,
            r.jobs,
            (r.video.width, r.video.height),
            r.dust,
            rep,
        )?
    } else {
        None
    };
    Ok(Some(Corrected {
        offsets: c.offsets.clone(),
        brightening: c.brightening.clone(),
        second: c.second.clone(),
        regional: c.regional.clone(),
        verified: None,
        verified_seen: None,
        dust,
        dust_seen: c.dust_seen,
        lively,
        sky_moving: c.sky_moving.clone(),
        size: c.size,
        render: r,
    }))
}

/// Dust spots plain to see in `seq` as rendered (for the hint while removal is off): `None` when it cannot
/// be told (too few frames, a render failing); never an error, as it only adds a hint. The others are not
/// counted: most of them are the scene's own (rock, snow, a wall), and dust that faint nobody sees.
pub fn dust_count(
    seq: &mut Sequence,
    plan: &DevelopPlan,
    offsets: &[f64],
    r: &RenderArgs,
    rep: &dyn Reporter,
) -> Option<usize> {
    let video = (r.video.width, r.video.height);
    dust::find(seq, plan, offsets, r.jobs, video, Dust::Clear, rep)
        .ok()
        .flatten()
        .map(|m| m.spots.len())
}

/// Flicker (stops, frame to frame) of the series as shot and as the deflicker with `smoothing` frames
/// would leave it, from the analysis; frames in `skip` (replaced ones) left out.
#[must_use]
pub fn predicted_flicker(a: &Analysis, smoothing: Option<f64>, skip: &[usize]) -> (f64, f64) {
    let values: Vec<Option<f64>> = a
        .compensated
        .iter()
        .enumerate()
        .map(|(i, v)| if skip.contains(&i) { None } else { *v })
        .collect();
    let before = jitter(&values);
    let Some(s) = smoothing else {
        return (before, before);
    };
    let c = deflicker::corrections(&values, &deflicker_for(a.disc.as_ref(), Some(s)));
    let after: Vec<Option<f64>> = values.iter().zip(&c).map(|(v, c)| v.map(|v| v + c)).collect();
    (before, jitter(&after))
}

/// Warns when the frames are smaller than the video (or its closest zoom) needs.
fn note_upscale(seq: &Sequence, r: &RenderArgs, rep: &dyn Reporter) {
    let Some(source) = seq.source_size(0) else { return };
    let zoom = r.framing.map_or(1.0, |m| m.max_zoom());
    let f = upscale(source, (r.video.width, r.video.height), zoom);
    if f > 1.05 {
        rep.note(&format!(
            "warning:       the frames ({}×{}) are scaled up {f:.1}× for this video{}: it will look softer than its size",
            source.0,
            source.1,
            if zoom > 1.0 { " and zoom" } else { "" }
        ));
    }
}

/// How far below the series' brightest (stops) the check pass measures a frame as it is: only what
/// lies deeper is lifted. A deep night sits in the tone curve's toe and is lifted out of it; a
/// sunrise shown within a couple of stops is not lifted into its sun and sky (a real A7 IV
/// sunrise, 2 stops in the video, lifted to its day: the check pass measured corrections acting
/// at 50-294 % and was thrown away, 0.019 stops of flicker left instead of 0.010).
const LIFT_FREE: f64 = 2.0;

/// How much darker than shot frames are measured (stops): room for a keyframe look's highlights
/// (a strong night look, +2 stops and cool, still measured unclipped).
const MEASURE_HEADROOM: f64 = 1.5;

/// Smallest step of the camera (stops) a measurement evens out. Steps of a third or two thirds of
/// a stop burn nothing out, and cameras that follow the light steplessly between frames (the
/// A7 IV's interval exposure) write such steps into EXIF that the sensor data do not show: evened
/// out, they came back as a saw tooth (the tone curve moves a frame by 114-148 % of an offset, so
/// taking the offset off again leaves the rest), and a real sunrise kept 0.039 stops of flicker
/// instead of 0.008.
const LOCAL_STEP_MIN: f64 = 0.75;

/// The part of an EXIF ramp a measurement evens out: the ramp's steps of at least
/// [`LOCAL_STEP_MIN`] less their smooth trend (a few frames wide), so a big step shows as a
/// fraction of a stop either side of it rather than at full height.
fn local_steps(exif_ramp: &[f64]) -> Vec<f64> {
    let mut big = Vec::with_capacity(exif_ramp.len());
    let mut sum = 0.0;
    let mut last = exif_ramp.first().copied().unwrap_or(0.0);
    for &r in exif_ramp {
        if r.is_finite() {
            let d = r - last;
            if d.abs() >= LOCAL_STEP_MIN {
                sum += d;
            }
            last = r;
        }
        big.push(sum);
    }
    let trend = lapsewerk_core::smooth::local_linear(&big, None, 6.0);
    big.iter()
        .zip(&trend)
        .map(|(r, t)| {
            let d = r - t;
            if d.is_finite() { d.clamp(-3.0, 3.0) } else { 0.0 }
        })
        .collect()
}

/// The folder a drive is mounted on (`/media/NAME/DRIVE`, `/mnt/DRIVE`, `/Volumes/DRIVE`) along
/// `out`, when nothing is mounted there: an empty folder on the same disk as the folder above it.
/// Rendering there would fill the system disk instead of the delivery drive.
fn unmounted_drive(out: &Path) -> Option<PathBuf> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let parts: Vec<_> = out.components().collect();
        // Where drives are mounted: /media/DRIVE or /media/USER/DRIVE, /run/media/USER/DRIVE,
        // /mnt/DRIVE, /Volumes/DRIVE.
        let depths: &[usize] = match parts.get(1).and_then(|c| c.as_os_str().to_str()) {
            Some("media") => &[3, 4],
            Some("run") => &[5],
            Some("mnt" | "Volumes") => &[3],
            _ => return None,
        };
        depths.iter().find_map(|&depth| {
            if parts.len() < depth {
                return None;
            }
            let mount: PathBuf = parts.iter().take(depth).collect();
            let parent = mount.parent()?;
            let (m, p) = (std::fs::metadata(&mount).ok()?, std::fs::metadata(parent).ok()?);
            let empty = std::fs::read_dir(&mount).ok()?.next().is_none();
            // Mounted: another device than the folder above. Not mounted and empty: nothing
            // there (the frames would go onto the system disk, the mount point itself too).
            (m.dev() == p.dev() && empty).then_some(mount)
        })
    }
    #[cfg(not(unix))]
    {
        let _ = out;
        None
    }
}

/// Refuses an output that would mix with or write over the photos: a frame sequence into the
/// folder holding them (its frames would sit among them, and frames of the same name be taken for
/// them), a movie in place of one of them, an empty path.
///
/// # Errors
/// When the output is one of those.
pub fn check_target(photos: &[PathBuf], out: &Path, sequence: bool) -> Result<(), String> {
    if out.as_os_str().is_empty() {
        return Err("the output path is empty".into());
    }
    // Compared as the system resolves them (links, "..", a relative path); a path not made yet
    // by its folder's resolved path and its name.
    let resolved = |p: &Path| -> PathBuf {
        if let Ok(c) = p.canonicalize() {
            return c;
        }
        match (p.parent(), p.file_name()) {
            (Some(d), Some(n)) => {
                let d = if d.as_os_str().is_empty() {
                    Path::new(".")
                } else {
                    d
                };
                d.canonicalize().map_or_else(|_| p.to_path_buf(), |d| d.join(n))
            }
            _ => p.to_path_buf(),
        }
    };
    // As given too: on a Mac /tmp, /var and /etc are links into /private, three levels deep.
    let given_top = out.is_absolute() && out.components().count() <= 2;
    let out = resolved(out);
    let mut folders: Vec<PathBuf> = Vec::new();
    for photo in photos {
        let photo = resolved(photo);
        if photo == out {
            return Err(format!(
                "{} is one of the photos: choose another output",
                out.display()
            ));
        }
        if let Some(d) = photo.parent()
            && !folders.iter().any(|f| f == d)
        {
            folders.push(d.to_path_buf());
        }
    }
    if sequence && folders.contains(&out) {
        return Err(format!(
            "{} is the photo folder itself: choose a folder of its own for the frames (inside it, or elsewhere)",
            out.display()
        ));
    }
    // Another series' folder (its project file, its photos): frames there would join that series.
    if sequence
        && out.is_dir()
        && let Ok(entries) = std::fs::read_dir(&out)
    {
        const PHOTOS: [&str; 17] = [
            "jpg", "jpeg", "arw", "cr2", "cr3", "nef", "dng", "raf", "orf", "rw2", "pef", "srw", "heic",
            "heif", "tif", "tiff", "png",
        ];
        // Frames of this output (TIFF too) are its own, not a series' photos.
        let own = out
            .file_name()
            .map(|n| format!("{}_", n.to_string_lossy().to_lowercase()))
            .unwrap_or_default();
        // Its project file, or several photos (one reference JPEG in a delivery folder is none).
        let (mut project, mut photos) = (false, 0usize);
        for e in entries.flatten().take(100_000) {
            let name = e.file_name().to_string_lossy().to_lowercase();
            project |= name == lapsewerk_develop::project::FILE_NAME;
            photos += usize::from(
                !name.starts_with(&own)
                    && name
                        .rsplit_once('.')
                        .is_some_and(|(_, ext)| PHOTOS.contains(&ext)),
            );
        }
        // A folder of Lapsewerk's own frames (its manifest beside them) is no series, whatever they are named.
        let ours = out.join(".lapsewerk-frames").is_file();
        let series = project || (photos > 3 && !ours);
        if series {
            return Err(format!(
                "{} holds a series' photos or pictures not made by Lapsewerk ({photos} picture files{}): choose a folder of its own for the frames",
                out.display(),
                if project { ", and a project file" } else { "" }
            ));
        }
    }
    // The root, a top-level system folder or the home folder itself: never a delivery's folder.
    let home = std::env::var_os("HOME").map(PathBuf::from);
    if sequence && (given_top || out.components().count() <= 2 || home.as_deref() == Some(out.as_path())) {
        return Err(format!(
            "{} is a system or home folder: choose a folder of its own for the frames",
            out.display()
        ));
    }
    // The system's own trees (devices, processes, the kernel): never a place for a delivery,
    // a movie or frames (/dev/null took the frames; /proc said "0 MB free").
    if out.starts_with("/dev") || out.starts_with("/proc") || out.starts_with("/sys") {
        return Err(format!(
            "{} is a system or home folder: choose a folder of its own for the frames",
            out.display()
        ));
    }
    if let Some(mount) = unmounted_drive(&out) {
        return Err(format!(
            "{} looks like a drive that is not mounted (an empty folder on the system disk where a drive belongs): mount it, or choose another output",
            mount.display()
        ));
    }
    Ok(())
}

/// Each frame's place between the series' darkest (0) and brightest (1) light (2nd and 98th
/// percentile), for sharpening that follows it; all 1 when the light hardly changes (under a stop).
#[must_use]
pub fn light_shares(scene: &[f64]) -> Vec<f64> {
    // The darkest and brightest by the 2nd and 98th percentile: a flash or a test shot does not
    // move the scale.
    let mut sorted: Vec<f64> = scene.iter().copied().filter(|v| v.is_finite()).collect();
    if sorted.is_empty() {
        return vec![1.0; scene.len()];
    }
    sorted.sort_by(f64::total_cmp);
    let at = |q: f64| {
        sorted
            .get(((sorted.len() - 1) as f64 * q).round() as usize)
            .copied()
            .unwrap_or(0.0)
    };
    let (lo, hi) = (at(0.02), at(0.98));
    if hi - lo <= 1.0 || !(hi - lo).is_finite() {
        return vec![1.0; scene.len()];
    }
    scene
        .iter()
        .map(|v| {
            if v.is_finite() {
                ((v - lo) / (hi - lo)).clamp(0.0, 1.0)
            } else {
                1.0
            }
        })
        .collect()
}

/// Renders the movie with `c`'s corrections; returns its path.
///
/// # Errors
/// As [`export::render`].
pub fn render(
    seq: &mut Sequence,
    plan: &DevelopPlan,
    a: &Analysis,
    c: &Corrected,
    rep: &dyn Reporter,
) -> Result<PathBuf, String> {
    render_into(seq, plan, a, c, None, rep)
}

/// As [`render`], the frames going into `film` as its next series ([`film::Film::begin`]) when there
/// is one.
///
/// # Errors
/// As [`render`].
pub fn render_into(
    seq: &mut Sequence,
    plan: &DevelopPlan,
    a: &Analysis,
    c: &Corrected,
    film: Option<&mut film::Film>,
    rep: &dyn Reporter,
) -> Result<PathBuf, String> {
    render_lanes(seq, plan, a, &[c], film, rep)?
        .pop()
        .ok_or_else(|| "nothing rendered".to_owned())
}

/// Renders several outputs in one go, each photo read once for all of them: `first` and those of `extra`
/// with its corrections ([`outputs::corrected_for`]). Returns their paths.
///
/// # Errors
/// As [`render`]; two outputs in one place.
pub fn render_many(
    seq: &mut Sequence,
    plan: &DevelopPlan,
    a: &Analysis,
    opts: &MeasureSettings,
    first: &Corrected,
    extra: &[outputs::Extra],
    rep: &dyn Reporter,
) -> Result<Vec<PathBuf>, String> {
    let mut more = Vec::with_capacity(extra.len());
    for e in extra {
        let args = e.args(&first.render);
        more.push(outputs::corrected_for(seq, plan, a, opts, first, &args, rep)?);
    }
    // Going on after stopped frames is for those among the outputs; a movie is made anew.
    let mut first = first.clone();
    if !first.render.sequence && more.iter().any(|m| m.render.resume) {
        first.render.resume = false;
    }
    let all: Vec<&Corrected> = std::iter::once(&first).chain(&more).collect();
    outputs::check_apart(&all.iter().map(|c| &c.render).collect::<Vec<_>>())?;
    render_lanes(seq, plan, a, &all, None, rep)
}

/// The outputs of `all`, one render ([`export::render_lanes`]).
fn render_lanes(
    seq: &mut Sequence,
    plan: &DevelopPlan,
    a: &Analysis,
    all: &[&Corrected],
    film: Option<&mut film::Film>,
    rep: &dyn Reporter,
) -> Result<Vec<PathBuf>, String> {
    let Some(c) = all.first() else {
        return Ok(Vec::new());
    };
    let photos: Vec<PathBuf> = seq.frames().iter().map(|f| f.path.clone()).collect();
    for c in all {
        check_target(&photos, &c.render.out, c.render.sequence)?;
    }
    // The light along the series: for sharpening that follows it and for the base look's night.
    let light = (c.render.sharpen_night.is_some() || c.render.base_look).then(|| light_shares(&a.scene));
    // Sharpened the same by day and night through a change into night: the app fades it out.
    if c.render.sharpen > 0.0 && c.render.sharpen_night.is_none() && a.day_to_night() {
        rep.note("note:          a series between day and night, sharpened the same throughout: --sharpen-night 0.1 weakens it towards the night, as the app does");
    }
    let plans: Vec<DevelopPlan> = all.iter().map(|c| looked_plan(seq, plan, c)).collect();
    let lanes: Vec<export::Lane<'_>> = all
        .iter()
        .zip(&plans)
        .map(|(c, plan)| export::Lane {
            plan,
            args: &c.render,
            fix: export::Corrections {
                offsets: &c.offsets,
                brightening: &c.brightening,
                dust: c.dust.as_ref().filter(|m| !m.is_empty()),
                regional: c.regional.as_deref(),
                motion: a.motion.as_deref(),
                disc: a.disc.as_ref(),
                light: light.as_deref(),
                calm: c.lively.as_ref().map(|l| l.calm.as_slice()),
            },
            measured: c.size,
        })
        .collect();
    export::render_lanes(seq, &lanes, film, rep)
}

/// A frame for the screen: 8-bit sRGB, RGBA.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}

/// A render job for a preview of `frame`: developed with `plan` (its keyframes) plus `offset` stops,
/// fitting `edge` pixels. Make it while holding the sequence, run it with [`run_preview`] anywhere.
///
/// # Errors
/// When `frame` is out of range or LightCraft cannot make the job.
pub fn preview_job(
    seq: &mut Sequence,
    plan: &DevelopPlan,
    frame: usize,
    offset: f64,
    edge: usize,
) -> Result<lapsewerk_develop::RenderJob, String> {
    preview_job_with(seq, frame, plan.settings(frame, offset), edge)
}

/// [`preview_job`] with explicit settings (a keyframe being edited).
///
/// # Errors
/// As [`preview_job`].
pub fn preview_job_with(
    seq: &mut Sequence,
    frame: usize,
    settings: lapsewerk_develop::DevelopSettings,
    edge: usize,
) -> Result<lapsewerk_develop::RenderJob, String> {
    seq.render_job(frame, settings, edge, edge, lapsewerk_develop::Output::Preview8)
        .map_err(|e| e.to_string())
}

/// Runs a [`preview_job`]; a crash in the renderer becomes an error.
///
/// # Errors
/// When the frame cannot be rendered.
pub fn run_preview(job: lapsewerk_develop::RenderJob) -> Result<Picture, String> {
    let done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| job.run()))
        .map_err(|_| "the renderer crashed".to_owned())?;
    let r = done.rendered?;
    let img = r.image;
    Ok(Picture {
        width: img.width,
        height: img.height,
        rgba: img.data.into_iter().flatten().collect(),
    })
}

/// Raw files in `folders` and their subfolders (four levels down at most), sorted; hidden files and
/// folders left out.
#[must_use]
pub fn raw_files_in(folders: &[PathBuf]) -> Vec<PathBuf> {
    fn walk(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for e in entries.flatten() {
            let path = e.path();
            if e.file_name().to_string_lossy().starts_with('.') {
                continue;
            }
            let Ok(kind) = e.file_type() else { continue };
            if kind.is_dir() && depth < 4 {
                walk(&path, depth + 1, out);
            } else if kind.is_file()
                && path
                    .extension()
                    .is_some_and(|x| RAW_EXTENSIONS.contains(&x.to_string_lossy().to_lowercase().as_str()))
            {
                out.push(path);
            }
        }
    }
    let mut out = Vec::new();
    for f in folders {
        if f.is_file() {
            out.push(f.clone());
        } else {
            walk(f, 0, &mut out);
        }
    }
    out.sort();
    out.dedup();
    out
}

/// Most photos read for a camera profile (spread over all that were found).
pub const CALIBRATE_MAX: usize = 300;

/// A camera profile from the raw files in `folders` (see `lapsewerk_develop::calibrate`), written
/// to LightCraft's profiles folder (or `dir`).
///
/// # Errors
/// When no raw file is found, nothing can be written, or [`CANCELLED`].
pub fn calibrate(
    folders: &[PathBuf],
    dir: Option<&Path>,
    rep: &dyn Reporter,
) -> Result<lapsewerk_develop::calibrate::Calibrated, String> {
    let found = raw_files_in(folders);
    if found.is_empty() {
        return Err("no raw files found".into());
    }
    let files = lapsewerk_develop::calibrate::spread(&found, CALIBRATE_MAX);
    rep.note(&format!(
        "calibrate:     {} of {} raw files",
        files.len(),
        found.len()
    ));
    rep.progress(Step::Calibrate, 0, files.len());
    let result = lapsewerk_develop::calibrate::calibrate(&files, dir, &|done, total| {
        rep.progress(Step::Calibrate, done, total);
        !rep.cancelled()
    });
    match result {
        Err(_) if rep.cancelled() => Err(CANCELLED.into()),
        Err(e) => Err(e),
        Ok(c) => {
            for (model, n, path) in &c.written {
                rep.note(&format!(
                    "profile:       {model} from {n} photos → {}",
                    path.display()
                ));
            }
            for (model, n) in &c.too_few {
                rep.note(&format!(
                    "too few:       {model}: {n} usable photo(s), {} needed",
                    lapsewerk_develop::calibrate::MIN_PHOTOS
                ));
            }
            Ok(c)
        }
    }
}

/// How far a `source` frame is scaled up to cover the `video` size at `zoom` (1: not at all; the
/// shape is turned to match, as the export does). Over 1, the video is softer than its size.
#[must_use]
pub fn upscale(source: (usize, usize), video: (usize, usize), zoom: f64) -> f64 {
    let (mut sw, mut sh) = (source.0.max(1) as f64, source.1.max(1) as f64);
    let (vw, vh) = (video.0 as f64, video.1 as f64);
    // An upright video from an upright frame: compare like with like.
    if (sw > sh) != (vw > vh) && sw != sh {
        std::mem::swap(&mut sw, &mut sh);
    }
    let cover = (vw / sw).max(vh / sh);
    let zoom = if zoom.is_finite() { zoom.max(1.0) } else { 1.0 };
    (cover * zoom).max(1.0)
}

/// What could spoil the movie, found by the analysis.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Quality {
    /// Frames that stand out from their steady neighbours (a flash, headlights).
    pub outliers: Vec<usize>,
    /// Frames with more than 1 % at white.
    pub clipped: Vec<usize>,
    /// The largest share at white of any frame.
    pub clipped_most: f32,
    /// (before which frame, how many missing): pauses in the capture.
    pub missing: Vec<(usize, usize)>,
}

/// How far (stops) a frame must stand out to count as odd.
pub const OUTLIER_STOPS: f64 = 0.4;

/// Most frames put into one gap; a longer pause is a cut.
pub const MAX_FILL: usize = 12;

/// The frames that stand out from their neighbours ([`Quality::outliers`]). A held disc's exposure changes
/// from frame to frame on purpose: only what the deflicker leaves of that counts.
#[must_use]
pub fn odd_frames(a: &Analysis) -> Vec<usize> {
    lapsewerk_core::quality::outliers(&steady_brightness(a), OUTLIER_STOPS)
}

/// Every frame's brightness as [`odd_frames`] looks at it.
pub(crate) fn steady_brightness(a: &Analysis) -> std::borrow::Cow<'_, [Option<f64>]> {
    match &a.disc {
        Some(d) if d.by_light => apply(&a.compensated, &a.corrections).into(),
        _ => a.compensated.as_slice().into(),
    }
}

/// The analysis's warnings for the frames of `seq`.
#[must_use]
pub fn quality(a: &Analysis, frames: &[sequence::Frame]) -> Quality {
    quality_with(a, frames, &[])
}

/// [`quality`], with `skipped` (before which frame, how many) unreadable photos left out: gaps,
/// whatever the capture times say.
#[must_use]
pub fn quality_with(a: &Analysis, frames: &[sequence::Frame], skipped: &[(usize, usize)]) -> Quality {
    let clipped: Vec<usize> = a
        .as_shot
        .clipped
        .iter()
        .enumerate()
        .filter(|(_, c)| c.is_some_and(|c| c > 0.01))
        .map(|(i, _)| i)
        .collect();
    let clipped_most = a.as_shot.clipped.iter().flatten().fold(0.0f32, |m, c| m.max(*c));
    Quality {
        outliers: odd_frames(a),
        clipped,
        clipped_most,
        missing: gaps_to_fill(frames, skipped),
    }
}

/// The pauses in the capture of `frames` (before which frame, how many missing) that `--fill-gaps`
/// fills, with `skipped` (before which frame, how many) unreadable photos left out: gaps, whatever the
/// capture times say. Known from the capture times alone, before anything is measured (the app's
/// step 1 says the video's length with them as the export makes it).
#[must_use]
pub fn gaps_to_fill(frames: &[sequence::Frame], skipped: &[(usize, usize)]) -> Vec<(usize, usize)> {
    let times: Vec<Option<i64>> = frames.iter().map(|f| f.captured_ms).collect();
    let timing = sequence::timing(frames);
    let interval = timing.as_ref().map_or(0, |t| t.interval_ms);
    // The pauses that set test shots apart are no missing frames: not filled (blending a test shot
    // into the series' start), they are left out instead ([`sequence::stray_ends`]).
    let stray = timing
        .as_ref()
        .map(|t| sequence::stray_ends(frames, t))
        .unwrap_or_default();
    let n_frames = frames.len();
    let in_stray = |at: usize| at <= stray.lead || (stray.trail > 0 && at >= n_frames - stray.trail);
    let mut m = lapsewerk_core::quality::missing_frames(&times, interval, MAX_FILL);
    m.retain(|(at, _)| !in_stray(*at));
    for &(at, n) in skipped {
        match m.iter_mut().find(|(f, _)| *f == at) {
            Some(g) => g.1 = g.1.max(n),
            None => m.push((at, n.min(MAX_FILL))),
        }
    }
    m.sort_unstable();
    m
}

/// The frames' common size as measured (the video is cut from it): every frame rendered must have
/// the same shape, or the movie would stop at the first one that does not (a camera turned upright
/// or pointed at the zenith flips the orientation in EXIF).
pub fn frame_size(sizes: &[Option<(usize, usize)>]) -> Result<(usize, usize), String> {
    let (first, size) = sizes
        .iter()
        .enumerate()
        .find_map(|(i, s)| s.map(|s| (i, s)))
        .ok_or("no frame could be rendered")?;
    let aspect = |(w, h): (usize, usize)| w as f64 / h.max(1) as f64;
    let other: Vec<String> = sizes
        .iter()
        .enumerate()
        .filter_map(|(i, s)| {
            s.filter(|s| (aspect(*s) / aspect(size) - 1.0).abs() > 0.02)
                .map(|s| (i, s))
        })
        .take(5)
        .map(|(i, (w, h))| format!("frame {} ({w}×{h})", i + 1))
        .collect();
    if !other.is_empty() {
        return Err(format!(
            "frames of another shape than frame {} ({}×{}): {}; crop them alike in LightCraft or leave them out (frames from 1)",
            first + 1,
            size.0,
            size.1,
            other.join(", ")
        ));
    }
    Ok(size)
}

/// How far above its surroundings a raw sample must be to count as a hot pixel: 2 % of the sensor's
/// range (about 330 of 16383 on a 14-bit raw).
pub const HOT_PIXEL_EXCESS: f32 = 0.02;

/// Up to `count` frames to look for hot pixels in: from the third of the sequence with the most light
/// gathered per frame (exposure time × ISO ÷ aperture²: hot pixels grow with exposure time and gain),
/// spread out over it so that stars have moved between them.
pub fn hot_pixel_frames(frames: &[sequence::Frame], count: usize) -> Vec<usize> {
    let mut by_exposure: Vec<(usize, f64)> = frames
        .iter()
        .enumerate()
        .map(|(i, f)| {
            let e = f
                .exposure
                .map_or(0.0, |e| e.shutter_s * e.iso / (e.aperture * e.aperture));
            (i, e)
        })
        .collect();
    by_exposure.sort_by(|a, b| b.1.total_cmp(&a.1));
    let third = by_exposure.len().div_ceil(3).max(count.min(by_exposure.len()));
    let mut top: Vec<usize> = by_exposure.iter().take(third).map(|(i, _)| *i).collect();
    top.sort_unstable();
    if top.len() <= count {
        return top;
    }
    (0..count)
        .filter_map(|k| top.get(k * (top.len() - 1) / (count - 1).max(1)).copied())
        .collect()
}

pub fn apply(values: &[Option<f64>], corrections: &[f64]) -> Vec<Option<f64>> {
    values
        .iter()
        .zip(corrections)
        .map(|(m, c)| m.map(|m| m + c))
        .collect()
}

/// How many stops darker than shot the frames are measured: a stop over the brightest keyframe
/// look, at least [`MEASURE_HEADROOM`], at most 8; none when no keyframe look brightens the
/// frames (`brightest` at most 0). Nothing then burns out that was not burnt out as shot, and
/// frames measured darker sink towards black, where the measurement stops following exposure: a
/// real sunrise (A7 IV, measured about six stops under white) measured 1.5 stops darker kept
/// several times the flicker.
fn measure_headroom(brightest: f64) -> f64 {
    if !brightest.is_finite() {
        MEASURE_HEADROOM
    } else if brightest <= 0.0 {
        0.0
    } else {
        (1.0 + brightest).clamp(MEASURE_HEADROOM, 8.0)
    }
}

#[cfg(test)]
mod tests {
    /// The hint for a sky mask with a moving camera names the photos to look at, as the range each photo alone is
    /// searched in (it reaches past the movement).
    #[test]
    fn a_moving_camera_under_a_sky_mask_names_its_photos() {
        use lapsewerk_develop::SkyCamera;
        let part = |moving: Vec<(usize, usize)>, still| super::sky_words(&SkyCamera { moving, still });
        let said = part(vec![(16, 48)], true).join("\n");
        assert!(
            said.contains("in photos 17–49") && said.contains("sky of photos 17–49"),
            "{said}"
        );
        assert!(said.contains("a little past the movement"), "{said}");
        assert_eq!(part(Vec::new(), true).len(), 1);
        assert_eq!(
            super::photo_ranges(&[(3, 3), (8, 12), (20, 24)], 2, "parts"),
            "4, 9–13, … (3 parts)"
        );
    }

    #[test]
    fn colour_flicker_is_said_by_brightness_from_day_into_night() {
        // 90 frames from bright to dark (6 stops), the colour calm by day and noisy by night.
        let perceived: Vec<Option<f64>> = (0..90).map(|i| Some(-f64::from(i) / 15.0)).collect();
        let colour: Vec<Option<(f64, f64)>> = (0..90)
            .map(|i| {
                let noise = if i >= 60 {
                    if i % 2 == 0 { 1.0 } else { -1.0 }
                } else {
                    0.0
                };
                Some((f64::from(i) * 0.01, noise))
            })
            .collect();
        let [bright, dim, dark] = super::colour_by_light(&colour, &perceived).unwrap();
        // The dim part's last frame reaches into the night's first: a little there.
        assert!(bright < 1e-9 && dim < 0.3, "{bright} {dim}");
        assert!((dark - 4.0).abs() < 0.2, "{dark}");
        // Little change of brightness: one part only.
        let flat: Vec<Option<f64>> = (0..90).map(|_| Some(-1.0)).collect();
        assert!(super::colour_by_light(&colour, &flat).is_none());
    }

    #[test]
    fn single_frames_jumping_in_colour_are_told_from_noise() {
        let perceived: Vec<Option<f64>> = (0..90).map(|i| Some(-f64::from(i) / 15.0)).collect();
        // Night noise alone (every frame alike): noise, no frames named.
        let noisy: Vec<Option<(f64, f64)>> = (0..90)
            .map(|i| Some((0.0, if i >= 60 && i % 2 == 0 { 1.0 } else { 0.0 })))
            .collect();
        assert_eq!(super::dark_colour_jumps(&noisy, &perceived), (Vec::new(), false));
        // A little noise, and two frames that jump far from both neighbours (a lit cloud): those.
        let jumps: Vec<Option<(f64, f64)>> = (0..90_u32)
            .map(|i| {
                let small = f64::from((i * 7919) % 13) / 13.0 * 0.2;
                let jump = if i == 70 || i == 81 { 3.0 } else { 0.0 };
                Some((small, jump))
            })
            .collect();
        assert_eq!(super::dark_colour_jumps(&jumps, &perceived), (vec![70, 81], true));
        // Wavering everywhere with a few larger steps: those named, but not as most of it.
        let waver: Vec<Option<(f64, f64)>> = (0..90_u32)
            .map(|i| {
                let w = if i >= 60 {
                    1.8 * (1.3 * f64::from(i)).sin()
                } else {
                    0.0
                };
                Some((0.0, w + if i == 75 { 4.0 } else { 0.0 }))
            })
            .collect();
        let (named, most) = super::dark_colour_jumps(&waver, &perceived);
        assert!(!most && named.contains(&75), "{named:?}");
        // Little change of brightness: no parts, nothing named.
        let flat: Vec<Option<f64>> = (0..90).map(|_| Some(-1.0)).collect();
        assert_eq!(super::dark_colour_jumps(&jumps, &flat), (Vec::new(), false));
    }

    #[test]
    fn long_frame_lists_are_said_in_runs() {
        assert_eq!(super::frames_said(&[0, 4, 8]), "[1, 5, 9]");
        let all: Vec<usize> = (0..230).collect();
        assert_eq!(super::frames_said(&all), "[1-230] (230 in all)");
        let holed: Vec<usize> = (0..230).filter(|f| *f != 83).collect();
        assert_eq!(super::frames_said(&holed), "[1-83, 85-230] (229 in all)");
        let every_other: Vec<usize> = (0..60).map(|k| k * 2).collect();
        let said = super::frames_said(&every_other);
        assert!(
            said.starts_with("[1, 3, 5,") && said.ends_with(", …] (60 in all)"),
            "{said}"
        );
    }

    #[test]
    fn the_light_scale_ignores_a_flash() {
        let mut scene: Vec<f64> = (0..100).map(|i| -f64::from(i) * 0.05).collect();
        scene[50] = 10.0;
        let w = super::light_shares(&scene);
        assert!(w[0] > 0.95 && w[99] < 0.05, "{} {}", w[0], w[99]);
    }

    #[test]
    fn day_lift_needs_daylight() {
        let ev = |t: f64, n: f64, iso: f64| scene_ev(&exposure::Exposure::new(t, n, iso).unwrap());
        // f/8, 1/250 s, ISO 100: a sunny day, lifted fully.
        assert!((ev(1.0 / 250.0, 8.0, 100.0) - 13.97).abs() < 0.01);
        assert!((daylight_share(ev(1.0 / 250.0, 8.0, 100.0)) - 1.0).abs() < 1e-12);
        // f/2.8, 2 s, ISO 400: a lit square at night, as bright as the camera made it: no day lift.
        assert!(daylight_share(ev(2.0, 2.8, 400.0)).abs() < 1e-12);
        // Dusk at f/4, 1/15 s, ISO 400 (EV 5.9): not a day yet.
        assert!(daylight_share(ev(1.0 / 15.0, 4.0, 400.0)) < 0.01);
    }

    #[test]
    fn headroom_follows_the_brightest_look() {
        assert!(
            super::measure_headroom(0.0).abs() < 1e-9,
            "no look brightens: none"
        );
        assert!(super::measure_headroom(-1.0).abs() < 1e-9);
        assert!((super::measure_headroom(0.3) - super::MEASURE_HEADROOM).abs() < 1e-9);
        assert!((super::measure_headroom(4.0) - 5.0).abs() < 1e-9);
        assert!((super::measure_headroom(6.0) - 7.0).abs() < 1e-9);
        assert!((super::measure_headroom(20.0) - 8.0).abs() < 1e-9);
        assert!((super::measure_headroom(f64::NAN) - super::MEASURE_HEADROOM).abs() < 1e-9);
    }

    use super::*;

    #[test]
    fn the_hand_shapes_gains_run_between_the_frames_measured() {
        assert!(gains_between(&[], 5).is_none());
        let g = gains_between(&[(2, 0.7), (6, 1.0)], 9).unwrap();
        assert_eq!(g.len(), 9);
        assert!((g[0] - 0.7).abs() < 1e-12 && (g[2] - 0.7).abs() < 1e-12);
        assert!((g[4] - 0.85).abs() < 1e-12, "{g:?}");
        assert!((g[8] - 1.0).abs() < 1e-12);
        assert_eq!(gains_between(&[(3, 0.8)], 5).unwrap(), vec![0.8; 5]);
    }

    #[test]
    fn a_camera_step_brightens_the_blacks_back_over_two_dozen_frames() {
        // A whole stop less brightening from frame 50 on (a camera step without EXIF).
        let steps: Vec<f64> = (0..100).map(|i| if i < 50 { 0.6 } else { -0.4 }).collect();
        let b = smoothed_triangle(&steps, BRIGHTENING_RADIUS);
        let most = b.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f64::max);
        // Over ±4 frames it fell 0.11 a frame; now under a twelfth of the step.
        assert!(most < 0.085, "{most}");
        assert!((b[10] - 0.6).abs() < 1e-12 && (b[90] + 0.4).abs() < 1e-12);
        assert!(smoothed_triangle(&[], 12).is_empty());
        assert!((smoothed_triangle(&[0.3], 12)[0] - 0.3).abs() < 1e-12);
    }

    #[test]
    fn the_output_never_goes_among_the_photos() {
        let dir = std::env::temp_dir().join(format!("lapsewerk-studio-target-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let photo = dir.join("dir_000001.tif");
        std::fs::write(&photo, b"x").unwrap();
        let photos = vec![photo.clone()];
        // A sequence into the photos' folder (however written), a movie over a photo, no path.
        assert!(check_target(&photos, &dir, true).is_err());
        assert!(check_target(&photos, &dir.join("..").join(dir.file_name().unwrap()), true).is_err());
        assert!(check_target(&photos, &photo, false).is_err());
        assert!(check_target(&photos, Path::new(""), true).is_err());
        assert!(check_target(&photos, Path::new("/"), true).is_err());
        assert!(check_target(&photos, Path::new("/tmp"), true).is_err());
        // The system's own trees: refused for frames and movies alike.
        for p in ["/dev/null", "/proc/x", "/sys/x"] {
            assert!(check_target(&photos, Path::new(p), false).is_err(), "{p}");
            assert!(check_target(&photos, Path::new(p), true).is_err(), "{p}");
        }
        // A folder of its own inside, or a movie beside them: fine.
        assert!(check_target(&photos, &dir.join("Lapsewerk-Export").join("clip"), true).is_ok());
        assert!(check_target(&photos, &dir.join("clip.mov"), false).is_ok());
        // Another series' folder.
        let other = dir.join("other");
        std::fs::create_dir_all(&other).unwrap();
        std::fs::write(other.join("ref.jpg"), b"x").unwrap();
        // One reference picture in a delivery folder is no series.
        assert!(check_target(&photos, &other, true).is_ok());
        for i in 1..5 {
            std::fs::write(other.join(format!("IMG_000{i}.JPG")), b"x").unwrap();
        }
        assert!(check_target(&photos, &other, true).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn upscaling_is_measured_like_the_export_fits() {
        // A 24 MP 3:2 frame covers 4K easily; a 640×400 one is scaled 6×; zoom adds to it.
        assert_eq!(upscale((6000, 4000), (3840, 2160), 1.0), 1.0);
        assert!((upscale((640, 400), (3840, 2160), 1.0) - 6.0).abs() < 1e-9);
        assert!((upscale((4000, 2250), (3840, 2160), 1.5) - 1.44).abs() < 1e-9);
        // An upright frame for an upright video.
        assert_eq!(upscale((4000, 6000), (2160, 3840), 1.0), 1.0);
    }

    #[test]
    fn raw_and_jpeg_pairs_give_one_frame_and_hidden_files_none() {
        let found: Vec<PathBuf> = [
            "DSC0002.JPG",
            "DSC0001.ARW",
            "DSC0001.JPG",
            "._DSC0001.ARW",
            ".DS_Store",
            "DSC0002.arw",
            "DSC0003.jpg",
            "notes.txt",
            "lapsewerk.json",
            "DSC0001.xmp",
        ]
        .iter()
        .map(|n| PathBuf::from("/seq").join(n))
        .collect();
        let (frames, beside) = pick_frames(found);
        let names: Vec<String> = frames
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, ["DSC0001.ARW", "DSC0002.arw", "DSC0003.jpg"]);
        assert_eq!(beside, 2);
    }

    #[test]
    fn frames_of_another_shape_are_found_before_rendering() {
        assert_eq!(
            frame_size(&[None, Some((768, 512)), Some((768, 513))]),
            Ok((768, 512))
        );
        let err = frame_size(&[Some((768, 512)), Some((512, 768)), None]).unwrap_err();
        assert!(err.contains("frame 2 (512×768)"), "{err}");
        assert!(frame_size(&[None, None]).is_err());
    }

    #[test]
    fn time_left_follows_the_rate_so_far() {
        let d = |s: f64| Duration::from_secs_f64(s);
        assert_eq!(estimate(d(10.0), 0, 100), None);
        assert_eq!(estimate(d(10.0), 25, 100), Some(d(30.0)));
        assert_eq!(estimate(d(10.0), 100, 100), Some(Duration::ZERO));
        assert_eq!(estimate(d(10.0), 101, 100), None);
    }
}
