//! The movie: every frame rendered at full quality as 16-bit sRGB on worker threads and handed to
//! the encoder in order.
//!
//! At most `jobs + 2` frames exist at a time (rendering or waiting for their turn), so memory stays
//! bounded however long the sequence is.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex};
use std::time::Instant;

use lapsewerk_core::temporal::Image16;
use lapsewerk_develop::{DeepSamples, DevelopPlan, Output, RenderJob, Sequence};
use lapsewerk_video::Encoder;

use crate::stage::Stage;
use crate::{CANCELLED, RenderArgs, Reporter, Step};

/// A rendered frame: 16-bit RGB samples, width, height.
type Frame = (Vec<u16>, usize, usize);

struct State {
    /// Next frame a worker takes.
    next: usize,
    /// Frames handed to the encoder.
    written: usize,
    /// A photo's renders, one for each output (`None`: not rendered for it).
    done: BTreeMap<usize, Vec<Option<Result<Frame, String>>>>,
    abort: bool,
}

/// What is corrected frame by frame.
#[derive(Clone, Copy)]
pub struct Corrections<'a> {
    /// Exposure offsets in stops (ramp, deflicker, day to night), per frame.
    pub offsets: &'a [f64],
    /// The part of `offsets` showing a frame brighter than its light (see
    /// [`crate::Corrected::brightening`]): what holding the blacks takes back.
    pub brightening: &'a [f64],
    /// Sensor dust to remove.
    pub dust: Option<&'a lapsewerk_core::dust::DustMap>,
    /// Regional deflicker, per frame and tile of `RenderArgs::regional`.
    pub regional: Option<&'a [Vec<f64>]>,
    /// Stabilization: how far to move the crop, per frame (thumb pixels).
    pub motion: Option<&'a [(f64, f64)]>,
    /// The sun's or the moon's way through the photos, to hold it still ([`RenderArgs::hold_disc`]).
    pub disc: Option<&'a crate::disc::DiscPath>,
    /// Per photo, its place between the darkest and brightest light (0..1), when the sharpening
    /// follows the light ([`crate::light_shares`]).
    pub light: Option<&'a [f64]>,
    /// The lively look's smoothing of coloured noise, per frame ([`lapsewerk_core::chroma::calm`]).
    pub calm: Option<&'a [f64]>,
}

/// One output of a render: how it is made and what its frames are developed with.
#[derive(Clone, Copy)]
pub struct Lane<'a> {
    pub plan: &'a DevelopPlan,
    pub args: &'a RenderArgs,
    pub fix: Corrections<'a>,
    /// A measuring render's size: its aspect ratio decides how the frames are scaled to cover the
    /// video's size; the excess is cropped at `args.position`.
    pub measured: (usize, usize),
}

/// Renders the movie, or several outputs in one go (sizes, crops, codecs): each photo is read once for all
/// of them ([`lapsewerk_develop::shared`]), each output is the one it would be by itself. Returns their
/// paths.
///
/// # Errors
/// When a frame cannot be rendered or written, or [`CANCELLED`]: that ends them all (movies not finished
/// are deleted, the frames of sequences stay).
pub fn render_lanes(
    seq: &mut Sequence,
    lanes: &[Lane<'_>],
    mut film: Option<&mut crate::film::Film>,
    rep: &dyn Reporter,
) -> Result<Vec<std::path::PathBuf>, String> {
    let n = seq.len();
    let mut out: Vec<Option<std::path::PathBuf>> = vec![None; lanes.len()];
    let mut runs: Vec<Run<'_, '_>> = Vec::new();
    let mut jobs: Vec<Vec<Mutex<Option<RenderJob>>>> = Vec::new();
    for (k, lane) in lanes.iter().enumerate() {
        if lanes.len() > 1 {
            rep.note(&format!(
                "output {} of {}: {}",
                k + 1,
                lanes.len(),
                lane.args.out.display()
            ));
        }
        match open(seq, *lane, film.take(), rep)? {
            Opened::There(path) => {
                if let Some(slot) = out.get_mut(k) {
                    *slot = Some(path);
                }
            }
            Opened::Run(run, work) => {
                runs.push(Run { at: k, ..*run });
                jobs.push(work);
            }
        }
    }
    if runs.is_empty() {
        return Ok(out.into_iter().flatten().collect());
    }
    let workers = lanes.iter().map(|l| l.args.jobs).max().unwrap_or(1);
    let started = Instant::now();
    let stoppers: Vec<_> = runs.iter().filter_map(|r| r.encoder.sink.stopper()).collect();
    cancellable(&stoppers, rep, || {
        develop(&mut runs, &jobs, (n, workers), rep)?;
        finish_all(runs, seq, started, lanes.len(), &mut out, rep)
    })?;
    Ok(out.into_iter().flatten().collect())
}

/// How long the movies' encoder may take over what it is at when the user cancels.
const LET_GO: std::time::Duration = std::time::Duration::from_secs(2);

/// Runs `work`; once the user cancels, the movies are stopped even while `work` waits for their encoder,
/// so cancelling always ends.
fn cancellable(
    movies: &[lapsewerk_video::Stopper],
    rep: &dyn Reporter,
    work: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    /// Ends the watch, also when `work` crashes.
    struct Over<'a>(&'a AtomicBool);
    impl Drop for Over<'_> {
        fn drop(&mut self) {
            self.0.store(true, Ordering::Relaxed);
        }
    }
    let over = AtomicBool::new(false);
    let stopped = AtomicBool::new(false);
    std::thread::scope(|scope| {
        if !movies.is_empty() {
            scope.spawn(|| {
                let tick = std::time::Duration::from_millis(50);
                let mut since = None;
                while !over.load(Ordering::Relaxed) {
                    if rep.cancelled() && since.get_or_insert_with(Instant::now).elapsed() >= LET_GO {
                        stopped.store(true, Ordering::Relaxed);
                        movies.iter().for_each(lapsewerk_video::Stopper::stop);
                        return;
                    }
                    std::thread::sleep(tick);
                }
            });
        }
        let _over = Over(&over);
        work()
    })
    .map_err(|e| {
        if stopped.load(Ordering::Relaxed) {
            CANCELLED.to_owned()
        } else {
            e
        }
    })
}

/// Closes every output once all photos went through (`out`: their paths, by output).
fn finish_all(
    runs: Vec<Run<'_, '_>>,
    seq: &Sequence,
    started: Instant,
    outputs: usize,
    out: &mut [Option<std::path::PathBuf>],
    rep: &dyn Reporter,
) -> Result<(), String> {
    // With several outputs one that fails does not take the finished others with it.
    let mut failed: Vec<String> = Vec::new();
    for run in runs {
        let at = run.at;
        if outputs > 1 {
            rep.note(&format!("output {} of {outputs}:", at + 1));
        }
        let path = match run.finish(seq, started, rep) {
            Ok(path) => path,
            Err(e) => match lapsewerk_video::kept_beside(&e).filter(|_| outputs > 1) {
                Some((_, path)) => {
                    rep.note(&e);
                    path
                }
                None => {
                    failed.push(e);
                    continue;
                }
            },
        };
        if let Some(slot) = out.get_mut(at) {
            *slot = Some(path);
        }
    }
    if failed.is_empty() {
        Ok(())
    } else {
        Err(failed.join("; "))
    }
}

/// An output while it is rendered.
struct Run<'a, 'f> {
    /// Which of the outputs.
    at: usize,
    args: &'a RenderArgs,
    fix: Corrections<'a>,
    n: usize,
    /// The first photo to render, and those after it kept as they are (resuming).
    start: usize,
    keep: std::collections::HashSet<usize>,
    held: Option<Vec<lapsewerk_core::disc::View>>,
    fine: bool,
    hdr_peak: Option<f32>,
    encoder: Out<'f>,
    stage: Stage,
    sky_frame: Option<usize>,
    in_film: bool,
    run_when: String,
    said_aside: Vec<String>,
}

enum Opened<'a, 'f> {
    /// Finished already (a sequence resumed that is whole).
    There(std::path::PathBuf),
    Run(Box<Run<'a, 'f>>, Vec<Mutex<Option<RenderJob>>>),
}

/// Everything before the first frame: the work size, the file or folder written to, the render jobs.
fn open<'a, 'f>(
    seq: &mut Sequence,
    Lane {
        plan,
        args,
        fix,
        measured: measured_size,
    }: Lane<'a>,
    film: Option<&'f mut crate::film::Film>,
    rep: &dyn Reporter,
) -> Result<Opened<'a, 'f>, String> {
    let in_film = film.is_some();
    let Corrections {
        offsets,
        motion,
        disc,
        light,
        ..
    } = fix;
    let n = seq.len();
    let v = args.video;
    let (mw, mh) = measured_size;
    if mw == 0 || mh == 0 {
        return Err("frame 0 rendered empty".into());
    }
    let held = disc
        .filter(|_| args.hold_disc)
        .and_then(|d| d.views((v.width, v.height), args.position, (mw, mh)));
    if let Some(d) = disc.filter(|_| args.hold_disc) {
        for line in crate::disc::words(d, held.as_ref(), v.width, args.position) {
            rep.note(&line);
        }
        if args.framing.is_some() || motion.is_some() {
            return Err("holding the disc still works without a camera move and without stabilizing".into());
        }
    }
    let held = held.map(|h| h.views);
    // The view held is a part of the photo: worked at the size that gives it the video's pixels, or
    // the photo's own when it has fewer.
    let (box_w, box_h, exact) = match held.as_ref().and_then(|v| v.first()) {
        Some(view) => {
            let (w, h) = (
                (v.width as f64 / view.width).ceil() as usize,
                (v.height as f64 / view.height).ceil() as usize,
            );
            let photo = seq.source_size(0).map_or((w, h), |(a, b)| {
                // As the measured picture lies (an upright photo's size is given lying).
                if (a >= b) == (mw >= mh) { (a, b) } else { (b, a) }
            });
            if photo.0 < w {
                rep.note(&format!(
                    "note:          the part of the photo shown has {:.0} pixels across for the video's {}: a smaller video would be as sharp",
                    photo.0 as f64 * view.width,
                    v.width
                ));
            }
            (w.min(photo.0), h.min(photo.1), false)
        }
        None => work_box(args, mw, mh, motion.is_some()),
    };
    // Stabilizing by whole pixels keeps the sharpness the same in every frame, but leaves up to half
    // a pixel of each jolt. In a smaller video that half pixel is a visible share of the picture
    // (a tripod bumped by wind jumps for one frame): below 2160 px on the long side the crop moves by
    // the exact amount by itself, as --subpixel does.
    let fine = motion.is_some() && (args.subpixel || v.width.max(v.height) < FINE_BELOW);
    if fine && !args.subpixel {
        rep.note(&format!(
            "stabilize:     shifted by fractions of a pixel (the video is under {FINE_BELOW} px on its long side, where a whole-pixel step would leave half a pixel of each jolt)"
        ));
    }
    // What each frame is worked at (the photo's shape around the video's): within what fits in
    // memory, or refused here rather than ended by the system halfway.
    if box_w.saturating_mul(box_h) > 120_000_000 {
        return Err(format!(
            "frames of {}x{} would be worked at {box_w}x{box_h} (the photos' shape around it), more than fits in memory; choose a size closer to the photos' shape",
            v.width, v.height
        ));
    }
    // Resuming what can't be resumed: refused before the folder is touched (its settings file
    // stays, so a finished delivery is not taken for a stopped one).
    if args.resume && !frame_by_frame(args) {
        return Err("resuming works without denoise, blend, star work and in-between frames (they use neighbouring frames over a window)".into());
    }
    // The output: a movie, or a folder of 16-bit TIFF frames (on any system; resumable).
    let mut sink = if let Some(film) = film {
        if args.sequence || args.resume {
            return Err("a series of a film has no output of its own".into());
        }
        Sink::Film(film)
    } else if args.sequence {
        let w = lapsewerk_video::FrameWriter::create_as(
            &args.out,
            v,
            args.frame_format,
            args.overwrite,
            args.resume,
            &manifest(args, plan, offsets, n),
        )
        .map_err(|e| e.to_string())?;
        // Pictures of another name there (another delivery): kept, but not this one's.
        let stem = format!("{}_", lapsewerk_video::frames::frame_stem(&args.out));
        let strangers = lapsewerk_video::frames::other_pictures(
            &args.out,
            &lapsewerk_video::frames::frame_stem(&args.out),
        );
        if !strangers.is_empty() {
            // Named (the first few): which files are meant is then plain.
            let more = strangers.len().saturating_sub(5);
            let shown = strangers.iter().take(5).cloned().collect::<Vec<_>>().join(", ");
            rep.note(&format!(
                "warning:       {} other picture file(s) in {} (not named {stem}…): {shown}{}; kept, but not part of this delivery; a folder of its own is clearer",
                strangers.len(),
                args.out.display(),
                if more > 0 { format!(" and {more} more") } else { String::new() }
            ));
        }
        for lock in lapsewerk_video::frames::taken_over_locks() {
            rep.note(&format!("lock:          a left-over lock taken over: {lock}"));
        }
        if w.removed() > 0 {
            rep.note(&format!(
                "replaced:      {} frame(s) of an earlier render in {} removed",
                w.removed(),
                args.out.display()
            ));
        }
        Sink::Frames(w)
    } else {
        if args.resume {
            return Err("resuming needs a frame sequence (--sequence)".into());
        }
        // The folder it goes into (by default one beside the photos) may not exist yet.
        if let Some(d) = args.out.parent().filter(|d| !d.as_os_str().is_empty()) {
            std::fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
        }
        Sink::Movie(Encoder::create(&args.out, v, args.overwrite).map_err(|e| e.to_string())?)
    };
    // Resuming: the frames there are kept, and rendering goes on where the next missing frame
    // comes from. Frames that blend their neighbours over a window (denoise, blend, star work,
    // in-between frames) would come out differently; repairs are fine: rendering starts at the
    // last good frame before the gap, so a replaced frame or a filled gap has its neighbours.
    // Resuming a sequence that is complete: nothing to render.
    let total = n + args.repair.fill.iter().map(|(_, m)| m).sum::<usize>();
    if let Sink::Frames(w) = &sink
        && args.resume
        && args.tween == 0
        && w.next() >= total
    {
        let there = w.next();
        // Frames past the end (one too many, from somewhere else): gone, so the edit gets this
        // render's frames only; named.
        if let Sink::Frames(w) = &mut sink {
            w.restart_at(total);
            note_past_end(w, rep, &[]);
        }
        // The delivery's own INFO.txt (its repairs, what made it, when) stays as it was; only a
        // folder without one gets it written.
        let info = args.out.join(lapsewerk_video::frames::INFO_FILE);
        let kept = lapsewerk_video::frames::read_text(&info).ok();
        let path = sink.finish()?;
        match kept {
            Some(text) if text.contains("made by") => {
                lapsewerk_video::frames::write_whole(&info, &text).map_err(|e| info_failed(&info, &e))?;
            }
            _ => note_delivery(&path, seq, args, "", None)?,
        }
        // The sequence's own length (frames past it were just named and removed).
        let _ = there;
        rep.note(&format!(
            "resume:        all {total} frames are there already: nothing to render ({})",
            path.display()
        ));
        return Ok(Opened::There(path));
    }
    // Frames of this render found edited and set aside on resuming: said as "changed" there, not
    // again as someone else's files.
    let mut said_aside: Vec<String> = Vec::new();
    let start = match &mut sink {
        Sink::Frames(w) if w.next() > 0 || !w.damaged_all().is_empty() => {
            if !frame_by_frame(args) {
                return Err("resuming works without denoise, blend, star work and in-between frames (they use neighbouring frames over a window)".into());
            }
            let there = w.next();
            let stem = lapsewerk_video::frames::frame_stem(&args.out);
            let path_of =
                |d: usize| lapsewerk_video::frames::frame_path_as(&args.out, &stem, d, args.frame_format);
            let name_of = |d: usize| {
                path_of(d)
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default()
            };
            // Each by name: those gone (deleted in a copy) apart from those damaged or cut short.
            // A whole frame not as written (retouched) was set aside as `….kept` just now: changed,
            // not gone.
            let aside = |d: usize| {
                let kept = format!("{}.kept", name_of(d));
                w.kept_foreign().iter().any(|k| k.starts_with(&kept))
            };
            let (changed, rest): (Vec<usize>, Vec<usize>) = w.damaged_all().iter().partition(|&&d| aside(d));
            let (missing, damaged): (Vec<usize>, Vec<usize>) =
                rest.iter().partition(|&&d| !path_of(d).exists());
            if !changed.is_empty() {
                let names: Vec<String> = changed.iter().map(|&d| name_of(d)).collect();
                said_aside.extend(names.iter().map(|n| format!("{n}.kept")));
                rep.note(&format!(
                    "changed:       {} frame(s) not as written (edited?): {}; set aside as .kept, made again",
                    names.len(),
                    names.join(", ")
                ));
            }
            if damaged.is_empty() && missing.is_empty() {
                if let Some(d) = w.damaged().filter(|_| changed.is_empty()) {
                    rep.note(&format!(
                        "damaged:       frame {} ({}) was damaged or cut short: made again from there",
                        d + 1,
                        name_of(d)
                    ));
                }
            } else {
                if !damaged.is_empty() {
                    let names: Vec<String> = damaged.iter().map(|&d| name_of(d)).collect();
                    rep.note(&format!(
                        "damaged:       {} frame(s) damaged or cut short: {}; made again",
                        names.len(),
                        names.join(", ")
                    ));
                }
                if !missing.is_empty() {
                    let names: Vec<String> = missing.iter().map(|&d| name_of(d)).collect();
                    rep.note(&format!(
                        "missing:       {} frame(s) gone from the folder: {}; made again",
                        names.len(),
                        names.join(", ")
                    ));
                }
            }
            let (from, written) = resume_point(&args.repair, n, there);
            w.restart_at(written);
            rep.note(&format!(
                "resume:        frames 1-{there} whole, rendering on from photo {} (video frame {})",
                from + 1,
                written + 1
            ));
            from
        }
        _ => 0,
    };
    let run_when = chrono::Local::now().format("%Y-%m-%d %H:%M:%S %z").to_string();
    // Whole frames after a damaged one are kept, not made again (only the damaged ones are): where
    // a photo is a video frame (no repairs, no in-between frames) and nothing hangs on each frame's
    // measured light (PQ's HDR10 figures).
    let keep: std::collections::HashSet<usize> = match &sink {
        Sink::Frames(w)
            if args.repair.replace.is_empty()
                && args.repair.fill.is_empty()
                && args.tween == 0
                && !matches!(v.transfer, lapsewerk_video::Transfer::Pq { .. }) =>
        {
            w.keepable().iter().copied().collect()
        }
        _ => std::collections::HashSet::new(),
    };
    if !keep.is_empty() {
        rep.note(&format!(
            "resume:        {} whole frame(s) after it kept, not made again (only the damaged and missing ones are)",
            keep.len()
        ));
    }
    // This run, from where it writes: a delivery made in two runs names both in its INFO.txt.
    // Frames kept between those it makes stay the earlier run's: each stretch it makes is noted,
    // and the earlier run again after it.
    if let Sink::Frames(w) = &sink {
        let earlier = lapsewerk_video::frames::runs(&args.out);
        // Which lens correction made them: a delivery before and after the lens database differs in
        // its geometry, said where the frames' runs are.
        let (lens, how) = seq.lens(0);
        let made = format!(
            "{}; lens {}: {}; lens profiles: {}; base look: {}{}",
            made_by(seq, &args.out),
            if lens.is_empty() { "unnamed" } else { lens.as_str() },
            match how {
                Some(false) => "corrected by the file",
                Some(true) if seq.lens_vignette() =>
                    "corrected by the lens database (distortion and vignetting)",
                Some(true) => "corrected by the lens database (distortion)",
                None => "not corrected",
            },
            lapsewerk_develop::lens_db::words(),
            if args.base_look { "on" } else { "off" },
            if args.base_look && args.lively {
                ", lively look"
            } else {
                ""
            }
        );
        let made = match seq.camera_profile() {
            Some(p) => format!("{made}; colour: {}", p.words()),
            None => made,
        };
        let mut i = w.next();
        while i < n {
            if keep.contains(&i) {
                i += 1;
                continue;
            }
            let start_at = i;
            while i < n && !keep.contains(&i) {
                i += 1;
            }
            // Noting a run from `start_at` drops the notes after it: the earlier runs there come
            // back after this stretch, each from where it began (three resumes keep all four).
            lapsewerk_video::frames::note_run(&args.out, start_at, &run_when, &made);
            if i < n
                && let Some((_, when, by)) = earlier.iter().rev().find(|(f, _, _)| *f <= i)
            {
                lapsewerk_video::frames::note_run(&args.out, i, when, by);
            }
            for (f, when, by) in earlier.iter().filter(|(f, _, _)| *f > i) {
                lapsewerk_video::frames::note_run(&args.out, *f, when, by);
            }
        }
    }
    let mut jobs = Vec::with_capacity(n);
    // HDR: rendered with LightCraft's HDR headroom up to the signal's peak, Rec. 2020, and carried
    // through the stages as `hdr::encode_frame` makes it (the encoder's table makes the signal).
    let hdr_peak = match v.transfer {
        lapsewerk_video::Transfer::Pq { peak } | lapsewerk_video::Transfer::Hlg { peak } => Some(peak),
        _ => None,
    };
    for i in 0..n {
        let mut settings = plan.settings(i, offsets.get(i).copied().unwrap_or(0.0));
        let output = match hdr_peak {
            Some(peak) => {
                settings.hdr.enabled = true;
                settings.hdr.max_ev = f64::from(peak).log2();
                Output::HdrRec2020
            }
            None => Output::Display16(lapsewerk_develop::OutputSpace::Srgb),
        };
        // Frames there already (resuming) are not rendered.
        let job = if i < start || keep.contains(&i) {
            None
        } else {
            let mut job = seq
                .render_job(i, settings, box_w, box_h, output)
                .map_err(|e| e.to_string())?;
            job.request.exact_size = exact;
            Some(job)
        };
        jobs.push(Mutex::new(job));
    }

    let mut encoder = Out {
        sink,
        fade: (!args.fade.is_off()).then(|| {
            (
                args.fade,
                video_frames(args, n),
                crate::film::Dimmer::new(args.video.transfer),
            )
        }),
        clip: ColourClip::new(hdr_peak.is_none()).with_camera_wb({
            let keyframes = seq.keyframe_frames();
            !keyframes.is_empty() && seq.camera_only_keyframes().len() == keyframes.len()
        }),
        sharpen: args.sharpen,
        // The sharpening along the light: per video frame (in-between frames take their photo's).
        sharpen_by: light
            .zip(args.sharpen_night.filter(|_| args.sharpen > 0.0))
            .map(|(l, night)| {
                let per = args.tween + 1;
                (0..l.len() * per)
                    .map(|f| {
                        // Full through the first half of the change of light (dusk keeps its crispness;
                        // the seams come with real night lights), weakening over the second.
                        let w = (2.0 * l.get(f / per).copied().unwrap_or(1.0)).min(1.0);
                        night + (args.sharpen - night) * w
                    })
                    .collect()
            }),
        // A resume counts the frames it keeps as the run that made them counted them.
        earlier: if args.sequence {
            ColourClip::load(&args.out)
        } else {
            Vec::new()
        },
    };
    // The frames before the resume's start stay as they are: counted as their run counted them.
    let before: Vec<_> = encoder.earlier.iter().copied().filter(|e| e.0 < start).collect();
    encoder.clip.shares.extend(before);
    let mut stage = Stage::new(args.denoise, args.blend, args.astro, &args.repair, args.tween);
    let mut sky_frame = None;
    if !args.transients.is_off() {
        let found = find_sky_at(seq, plan, offsets, measured_size, args);
        let moving = args.framing.is_some_and(|m| m.moves())
            || found
                .as_ref()
                .is_some_and(|(m, i)| sky_moves(seq, plan, offsets, measured_size, args, m, *i));
        let mut sky = found.map(|(m, _)| m);
        if sky.is_none() && !moving {
            sky = all_sky(seq, plan, offsets, measured_size, args);
            if sky.is_some() {
                rep.note("sky clean-up:  no land found: the whole picture is taken as sky");
            }
        }
        stage.set_transients(args.transients, sky, moving);
    }
    if args.denoise_stars && args.denoise.is_some() {
        let found = find_sky_at(seq, plan, offsets, measured_size, args);
        let moving = args.framing.is_some_and(|m| m.moves())
            || found
                .as_ref()
                .is_some_and(|(m, i)| sky_moves(seq, plan, offsets, measured_size, args, m, *i));
        let mut sky = found.map(|(m, _)| m);
        if sky.is_none() && !moving {
            sky = all_sky(seq, plan, offsets, measured_size, args);
            if sky.is_some() {
                rep.note("night sky:     no land found: the whole picture is taken as sky");
            }
        }
        stage.set_follow_stars(sky, moving);
    }
    if stage.wants_sky() {
        let found = find_sky_at(seq, plan, offsets, measured_size, args);
        sky_frame = found.as_ref().map(|(_, i)| *i);
        // Trails over a sky that moves in the frame keep to the area given as well.
        let moving = args.astro.trails.is_some()
            && found
                .as_ref()
                .is_some_and(|(m, i)| sky_moves(seq, plan, offsets, measured_size, args, m, *i));
        stage.set_sky(found.map(|(m, _)| m));
        stage.set_sky_moving(moving);
    }

    Ok(Opened::Run(
        Box::new(Run {
            at: 0,
            args,
            fix,
            n,
            start,
            keep,
            held,
            fine,
            hdr_peak,
            encoder,
            stage,
            sky_frame,
            in_film,
            run_when,
            said_aside,
        }),
        jobs,
    ))
}

/// Develops the photos on `workers` threads and hands them on in order, every photo to every output.
fn develop(
    runs: &mut [Run<'_, '_>],
    jobs: &[Vec<Mutex<Option<RenderJob>>>],
    (n, workers): (usize, usize),
    rep: &dyn Reporter,
) -> Result<(), String> {
    let window = workers + 2;
    // Photos every output has already are not rendered (resuming).
    let wanted: Vec<bool> = (0..n).map(|i| runs.iter().any(|r| r.wants(i))).collect();
    let start = runs.iter().map(|r| r.start).min().unwrap_or(0);
    let peaks: Vec<Option<f32>> = runs.iter().map(|r| r.hdr_peak).collect();
    let state = Mutex::new(State {
        next: start,
        written: start,
        done: BTreeMap::new(),
        abort: false,
    });
    let changed = Condvar::new();
    let mut error = None;
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                loop {
                    let i = {
                        let Ok(mut s) = state.lock() else { return };
                        while !s.abort && s.next < n && s.next >= s.written + window {
                            s = match changed.wait(s) {
                                Ok(s) => s,
                                Err(_) => return,
                            };
                        }
                        if s.abort || s.next >= n {
                            return;
                        }
                        s.next += 1;
                        s.next - 1
                    };
                    // Kept as it is: nothing to render (the writer keeps it in turn).
                    if !wanted.get(i).copied().unwrap_or(false) {
                        continue;
                    }
                    let work: Vec<Option<RenderJob>> = jobs
                        .iter()
                        .map(|j| j.get(i).and_then(|j| j.lock().ok().and_then(|mut j| j.take())))
                        .collect();
                    let there: Vec<bool> = work.iter().map(Option::is_some).collect();
                    let work: Vec<RenderJob> = work.into_iter().flatten().collect();
                    let count = work.len();
                    // A crash in one frame must not leave the writer waiting for it forever.
                    let mut rendered = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        lapsewerk_develop::shared::run_together(work)
                    }))
                    .unwrap_or_else(|_| {
                        (0..count)
                            .map(|_| Err("the renderer crashed".to_owned()))
                            .collect()
                    })
                    .into_iter();
                    let frames = there
                        .iter()
                        .zip(&peaks)
                        .map(|(there, peak)| {
                            there
                                .then(|| rendered.next())
                                .flatten()
                                .map(|r| frame_of(r, *peak))
                        })
                        .collect();
                    if let Ok(mut s) = state.lock() {
                        s.done.insert(i, frames);
                    }
                    changed.notify_all();
                }
            });
        }

        // Counted from where this run starts, so a resume's speed and time left are right; frames
        // kept as they are count neither (the count is of frames made).
        let to_make = wanted.iter().filter(|w| **w).count();
        let mut made = 0;
        rep.progress(Step::Render, 0, to_make);
        for i in start..n {
            if rep.cancelled() {
                if let Ok(mut s) = state.lock() {
                    s.abort = true;
                }
                changed.notify_all();
                error = Some(CANCELLED.to_owned());
                break;
            }
            let wanted = wanted.get(i).copied().unwrap_or(false);
            let frames: Vec<Option<Result<Frame, String>>> = if wanted {
                let Ok(mut s) = state.lock() else {
                    error = Some("worker state poisoned".to_owned());
                    break;
                };
                loop {
                    if let Some(f) = s.done.remove(&i) {
                        break f;
                    }
                    s = match changed.wait(s) {
                        Ok(s) => s,
                        Err(_) => break Vec::new(),
                    };
                }
            } else {
                Vec::new()
            };
            let result = hand_on(runs, i, frames);
            if let Ok(mut s) = state.lock() {
                s.written = i + 1;
                if result.is_err() {
                    s.abort = true;
                }
            }
            changed.notify_all();
            if let Err(e) = result {
                error = Some(e);
                break;
            }
            if wanted {
                made += 1;
                rep.progress(Step::Render, made, to_make);
            }
        }
    });
    // (Dropping the encoders deletes the partial movies.)
    error.map_or(Ok(()), Err)
}

/// One photo's renders to their outputs, side by side when there are several.
fn hand_on(
    runs: &mut [Run<'_, '_>],
    i: usize,
    frames: Vec<Option<Result<Frame, String>>>,
) -> Result<(), String> {
    let mut frames = frames.into_iter();
    if let [run] = runs {
        return run.take(i, frames.next().flatten());
    }
    let count = runs.len();
    std::thread::scope(|scope| {
        let parts: Vec<_> = runs
            .iter_mut()
            .map(|run| {
                let frame = frames.next().flatten();
                let out = run.args.out.clone();
                scope.spawn(move || {
                    run.take(i, frame)
                        .map_err(|e| format!("output {} of {count} ({}): {e}", run.at + 1, out.display()))
                })
            })
            .collect();
        parts
            .into_iter()
            .map(|p| {
                p.join()
                    .unwrap_or_else(|_| Err("writing a frame crashed".to_owned()))
            })
            .collect::<Vec<_>>()
            .into_iter()
            .collect()
    })
}

impl Run<'_, '_> {
    /// Whether photo `i` is rendered (not there already, resuming).
    fn wants(&self, i: usize) -> bool {
        i >= self.start && !self.keep.contains(&i)
    }

    /// Photo `i` as rendered (`None`: not rendered, there already), corrected, cropped and handed on.
    fn take(&mut self, i: usize, frame: Option<Result<Frame, String>>) -> Result<(), String> {
        if i < self.start {
            return Ok(());
        }
        if self.keep.contains(&i) {
            return self.encoder.keep();
        }
        let Corrections {
            brightening,
            dust,
            regional,
            motion,
            light,
            calm,
            ..
        } = self.fix;
        let Self {
            args,
            n,
            ref held,
            fine,
            hdr_peak,
            ref mut encoder,
            ref mut stage,
            ..
        } = *self;
        let v = args.video;
        let (mut rgb, w, h) = match frame {
            Some(Ok(f)) => f,
            Some(Err(e)) => return Err(format!("frame {}: {e}", i + 1)),
            None => return Err("render job missing".into()),
        };

        // Dust first: it sits on the sensor, in the whole frame, before anything moves.
        if let Some(map) = dust {
            map.apply_srgb16(&mut rgb, w, h);
        }
        // Black stays black in a frame shown brighter than shot (before anything blends).
        if args.hold_blacks
            && let Some(&o) = brightening.get(i)
            && o > 0.0
        {
            let pedestal = lapsewerk_core::blacks::pedestal(o, lapsewerk_core::blacks::darkest(&rgb, w));
            lapsewerk_core::blacks::hold(&mut rgb, pedestal, hdr_peak.map_or(1.0, f64::from));
        }
        // Regional deflicker on the whole render, so tiles keep their place when cropping.
        if let (Some(grid), Some(stops)) = (args.regional, regional.and_then(|r| r.get(i))) {
            lapsewerk_core::regional::apply_srgb16(&mut rgb, w, h, grid, stops);
        }
        // The base look's night: deeper dark tones the further a day-to-night series is
        // into the night (SDR; an HDR delivery keeps its own blacks).
        if args.base_look
            && hdr_peak.is_none()
            && let Some(&l) = light.and_then(|l| l.get(i))
        {
            lapsewerk_core::blacks::deepen(&mut rgb, lapsewerk_core::blacks::night_share(l));
        }
        if let Some(&much) = calm.and_then(|c| c.get(i)) {
            lapsewerk_core::chroma::calm(&mut rgb, w, much);
        }
        if let Some(view) = held.as_ref().and_then(|v| v.get(i)) {
            let win = lapsewerk_core::framing::Window {
                left: view.left * w as f64,
                top: view.top * h as f64,
                width: view.width * w as f64,
                height: view.height * h as f64,
            };
            lapsewerk_core::framing::resample(&rgb, w, h, win, v.width, v.height)
                .and_then(|data| Image16::new(v.width, v.height, data))
                .ok_or_else(|| format!("frame {}: cannot scale the view", i + 1))
                .and_then(|frame| {
                    stage
                        .push(i, frame)
                        .into_iter()
                        .try_for_each(|f| encoder.push(&f.data, f.width))
                })
        } else if w < v.width || h < v.height {
            Err(format!(
                "frame {} renders {w}×{h}, smaller than the {}×{} video",
                i + 1,
                v.width,
                v.height
            ))
        } else {
            if let Some(mv) = args.framing {
                let view = mv.at_frame(i, n);
                let aspect = v.width as f64 / v.height as f64;
                let mut win = lapsewerk_core::framing::window(view, w as f64, h as f64, aspect);
                if let Some(c) = motion.and_then(|m| m.get(i)) {
                    let scale = lapsewerk_core::stabilize::SIZE as f64;
                    win.left = (win.left - c.0 * w as f64 / scale).clamp(0.0, w as f64 - win.width);
                    win.top = (win.top - c.1 * h as f64 / scale).clamp(0.0, h as f64 - win.height);
                }
                lapsewerk_core::framing::resample(&rgb, w, h, win, v.width, v.height)
                    .and_then(|data| Image16::new(v.width, v.height, data))
                    .ok_or_else(|| format!("frame {}: cannot scale the view", i + 1))
                    .and_then(|frame| {
                        stage
                            .push(i, frame)
                            .into_iter()
                            .try_for_each(|f| encoder.push(&f.data, f.width))
                    })
            } else {
                let mut left = offset(w - v.width, args.position.0);
                let mut top = offset(h - v.height, args.position.1);
                // Stabilization: the crop moves against the shake (thumb pixels scaled to this
                // render), by whole pixels (no resampling, so no sharpness changing frame to
                // frame), never past the frame.
                let shake = motion.and_then(|m| m.get(i)).map(|c| {
                    let scale = lapsewerk_core::stabilize::SIZE as f64;
                    (c.0 * w as f64 / scale, c.1 * h as f64 / scale)
                });
                // Sub-pixel (asked for): the exact shift, resampled 1:1 (Lanczos). Steadier,
                // at the cost of a slightly softer picture that varies a little frame to frame.
                let sub = shake.filter(|_| fine).map(|(dx, dy)| {
                    let win = lapsewerk_core::framing::Window {
                        left: (left as f64 - dx).clamp(0.0, (w - v.width) as f64),
                        top: (top as f64 - dy).clamp(0.0, (h - v.height) as f64),
                        width: v.width as f64,
                        height: v.height as f64,
                    };
                    lapsewerk_core::framing::resample(&rgb, w, h, win, v.width, v.height)
                        .and_then(|data| Image16::new(v.width, v.height, data))
                        .ok_or_else(|| format!("frame {}: cannot shift the crop", i + 1))
                });
                if let Some((dx, dy)) = shake.filter(|_| !fine) {
                    left = left
                        .saturating_add_signed(-(dx.round() as isize))
                        .min(w - v.width);
                    top = top
                        .saturating_add_signed(-(dy.round() as isize))
                        .min(h - v.height);
                }
                sub.unwrap_or_else(|| crop(&rgb, w, left, top, v.width, v.height))
                    .and_then(|frame| {
                        stage
                            .push(i, frame)
                            .into_iter()
                            .try_for_each(|f| encoder.push(&f.data, f.width))
                    })
            }
        }
    }

    /// The rest once every photo went through: the frames held back, the file closed, what is said of it.
    fn finish(
        self,
        seq: &Sequence,
        started: Instant,
        rep: &dyn Reporter,
    ) -> Result<std::path::PathBuf, String> {
        let Self {
            args,
            fix: self_fix,
            n,
            mut encoder,
            mut stage,
            sky_frame,
            in_film,
            run_when,
            said_aside,
            ..
        } = self;
        let light = self_fix.light;
        let v = args.video;
        for f in stage.finish() {
            encoder.push(&f.data, f.width)?;
        }
        let Out { sink, clip, .. } = encoder;
        if args.sequence {
            clip.save(&args.out);
        }
        let astro = args.astro;
        if args.denoise.is_some() || args.blend > 1 || astro != crate::stage::AstroParams::default() {
            let what = [
                astro.light_pollution.map(|(_, amount)| {
                    let missed = if stage.unfitted > 0 {
                        format!(
                            " ({} frames could not be fitted, left as they were)",
                            stage.unfitted
                        )
                    } else {
                        String::new()
                    };
                    format!("light pollution {:.0} % out{missed}", amount * 100.0)
                }),
                astro.reduce_stars.map(|amount| {
                    format!(
                        "stars dimmed by {:.0} % ({:.0} a frame)",
                        amount * 100.0,
                        stage.stars as f64 / n as f64
                    )
                }),
                astro.trails.map(|t| {
                    if t == 0 {
                        "star trails (endless)".to_owned()
                    } else {
                        format!("star trails fading over {t} frames")
                    }
                }),
                args.denoise.map(|d| {
                    format!(
                        "denoise {} frames each side (tolerance {})",
                        d.radius, d.tolerance
                    )
                }),
                (args.blend > 1).then(|| format!("blend {} frames", args.blend)),
                (astro.light_pollution.is_some() || astro.reduce_stars.is_some() || astro.trails.is_some())
                    .then(|| {
                        stage.sky_share().map_or_else(
                            || "no sky found (looked in 5 frames): in the sky area given".to_owned(),
                            |c| match sky_frame.filter(|i| *i > 0) {
                                // Found in a later frame: said, as a camera that moves would want to know.
                                Some(i) => format!(
                                    "in the sky found in frame {} (none in the first): {:.0} % of the frame",
                                    i + 1,
                                    c * 100.0
                                ),
                                None => format!("in the sky found ({:.0} % of the frame)", c * 100.0),
                            },
                        )
                    }),
            ];
            if stage.sky_moved() {
                rep.note(if astro.trails_area.is_some() {
                "note:          the sky lies elsewhere in later frames (the camera pans or tracks the stars): star trails keep within the area given (--sky) as well as the first frame's sky"
            } else {
                "warning:       the sky lies elsewhere in later frames (the camera pans or tracks the stars): star trails form in the first frame's sky, foreground lights that move into it leave trails; --sky (top share) keeps them out"
            });
            }
            rep.note(&format!(
                "frame stage:   {}; {:.2} s/frame",
                what.into_iter().flatten().collect::<Vec<_>>().join(", "),
                stage.time.as_secs_f64() / n as f64
            ));
        }
        if let Some(d) = stage.followed() {
            rep.note(&followed_words(args, d, n));
        }
        if let Some(t) = stage.transients() {
            for line in transient_words(args, t, n) {
                rep.note(&line);
            }
        }
        // Repairs can add frames (gaps filled): the movie's length is what was written.
        let written = usize::try_from(sink.frames()).unwrap_or(n);
        let clip_line = clip.words();
        if let Some(line) = &clip_line {
            rep.note(line);
        }
        if args.sharpen_night.is_some() && args.sharpen <= 0.0 {
            rep.note("note:          --sharpen-night only acts with --sharpen: ignored");
        }
        rep.note(&if args.sharpen > 0.0 {
        format!(
            "sharpen:       {} at the video's size{}; edges only: the noise of flat areas is left alone, and each pixel is held near its neighbours (no dark rings, at most faint seams beside very bright lights)",
            args.sharpen,
            args.sharpen_night.map_or(String::new(), |n| format!(
                " by day, {n} by night, following the scene's light{}",
                match light {
                    // Full through the first half of the change of light, weakening over the second.
                    Some(l) => l
                        .iter()
                        .position(|v| *v < 0.5)
                        .zip(l.iter().enumerate().min_by(|a, b| a.1.total_cmp(b.1)).map(|(i, _)| i))
                        .map_or_else(
                            || " (the light never falls far enough: full throughout)".to_owned(),
                            |(from, low)| format!(
                                " (weakening from frame {}, weakest at frame {}; from 1)",
                                from + 1,
                                low + 1
                            )
                        ),
                    None => " (not known here, so the same throughout)".to_owned(),
                }
            ))
        )
    } else {
        "sharpen:       off".to_owned()
    });
        if !args.repair.is_empty() {
            rep.note(&format!(
                "repairs:       {} odd frame(s) replaced, {} frame(s) put into gaps",
                args.repair.replace.len(),
                args.repair.fill.iter().map(|(_, m)| m).sum::<usize>()
            ));
        }
        let light = sink.light_level();
        let total = match &sink {
            Sink::Frames(w) => w.frames_total() as u64,
            Sink::Movie(e) => e.frames(),
            Sink::Film(_) => 0,
        };
        if let Sink::Frames(w) = &sink {
            note_past_end(w, rep, &said_aside);
        }
        if in_film {
            rep.note(&format!(
            "scene:         {written} frame{} into the film ({:.1} s; rendered in {:.1} s, {:.2} s/frame with {} job(s))",
            if written == 1 { "" } else { "s" },
            written as f64 * f64::from(v.fps_den) / f64::from(v.fps_num),
            started.elapsed().as_secs_f64(),
            started.elapsed().as_secs_f64() / n as f64,
            args.jobs
        ));
            return Ok(args.out.clone());
        }
        let path = sink.finish()?;
        if args.sequence {
            note_delivery(&path, seq, args, &run_when, clip_line.as_deref())?;
        }
        if let Some(l) = light {
            rep.note(&format!(
            "HDR10 light:   MaxCLL {} cd/m², MaxFALL {} cd/m² (measured over {} of {} frame(s){}{})",
            l.max_cll,
            l.max_fall,
            l.frames,
            total,
            if l.frames < total {
                "; INCOMPLETE: frames of an earlier render have no light log, --overwrite renders and measures all"
            } else {
                ""
            },
            if args.sequence {
                "; in HDR10.txt beside the frames, for the grading or delivery tool"
            } else {
                "; written into the movie"
            }
        ));
        }
        let elapsed = started.elapsed().as_secs_f64();
        rep.note(&format!(
            "{}{} ({}×{}, {} frame{}, {:.1} s; rendered in {elapsed:.1} s, {:.2} s/frame with {} job(s))",
            if args.sequence {
                "frames:        "
            } else {
                "movie:         "
            },
            path.display(),
            v.width,
            v.height,
            written,
            if written == 1 { "" } else { "s" },
            written as f64 * f64::from(v.fps_den) / f64::from(v.fps_num),
            elapsed / n as f64,
            args.jobs
        ));
        if args.sequence {
            let curve = match (args.frame_format, v.transfer) {
                (lapsewerk_video::frames::FrameFormat::Exr, t) => {
                    if t.is_hdr() {
                        "linear display light, Rec. 2020"
                    } else {
                        "linear display light, Rec. 709"
                    }
                }
                (_, t) => match t {
                    lapsewerk_video::Transfer::Srgb => "sRGB",
                    lapsewerk_video::Transfer::Rec709 => "Rec. 709 (BT.1886)",
                    lapsewerk_video::Transfer::Pq { .. } => "PQ, Rec. 2020",
                    lapsewerk_video::Transfer::Hlg { .. } => "HLG, Rec. 2020",
                },
            };
            // As the movie's line: kind, size, rate, count, timecode, curve.
            rep.note(&format!(
            "delivery:      {} frames, {}x{}, {:.3} fps ({}/{}), {written} frame{}, timecode {}, curve {curve}; all details in {} beside them",
            args.frame_format.name(),
            v.width,
            v.height,
            f64::from(v.fps_num) / f64::from(v.fps_den.max(1)),
            v.fps_num,
            v.fps_den,
            if written == 1 { "" } else { "s" },
            timecode_range(&v, written),
            lapsewerk_video::frames::INFO_FILE
        ));
        } else {
            rep.note(&format!("delivery:      {}", movie_delivery(&v, written)));
            // A timecode is asked for an edit or a broadcast, which expect Rec. 709: sRGB is the
            // default for HEVC (to share), said here rather than found in the grade.
            if v.timecode.is_some() && matches!(v.transfer, lapsewerk_video::Transfer::Srgb) {
                rep.note(
                "note:          the curve is sRGB (the default for sharing); an edit or broadcast with this timecode most likely expects Rec. 709: --transfer rec709",
            );
            }
        }
        Ok(path)
    }
}

/// How many video frames `n` photos make: with those put into gaps and in between.
#[must_use]
pub fn video_frames(args: &RenderArgs, n: usize) -> usize {
    let photos = n + args.repair.fill.iter().map(|(_, m)| m).sum::<usize>();
    photos.saturating_sub(1) * (args.tween + 1) + 1
}

/// Whether each video frame is made from its photo alone, so a stopped render can go on anywhere: no
/// work that looks at neighbouring frames.
#[must_use]
pub fn frame_by_frame(args: &RenderArgs) -> bool {
    args.denoise.is_none()
        && args.blend <= 1
        && args.astro == crate::stage::AstroParams::default()
        && args.transients.is_off()
        && args.tween == 0
}

/// Every one of `frames` (from 0) counted from 1, runs shortened ("3, 7-9").
fn every_frame(frames: &[usize]) -> String {
    let mut runs: Vec<(usize, usize)> = Vec::new();
    for f in frames.iter().map(|f| f + 1) {
        match runs.last_mut() {
            Some((_, b)) if *b + 1 == f => *b = f,
            _ => runs.push((f, f)),
        }
    }
    runs.iter()
        .map(|&(a, b)| if a == b { a.to_string() } else { format!("{a}-{b}") })
        .collect::<Vec<_>>()
        .join(", ")
}

/// How the noise reduction followed the stars, for the log.
fn followed_words(args: &RenderArgs, d: &crate::stage::FollowDone, n: usize) -> String {
    if d.no_sky {
        return "night sky:     no sky found (looked in 5 frames): the stars are not followed, only what stands still is averaged".to_owned();
    }
    let left: Vec<usize> = d.left.iter().map(|f| f * (args.tween + 1)).collect();
    let mut words = if d.frames == 0 {
        "night sky:     too few stars (clouds, twilight, daylight): the sky is left as it is in every frame"
            .to_owned()
    } else {
        format!(
            "night sky:     noise averaged along the stars in {} frame(s), {:.1} others each on average ({} stars found again a frame)",
            d.frames,
            d.neighbours as f64 / d.frames as f64,
            d.stars / d.frames
        )
    };
    if d.frames > 0 && !left.is_empty() {
        words.push_str(&format!(
            "; too few stars (clouds, twilight), sky left as it is, in video frame(s) {} (from 1)",
            every_frame(&left)
        ));
    }
    format!("{words}; {:.2} s/frame", d.time.as_secs_f64() / n.max(1) as f64)
}

/// What was taken out of the sky, for the log: how much, and in which video frames (from 1).
fn transient_words(args: &RenderArgs, t: &crate::stage::TransientsDone, n: usize) -> Vec<String> {
    use lapsewerk_core::transient::LightTrails;
    if t.no_sky {
        return vec![
            "sky clean-up:  no sky found (looked in 5 frames): nothing taken out, light trails and birds stay".to_owned(),
        ];
    }
    // As numbered in the video: in-between frames come before every frame but the first.
    let said = |v: &[(usize, usize)]| {
        let frames: Vec<usize> = v.iter().map(|(f, _)| f * (args.tween + 1)).collect();
        (
            v.iter().map(|(_, k)| k).sum::<usize>(),
            v.len(),
            every_frame(&frames),
        )
    };
    let mut out = Vec::new();
    if args.transients.trails != LightTrails::Keep {
        let counted = |v: &[(usize, Vec<lapsewerk_core::transient::Streak>)]| -> Vec<(usize, usize)> {
            v.iter().map(|(f, s)| (*f, s.len())).collect()
        };
        let (k, f, list) = said(&counted(&t.trails));
        out.push(if k == 0 {
            format!("light trails:  none taken out ({} dark frame(s) looked through)", t.looked.0)
        } else {
            format!("light trails:  {k} taken out in {f} video frame(s): {list} (from 1); filled from the frames around them")
        });
        let (k, f, list) = said(&counted(&t.single));
        if k > 0 {
            out.push(format!(
                "light trails:  {k} seen in one frame only left in, possibly meteors, in {f} video frame(s): {list} (from 1); --remove-trails all takes them out too"
            ));
        }
        if args.transients.trails == LightTrails::All {
            out.push("note:          --remove-trails all takes meteors out as well".to_owned());
        }
    }
    if args.transients.birds {
        let (k, f, list) = said(&t.birds);
        out.push(if k == 0 {
            format!("birds:         none taken out ({} bright frame(s) looked through)", t.looked.1)
        } else {
            format!("birds:         {k} small dark thing(s) (birds, insects) taken out of the sky in {f} video frame(s): {list} (from 1)")
        });
    }
    out.push(format!(
        "sky clean-up:  {:.2} s/frame",
        t.time.as_secs_f64() / n.max(1) as f64
    ));
    out
}

/// The photo a resume renders from and the video frame that photo becomes, when `there` video
/// frames exist: repairs put frames into gaps (shifting the numbers) and replace frames from their
/// neighbours, so it starts at the last good photo (neither replaced nor after a gap) whose video
/// frame is not past those there.
fn resume_point(repair: &crate::stage::RepairParams, n: usize, there: usize) -> (usize, usize) {
    let fill: std::collections::HashMap<usize, usize> = repair.fill.iter().copied().collect();
    // Video frame of each photo: its index plus the frames put into gaps before it.
    let mut video = Vec::with_capacity(n);
    let mut added = 0;
    for i in 0..n {
        if i > 0 {
            added += fill.get(&i).copied().unwrap_or(0);
        }
        video.push(i + added);
    }
    let first_missing = video.iter().position(|&o| o >= there).unwrap_or(n);
    let mut from = first_missing.min(n.saturating_sub(1));
    while from > 0 && (repair.replace.contains(&from) || fill.contains_key(&from)) {
        from -= 1;
    }
    (from, video.get(from).copied().unwrap_or(there).min(there))
}

/// What a frame render with `args` keeps beside its frames, to tell whether frames there were made
/// with the same settings ([`lapsewerk_video::frames::render_there`]).
#[must_use]
pub fn frames_manifest(args: &RenderArgs, plan: &DevelopPlan, offsets: &[f64], n: usize) -> String {
    manifest(args, plan, offsets, n)
}

/// A fingerprint of everything that decides how the frames look: the arguments (not where they go
/// or how many jobs), the exposure offsets, and the keyframes' settings.
fn manifest(args: &RenderArgs, plan: &DevelopPlan, offsets: &[f64], n: usize) -> String {
    let mut r = args.clone();
    r.out = std::path::PathBuf::new();
    (r.overwrite, r.resume, r.jobs) = (false, false, 0);
    // What only decides the offsets (which are in the text themselves) or never touches a pixel:
    // a render started in the app goes on from the command line or the queue, and the other way
    // round, whether it verified or how it arrived at the same offsets.
    (r.verify, r.passes, r.deflicker, r.keep_light) = (false, 0, None, None);
    (r.video.codec, r.video.bitrate) = (lapsewerk_video::Codec::Hevc, None);
    // The switches that lead to repairs: what they lead to is in `repair` itself.
    (r.replace_outliers, r.fill_gaps) = (false, false);
    // The program and the LightCraft that made them: frames of another build develop differently
    // (also when `.lapsewerk-settings`, which says it in words, is gone).
    let mut text = format!(
        "Lapsewerk {} LightCraft {} {} frames {n}",
        env!("CARGO_PKG_VERSION"),
        env!("LAPSEWERK_LIGHTCRAFT"),
        used_only(&format!("{r:?}"))
    );
    // (The lively look is said by its name: measured, it may differ by a hair from run to run.)
    let plan = &plan.without_frame_looks();
    for &k in plan.keyframes() {
        text.push_str(&format!(" {k}:{:?}", plan.settings(k, 0.0)));
    }
    // The white balance smoothed between the keyframes (nothing added where it was not: those
    // fingerprints stay as they were).
    if let Some(w) = plan.wb_smoothed() {
        text.push_str(&format!(" white balance smoothed {:.3}", w.sigma));
    }
    // The offsets beside the fingerprint, compared with a tolerance (the app and the command line
    // measure the same frames on different threads and agree to about a millionth of a stop).
    let offsets: Vec<String> = offsets.iter().map(|o| format!("{o:.5}")).collect();
    format!(
        "{} {}{}\n{}",
        lapsewerk_video::frames::fingerprint(&text),
        lapsewerk_video::frames::OFFSETS_MARK,
        offsets.join(","),
        settings_in_words(args, plan, n)
    )
}

/// The arguments' text without the settings from after 0.4.5 that are off: a fingerprint without them
/// is the one it was before there were any.
fn used_only(text: &str) -> String {
    let off = lapsewerk_core::transient::TransientParams::default();
    let unfaded = crate::film::Fade::default();
    text.replace(&format!(" transients: {off:?},"), "")
        .replace(&format!(" fade: {unfaded:?},"), "")
        .replace(" hold_disc: false,", "")
        .replace(" denoise_stars: false,", "")
        .replace(" lively: false,", "")
}

/// The render's settings in words, one `name: value` a line, for a refused resume to say which
/// differ (a keyframe by its number and a fingerprint of its settings: changed in LightCraft?).
fn settings_in_words(args: &RenderArgs, plan: &DevelopPlan, n: usize) -> String {
    let mut lines = args_in_words(args, n);
    if let Some(w) = plan.wb_smoothed() {
        lines.push(format!(
            "white balance: smoothed ({:.1} frames each side)",
            2.0 * w.sigma
        ));
    }
    for &k in plan.keyframes() {
        lines.push(format!(
            "keyframe {}: {}",
            k + 1,
            lapsewerk_video::frames::fingerprint(&format!("{:?}", plan.settings(k, 0.0)))
        ));
    }
    lines.join("\n")
}

/// The settings a resume is refused for that are known before any photo is measured: those in the
/// render's fingerprint that come from the settings alone (not the frame count, repairs or
/// keyframes, which the analysis decides or the writer compares later). Deflicker, keep light and
/// passes are left out: they only decide the offsets, which are compared with a tolerance.
const EARLY_SETTINGS: [&str; 20] = [
    "lively look",
    "hold disc",
    "fade",
    "sky clean-up",
    "program",
    "photos",
    "lens profiles",
    "colour",
    "size",
    "frame rate",
    "timecode",
    "curve",
    "in-between frames",
    "position",
    "hold blacks",
    "sharpen",
    "stabilize",
    "camera move",
    "dust",
    "regional",
];

/// The render's settings known before measuring, in words as the frames' settings file has them,
/// for [`lapsewerk_video::frames::resume_preflight`]: a resume of another size, frame rate,
/// timecode or curve is refused before minutes of measuring.
#[must_use]
pub fn early_settings_words(args: &RenderArgs) -> String {
    args_in_words(args, 0)
        .into_iter()
        .filter(|l| {
            l.split_once(": ")
                .is_some_and(|(k, _)| EARLY_SETTINGS.contains(&k))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The render's settings in words but its keyframes, one `name: value` a line.
fn args_in_words(args: &RenderArgs, n: usize) -> Vec<String> {
    let mut words = usual_words(args, n);
    // Settings from after 0.4.5 are said only when used: without them a delivery's settings stay as
    // they were, and its frames go on being its own.
    if !args.transients.is_off() {
        use lapsewerk_core::transient::LightTrails;
        words.push(format!(
            "sky clean-up: light trails {}, birds {}",
            match args.transients.trails {
                LightTrails::Keep => "kept",
                LightTrails::Moving => "out (single ones kept)",
                LightTrails::All => "out",
            },
            if args.transients.birds { "out" } else { "kept" }
        ));
    }
    if args.denoise_stars {
        words.push("denoise: along the stars".to_owned());
    }
    if args.lively {
        words.push("lively look: on".to_owned());
    }
    if args.hold_disc {
        words.push("hold disc: on".to_owned());
    }
    if !args.fade.is_off() {
        words.push(format!(
            "fade: {} frames in, {} out",
            args.fade.start, args.fade.end
        ));
    }
    words
}

/// [`args_in_words`] as up to 0.4.5.
fn usual_words(args: &RenderArgs, n: usize) -> Vec<String> {
    let v = &args.video;
    let mut words = vec![format!(
        "program: Lapsewerk {}, LightCraft {}",
        env!("CARGO_PKG_VERSION"),
        env!("LAPSEWERK_LIGHTCRAFT")
    )];
    if !args.photos.is_empty() {
        words.push(format!("photos: {}", args.photos));
    }
    words.push(format!(
        "lens profiles: {}{}",
        lapsewerk_develop::lens_db::words(),
        if args.lens_vignette {
            ", vignetting evened"
        } else {
            ""
        }
    ));
    // A DCP camera profile (or a profile written as XMP on one) by its file and content (none: the camera
    // look, said by no line, as before).
    if let Some(path) = &args.camera_profile {
        let xmp = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("xmp"));
        words.push(format!(
            "colour: {} {} {}",
            if xmp {
                "profile written as XMP"
            } else {
                "DCP camera profile"
            },
            path.display(),
            lapsewerk_develop::camera_profile::print_of(path).unwrap_or_else(|| "unreadable".to_owned())
        ));
    }
    words.extend([
        format!("size: {}x{}", v.width, v.height),
        format!("frame rate: {}/{}", v.fps_num, v.fps_den),
        format!(
            "timecode: {}",
            v.timecode.map_or_else(
                || "none".to_owned(),
                |t| lapsewerk_video::frames::timecode_text(t, (v.fps_num, v.fps_den), v.drop_frame)
            )
        ),
        format!("curve: {}", transfer_words(v.transfer)),
        format!("frames: {n}"),
        format!(
            "deflicker: {}",
            args.deflicker
                .map_or_else(|| "off".to_owned(), |d| format!("{d}"))
        ),
        format!(
            "keep light: {}",
            args.keep_light
                .map_or_else(|| "off".to_owned(), |k| format!("{k}"))
        ),
        format!(
            "brightness: {}",
            if args.brightness.is_empty() {
                "none".to_owned()
            } else {
                args.brightness
                    .iter()
                    .map(|(f, v)| format!("frame {} {v:+.2}", f + 1))
                    .collect::<Vec<_>>()
                    .join(", ")
            }
        ),
        format!("in-between frames: {}", args.tween),
        format!("repairs: {}", repairs_in_words(&args.repair)),
        format!("passes: {}", args.passes),
        format!("position: {:.3},{:.3}", args.position.0, args.position.1),
        format!("hold blacks: {}", if args.hold_blacks { "on" } else { "off" }),
        format!(
            "sharpen: {}",
            match (args.sharpen > 0.0, args.sharpen_night) {
                (true, Some(n)) => format!("{} by day, {n} by night", args.sharpen),
                (true, None) => format!("{}", args.sharpen),
                (false, _) => "off".to_owned(),
            }
        ),
        format!("stabilize: {}", if args.stabilize { "on" } else { "off" }),
        format!(
            "camera move: {}",
            args.framing.map_or_else(
                || "none".to_owned(),
                |m| {
                    // A pan alone is said as one ("zoom 1.30 to 1.30" read oddly).
                    if (m.from.zoom - m.to.zoom).abs() < 0.005 {
                        format!(
                            "pan from {:.2}/{:.2} to {:.2}/{:.2} at zoom {:.2}",
                            m.from.x, m.from.y, m.to.x, m.to.y, m.from.zoom
                        )
                    } else if (m.from.x - m.to.x).abs() < 0.005 && (m.from.y - m.to.y).abs() < 0.005 {
                        format!("zoom {:.2} to {:.2}", m.from.zoom, m.to.zoom)
                    } else {
                        format!(
                            "zoom {:.2} to {:.2}, from {:.2}/{:.2} to {:.2}/{:.2}",
                            m.from.zoom, m.to.zoom, m.from.x, m.from.y, m.to.x, m.to.y
                        )
                    }
                }
            )
        ),
        format!(
            "dust: {}",
            match args.dust {
                crate::Dust::Off => "off",
                crate::Dust::Clear => "plain",
                crate::Dust::All => "on",
            }
        ),
        format!(
            "regional: {}",
            args.regional
                .map_or_else(|| "off".to_owned(), |g| format!("{}x{}", g.cols, g.rows))
        ),
    ]);
    words
}

/// Photos replaced and frames put into gaps, counted from 1 ("none" without).
fn repairs_in_words(r: &crate::stage::RepairParams) -> String {
    let mut parts = Vec::new();
    if !r.replace.is_empty() {
        let list: Vec<String> = r.replace.iter().map(|f| (f + 1).to_string()).collect();
        parts.push(format!("photos {} replaced", list.join(", ")));
    }
    for (before, count) in &r.fill {
        parts.push(format!("{count} frame(s) put in before photo {}", before + 1));
    }
    if parts.is_empty() {
        "none".into()
    } else {
        parts.join(", ")
    }
}

/// A transfer curve as INFO.txt names it.
fn transfer_words(t: lapsewerk_video::Transfer) -> String {
    match t {
        lapsewerk_video::Transfer::Srgb => "sRGB".into(),
        lapsewerk_video::Transfer::Pq { .. } => "PQ (HDR)".into(),
        lapsewerk_video::Transfer::Hlg { .. } => "HLG (HDR)".into(),
        other => format!("{other:?}").replace("Rec709", "Rec. 709"),
    }
}

/// Adds to the sequence's INFO.txt what was repaired (photos replaced, frames put into gaps) and
/// what made it: the command line as given, or the app with the command that renders the same.
fn note_delivery(
    dir: &std::path::Path,
    seq: &Sequence,
    args: &RenderArgs,
    run_when: &str,
    clip: Option<&str>,
) -> Result<(), String> {
    let info = dir.join(lapsewerk_video::frames::INFO_FILE);
    let Ok(mut text) = lapsewerk_video::frames::read_text(&info) else {
        return Ok(());
    };
    // In the video's own count (what an edit or a complaint names: "frame 19"), with the photos'
    // file names: each photo moves on by the frames put into gaps before it, and in-between
    // frames multiply it.
    let per = args.tween + 1;
    let inserted_before = |photo: usize| -> usize {
        args.repair
            .fill
            .iter()
            .filter(|(at, _)| *at <= photo)
            .map(|(_, m)| *m)
            .sum()
    };
    let video_of = |photo: usize| (photo + inserted_before(photo)) * per + 1;
    let name = |photo: usize| {
        seq.frames()
            .get(photo)
            .and_then(|f| f.path.file_name())
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
    };
    let mut parts = Vec::new();
    if !args.repair.replace.is_empty() {
        let shown: Vec<String> = args
            .repair
            .replace
            .iter()
            .map(|&i| format!("{} ({})", video_of(i), name(i)))
            .collect();
        parts.push(format!(
            "video frame(s) {} replaced by their neighbours blended",
            shown.join(", ")
        ));
    }
    if !args.repair.fill.is_empty() {
        let shown: Vec<String> = args
            .repair
            .fill
            .iter()
            .map(|&(at, m)| {
                let last = video_of(at).saturating_sub(1);
                let first = video_of(at).saturating_sub(m * per);
                format!("{first}-{last} (before {})", name(at))
            })
            .collect();
        parts.push(format!("video frames blended into gaps: {}", shown.join("; ")));
    }
    if !seq.skipped().is_empty() {
        let names: Vec<String> = seq
            .skipped()
            .iter()
            .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
            .collect();
        parts.push(format!("photos left out (unreadable): {}", names.join(", ")));
    }
    let repairs = if parts.is_empty() {
        "none".to_owned()
    } else {
        parts.join("; ")
    };
    let keyframes = keyframes_in_words(seq);
    let made = made_by(seq, dir);
    // Made in more than one run (stopped, then gone on with, maybe from the app and a terminal):
    // the earlier runs whose frames are kept are named too.
    let runs = lapsewerk_video::frames::runs(dir);
    // Each run's stretch of frames ("5" or "5-19", the last one "21 on"); this run's apart.
    // The sequence's length, as INFO.txt counts it: the last stretch ends there.
    let last = text
        .split_once(" frames, numbered")
        .and_then(|(head, _)| head.rsplit('(').next()?.trim().parse::<usize>().ok());
    let stretch = |k: usize| -> String {
        let from = runs.get(k).map_or(0, |r| r.0) + 1;
        let to = runs.get(k + 1).map(|(next, _, _)| *next).or(last);
        match to {
            Some(to) if to <= from => format!("{from}"),
            Some(to) => format!("{from}-{to}"),
            None => format!("{from} on"),
        }
    };
    // Each earlier run once, with all its stretches (in the order the runs first appear).
    let mut grouped: Vec<(String, String, Vec<String>)> = Vec::new();
    let mut mine: Vec<String> = Vec::new();
    for (k, (_, when, by)) in runs.iter().enumerate() {
        if when == run_when {
            mine.push(stretch(k));
        } else if let Some(g) = grouped.iter_mut().find(|(w, b, _)| w == when && b == by) {
            g.2.push(stretch(k));
        } else {
            grouped.push((when.clone(), by.clone(), vec![stretch(k)]));
        }
    }
    let earlier: Vec<String> = grouped
        .iter()
        .map(|(when, by, parts)| {
            format!(
                "earlier    frames {} made on {when} by {}\n",
                parts.join(", "),
                by.replace('\n', "\n           ")
            )
        })
        .collect();
    if args.tween > 0 {
        text.push_str(&format!(
            "in-between {} frame(s) after each photo, made along the motion: of every {} video frames the first is a photo (frame 1 is photo 1)\n",
            args.tween,
            args.tween + 1
        ));
    }
    let when = chrono::Local::now().format("%Y-%m-%d %H:%M:%S %z");
    // The lens correction and the base look: a delivery before and after the lens database
    // differs in its geometry, and the base look in its tone; said in every INFO.txt.
    let (lens, how) = seq.lens(0);
    text.push_str(&format!(
        "colour     {}\n",
        seq.camera_profile().map_or_else(
            || "camera look".to_owned(),
            |p| format!("{} (made for the {})", p.words(), p.camera_model)
        )
    ));
    text.push_str(&format!(
        "lens       {}: {} (lens profiles: {})\nbase look  {}\n",
        if lens.is_empty() { "unnamed" } else { lens.as_str() },
        match how {
            Some(false) => "corrected by the file's own data",
            Some(true) if seq.lens_vignette() => "corrected by the lens database (distortion and vignetting)",
            Some(true) => "corrected by the lens database (distortion only)",
            None => "not corrected",
        },
        lapsewerk_develop::lens_db::words(),
        if args.base_look {
            crate::BASE_LOOK
                .iter()
                .map(|(k, v)| format!("{k} {v:+}"))
                .collect::<Vec<_>>()
                .join(", ")
        } else {
            "off (the keyframes' own look)".to_owned()
        }
    ));
    if args.base_look && args.lively {
        text.push_str(
            "look       lively: contrast, clarity and colour by the light of the scene, sky and land apart where they can be told\n",
        );
    }
    text.push_str(&format!(
        "program    Lapsewerk {}, LightCraft {}\n",
        env!("CARGO_PKG_VERSION"),
        env!("LAPSEWERK_LIGHTCRAFT")
    ));
    text.push_str(&format!(
        "sharpen    {}\n",
        if args.sharpen > 0.0 {
            format!(
                "{}{} at the video's size (edges only; noise and flat areas left)",
                args.sharpen,
                args.sharpen_night.map_or(String::new(), |n| format!(
                    " by day, fading to {n} by night along the scene's light"
                ))
            )
        } else {
            "off".to_owned()
        }
    ));
    // Colours at their limit (a saturated sky), for the grade: counted in the frames this run
    // made (a resume's kept frames were counted by the run that made them, in its log).
    let counted_here = if mine.is_empty() {
        " (counted by the runs that made the frames, in their logs)".to_owned()
    } else {
        format!(
            " (counted in frames {} only, made by this run; the frames kept from an earlier run were counted in that run's log)",
            mine.join(", ")
        )
    };
    if let Some(c) = clip.and_then(|c| c.strip_prefix("colour clip:")) {
        text.push_str(&format!(
            "colour     {}{}\n",
            c.trim_start(),
            if mine.len() < runs.len() {
                counted_here.clone()
            } else {
                String::new()
            }
        ));
    } else if !args.video.transfer.is_hdr() {
        text.push_str(&format!(
            "colour     no colour at its limit over more than {:.0} % of the picture{}\n",
            CLIP_SHARE * 100.0,
            if mine.len() < runs.len() {
                counted_here.clone()
            } else {
                String::new()
            }
        ));
    }
    text.push_str(&format!(
        "repairs    {repairs}\n{keyframes}{}made by    {}{made}\nmade on    {when}\n",
        earlier.concat(),
        if earlier.is_empty() || mine.is_empty() {
            String::new()
        } else {
            // "frame 10" for one, "frames 4-10" for a stretch or more.
            let word = if mine.len() == 1 && !mine.iter().any(|m| m.contains('-') || m.contains(" on")) {
                "frame"
            } else {
                "frames"
            };
            format!("{word} {}: ", mine.join(", "))
        }
    ));
    // Whole or not at all (a full disk must not leave it empty). Not written: the short one goes
    // too, so the delivery counts as not ended and a resume finishes it (app and command line).
    lapsewerk_video::frames::write_whole(&info, &text).map_err(|e| {
        let _ = std::fs::remove_file(&info);
        info_failed(&info, &e)
    })
}

/// INFO.txt could not be written: said, with what is there and how to finish.
fn info_failed(info: &std::path::Path, e: &std::io::Error) -> String {
    format!(
        "{}: could not be written ({e}; is the disk full?): the frames are there, render again with --resume to finish the delivery",
        info.display()
    )
}

/// INFO.txt's keyframes line: each keyframe's photo, its sidecar and a short print of what it
/// holds (a later delivery that looks different shows which one changed); the automatic ones
/// (never edited, following the others) marked. Empty without keyframes.
fn keyframes_in_words(seq: &Sequence) -> String {
    let frames = seq.keyframe_frames();
    if frames.is_empty() {
        return String::new();
    }
    let folder = seq
        .frames()
        .first()
        .and_then(|f| f.path.parent().map(std::path::Path::to_path_buf));
    let mut auto: Vec<(usize, String)> = folder
        .and_then(|f| lapsewerk_develop::project::Project::load(&f).ok().flatten())
        .and_then(|p| p.app)
        .map(|app| crate::cache::untouched_in(&app))
        .unwrap_or_default();
    crate::cache::with_marked(seq, &mut auto);
    let items: Vec<String> = frames
        .iter()
        .map(|&k| {
            let print = crate::cache::sidecar_print(seq, k);
            let file = seq
                .sidecar(k)
                .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
                .unwrap_or_default();
            let short: String = print.chars().take(8).collect();
            let automatic = auto.iter().any(|(f, p)| *f == k && (*p == print || p.is_empty()));
            format!(
                "{} ({file}{}, {short})",
                k + 1,
                if automatic { ", automatic" } else { "" }
            )
        })
        .collect();
    format!(
        "keyframes  {} (photo, sidecar, print of its settings)\n",
        items.join(", ")
    )
}

/// A frame's share of pixels counted as a colour at its limit before the delivery says so.
const CLIP_SHARE: f32 = 0.10;
/// The same for a dark shade with a channel at zero (a sodium-lit wood: blue at 0 in 18 % of the
/// picture); a little higher than for the top, as deep shadows often hold a few such pixels.
const ZERO_SHARE: f32 = 0.15;
/// The colour counts kept beside a frame sequence, for a resume.
const COLOUR_FILE: &str = ".lapsewerk-colour";
/// Frames over [`CLIP_SHARE`] this far apart or closer count as one stretch.
const CLIP_GAP: usize = 12;

/// The frames written, counted for colours at their limit: a saturated sky (a blue hour lifted
/// by a keyframe's exposure) whose strongest channel stops at full scale while the others do not,
/// so its shading is gone there (white highlights are not counted: those are said as burnt out).
/// SDR only: an HDR delivery keeps the range above white.
struct ColourClip {
    on: bool,
    /// Every keyframe's sidecar holds only the camera's white balance: no keyframe sets one, so the
    /// advice is a white balance of their own, not their saturation.
    camera_wb: bool,
    /// Per frame written by this run: its number in the delivery from 0, then for a colour at its
    /// top and at zero each the share of its pixels and the channel (0 red, 1 green, 2 blue) most
    /// often so.
    shares: Vec<(usize, [(f32, usize); 2])>,
}

impl ColourClip {
    fn new(on: bool) -> Self {
        Self {
            on,
            camera_wb: false,
            shares: Vec::new(),
        }
    }

    /// [`Self::camera_wb`] set.
    fn with_camera_wb(mut self, camera_wb: bool) -> Self {
        self.camera_wb = camera_wb;
        self
    }

    /// The counts kept beside a frame sequence ([`COLOUR_FILE`], one frame a line), so a resume's
    /// kept frames are counted as their run counted them; none when there is no such file.
    fn load(dir: &std::path::Path) -> Vec<(usize, [(f32, usize); 2])> {
        let Ok(text) = std::fs::read_to_string(dir.join(COLOUR_FILE)) else {
            return Vec::new();
        };
        text.lines()
            .filter_map(|l| {
                let v: Vec<&str> = l.split_whitespace().collect();
                let num = |i: usize| v.get(i).and_then(|s| s.parse::<f64>().ok());
                let (f, a, b, c, d) = (num(0)?, num(1)?, num(2)?, num(3)?, num(4)?);
                Some((f as usize, [(a as f32, b as usize), (c as f32, d as usize)]))
            })
            .collect()
    }

    /// Keeps the counts beside a frame sequence (written whole; a failure only costs a resume's
    /// count of its kept frames).
    fn save(&self, dir: &std::path::Path) {
        if !self.on {
            return;
        }
        let mut shares = self.shares.clone();
        shares.sort_by_key(|s| s.0);
        let text: String = shares
            .iter()
            .map(|(f, [(a, b), (c, d)])| format!("{f} {a} {b} {c} {d}\n"))
            .collect();
        let _ = lapsewerk_video::frames::write_whole(&dir.join(COLOUR_FILE), &text);
    }

    fn add(&mut self, frame: usize, rgb: &[u16]) {
        let px = rgb.len() / 3;
        if !self.on || px == 0 {
            return;
        }
        // [top, zero] × [red, green, blue]
        let mut by = [[0usize; 3]; 2];
        for &[r, g, b] in rgb.as_chunks::<3>().0 {
            let (hi, lo) = (r.max(g).max(b), r.min(g).min(b));
            // A colour at its top, not white: its weaker channels still well below.
            if hi >= 65_400 && lo < 55_000 {
                let c = if b == hi {
                    2
                } else if r == hi {
                    0
                } else {
                    1
                };
                if let Some(n) = by[0].get_mut(c) {
                    *n += 1;
                }
            }
            // A colour with a channel at zero, not black: a deep shadow tinted beyond what the
            // file can hold (blue at 0 in a sodium-lit wood), as lost as a clipped sky.
            // A dark, tinted shade only (counted before the delivery's curve, which lifts the dark):
            // 800 here is a visible shade, not black; under 26000 keeps a bright saturated surface (a
            // turquoise lake with red at 0) out, which is colour, not a lost shadow. (2000 here missed
            // the sodium-lit wood: 11 % for 18 %.)
            if lo == 0 && hi > 800 && hi < 26_000 {
                let c = if b == 0 {
                    2
                } else if r == 0 {
                    0
                } else {
                    1
                };
                if let Some(n) = by[1].get_mut(c) {
                    *n += 1;
                }
            }
        }
        let side = |k: [usize; 3]| {
            let n: usize = k.iter().sum();
            let c = (0..3)
                .max_by_key(|&c| k.get(c).copied().unwrap_or(0))
                .unwrap_or(2);
            (n as f32 / px as f32, c)
        };
        self.shares.push((frame, [side(by[0]), side(by[1])]));
    }

    /// The delivery's line about it, when a frame's colours reach their top or zero over more
    /// than [`CLIP_SHARE`] of the picture: each stretch of such frames with its colour and its
    /// worst frame (frames counted from 1 as written), so a blue sky and a red sunrise, a clipped
    /// sky and a clipped shadow are told apart.
    fn words(&self) -> Option<String> {
        let mut parts: Vec<(usize, String)> = Vec::new();
        let mut spanned = std::collections::BTreeSet::new();
        let mut count = std::collections::BTreeSet::new();
        for (k, at) in [(0usize, ""), (1, " at zero")] {
            let mut over: Vec<(usize, f32, usize)> = self
                .shares
                .iter()
                .filter_map(|(f, s)| s.get(k).map(|&(share, c)| (*f, share, c)))
                .filter(|s| s.1 > if k == 0 { CLIP_SHARE } else { ZERO_SHARE })
                .collect();
            over.sort_by_key(|s| s.0);
            let mut stretches: Vec<Vec<(usize, f32, usize)>> = Vec::new();
            for s in over {
                count.insert(s.0);
                match stretches.last_mut() {
                    Some(st) if st.last().is_some_and(|l| s.0 <= l.0 + CLIP_GAP + 1) => st.push(s),
                    _ => stretches.push(vec![s]),
                }
            }
            // Each stretch reaches on over neighbours just under the threshold (a tenth under it,
            // at most CLIP_GAP frames each way), so a stretch does not break up where the share
            // wavers about it, nor spreads over a whole film that lies just below.
            let limit = if k == 0 { CLIP_SHARE } else { ZERO_SHARE };
            let near: std::collections::BTreeMap<usize, (f32, usize)> = self
                .shares
                .iter()
                .filter_map(|(f, s)| s.get(k).map(|&(share, c)| (*f, (share, c))))
                .filter(|(_, (share, _))| *share > 0.9 * limit)
                .collect();
            for st in &mut stretches {
                let (start, end) = (st.first().map_or(0, |s| s.0), st.last().map_or(0, |s| s.0));
                while let Some(first) = st.first().map(|s| s.0)
                    && first + CLIP_GAP > start
                    && let Some(prev) = first.checked_sub(1)
                    && let Some(&(share, c)) = near.get(&prev)
                {
                    st.insert(0, (prev, share, c));
                    count.insert(prev);
                }
                while let Some(last) = st.last().map(|s| s.0)
                    && last < end + CLIP_GAP
                    && let Some(&(share, c)) = near.get(&(last + 1))
                {
                    st.push((last + 1, share, c));
                    count.insert(last + 1);
                }
            }
            // Stretches reaching into each other, or as close as frames within one, are one (each
            // frame once).
            let mut merged: Vec<Vec<(usize, f32, usize)>> = Vec::new();
            for st in stretches {
                match merged.last_mut() {
                    Some(m)
                        if m.last()
                            .is_some_and(|l| st.first().is_some_and(|f| f.0 <= l.0 + CLIP_GAP + 1)) =>
                    {
                        for s in st {
                            if m.last().is_none_or(|l| s.0 > l.0) {
                                m.push(s);
                            }
                        }
                    }
                    _ => merged.push(st),
                }
            }
            for st in &merged {
                let (Some(first), Some(last)) = (st.first(), st.last()) else {
                    continue;
                };
                // The frames the line names: each stretch whole (a frame just under the threshold
                // inside one counts with it).
                spanned.extend(first.0..=last.0);
                let worst = st
                    .iter()
                    .copied()
                    .fold((0, 0.0f32, 2), |m, s| if s.1 > m.1 { s } else { m });
                let mut by = [0usize; 3];
                for s in st {
                    if let Some(n) = by.get_mut(s.2) {
                        *n += 1;
                    }
                }
                let colour = match (0..3).max_by_key(|&c| by.get(c).copied().unwrap_or(0)) {
                    Some(0) => "red",
                    Some(1) => "green",
                    _ => "blue",
                };
                let span = if first.0 == last.0 {
                    format!("frame {}", first.0 + 1)
                } else {
                    format!("frames {}–{}", first.0 + 1, last.0 + 1)
                };
                parts.push((
                    first.0,
                    format!(
                        "{span} ({colour}{at}, up to {:.0} % in frame {})",
                        worst.1 * 100.0,
                        worst.0 + 1
                    ),
                ));
            }
        }
        parts.sort_by_key(|p| p.0);
        let dark = parts.iter().any(|p| p.1.contains(" at zero"));
        // Sidecars holding only the camera's white balance: the camera's choice tints it (a night
        // under town lights goes olive), and editing their saturation would make them edited
        // keyframes; a white balance of their own is what helps.
        let advice = if self.camera_wb {
            "the sidecars hold only the camera's white balance, which tints it there (a night under town lights turns yellow or olive): a keyframe there with a white balance of its own (cooler for a night) helps"
                .to_owned()
        } else {
            format!(
                "lower the saturation of the keyframes around them{}",
                if dark {
                    " (for a colour at zero: lift their shadows or blacks)"
                } else {
                    ""
                }
            )
        };
        (!parts.is_empty()).then(|| {
            format!(
                "colour clip:   in {} frame(s) a colour stops at its limit over more than {:.0} % of the picture (a channel at zero: {:.0} %), roughly: {}; counted in the delivered frames at their size, white and black left out (a channel at zero only in a visible dark shade, not in a bright colour), so a scope counting every pixel at a channel's limit finds longer stretches; a saturated colour (mostly a sky) loses its shading there: {advice}, or deliver HDR (--hdr pq) to grade it",
                spanned.len(),
                CLIP_SHARE * 100.0,
                ZERO_SHARE * 100.0,
                parts.into_iter().map(|p| p.1).collect::<Vec<_>>().join(", "),
            )
        })
    }
}

/// The sink as the render loop writes to it, with the frames counted for [`ColourClip`].
struct Out<'f> {
    sink: Sink<'f>,
    /// The fade and the video's length in frames, when it has one.
    fade: Option<(crate::film::Fade, usize, crate::film::Dimmer)>,
    clip: ColourClip,
    /// Output sharpening ([`lapsewerk_core::sharpen`]), 0: none.
    sharpen: f64,
    /// Per video frame instead, when it follows the light (`--sharpen-night`).
    sharpen_by: Option<Vec<f64>>,
    /// The colour counts an earlier run kept beside the frames ([`ColourClip::load`]).
    earlier: Vec<(usize, [(f32, usize); 2])>,
}

impl Out<'_> {
    fn keep(&mut self) -> Result<(), String> {
        let frame = usize::try_from(self.sink.frames()).unwrap_or(usize::MAX);
        if let Some(e) = self.earlier.iter().find(|e| e.0 == frame) {
            self.clip.shares.push(*e);
        }
        self.sink.keep()
    }

    fn push(&mut self, rgb: &[u16], width: usize) -> Result<(), String> {
        let frame = usize::try_from(self.sink.frames()).unwrap_or(usize::MAX);
        let amount = self
            .sharpen_by
            .as_ref()
            .and_then(|v| v.get(frame).or_else(|| v.last()).copied())
            .unwrap_or(self.sharpen);
        if amount > 0.0 {
            let mut sharp = rgb.to_vec();
            lapsewerk_core::sharpen::unsharp(&mut sharp, width, amount);
            self.clip.add(frame, &sharp);
            return self.write(frame, &sharp, width);
        }
        self.clip.add(frame, rgb);
        self.write(frame, rgb, width)
    }

    fn write(&mut self, frame: usize, rgb: &[u16], width: usize) -> Result<(), String> {
        match &self.fade {
            Some((f, total, dimmer)) if f.level(frame, *total) < 1.0 => {
                self.sink.push(&dimmer.at(rgb, f.level(frame, *total)), width)
            }
            _ => self.sink.push(rgb, width),
        }
    }
}

/// Where the frames go: a movie, or a folder of TIFF frames.
enum Sink<'f> {
    Movie(Encoder),
    Frames(lapsewerk_video::FrameWriter),
    /// A film of several series: this one's frames go into it.
    Film(&'f mut crate::film::Film),
}

impl Sink<'_> {
    /// Stops it from outside, a movie of its own.
    fn stopper(&self) -> Option<lapsewerk_video::Stopper> {
        match self {
            Self::Movie(e) => Some(e.stopper()),
            Self::Frames(_) | Self::Film(_) => None,
        }
    }

    /// Keeps the frame there (whole, as written) as the next one.
    fn keep(&mut self) -> Result<(), String> {
        match self {
            Self::Movie(_) | Self::Film(_) => Err("a movie keeps no frames".into()),
            Self::Frames(w) => w.keep_existing().map_err(|e| e.to_string()),
        }
    }

    fn push(&mut self, rgb: &[u16], width: usize) -> Result<(), String> {
        match self {
            Self::Movie(e) => e.push(rgb, width, 0, 0),
            Self::Frames(w) => w.push(rgb, width, 0, 0),
            Self::Film(f) => return f.push(rgb, width),
        }
        .map_err(|e| e.to_string())
    }

    fn frames(&self) -> u64 {
        match self {
            Self::Movie(e) => e.frames(),
            // Every frame in the folder, those of an earlier run too.
            Self::Frames(w) => w.next() as u64,
            Self::Film(f) => f.in_scene() as u64,
        }
    }

    fn light_level(&self) -> Option<lapsewerk_core::hdr::LightLevel> {
        match self {
            Self::Movie(e) => e.light_level(),
            Self::Frames(w) => w.light_level(),
            Self::Film(_) => None,
        }
    }

    fn finish(self) -> Result<std::path::PathBuf, String> {
        match self {
            Self::Movie(e) => e.finish().map_err(|e| e.to_string()),
            Self::Frames(w) => w.finish_checked().map_err(|e| e.to_string()),
            Self::Film(f) => Ok(f.settings().out.clone()),
        }
    }
}

/// The `width × height` window at (`left`, `top`) of a 16-bit RGB image `src_width` pixels wide.
fn crop(
    rgb: &[u16],
    src_width: usize,
    left: usize,
    top: usize,
    width: usize,
    height: usize,
) -> Result<Image16, String> {
    let mut data = Vec::with_capacity(width * height * 3);
    for y in top..top + height {
        let start = (y * src_width + left) * 3;
        let row = rgb
            .get(start..start + width * 3)
            .ok_or_else(|| format!("crop {width}×{height} at {left},{top} does not fit"))?;
        data.extend_from_slice(row);
    }
    Image16::new(width, height, data).ok_or_else(|| "crop size".to_owned())
}

/// Videos smaller than this on their long side are stabilized by fractions of a pixel by themselves.
pub const FINE_BELOW: usize = 2160;

/// The size each frame is rendered at for `args` from photos of `mw × mh` (any scale): the
/// photo's shape around the video's, with room for stabilizing (`moves`) and a camera move; and whether the
/// render must come out at exactly this size (it has no margin).
fn work_box(args: &RenderArgs, mw: usize, mh: usize, moves: bool) -> (usize, usize, bool) {
    let v = args.video;
    let zooms = args.framing.is_some_and(|m| m.max_zoom() > 1.0);
    if !moves && !zooms {
        let (w, h) = covering_box((v.width, v.height), (mw, mh));
        return (w, h, true);
    }
    // Fit the frame to the side that limits it, with a margin (8 px + 0.5 %) beside the room to move in.
    // The other side of the box follows from the aspect ratio, so LightCraft loads the source at the size
    // needed instead of the whole sensor.
    // Stabilizing needs room to move the crop: the frame is rendered 4 % larger than it would be.
    // A camera move zooming in renders the frame as much larger, so the closest view still has a
    // source pixel for each video pixel.
    let zoom = args.framing.map_or(1.0, |m| m.max_zoom());
    let room = |v: usize| {
        let v = (v as f64 * zoom).ceil() as usize;
        if moves { v + v / 25 } else { v }
    };
    let margin = |v: usize| room(v) + 8 + v / 200;
    let wider = mw * v.height >= mh * v.width;
    let (box_w, box_h) = if wider {
        let h = margin(v.height);
        (margin((h * mw).div_ceil(mh)), h)
    } else {
        let w = margin(v.width);
        (w, margin((w * mh).div_ceil(mw)))
    };
    (box_w, box_h, false)
}

/// The smallest size of `photo`'s shape that covers `video`: the video shows the photo's whole width or height.
/// LightCraft renders exactly this size (`RenderRequest::exact_size`), so it needs no margin: the 8 px + 0.5 %
/// there were cut off every film's edges, 0.7 % of the picture at 4K and 1.7 % at 640 px. A photo of the
/// video's shape, as far as its measured size (rounded to pixels) tells, gets the video's size.
fn covering_box(video: (usize, usize), photo: (usize, usize)) -> (usize, usize) {
    let ((w, h), (mw, mh)) = (video, photo);
    let wide = (h * mw).div_ceil(mh.max(1));
    let high = (w * mh).div_ceil(mw.max(1));
    // one pixel of the measured size, in the video's
    let (step_w, step_h) = (h.div_ceil(mh.max(1)) + 1, w.div_ceil(mw.max(1)) + 1);
    (
        if wide <= w + step_w { w } else { wide },
        if high <= h + step_h { h } else { high },
    )
}

/// The sky the night sky work takes (none asked for: `None`): looked for in the first frame as the
/// video shows it, and where that shows none (city light over a dark land, a moonless start) in
/// later frames, the last, the middle and the quarters, as a later, brighter frame shows the
/// horizon. The same for every frame of the render (and a resumed one).
#[must_use]
pub fn find_sky(
    seq: &mut Sequence,
    plan: &DevelopPlan,
    offsets: &[f64],
    measured_size: (usize, usize),
    args: &RenderArgs,
) -> Option<lapsewerk_core::skymask::SkyMatte> {
    find_sky_at(seq, plan, offsets, measured_size, args).map(|(m, _)| m)
}

/// [`find_sky`] with the frame (from 0) it was found in.
#[must_use]
pub fn find_sky_at(
    seq: &mut Sequence,
    plan: &DevelopPlan,
    offsets: &[f64],
    measured_size: (usize, usize),
    args: &RenderArgs,
) -> Option<(lapsewerk_core::skymask::SkyMatte, usize)> {
    let n = seq.len();
    let v = args.video;
    let (mw, mh) = measured_size;
    if n == 0 || mw == 0 || mh == 0 || v.width == 0 || v.height == 0 {
        return None;
    }
    let mut tried = Vec::new();
    for i in [0, n - 1, n / 2, n / 4, 3 * n / 4] {
        if tried.contains(&i) {
            continue;
        }
        tried.push(i);
        if let Some(sky) = sky_in_frame(seq, plan, offsets, measured_size, args, i) {
            return Some((sky, i));
        }
    }
    None
}

/// The sky of frame `i` as the video shows it (the camera move's first view, or the crop), if one
/// is found there.
fn sky_in_frame(
    seq: &mut Sequence,
    plan: &DevelopPlan,
    offsets: &[f64],
    measured_size: (usize, usize),
    args: &RenderArgs,
    i: usize,
) -> Option<lapsewerk_core::skymask::SkyMatte> {
    frame_to_look_at(seq, plan, offsets, measured_size, args, i)
        .and_then(|f| lapsewerk_core::astro::sky_matte(&f))
}

/// The whole frame as sky for the sky's clean-up, when first, middle and last frame show nothing else.
fn all_sky(
    seq: &mut Sequence,
    plan: &DevelopPlan,
    offsets: &[f64],
    measured_size: (usize, usize),
    args: &RenderArgs,
) -> Option<lapsewerk_core::skymask::SkyMatte> {
    let last = seq.len().checked_sub(1)?;
    let mut sky = None;
    for i in [0, last / 2, last] {
        let f = frame_to_look_at(seq, plan, offsets, measured_size, args, i)?;
        sky = Some(lapsewerk_core::astro::all_sky(&f)?);
    }
    sky
}

/// Frame `i` as the video shows it, without the video's repairs.
fn frame_to_look_at(
    seq: &mut Sequence,
    plan: &DevelopPlan,
    offsets: &[f64],
    measured_size: (usize, usize),
    args: &RenderArgs,
    i: usize,
) -> Option<Image16> {
    let n = seq.len();
    let v = args.video;
    let (mw, mh) = measured_size;
    let (box_w, box_h, exact) = work_box(args, mw, mh, false);
    let settings = plan.settings(i, offsets.get(i).copied().unwrap_or(0.0));
    let mut job = seq
        .render_job(
            i,
            settings,
            box_w,
            box_h,
            Output::Display16(lapsewerk_develop::OutputSpace::Srgb),
        )
        .ok()?;
    job.request.exact_size = exact;
    let (rgb, w, h) = frame_of(job.run().rendered, None).ok()?;
    if w < v.width || h < v.height {
        return None;
    }
    match args.framing {
        Some(mv) => {
            let win = lapsewerk_core::framing::window(
                mv.at_frame(0, n),
                w as f64,
                h as f64,
                v.width as f64 / v.height as f64,
            );
            lapsewerk_core::framing::resample(&rgb, w, h, win, v.width, v.height)
                .and_then(|data| Image16::new(v.width, v.height, data))
        }
        None => crop(
            &rgb,
            w,
            offset(w - v.width, args.position.0),
            offset(h - v.height, args.position.1),
            v.width,
            v.height,
        )
        .ok(),
    }
}

/// Whether the sky lies elsewhere in the middle or the last frame than in `sky` (found in frame
/// `found_in`): a camera that pans or follows the stars, whose foreground moves into the first
/// frame's sky. Known before the render, so the app can say it where the trails are set.
#[must_use]
pub fn sky_moves(
    seq: &mut Sequence,
    plan: &DevelopPlan,
    offsets: &[f64],
    measured_size: (usize, usize),
    args: &RenderArgs,
    sky: &lapsewerk_core::skymask::SkyMatte,
    found_in: usize,
) -> bool {
    let n = seq.len();
    [n / 2, n.saturating_sub(1)]
        .into_iter()
        .filter(|&i| i != found_in)
        .filter_map(|i| sky_in_frame(seq, plan, offsets, measured_size, args, i))
        .any(|m| lapsewerk_core::skymask::differ(sky, &m))
}

/// What a movie of `written` frames with `v` delivers, in one line: codec, size, rate, the
/// timecode from first to last frame (drop-frame or not) and the curve. The log's `delivery:`
/// line, and the app's after an export (a movie has no INFO.txt beside it).
#[must_use]
pub fn movie_delivery(v: &lapsewerk_video::VideoSettings, written: usize) -> String {
    let codec = match v.codec {
        lapsewerk_video::Codec::ProRes422Hq => "ProRes 422 HQ",
        lapsewerk_video::Codec::ProRes422 => "ProRes 422",
        lapsewerk_video::Codec::ProRes4444 => "ProRes 4444",
        lapsewerk_video::Codec::Hevc => "HEVC Main 10",
    };
    let curve = match v.transfer {
        lapsewerk_video::Transfer::Srgb => "sRGB",
        lapsewerk_video::Transfer::Rec709 => "Rec. 709 (BT.1886)",
        lapsewerk_video::Transfer::Pq { .. } => "PQ, Rec. 2020",
        lapsewerk_video::Transfer::Hlg { .. } => "HLG, Rec. 2020",
    };
    let timecode = timecode_range(v, written);
    format!(
        "{codec}, {}x{}, {:.3} fps ({}/{}), {written} frame{}, timecode {timecode}, curve {curve}",
        v.width,
        v.height,
        f64::from(v.fps_num) / f64::from(v.fps_den.max(1)),
        v.fps_num,
        v.fps_den,
        if written == 1 { "" } else { "s" }
    )
}

/// The timecode of `written` frames of `v`, first to last: "01:00:00;00 - 01:00:16;08 (drop-frame)",
/// or "none".
fn timecode_range(v: &lapsewerk_video::VideoSettings, written: usize) -> String {
    v.timecode.map_or_else(
        || "none".to_owned(),
        |start| {
            let last = start.saturating_add(u32::try_from(written.saturating_sub(1)).unwrap_or(u32::MAX));
            format!(
                "{} - {} ({})",
                lapsewerk_video::frames::timecode_text(start, (v.fps_num, v.fps_den), v.drop_frame),
                lapsewerk_video::frames::timecode_text(last, (v.fps_num, v.fps_den), v.drop_frame),
                if v.drop_frame { "drop-frame" } else { "non-drop" }
            )
        },
    )
}

/// The crop offset for `excess` pixels at `position` (0: start, 1: end).
fn offset(excess: usize, position: f64) -> usize {
    ((excess as f64 * position.clamp(0.0, 1.0)).round() as usize).min(excess)
}

/// A frame developed as 16-bit sRGB.
pub(crate) fn image_of(rendered: Result<lapsewerk_develop::Rendered, String>) -> Result<Image16, String> {
    let (rgb, w, h) = frame_of(rendered, None)?;
    Image16::new(w, h, rgb).ok_or_else(|| "an empty frame".to_owned())
}

/// A render as the 16-bit frame the stages carry: SDR as rendered; HDR (linear float, up to `peak`)
/// through [`lapsewerk_core::hdr::encode_frame`].
fn frame_of(
    rendered: Result<lapsewerk_develop::Rendered, String>,
    hdr_peak: Option<f32>,
) -> Result<Frame, String> {
    let r = rendered?;
    let deep = r.deep.ok_or("no 16-bit output")?;
    match (deep.samples, hdr_peak) {
        (DeepSamples::U16(data), None) => Ok((data, deep.width, deep.height)),
        (DeepSamples::F32(data), Some(peak)) => Ok((
            lapsewerk_core::hdr::encode_frame(&data, peak),
            deep.width,
            deep.height,
        )),
        _ => Err("unexpected sample format".into()),
    }
}

/// Names the frames past `total` that finishing removes (a copy put there by hand, a longer
/// render's).
fn note_past_end(w: &lapsewerk_video::frames::FrameWriter, rep: &dyn Reporter, said: &[String]) {
    let list = |names: &[String]| {
        let more = names.len().saturating_sub(5);
        format!(
            "{}{}",
            names.iter().take(5).cloned().collect::<Vec<_>>().join(", "),
            if more > 0 {
                format!(" and {more} more")
            } else {
                String::new()
            }
        )
    };
    let (removed, kept) = w.past_end();
    if !removed.is_empty() {
        rep.note(&format!(
            "removed:       {} frame(s) past the end, from an earlier render here: {}",
            removed.len(),
            list(&removed)
        ));
    }
    // Copies put there, set aside at a fresh start (the render would have written over them).
    // (Those said as this render's edited frames: `name.kept`, or `name.kept-2` … beside an older.)
    let aside: Vec<String> = w
        .kept_foreign()
        .iter()
        .filter(|k| !said.iter().any(|s| k.starts_with(s.as_str())))
        .cloned()
        .collect();
    if !aside.is_empty() {
        rep.note(&format!(
            "warning:       {} file(s) named like this delivery's frames but not made by Lapsewerk here, set aside (not written over): {}",
            aside.len(),
            list(&aside)
        ));
    }
    if !kept.is_empty() {
        rep.note(&format!(
            "warning:       {} file(s) named like this delivery's frames but not made by Lapsewerk here, kept: {} (move them out, or an edit takes them for frames)",
            kept.len(),
            list(&kept)
        ));
    }
}

/// The render's settings spelled out as one command (`render FOLDER --out … …`), when the caller
/// resolved them (the command line's `--from-project`): INFO.txt's `settings` line.
static SETTINGS_LINE: std::sync::OnceLock<String> = std::sync::OnceLock::new();

/// Sets [`SETTINGS_LINE`] (once).
pub fn set_settings_line(line: String) {
    let _ = SETTINGS_LINE.set(line);
}

/// `text` with the home folder written `~`: a delivery's INFO.txt goes to clients, and the
/// user's name in its paths is none of theirs.
fn home_short(text: &str) -> String {
    match std::env::var("HOME") {
        Ok(home) if home.len() > 1 => text.replace(&format!("{}/", home.trim_end_matches('/')), "~/"),
        _ => text.to_owned(),
    }
}

/// What made this render, as INFO.txt names it: the app (with the same from the command line,
/// spelled out), or the command as a shell takes it back.
fn made_by(seq: &Sequence, out: &std::path::Path) -> String {
    let made = made_by_program(seq);
    // The frames' name kept from an earlier run (`--name` given then, not now): in the settings
    // too, so they make the same files again.
    match lapsewerk_video::frames::given_name(out) {
        Some(name) if !made.contains("--name") => match made.split_once("\nsettings   ") {
            Some((command, settings)) => format!("{command}\nsettings   {settings} --name {name}"),
            None => format!(
                "{made}\nsettings   {} --name {name}",
                made.split_once(" && ").map_or(made.as_str(), |(_, c)| c)
            ),
        },
        _ => made,
    }
}

/// [`made_by`] as the program was run.
fn made_by_program(seq: &Sequence) -> String {
    let program = std::env::args().next().unwrap_or_default();
    if program.contains("lapsewerk-app") {
        let folder = seq
            .frames()
            .first()
            .and_then(|f| f.path.parent())
            .map_or_else(String::new, |p| p.display().to_string());
        // Spelled out too: the project may change later, the delivery's settings don't.
        let spelled = project_render(&folder);
        format!(
            "the Lapsewerk app; the same from the command line: lapsewerk render \"{folder}\" --from-project\nsettings   lapsewerk render \"{folder}\" {spelled}"
        )
    } else {
        // As a shell takes it back: in the folder it was run from, each argument quoted where it
        // needs it (a ";" of a drop-frame timecode, a space in a folder's name).
        let quote = |a: &str| {
            if !a.is_empty()
                && a.chars()
                    .all(|c| c.is_ascii_alphanumeric() || "_./:=,+-@%".contains(c))
            {
                a.to_owned()
            } else {
                format!("'{}'", a.replace('\'', "'\\''"))
            }
        };
        let cwd = std::env::current_dir()
            .map(|d| d.display().to_string())
            .unwrap_or_default();
        let command = home_short(&format!(
            "cd {} && {}",
            quote(&cwd),
            std::env::args().map(|a| quote(&a)).collect::<Vec<_>>().join(" ")
        ));
        // From the project: its settings spelled out too, with the options given on top (the
        // project may change later, the delivery's settings don't).
        if let Some(line) = SETTINGS_LINE.get() {
            format!("{command}\nsettings   lapsewerk {}", home_short(line))
        } else if std::env::args().any(|a| a == "--from-project") {
            let folder = seq
                .frames()
                .first()
                .and_then(|f| f.path.parent())
                .map_or_else(String::new, |p| p.display().to_string());
            let given: Vec<String> = std::env::args()
                .skip(3)
                .filter(|a| a != "--from-project")
                .map(|a| quote(&a))
                .collect();
            let spelled = project_render(&folder);
            format!(
                "{command}\nsettings   lapsewerk render \"{folder}\" {spelled} {}",
                given.join(" ")
            )
            .trim_end()
            .to_owned()
        } else {
            command
        }
    }
}

/// The render options kept in `folder`'s project (what the app last exported with), quoted as a
/// shell takes them back.
fn project_render(folder: &str) -> String {
    lapsewerk_develop::project::Project::load(std::path::Path::new(folder))
        .ok()
        .flatten()
        .and_then(|p| p.app)
        .and_then(|a| a.get("render").and_then(|r| r.as_array()).cloned())
        .map(|r| {
            r.iter()
                .filter_map(|v| v.as_str())
                .map(|a| {
                    if a.chars()
                        .all(|c| c.is_ascii_alphanumeric() || "_./:=,+-@%".contains(c))
                    {
                        a.to_owned()
                    } else {
                        format!("'{}'", a.replace('\'', "'\\''"))
                    }
                })
                .collect::<Vec<_>>()
                .join(" ")
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    /// The film shows the photo's whole width or height: a photo of the video's shape is rendered at the video's
    /// size, another covers it on both sides with one of them equal.
    #[test]
    fn a_render_covers_the_video_without_a_margin() {
        let video = (3840, 2160);
        assert_eq!(super::covering_box((960, 640), (512, 341)), (960, 640));
        assert_eq!(super::covering_box((640, 960), (341, 512)), (640, 960));
        for photo in [(512, 341), (341, 512), (512, 288), (512, 220), (512, 512)] {
            let (w, h) = super::covering_box(video, photo);
            assert!(w >= video.0 && h >= video.1, "{photo:?}: {w}×{h}");
            assert!(w == video.0 || h == video.1, "{photo:?}: {w}×{h}");
        }
    }

    use super::*;
    use crate::stage::RepairParams;

    #[test]
    fn a_saturated_sky_at_its_limit_is_said_with_its_frames() {
        let blue = [20_000u16, 40_000, 65_535];
        let red = [65_535u16, 30_000, 20_000];
        let grey = [30_000u16, 30_000, 30_000];
        let white = [65_535u16; 3];
        let frame = |sky: usize, of: [u16; 3]| -> Vec<u16> {
            (0..100).flat_map(|i| if i < sky { of } else { grey }).collect()
        };
        let mut c = ColourClip::new(true);
        c.add(0, &frame(5, blue));
        c.add(1, &frame(30, blue));
        c.add(2, &frame(60, white));
        c.add(3, &frame(15, blue));
        c.add(40, &frame(20, red));
        let line = c.words().unwrap_or_default();
        assert!(
            line.contains("in 4 frame(s)")
                && line.contains("frames 2–4 (blue, up to 30 % in frame 2)")
                && line.contains("frame 41 (red, up to 20 % in frame 41)"),
            "{line}"
        );
        // Two stretches that reach into each other over frames just under the threshold: one.
        let mut near = ColourClip::new(true);
        for f in 0..40 {
            near.add(f, &frame(if f == 5 || f == 30 { 20 } else { 10 }, blue));
        }
        let n = near.words().unwrap_or_default();
        assert_eq!(n.matches("(blue,").count(), 1, "{n}");
        let mut dark = ColourClip::new(true);
        dark.add(0, &frame(30, [9_000u16, 6_000, 0]));
        dark.add(1, &frame(15, [9_000u16, 6_000, 0]));
        let d = dark.words().unwrap_or_default();
        assert!(
            d.contains("frames 1–2 (blue at zero, up to 30 % in frame 1)")
                && d.contains("lift their shadows"),
            "{d}"
        );
        // Sidecars holding only the camera's white balance: a white balance of their own is the advice.
        let mut camera = ColourClip::new(true).with_camera_wb(true);
        camera.add(0, &frame(30, [9_000u16, 6_000, 0]));
        let c = camera.words().unwrap_or_default();
        assert!(
            c.contains("white balance of its own")
                && !c.contains("saturation of the keyframes")
                && !c.contains("lift their"),
            "{c}"
        );
        let mut hdr = ColourClip::new(false);
        hdr.add(0, &frame(90, blue));
        assert!(hdr.words().is_none());
    }

    #[test]
    fn repairs_are_said_in_words() {
        assert_eq!(repairs_in_words(&crate::stage::RepairParams::default()), "none");
        let r = crate::stage::RepairParams {
            replace: vec![2, 6],
            fill: vec![(9, 2)],
        };
        assert_eq!(
            repairs_in_words(&r),
            "photos 3, 7 replaced, 2 frame(s) put in before photo 10"
        );
    }

    #[test]
    fn a_resume_starts_at_the_last_good_photo_before_the_gap() {
        let none = RepairParams::default();
        assert_eq!(resume_point(&none, 10, 4), (4, 4));
        // Two frames put in before photo 5 (video frames 5, 6): photo 5 is video frame 7.
        let fill = RepairParams {
            replace: Vec::new(),
            fill: vec![(5, 2)],
        };
        assert_eq!(resume_point(&fill, 10, 9), (7, 9));
        // Stopped inside the gap: from photo 4, so the gap has its frame before.
        assert_eq!(resume_point(&fill, 10, 6), (4, 4));
        // A replaced photo needs the good one before it.
        let odd = RepairParams {
            replace: vec![6],
            fill: Vec::new(),
        };
        assert_eq!(resume_point(&odd, 10, 6), (5, 5));
        assert_eq!(resume_point(&none, 10, 99), (9, 9));
    }
}
