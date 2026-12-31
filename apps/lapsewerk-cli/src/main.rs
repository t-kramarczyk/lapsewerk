//! Lapsewerk on the command line.
//!
//! - `lapsewerk import <folder>`: reads the frames' capture times and camera settings and writes the
//!   project file (`lapsewerk.json`) beside them.
//! - `lapsewerk analyze <folder>`: timing, exposure steps and flicker of a sequence, as a summary and
//!   a CSV.
//! - `lapsewerk render <folder> --out FILE.mov`: the same analysis, then every frame developed with its
//!   keyframes, the camera's exposure steps undone and the flicker taken out, written as a movie.

// Messages never stop a render: when stderr or stdout is a pipe that closed (`| head`, a `tee`
// that died), std's `eprintln!`/`println!` panic; these drop the text instead. Declared before the
// modules, so they replace the standard macros in the whole binary.
macro_rules! eprintln {
    ($($t:tt)*) => {{
        use std::io::Write as _;
        let _ = writeln!(std::io::stderr(), $($t)*);
    }};
}
macro_rules! println {
    ($($t:tt)*) => {{
        use std::io::Write as _;
        let _ = writeln!(std::io::stdout(), $($t)*);
    }};
}

mod auto;
mod bench;
mod film;

use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Mutex;
use std::time::Instant;

use lapsewerk_core::sequence;
use lapsewerk_develop::{DevelopPlan, Sequence};
use lapsewerk_studio::{
    Analysis, MeasureSettings, OpenSettings, Pass, Remaining, RenderArgs, Reporter, Step, apply, jitter,
};
use lapsewerk_video::{Codec, Transfer, VideoSettings};

/// Prints notes to stdout and progress to stderr, as the command line always has.
#[derive(Default)]
struct Console {
    clocks: Mutex<HashMap<Step, Remaining>>,
    /// The last step finished that was said ("checked 30/30" once, though measured in two goes).
    said_done: Mutex<Option<(Step, usize)>>,
}

impl Reporter for Console {
    fn progress(&self, step: Step, done: usize, total: usize) {
        let Ok(mut clocks) = self.clocks.lock() else {
            return;
        };
        // For a program running this one (the app's render queue): every step, as it happens.
        if std::env::var_os("LAPSEWERK_PROGRESS_LINES").is_some() {
            eprintln!("progress {} {done} {total}", step.label());
        }
        if done == 0 {
            clocks.insert(step, Remaining::start());
            return;
        }
        match step {
            Step::Render if done.is_multiple_of(25) || done == total => {
                let clock = clocks.entry(step).or_insert_with(Remaining::start);
                let rate = done as f64 / clock.elapsed().as_secs_f64().max(1e-9);
                let left = clock.left(done, total).map_or(0.0, |d| d.as_secs_f64());
                eprintln!("lapsewerk: rendered {done}/{total} ({rate:.1} frames/s, {left:.0} s left)");
            }
            Step::Measure | Step::Check | Step::Verify if done.is_multiple_of(50) || done == total => {
                if done == total
                    && let Ok(mut said) = self.said_done.lock()
                {
                    if *said == Some((step, total)) {
                        return;
                    }
                    *said = Some((step, total));
                }
                eprintln!("lapsewerk: {} {done}/{total}", step.label());
            }
            _ => {}
        }
    }

    fn note(&self, line: &str) {
        println!("{line}");
    }
}

/// `--camera-profile camera-look`: the camera look, also over a project's profile.
const CAMERA_LOOK: &str = "camera-look";

const USAGE: &str = "\
usage:
  lapsewerk import  <folder> [--skip-foreign on|off|auto]   (frames, timing, exposure steps → <folder>/lapsewerk.json)
  lapsewerk analyze <folder> [--csv FILE] [--write-keyframes] [--meteors] [--meteor-list DIR] [--meteor-image FILE.tif] [OPTIONS]
  lapsewerk auto    <folder> [--series N] [OPTIONS]   (a finished video without a question: what fits the
                    series is chosen, as the app's one click does; into <folder>/Lapsewerk-Export, never over
                    an earlier video; a folder with a project is rendered with its settings)
  lapsewerk series  <folder>   (a folder of several series and single photos: which are in it)
  lapsewerk bench   <folder> [--frames N] [--size WxH]   (where render time goes)
  lapsewerk calibrate <folder>… [--out DIR]   (a colour profile of your camera from many of your raw
                    photos with their camera JPEG, at least 5 of a model, the more varied the better;
                    written where LightCraft and Lapsewerk read it)
  lapsewerk verify  <frames folder>   (every frame against its SHA256SUMS.txt; exit 1 when one differs)
  lapsewerk --camera-profiles <folder>   (the camera profiles installed for the folder's camera)
  lapsewerk render  <folder> --from-project [OPTIONS]   (exactly as set in the app; options given win)
  lapsewerk film    --out FILM.mov [--transition S] [--fade-in S] [--fade-out S] [--size WxH] [--fps N] …
                    --scene <folder> [OPTIONS] --scene <folder> [OPTIONS] …   (several series in one film)
  lapsewerk render  <folder> --out FILE.mov [--also …] [--size WxH] [--position X,Y] [--move-from X,Y,ZOOM] [--move-to X,Y,ZOOM] [--fps 25] [--codec prores422hq|prores422|prores4444|hevc]
                    [--bitrate BPS] [--transfer srgb|rec709] [--hdr pq|hlg] [--hdr-peak EV] [--deflicker N] [--passes 1|2] [--verify] [--regional 6x4] [--denoise R] [--denoise-stars] [--blend N] [--tween N] [--stabilize] [--hold-disc] [--dust] [--clear-dust] [--light-pollution F] [--reduce-stars F] [--star-trails N] [--remove-trails moving|all] [--remove-birds] [--sky X,Y,W,H] [--replace-outliers] [--fill-gaps] [--keep-light F] [--wb-smooth on|off|auto] [--skip-foreign on|off|auto] [--auto-brightness] [--base-look] [--lively] [--render-jobs N] [--overwrite] [--sequence] [--frames tiff|dpx|exr] [--name NAME] [--timecode HH:MM:SS:FF] [--movie] [--resume] [--fit-orientation] [--sharpen F] [--subpixel] [--replace-frames N,N] [OPTIONS]
analyze:
  --write-keyframes    make the suggested keyframes: an XMP sidecar, to edit in LightCraft, beside
                       each suggested frame that has none (existing sidecars are never changed)
  --meteors            look for possible shooting stars: trails of light in the night sky seen in one photo
                       only, listed with photo, time and how likely each is one (likely, possible, unsure)
  --meteor-list DIR    the list as a table (CSV) with a small picture of each, into DIR
  --meteor-image F.tif one picture of the likely ones on one photo: a composite (it says so in its file),
                       16-bit TIFF with a JPEG beside it; --overwrite replaces it
  --meteor-pick LIST   which of them: likely (default), all, or numbers of the list (2,5,7)
  --meteor-base N      the photo they go on (default: that of the middle one)
  --meteor-still       each where it was in its photo (by default at its place among the stars)
options:
  --edge PX            size of the measuring renders (768)
  --jobs N             measuring threads
  --look FRAME         develop every frame with one look: this frame's camera look, else another's, else none (default 0)
  --per-frame-look     each frame with its own look
  --keep-hot-pixels    leave hot pixels as they are (by default they are found and repaired)
  --skip-first N       leave out the folder's first N photos (test shots before the series);
                       frame numbers then count from the first photo kept
  --skip-last N        leave out the folder's last N photos
  --series N|PHOTO     take one series of a folder that holds several (see lapsewerk series): its number
                       there, or the name of a photo of it; the others stay where they are and count
                       nowhere
  --skip-foreign on|off|auto  photos that do not belong to the series: taken at another time than
                       the rest (another day; files of another shoot with the same numbers), or
                       with another camera or lens; read from their EXIF, exposure never counts.
                       auto (default): those whose time does not fit are left out and named (they
                       would flash up in the video), those only with another camera or lens are
                       named and kept; on: every one found left out; off: all kept, named. A photo
                       left out counts nowhere (deflicker, keyframes, white balance, the video's
                       length); frame numbers count without it. The originals are never touched.
                       Only a few count as foreign (at most 1 in 20 of the photos, at least 3):
                       more that differ (a block of another day, another lens) are a second
                       series, named and always kept. --from-project with a project saved before
                       0.4.3 keeps them (off), as its video had them and its frame numbers count so;
                       a script from 0.4.2 with --replace-frames or --brightness needs off too
  --lens-vignette      with a lens profile from the lens database: even the corners' vignetting too
                       (by default only the distortion is corrected)
  --camera-profile P   develop every frame with a DCP camera profile instead of the camera look (the
                       default), or with a profile of the raw software written as XMP that builds on
                       one (its colour look …): a profile's name as --camera-profiles lists it (case
                       doesn't matter), or the path of a .dcp or profile .xmp file; it changes the
                       colours of all frames;
                       camera-look: the camera look (also over a project's profile, --from-project)
  --camera-profiles    list the camera profiles installed for the series' camera (DCP, and XMP ones
                       building on them, by raw software on this computer) and end, nothing rendered:
                       lapsewerk --camera-profiles FOLDER
  --reference X,Y,W,H  measure brightness for deflicker only in this part of the frame, as fractions
                       of the developed frame from the left and top: 0,0,1,0.4 is the upper 40 %
                       (the sky, without people, traffic or water moving below it)
render:
  --from-project       the settings the app saved for this folder (lapsewerk.json); options after
                       it change single ones
  --out PATH           the movie (.mov), or with --sequence the folder for the frames
  --also SPEC          one more output of the same render, may be given several times: another size, crop or
                       format of the same video, each exactly as a render of it alone; the photos are read
                       once for all of them. SPEC: size=WxH,position=X:Y,codec=C,out=PATH, out last, the
                       others as in --size, --position and --codec or left out (as in the first output);
                       codec=tiff, dpx or exr writes a folder of frames; also bitrate=BPS, curve=srgb|709.
                       --also size=1080x1920,position=0.4:0.5,codec=hevc,out=upright.mov
  --size WxH           video size; default 3840x2160, or 2160x3840 when the frames are upright
  --fps N              frames a second (25; 23.976, 29.97, 59.94 or 30000/1001 for NTSC rates)
  --codec C            prores422hq (default), prores422, prores4444 or hevc (movies, Mac only)
  --bitrate BPS        HEVC bit rate (default 0.3 bits a pixel at Full HD, 0.2 from 4K, up to 0.45 below)
  --transfer T         srgb, or rec709 (BT.1886, gamma 2.4: the default for ProRes and for the
                       command line's default codec); in viewers without colour management Rec. 709
                       frames look lighter, which is right on a video monitor
  --passes 1|2         2 (default): a check pass measures the frames as rendered and corrects what
                       is left
  --verify             measure the finished corrections once more and report the flicker left
  --render-jobs N      frames rendered at a time (2; more is faster and takes more memory)
  --overwrite          replace the movie or the frames there
  --brightness F:S,…   shape the video's brightness by hand: at frame F (from 1) S stops brighter
                       (or darker), smooth in between, held before the first and after the last
                       point (e.g. 1:0,300:+0.8,600:+0.3); added after deflicker and day to night
  --auto-brightness    lift a sequence shown too dark to a readable brightness, once for all
                       frames and never darker: a night as shot, or a day whose brightest frames
                       show under the day level (a starry night: its sky to about 30 of 255);
                       nothing happens when --brightness is drawn
  --base-look          a look for keyframes nobody edited: shadows opened, highlights held,
                       some contrast and vibrance (the app uses it until a keyframe is edited);
                       left out, and said, when a keyframe is edited (another raw editor, LightCraft, app)
  --lively             on top of the base look (which it turns on): depth and colour by the light of
                       the scene (day, dusk, lit night, stars), sky and land apart, highlights held;
                       measured on small frames first, evened over time; as auto does it
  --no-lively          without it (with auto)
  --no-hold-blacks     let blacks rise with a frame shown brighter than shot (by default the
                       brightening of day to night and the camera's steps leaves black black)
  --no-space-check     render even when the destination looks too full (checked before measuring)
  --position X,Y       where the video sits in a frame that is cropped to fit, 0..1 from the
                       left and top (default 0.5,0.5: centred; 0.5,1: the bottom)
  --move-from X,Y,ZOOM a camera move: the view on the first frame, position 0..1 as --position,
                       zoom 1..2 (2: half as wide), eased to --move-to on the last frame; one of
                       the two alone moves from or to --position unzoomed
  --deflicker N        deflicker smoothing in frames (default 8; larger is steadier but follows
                       quick real changes such as cloud shadows less; 0: no deflicker)
  --tween N            N frames in between every two, along the motion (optical flow): smoother
                       clouds and traffic, or a slower video (1-3; the movie gets N+1 times longer)
  --sharpen F          sharpen the finished frames at the video's size (0 to 2; the app takes 0.3,
                       0 or left out: none); edges only, the noise of flat areas and night skies stays
  --sharpen-night F    with --sharpen: the strength at the darkest frame, the sharpening following the
                       scene's light between (day into night: --sharpen 0.3 --sharpen-night 0.1, as the app;
                       a night throughout the app leaves unsharpened)
  --subpixel           with --stabilize: shift by the exact amount (resampled) instead of whole
                       pixels: steadier, slightly softer (on by itself under 2160 px on the long side)
  --fit-orientation    with --size: turn a landscape size upright for upright frames (as the app's
                       presets); an upright size stays as it is
  --replace-frames L   frames (from 1) replaced by their neighbours, as marked by hand in the app
  --sequence           write the video as a folder of 16-bit TIFF frames (--out is the folder) instead
                       of a movie: works on every system, for Resolve, Premiere, After Effects
  --frames tiff|dpx|exr with --sequence: 16-bit TIFF (default), 10-bit DPX, or OpenEXR (half float,
                       linear light, for programs that want EXR: SDR frames hold 0 to 1, clipped as in
                       the 16-bit TIFF, so no more room in highlights or colours; only with --hdr do
                       highlights go above 1.0)
  --name NAME          with --sequence: frames named NAME_000001.tif … instead of after the folder
                       (letters A-Z, digits, '-', '_', '.'); kept for --resume and verify
  --timecode HH:MM:SS:FF  the timecode of the first frame (e.g. 01:00:00:00 for a broadcast
                       master): a timecode track in movies, in each DPX / EXR frame's header;
                       HH:MM:SS;FF is drop-frame (29.97, 59.94)
  --movie              a movie file after all (when the project's settings say --sequence)
  --resume             with --sequence: keep the frames a stopped render left and go on after them
                       (with repairs too; not with denoise, blend, star work or --tween; the
                       settings must be those of the frames there)
  --regional CxR       regional deflicker on a grid of C × R tiles (needs --passes 2)
  --hdr pq|hlg         HDR video (Rec. 2020): frames rendered with LightCraft's HDR headroom, SDR
                       white at 203 cd/m². pq: HDR10 (YouTube, Apple TV); hlg: broadcast, also looks
                       right on SDR screens. A movie needs ProRes or HEVC (10 bit); frames
                       (--sequence) work in every format, DPX and EXR name it in their headers
  --hdr-peak EV        headroom above SDR white in stops (pq: default 3, at most 5; hlg: default and
                       at most 2.3, its 1000 cd/m²)
  --keep-light F       day to night: keep this fraction (0-1) of the scene's real change of light
                       (0: as bright throughout, 1: night as dark as it was; 0.1 is the app's;
                       left out: as bright as the camera exposed, its steps smoothed)
  --wb-smooth on|off|auto  colour flicker: a camera on auto white balance sets each photo's white a
                       little differently; this smooths temperature and tint over about 2 s of
                       video (a slow change, a sunset growing warmer, stays; a white balance set by
                       hand on a keyframe is kept exactly). auto (default): when the white balance
                       changes from frame to frame
  --stabilize          remove camera shake (renders 4 % larger and crops against the shake)
  --hold-disc          (still on trial) sun, moon or an eclipse: find the disc in every photo and hold
                       it still in the video, as near to --position (default the middle) as its way
                       allows; where it stands is said, and which frames miss it. Clouds are bridged, a
                       sun covered whole is held by the moon before it, and the brightness is evened by
                       the disc's own. Shows the part of the photo its way leaves
                       free (at least a third). Not with --stabilize, --move-from/--move-to, night sky
                       work (--light-pollution, --reduce-stars, --star-trails) or --remove-…
  --dust               remove sensor dust: soft dark spots in the same place in every frame, found
                       where the scene is smooth (sky, mist, still water)
  --clear-dust         only the spots that are dust beyond doubt and plain to see, as auto does it
  --no-dust            none, not even those (with auto)
  --blend N            motion blur: each frame blended with its neighbours, N frames in all (2-8)
  --light-pollution F  night sky: take this fraction (0-1) of the light pollution out: a smooth glow
                       over the sky (a town's dome, the moon) fitted per frame, averaged over 13
                       frames; its bright side is brought down to the sky's dark side
  --sky X,Y,W,H        the sky, fractions of the video frame: where --light-pollution is fitted
                       (default 0,0,1,0.6: the upper 60 %) and where --star-trails form (with the
                       sky found in the first frame: within both); keep the foreground out of it
  --reduce-stars F     dim the stars by this fraction (0-1; 0.5 calms a busy sky)
  --star-trails N      star trails, fading over N frames (0: endless trails)
  --remove-trails moving|all  take light trails (aircraft, satellites) out of the night sky, filled
                       from the frames around them. moving: only those that go on in a frame before
                       or after; one seen in a single frame may be a meteor and stays. all: every one
  --remove-birds       (still on trial) take small dark things (birds, insects) out of the bright sky,
                       likewise
  --fade-in S          fade from black over the first S seconds of the video (0 to 30)
  --fade-out S         fade to black over the last S seconds
  --replace-outliers   replace frames that stand out from their neighbours (a flash, headlights)
                       by the neighbours blended
  --fill-gaps          put blended frames into pauses of the capture (a card change), so the
                       video does not jump there
  --denoise R          temporal noise reduction over R frames on each side (1-4; 2 is a good start)
  --denoise-stars      with --denoise, a night sky: the stars turn a little from frame to frame; with
                       this they are followed, so the sky is averaged star on star and loses its noise
                       without losing faint stars (3 frames each side are a good start). Clouds, the
                       land and what flies by are not smeared; where too few stars are seen (clouds,
                       twilight) the sky is left as it is, and the frames are named
  --denoise-tolerance T  how much change counts as noise, in multiples of it (default 1; 2 averages more)
film (several series in one film; each keeps its own settings):
  --scene FOLDER [OPTIONS]  a series, in the film's order, with the options `render` takes; with
                       --from-project those saved in the app. What belongs to the whole film is not
                       taken from a series: size, frame rate, codec, curve, HDR, timecode, frames
  --out, --size, --fps, --codec, --transfer, --hdr, --timecode, --sequence …  before the first
                       --scene: for the whole film; left out, as the first series has them
  --transition S       a soft transition of S seconds between the series, mixed in linear light
                       (0 to 10; default 0: a hard cut); at most half of either series, and the
                       film is that much shorter
  --fade-in S, --fade-out S  from black at the film's start, to black at its end
                       (a film cannot be continued with --resume: it is made in one go)";

struct Args {
    /// Check that the export fits on its disk before measuring (`--no-space-check`: don't).
    space_check: bool,
    folder: PathBuf,
    csv: Option<PathBuf>,
    edge: usize,
    jobs: usize,
    /// Frame whose camera look every frame is developed with; `None`: each frame's own.
    look: Option<usize>,
    hot_pixels: bool,
    /// Area the deflicker measures in (`--reference`); `None`: the whole frame.
    reference: Option<lapsewerk_core::deflicker::Rect>,
    /// Write sidecars for the suggested keyframes (`analyze` only).
    write_keyframes: bool,
    /// The frames' name (`--name`), when not the folder's.
    frame_name: Option<String>,
    /// Photos at the folder's start and end left out (`--skip-first`, `--skip-last`): test shots.
    skip: (usize, usize),
    /// A lens database's profile corrects the vignetting too (`--lens-vignette`).
    lens_vignette: bool,
    /// How the white balance is smoothed over the frames (`--wb-smooth`).
    wb_smooth: lapsewerk_studio::WbSmooth,
    /// Whether photos that do not belong to the series are left out (`--skip-foreign`).
    skip_foreign: lapsewerk_studio::SkipForeign,
    /// One series of a folder of several (`--series`): a photo of it, or its number.
    series: Option<String>,
    /// `--camera-profile`: a profile's name or a `.dcp` file as given, the file once resolved
    /// ([`camera_profile_chosen`]).
    camera_profile: Option<String>,
    /// `--camera-profiles`: list the camera profiles for the series and end.
    list_camera_profiles: bool,
    /// `--camera-profile camera-look`: the camera look asked for by name (over a project's profile).
    camera_look_asked: bool,
    /// `--meteors`: possible shooting stars looked for (`analyze` only).
    meteors: Option<MeteorArgs>,
    render: Option<RenderArgs>,
    /// `--also`: further outputs of the same render.
    also: Vec<lapsewerk_studio::outputs::Extra>,
    /// `lapsewerk auto`: what fits the series is chosen after its analysis.
    auto: Option<Auto>,
}

/// How `lapsewerk auto` runs ([`auto`]).
#[derive(Clone, Copy)]
struct Auto {
    /// With the settings of the folder's project, so nothing is chosen.
    own: bool,
    /// `--sharpen` was given.
    sharpen_given: bool,
    /// `--dust`, `--clear-dust` or `--no-dust` was given.
    dust_given: bool,
    /// `--lively` or `--no-lively` was given.
    lively_given: bool,
}

impl Args {
    /// Every output of the render, the first (`--out`) first.
    fn outputs(&self) -> Vec<RenderArgs> {
        self.render.as_ref().map_or_else(Vec::new, |r| {
            std::iter::once(r.clone())
                .chain(self.also.iter().map(|e| e.args(r)))
                .collect()
        })
    }
}

/// Looking for shooting stars (`--meteors` and what goes with it).
#[derive(Clone, Default)]
struct MeteorArgs {
    /// `--meteor-list`: the folder for the table and the small pictures.
    list: Option<PathBuf>,
    /// `--meteor-image`: the composite's TIFF.
    image: Option<PathBuf>,
    /// `--meteor-pick`: numbers of the list (from 1); empty: the likely ones, or all of them.
    pick: Vec<usize>,
    pick_all: bool,
    /// `--meteor-base`: the photo they go on (from 1).
    base: Option<usize>,
    /// `--meteor-still`: each where it was in its photo, the turning of the sky left out.
    still: bool,
    overwrite: bool,
}

/// `--option=value` as `--option value`, as most programs take it (`--name=SHOT010`); a lone
/// `--` or a value without an option stays as it is.
fn split_equals(args: Vec<String>) -> Vec<String> {
    args.into_iter()
        .flat_map(|a| match a.strip_prefix("--").and_then(|r| r.split_once('=')) {
            Some((opt, value)) if !opt.is_empty() => vec![format!("--{opt}"), value.to_owned()],
            _ => vec![a],
        })
        .collect()
}

fn main() -> ExitCode {
    // Interrupted (Ctrl-C, `kill`): the process ends without running destructors, so the movie being
    // written is stopped and its hidden partial file deleted here.
    if let Err(e) = ctrlc::set_handler(|| {
        let movies = lapsewerk_video::abort_all();
        // Its folders free again at once (another computer need not wait for them to go stale).
        let folders = lapsewerk_video::frames::release_all_locks();
        eprintln!(
            "\nlapsewerk: interrupted{}",
            match movies {
                0 => "",
                1 => "; partial movie deleted (a movie is always made from its start)",
                _ => "; partial movies deleted (a movie is always made from its start)",
            }
        );
        // A frame sequence stopped: the frames written stay, and going on makes only the rest.
        for d in folders {
            let stem = d
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            use lapsewerk_video::frames::{FrameFormat, finished_frames_as};
            if [FrameFormat::Tiff, FrameFormat::Dpx, FrameFormat::Exr]
                .into_iter()
                .any(|f| finished_frames_as(&d, &stem, f) > 0)
            {
                eprintln!(
                    "lapsewerk: the frames written in {} stay: the same command with --resume goes on from there",
                    d.display()
                );
            } else {
                // Stopped while measuring: nothing written; an empty folder made for it goes again.
                let _ = std::fs::remove_dir(&d);
            }
        }
        std::process::exit(130);
    }) {
        eprintln!(
            "lapsewerk: no Ctrl-C handler ({e}); an interrupted render may leave a hidden .partial.mov"
        );
    }
    let args: Vec<String> = match from_project(split_equals(std::env::args().skip(1).collect())) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("lapsewerk: {e}");
            return ExitCode::FAILURE;
        }
    };
    if args
        .first()
        .is_some_and(|a| a == "--version" || a == "-V" || a == "version")
    {
        println!("lapsewerk {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    // Help asked anywhere (`render --help` too): the usage, not an unknown option.
    if args.iter().any(|a| a == "-h" || a == "--help") {
        println!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    let rest = args.get(1..).unwrap_or_default();
    let result = match args.first().map(String::as_str) {
        Some("analyze") => parse(rest, false)
            .and_then(camera_profile_chosen)
            .and_then(|a| a.map_or(Ok(()), |a| run(&a, None))),
        Some("render") => parse(rest, true)
            .and_then(camera_profile_chosen)
            .and_then(|a| a.map_or(Ok(()), |a| run(&a, None))),
        // `lapsewerk --camera-profiles FOLDER`: the list, as `analyze FOLDER --camera-profiles` gives it.
        Some("--camera-profiles") if args.get(1).is_none_or(|a| a.starts_with("--")) => {
            Err("folder missing: lapsewerk --camera-profiles FOLDER".to_owned())
        }
        Some("--camera-profiles") => parse(&args, false).and_then(camera_profile_chosen).map(|_| ()),
        Some("auto") => auto::run(rest),
        Some("film") => film::run(rest),
        Some("bench") => bench::run(rest),
        Some("import") => import(rest),
        Some("series") => series(rest),
        Some("calibrate") => calibrate(rest),
        Some("verify") => verify(rest),
        Some("-h" | "--help") => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        // Nothing asked: the usage, and a failure for a script that forgot its command.
        None => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
        Some(other) => Err(format!("unknown command `{other}`\n{USAGE}")),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("lapsewerk: {e}");
            ExitCode::FAILURE
        }
    }
}

/// `render FOLDER --from-project [OPTIONS]`: the options the app saved for the folder
/// (`lapsewerk.json`, `app.render`), then those given (which win).
fn from_project(args: Vec<String>) -> Result<Vec<String>, String> {
    if !args.iter().any(|a| a == "--from-project") {
        return Ok(args);
    }
    if args.first().map(String::as_str) != Some("render") {
        return Err("--from-project goes with `lapsewerk render FOLDER`".into());
    }
    // The folder: the first word that is no option (its place kept: a value further on spelled
    // like it, such as `--name A` for a folder A, is a value, not the folder again).
    let folder_at = args
        .iter()
        .enumerate()
        .skip(1)
        .find(|(_, a)| !a.starts_with("--"))
        .map(|(i, _)| i)
        .ok_or("--from-project needs the folder")?;
    let folder = args
        .get(folder_at)
        .cloned()
        .ok_or("--from-project needs the folder")?;
    let project = lapsewerk_develop::project::Project::load(std::path::Path::new(&folder))
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("{folder} has no lapsewerk.json (open it in the app first)"))?;
    let saved: Vec<String> = project
        .app
        .as_ref()
        .and_then(|a| a.get("render"))
        .and_then(|v| v.as_array())
        .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect())
        .ok_or("the project has no render settings yet: export once in the app, or save it there")?;
    // A project copied or moved since: its output follows it (a path inside the folder it was
    // saved in, or into a folder of the same name elsewhere, was the original's).
    let here = std::path::Path::new(&folder);
    let was = project
        .app
        .as_ref()
        .and_then(|a| a.get("export"))
        .and_then(|e| e.get("folderPath"))
        .and_then(|v| v.as_str())
        .map(PathBuf::from);
    let here_abs = here.canonicalize().unwrap_or_else(|_| here.to_path_buf());
    let mut saved = saved;
    for k in 1..saved.len() {
        let also = match saved.get(k - 1).map(String::as_str) {
            Some("--out") => false,
            Some("--also") => true,
            _ => continue,
        };
        if let Some(v) = saved.get_mut(k) {
            // (of a further output the path is what comes after `out=`, its last part)
            let mut before = String::new();
            if also && let Some((b, path)) = v.split_once("out=") {
                before = format!("{b}out=");
                *v = path.to_owned();
            }
            let p = std::path::PathBuf::from(&*v);
            if let Some(inside) = was
                .as_ref()
                .filter(|w| **w != here_abs)
                .and_then(|w| p.strip_prefix(w).ok())
            {
                *v = before + &here.join(inside).to_string_lossy();
                continue;
            }
            let elsewhere = p
                .parent()
                .is_some_and(|d| d != here && d.file_name().is_some() && d.file_name() == here.file_name());
            if elsewhere && let Some(name) = p.file_name() {
                *v = here.join(name).to_string_lossy().into_owned();
            }
            v.insert_str(0, &before);
        }
    }
    // Options given win: the project's same option goes, and those it contradicts.
    let given: Vec<&str> = args
        .iter()
        .skip(1)
        .filter(|a| a.starts_with("--") && *a != "--from-project")
        .map(String::as_str)
        .collect();
    let gives_tiff = args.windows(2).any(|w| {
        w.first().is_some_and(|a| a == "--frames")
            && w.get(1).is_some_and(|v| {
                lapsewerk_video::frames::FrameFormat::parse(v)
                    == Some(lapsewerk_video::frames::FrameFormat::Tiff)
            })
    });
    // Why the project's option goes: the same one given, or one it contradicts.
    let contradicted = |flag: &str| -> Option<&'static str> {
        if given.contains(&flag) {
            return Some("given on the command line");
        }
        match flag {
            "--transfer" if given.contains(&"--hdr") => Some("--hdr given (HDR has its own curve)"),
            "--hdr" | "--hdr-peak" if given.contains(&"--transfer") => Some("--transfer given"),
            "--timecode" if gives_tiff => Some("TIFF frames carry no timecode"),
            "--sequence" | "--frames" | "--resume" if given.contains(&"--movie") => Some("--movie given"),
            "--codec" | "--bitrate" if given.contains(&"--sequence") => Some("--sequence given"),
            _ => None,
        }
    };
    let mut kept = Vec::with_capacity(saved.len());
    let mut k = 0;
    while let Some(a) = saved.get(k) {
        let takes_value = saved.get(k + 1).is_some_and(|v| !v.starts_with("--"));
        let width = if a.starts_with("--") && takes_value { 2 } else { 1 };
        if let Some(why) = a.starts_with("--").then(|| contradicted(a)).flatten() {
            eprintln!(
                "lapsewerk: the project's {} left out: {why}",
                saved.get(k..k + width).map(|s| s.join(" ")).unwrap_or_default()
            );
        } else {
            kept.extend(saved.get(k..k + width).unwrap_or_default().iter().cloned());
        }
        k += width;
    }
    // The project's camera profile, when its file is gone (raw software updated or removed, another
    // computer): not silently the camera look, which changes the colours of a delivery.
    if !given.contains(&"--camera-profile") {
        let in_command = kept
            .windows(2)
            .find(|w| w.first().is_some_and(|a| a == "--camera-profile"))
            .and_then(|w| w.get(1).cloned());
        // Projects saved before the command kept a missing profile have it in the settings only.
        let in_settings = project
            .app
            .as_ref()
            .and_then(|a| a.get("finish"))
            .and_then(|f| f.get("cameraProfile"))
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .map(str::to_owned);
        // The app writes both from one setting; they differ only when the file was edited by hand.
        // The saved command is what renders (as for every other option): said, not guessed.
        if let (Some(c), Some(s)) = (&in_command, &in_settings)
            && c != s
        {
            eprintln!(
                "lapsewerk: the project's settings name the camera profile {s}, its saved command {c}: the command's is used \
                 (lapsewerk.json app.render; the app writes both alike when it saves)"
            );
        }
        // The saved command names one, the settings say the camera look (their profile empty): the same,
        // said too (a project from before the settings kept the profile has no such entry: nothing to say).
        let settings_say_camera_look = in_settings.is_none()
            && project
                .app
                .as_ref()
                .and_then(|a| a.get("finish"))
                .and_then(|f| f.get("cameraProfile"))
                .is_some();
        if let Some(c) = &in_command
            && settings_say_camera_look
        {
            eprintln!(
                "lapsewerk: the project's saved command names the camera profile {c}, its settings the camera look: the command's is used \
                 (lapsewerk.json app.render; the app writes both alike when it saves)"
            );
        }
        // Only the settings name one (a project saved before the command carried it, or edited by
        // hand): the app renders with it, so the command line does too, and says so.
        // A profile named, not a path (a project written by hand or a script): resolved as
        // `--camera-profile NAME` on the command line is.
        if in_command.is_none()
            && let Some(s) = &in_settings
            && (Path::new(s).is_file() || !names_a_file(s))
        {
            eprintln!(
                "lapsewerk: the project's camera profile {s} is taken from its settings \
                 (lapsewerk.json app.finish; its saved command names none)"
            );
            kept.push("--camera-profile".to_owned());
            kept.push(s.clone());
        }
        if let Some(p) = in_command
            .or(in_settings)
            .filter(|p| names_a_file(p) && !Path::new(p).is_file())
        {
            return Err(project_profile_missing(&p, &folder));
        }
    }
    // Photos that do not belong to the series: as the project chose (a project whose command names
    // none, saved while there were none, has the choice in its settings); one saved before Lapsewerk
    // 0.4.3 knew none, so its video had them and its frame numbers count with them: kept.
    if !kept.iter().any(|a| a == "--skip-foreign") {
        let (how, old) = lapsewerk_studio::foreign::project_choice(project.app.as_ref());
        let found: Vec<String> = if old {
            lapsewerk_studio::frame_files(here)
                .map(|f| lapsewerk_studio::foreign::find(&f.files))
                .unwrap_or_default()
                .iter()
                .map(lapsewerk_studio::foreign::ForeignPhoto::name)
                .collect()
        } else {
            Vec::new()
        };
        let given_how = args
            .windows(2)
            .find(|w| w.first().is_some_and(|a| a == "--skip-foreign"))
            .and_then(|w| w.get(1))
            .and_then(|v| lapsewerk_studio::SkipForeign::parse(v));
        let (add, say) = old_project_foreign(how, old, &found, given_how);
        if let Some(s) = say {
            eprintln!("lapsewerk: {s}");
        }
        kept.extend(add);
    }
    let mut out = vec!["render".to_owned(), folder.clone()];
    out.extend(kept);
    out.extend(
        args.into_iter()
            .enumerate()
            .skip(1)
            .filter(|(i, a)| a != "--from-project" && *i != folder_at)
            .map(|(_, a)| a),
    );
    // INFO.txt's settings line: this command, as a shell takes it back, the output absolute and
    // without what never changes a pixel (threads).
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
    // As a shell takes it back (copied from a log, it runs as it ran).
    eprintln!(
        "lapsewerk: {}",
        out.iter().map(|a| quote(a)).collect::<Vec<_>>().join(" ")
    );
    let mut spelled = Vec::new();
    let mut k = 0;
    while let Some(a) = out.get(k) {
        match a.as_str() {
            "--render-jobs" | "--jobs" => k += 2,
            // How this run treated what was there, not how the frames look: run again, the
            // settings make the same frames into an empty folder.
            "--resume" | "--overwrite" => k += 1,
            "--out" => {
                if let Some(v) = out.get(k + 1) {
                    let abs = plain_path(Path::new(v)).display().to_string();
                    spelled.push("--out".to_owned());
                    spelled.push(quote(&abs));
                }
                k += 2;
            }
            "--also" => {
                if let Some(v) = out.get(k + 1) {
                    let abs = lapsewerk_studio::outputs::Extra::parse(v).map_or_else(
                        |_| v.clone(),
                        |mut e| {
                            e.out = plain_path(&e.out);
                            e.text()
                        },
                    );
                    spelled.push("--also".to_owned());
                    spelled.push(quote(&abs));
                }
                k += 2;
            }
            _ => {
                let a = if k == 1 {
                    plain_path(Path::new(a)).display().to_string()
                } else {
                    a.clone()
                };
                spelled.push(quote(&a));
                k += 1;
            }
        }
    }
    lapsewerk_studio::export::set_settings_line(spelled.join(" "));
    Ok(out)
}

/// For `--from-project` whose saved command names no `--skip-foreign`: what to add to it, and what to say.
/// `how` and `old` as [`lapsewerk_studio::foreign::project_choice`] reads the project, `found` the foreign
/// photos in the folder (looked for in an old project only), `given` the choice given on the command line.
fn old_project_foreign(
    how: lapsewerk_studio::SkipForeign,
    old: bool,
    found: &[String],
    given: Option<lapsewerk_studio::SkipForeign>,
) -> (Vec<String>, Option<String>) {
    use lapsewerk_studio::SkipForeign;
    let names = || {
        let shown: Vec<&str> = found.iter().take(5).map(String::as_str).collect();
        let more = found.len().saturating_sub(shown.len());
        if more > 0 {
            format!("{} and {more} more", shown.join(", "))
        } else {
            shown.join(", ")
        }
    };
    match (old, given) {
        // A project from before 0.4.3 with foreign photos: kept as in its video, unless asked otherwise.
        (true, None) if !found.is_empty() => (
            vec!["--skip-foreign".to_owned(), "off".to_owned()],
            Some(format!(
                "the project holds {} photo(s) that do not belong to the series ({}) and was saved before Lapsewerk 0.4.3: kept, as in its video (--skip-foreign off); --skip-foreign on leaves them out, but then the frame numbers the project sets (--replace-frames, --brightness, keyframes left automatic) shift to other photos: better leave them out in the app, which moves those along",
                found.len(),
                names()
            )),
        ),
        (true, Some(g)) if !found.is_empty() && g != SkipForeign::Off => (
            Vec::new(),
            Some(format!(
                "the project was saved before Lapsewerk 0.4.3 with {} photo(s) that do not belong to the series in it ({}): with them left out (--skip-foreign {}), the frame numbers it sets (--replace-frames, --brightness, keyframes left automatic) point to later photos; the app moves them along when it leaves them out",
                found.len(),
                names(),
                g.word()
            )),
        ),
        // Saved by this version (the command names none while there were none): its settings' choice.
        (false, None) if how != SkipForeign::Auto => {
            (vec!["--skip-foreign".to_owned(), how.word().to_owned()], None)
        }
        _ => (Vec::new(), None),
    }
}

fn parse(args: &[String], render: bool) -> Result<Args, String> {
    let mut folder = None;
    let mut csv = None;
    let mut edge = 768;
    let mut look = Some(0);
    let mut skip = (0_usize, 0_usize);
    let mut lens_vignette = false;
    let mut wb_smooth = lapsewerk_studio::WbSmooth::Auto;
    let mut skip_foreign = lapsewerk_studio::SkipForeign::Auto;
    let mut series = None;
    let mut camera_profile = None;
    let mut list_camera_profiles = false;
    let mut hot_pixels = true;
    let mut write_keyframes = false;
    let mut meteors: Option<MeteorArgs> = None;
    let mut reference = None;
    let cores = std::thread::available_parallelism().map_or(2, std::num::NonZero::get);
    // A measuring job holds one decoded raw at a time; four keep 16 GB machines comfortable.
    let mut jobs = (cores / 2).clamp(1, 4);
    let mut out = None;
    let mut also: Vec<lapsewerk_studio::outputs::Extra> = Vec::new();
    let mut size = None;
    let mut position = (0.5, 0.5);
    let (mut move_from, mut move_to) = (None, None);
    let mut fps = (25, 1);
    let mut codec = Codec::default();
    let mut bitrate = None;
    let mut transfer = Transfer::default();
    let mut passes = 2;
    // A full-size render needs about 2.5 GB; two at a time fit 16 GB beside the encoder.
    let mut render_jobs = 2;
    let mut overwrite = false;
    let mut sequence = false;
    let mut fit_orientation = false;
    let mut subpixel = false;
    let mut sharpen = 0.0_f64;
    let mut sharpen_night = None;
    let mut space_check = true;
    let mut hold_blacks = true;
    let mut auto_brightness = false;
    let mut base_look = false;
    let mut lively = false;
    let mut brightness: Vec<(usize, f64)> = Vec::new();
    let mut replace_frames: Vec<usize> = Vec::new();
    let mut resume = false;
    let mut frame_format = lapsewerk_video::frames::FrameFormat::Tiff;
    let mut timecode_text: Option<String> = None;
    let mut frame_name: Option<String> = None;
    let mut verify = false;
    let mut denoise_radius = 0usize;
    let mut denoise_stars = false;
    let mut regional = None;
    let mut blend = 1usize;
    let mut stabilize = false;
    let mut hold_disc = false;
    let mut dust = lapsewerk_studio::Dust::Off;
    let mut keep_light = None;
    let mut tolerance = 1.0f32;
    let mut hdr: Option<lapsewerk_core::hdr::Signal> = None;
    let mut hdr_peak: Option<f64> = None;
    let mut transfer_given = false;
    let mut light_pollution: Option<f32> = None;
    let mut sky: Option<lapsewerk_core::deflicker::Rect> = None;
    let mut reduce_stars: Option<f32> = None;
    let mut star_trails: Option<usize> = None;
    let mut transients = lapsewerk_core::transient::TransientParams::default();
    let mut replace_outliers = false;
    let mut fill_gaps = false;
    let mut tween = 0usize;
    let (mut fade_in, mut fade_out) = (0.0_f64, 0.0_f64);
    let mut deflicker = Some(lapsewerk_core::deflicker::DeflickerParams::default().smoothing_frames);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut value = |name: &str| it.next().ok_or_else(|| format!("{name} needs a value"));
        let render_only = |name: &str| {
            if render {
                Ok(())
            } else {
                Err(format!("{name} belongs to `lapsewerk render`"))
            }
        };
        match a.as_str() {
            "--csv" => csv = Some(PathBuf::from(value("--csv")?)),
            "--edge" => edge = value("--edge")?.parse().map_err(|_| "--edge expects pixels")?,
            "--look" => {
                look = Some(
                    value("--look")?
                        .parse()
                        .map_err(|_| "--look expects a frame number")?,
                );
            }
            "--per-frame-look" => look = None,
            "--lens-vignette" => lens_vignette = true,
            "--wb-smooth" => {
                wb_smooth = lapsewerk_studio::WbSmooth::parse(value("--wb-smooth")?)
                    .ok_or("--wb-smooth expects on, off or auto")?;
            }
            "--skip-foreign" => {
                skip_foreign = lapsewerk_studio::SkipForeign::parse(value("--skip-foreign")?)
                    .ok_or("--skip-foreign expects on, off or auto")?;
            }
            "--series" => series = Some(value("--series")?.clone()),
            "--camera-profile" => camera_profile = Some(value("--camera-profile")?.clone()),
            "--camera-profiles" => list_camera_profiles = true,
            "--skip-first" => {
                skip.0 = value("--skip-first")?
                    .parse()
                    .map_err(|_| "--skip-first expects a number of photos")?;
            }
            "--skip-last" => {
                skip.1 = value("--skip-last")?
                    .parse()
                    .map_err(|_| "--skip-last expects a number of photos")?;
            }
            "--keep-hot-pixels" => hot_pixels = false,
            "--reference" => {
                let v: Vec<f32> = value("--reference")?
                    .split(',')
                    .map(|p| p.trim().parse::<f32>())
                    .collect::<Result<_, _>>()
                    .map_err(|_| "--reference expects X,Y,W,H, such as 0,0,1,0.4")?;
                reference = match v.as_slice() {
                    [x, y, w, h] => lapsewerk_core::deflicker::Rect::new(*x, *y, *w, *h),
                    _ => None,
                };
                if reference.is_none() {
                    return Err(format!(
                        "--reference expects X,Y,W,H inside the frame (0 to 1, X+W and Y+H at most 1, \
                         W and H at least {}), such as 0,0,1,0.4",
                        lapsewerk_core::deflicker::Rect::MIN_SIDE
                    ));
                }
            }
            "--write-keyframes" => {
                if render {
                    return Err("--write-keyframes belongs to `lapsewerk analyze`".into());
                }
                write_keyframes = true;
            }
            "--jobs" => jobs = value("--jobs")?.parse().map_err(|_| "--jobs expects a number")?,
            "--out" => {
                render_only(a)?;
                out = Some(PathBuf::from(value("--out")?));
            }
            "--also" => {
                render_only(a)?;
                let mut e = lapsewerk_studio::outputs::Extra::parse(value("--also")?)?;
                e.out = plain_path(&e.out);
                also.push(e);
            }
            "--size" => {
                render_only(a)?;
                let v = value("--size")?;
                size = Some(
                    v.split_once(['x', 'X', '×'])
                        .and_then(|(w, h)| Some((w.trim().parse().ok()?, h.trim().parse().ok()?)))
                        .ok_or("--size expects WIDTHxHEIGHT, such as 3840x2160")?,
                );
                // 16K a side, 8K × 8K at most: a frame and its work fit in memory.
                if let Some((w, h)) = size
                    && (w > 16_384 || h > 16_384 || w * h > 8_192 * 8_192 || w > 8 * h || h > 8 * w)
                {
                    return Err(format!(
                        "--size {w}x{h} is beyond what Lapsewerk renders (16384 a side, 67 megapixels, sides at most 8:1)"
                    ));
                }
            }
            "--position" => {
                render_only(a)?;
                let v = value("--position")?;
                position = v
                    .split_once(',')
                    .and_then(|(x, y)| Some((x.trim().parse::<f64>().ok()?, y.trim().parse::<f64>().ok()?)))
                    .filter(|(x, y)| (0.0..=1.0).contains(x) && (0.0..=1.0).contains(y))
                    .ok_or("--position expects X,Y between 0 and 1, such as 0.5,1")?;
            }
            "--fade-in" | "--fade-out" => {
                render_only(a)?;
                let s = value(a)?
                    .replace(',', ".")
                    .parse()
                    .ok()
                    .filter(|s: &f64| (0.0..=30.0).contains(s))
                    .ok_or_else(|| format!("{a} expects seconds from 0 to 30"))?;
                if a == "--fade-in" {
                    fade_in = s;
                } else {
                    fade_out = s;
                }
            }
            "--tween" => {
                render_only(a)?;
                tween = value("--tween")?
                    .parse()
                    .ok()
                    .filter(|n| (1..=3).contains(n))
                    .ok_or("--tween expects 1 to 3")?;
            }
            "--deflicker" => {
                render_only(a)?;
                let n: f64 = value("--deflicker")?
                    .parse()
                    .ok()
                    .filter(|n: &f64| (0.0..=60.0).contains(n))
                    .ok_or("--deflicker expects frames from 0 (off) to 60")?;
                deflicker = (n > 0.0).then_some(n.max(1.0));
            }
            "--move-from" | "--move-to" => {
                render_only(a)?;
                let v = value(a)?;
                let n: Vec<f64> = v.split(',').filter_map(|p| p.trim().parse().ok()).collect();
                let view = match n.as_slice() {
                    [x, y, zoom]
                        if (0.0..=1.0).contains(x)
                            && (0.0..=1.0).contains(y)
                            && (1.0..=lapsewerk_core::framing::MAX_ZOOM).contains(zoom) =>
                    {
                        lapsewerk_core::framing::View {
                            x: *x,
                            y: *y,
                            zoom: *zoom,
                        }
                    }
                    _ => {
                        return Err(format!(
                            "{a} expects X,Y,ZOOM: position 0..1, zoom 1..2, such as 0.5,0.5,1.3"
                        ));
                    }
                };
                if a == "--move-from" {
                    move_from = Some(view);
                } else {
                    move_to = Some(view);
                }
            }
            "--fps" => {
                render_only(a)?;
                fps = lapsewerk_video::parse_fps(value("--fps")?)
                    .ok_or("--fps expects 25, 29.97 or 30000/1001")?;
                let rate = f64::from(fps.0) / f64::from(fps.1.max(1));
                if !(1.0..=240.0).contains(&rate) {
                    return Err(format!("--fps {rate} is outside 1 to 240 frames a second"));
                }
            }
            "--codec" => {
                render_only(a)?;
                codec = Codec::parse(value("--codec")?)
                    .ok_or("--codec: prores422hq, prores422, prores4444, hevc")?;
            }
            "--bitrate" => {
                render_only(a)?;
                bitrate = Some(
                    value("--bitrate")?
                        .parse()
                        .map_err(|_| "--bitrate expects bits per second")?,
                );
            }
            "--transfer" => {
                render_only(a)?;
                transfer_given = true;
                transfer = match value("--transfer")?.as_str() {
                    "srgb" => Transfer::Srgb,
                    "709" | "rec709" | "bt1886" => Transfer::Rec709,
                    _ => {
                        return Err("--transfer is srgb (web, Apple) or rec709 (broadcast, gamma 2.4)".into());
                    }
                };
            }
            "--hdr" => {
                render_only(a)?;
                hdr = Some(match value("--hdr")?.as_str() {
                    "pq" | "PQ" | "hdr10" => lapsewerk_core::hdr::Signal::Pq,
                    "hlg" | "HLG" => lapsewerk_core::hdr::Signal::Hlg,
                    _ => return Err("--hdr is pq or hlg".into()),
                });
            }
            "--hdr-peak" => {
                render_only(a)?;
                hdr_peak = Some(
                    value("--hdr-peak")?
                        .parse::<f64>()
                        .ok()
                        .filter(|v| v.is_finite() && *v > 0.0)
                        .ok_or("--hdr-peak expects stops above SDR white, such as 3")?,
                );
            }
            "--light-pollution" => {
                render_only(a)?;
                light_pollution = Some(
                    value("--light-pollution")?
                        .parse::<f32>()
                        .ok()
                        .filter(|v| (0.0..=1.0).contains(v))
                        .ok_or("--light-pollution expects 0 to 1, such as 1")?,
                );
            }
            "--sky" => {
                render_only(a)?;
                let v: Vec<f32> = value("--sky")?
                    .split(',')
                    .map(|p| p.trim().parse::<f32>())
                    .collect::<Result<_, _>>()
                    .map_err(|_| "--sky expects X,Y,W,H, such as 0,0,1,0.6")?;
                sky = match v.as_slice() {
                    [x, y, w, h] => lapsewerk_core::deflicker::Rect::new(*x, *y, *w, *h),
                    _ => None,
                };
                if sky.is_none() {
                    return Err("--sky expects X,Y,W,H inside the frame, such as 0,0,1,0.6".into());
                }
            }
            "--reduce-stars" => {
                render_only(a)?;
                reduce_stars = Some(
                    value("--reduce-stars")?
                        .parse::<f32>()
                        .ok()
                        .filter(|v| (0.0..=1.0).contains(v))
                        .ok_or("--reduce-stars expects 0 to 1, such as 0.5")?,
                );
            }
            "--remove-trails" => {
                render_only(a)?;
                use lapsewerk_core::transient::LightTrails;
                transients.trails = match value("--remove-trails")?.as_str() {
                    "moving" => LightTrails::Moving,
                    "all" => LightTrails::All,
                    "off" => LightTrails::Keep,
                    other => {
                        return Err(format!(
                            "--remove-trails {other}: moving (a trail seen in one frame only stays: it may be a meteor), all or off"
                        ));
                    }
                };
            }
            "--remove-birds" => {
                render_only(a)?;
                transients.birds = true;
            }
            "--star-trails" => {
                render_only(a)?;
                star_trails = Some(
                    value("--star-trails")?
                        .parse::<usize>()
                        .ok()
                        .filter(|n| *n <= 100_000)
                        .ok_or("--star-trails expects a number of frames (0: endless)")?,
                );
            }
            "--replace-outliers" => {
                render_only(a)?;
                replace_outliers = true;
            }
            "--fill-gaps" => {
                render_only(a)?;
                fill_gaps = true;
            }
            "--passes" => {
                render_only(a)?;
                passes = match value("--passes")?.as_str() {
                    "1" => 1,
                    "2" => 2,
                    _ => return Err("--passes is 1 or 2".into()),
                };
            }
            "--render-jobs" => {
                render_only(a)?;
                render_jobs = value("--render-jobs")?
                    .parse()
                    .map_err(|_| "--render-jobs expects a number")?;
                if !(1..=8).contains(&render_jobs) {
                    return Err(format!("--render-jobs {render_jobs} is outside 1 to 8"));
                }
            }
            "--overwrite" => overwrite = true,
            "--brightness" => {
                render_only(a)?;
                let v = value("--brightness")?;
                brightness = v
                    .split(',')
                    .map(|p| {
                        let (f, s) = p.split_once(':')?;
                        let f: usize = f.trim().parse().ok().filter(|f| *f >= 1)?;
                        let s: f64 = s.trim().parse().ok().filter(|s: &f64| s.is_finite() && s.abs() <= 6.0)?;
                        Some((f - 1, s))
                    })
                    .collect::<Option<Vec<_>>>()
                    .ok_or("--brightness expects frame:stops points, frames from 1 and stops between -6 and +6, such as 1:0,120:+0.7,240:-0.3")?;
            }
            "--no-hold-blacks" => {
                render_only(a)?;
                hold_blacks = false;
            }
            "--auto-brightness" => {
                render_only(a)?;
                auto_brightness = true;
            }
            "--base-look" => {
                render_only(a)?;
                base_look = true;
            }
            "--lively" | "--no-lively" => {
                render_only(a)?;
                lively = a == "--lively";
            }
            "--no-space-check" => {
                render_only(a)?;
                space_check = false;
            }
            "--subpixel" => {
                render_only(a)?;
                subpixel = true;
            }
            "--sharpen-night" => {
                render_only(a)?;
                sharpen_night = Some(
                    value("--sharpen-night")?
                        .parse::<f64>()
                        .ok()
                        .filter(|k| (0.0..=2.0).contains(k))
                        .ok_or("--sharpen-night expects 0 to 2, such as 0")?,
                );
            }
            "--sharpen" => {
                render_only(a)?;
                sharpen = value("--sharpen")?
                    .parse::<f64>()
                    .ok()
                    .filter(|k| (0.0..=2.0).contains(k))
                    .ok_or("--sharpen expects 0 to 2, such as 0.3")?;
            }
            "--fit-orientation" => {
                render_only(a)?;
                fit_orientation = true;
            }
            "--replace-frames" => {
                render_only(a)?;
                replace_frames = value("--replace-frames")?
                    .split(',')
                    .filter(|p| !p.trim().is_empty())
                    .map(|p| p.trim().parse::<usize>().ok().filter(|n| *n >= 1).map(|n| n - 1))
                    .collect::<Option<Vec<usize>>>()
                    .ok_or("--replace-frames expects frame numbers from 1, such as 13,20")?;
            }
            "--sequence" => {
                render_only(a)?;
                sequence = true;
            }
            "--name" => {
                render_only(a)?;
                frame_name = Some(
                    lapsewerk_video::frames::clean_name(value("--name")?)
                        .map_err(|e| format!("--name: {e}"))?,
                );
            }
            "--timecode" => {
                render_only(a)?;
                // Empty: none (a project's timecode taken back on the command line).
                timecode_text = Some(value("--timecode")?.to_owned()).filter(|t| !t.trim().is_empty());
            }
            "--frames" => {
                render_only(a)?;
                let v = value("--frames")?;
                frame_format = lapsewerk_video::frames::FrameFormat::parse(v)
                    .ok_or_else(|| format!("--frames {v}: tiff, dpx or exr"))?;
            }
            "--movie" => {
                render_only(a)?;
                sequence = false;
            }
            "--resume" => {
                render_only(a)?;
                resume = true;
            }
            "--verify" => {
                render_only(a)?;
                verify = true;
            }
            "--regional" => {
                render_only(a)?;
                let v = value("--regional")?;
                regional = Some(
                    v.split_once(['x', 'X', '×'])
                        .and_then(|(c, r)| {
                            lapsewerk_core::regional::Grid::new(
                                c.trim().parse().ok()?,
                                r.trim().parse().ok()?,
                            )
                        })
                        .ok_or("--regional expects COLSxROWS between 1 and 32, such as 6x4")?,
                );
            }
            "--keep-light" => {
                render_only(a)?;
                keep_light = Some(
                    value("--keep-light")?
                        .parse::<f64>()
                        .ok()
                        .filter(|k| (0.0..=1.0).contains(k))
                        .ok_or("--keep-light expects 0 to 1, such as 0.1")?,
                );
            }
            "--stabilize" => {
                render_only(a)?;
                stabilize = true;
            }
            "--hold-disc" => {
                render_only(a)?;
                hold_disc = true;
            }
            "--dust" | "--clear-dust" | "--no-dust" => {
                render_only(a)?;
                dust = match a.as_str() {
                    "--dust" => lapsewerk_studio::Dust::All,
                    "--clear-dust" => lapsewerk_studio::Dust::Clear,
                    _ => lapsewerk_studio::Dust::Off,
                };
            }
            "--blend" => {
                render_only(a)?;
                blend = value("--blend")?
                    .parse()
                    .ok()
                    .filter(|b| (1..=8).contains(b))
                    .ok_or("--blend expects 1 to 8 frames")?;
            }
            "--denoise" => {
                render_only(a)?;
                denoise_radius = value("--denoise")?
                    .parse()
                    .ok()
                    .filter(|r| (0..=4).contains(r))
                    .ok_or("--denoise expects 0 to 4")?;
            }
            "--denoise-stars" => {
                render_only(a)?;
                denoise_stars = true;
            }
            "--meteors" | "--meteor-list" | "--meteor-image" | "--meteor-pick" | "--meteor-base"
            | "--meteor-still" => {
                if render {
                    return Err(format!("{a} belongs to `lapsewerk analyze`"));
                }
                let m = meteors.get_or_insert_default();
                match a.as_str() {
                    "--meteor-list" => m.list = Some(plain_path(Path::new(value(a)?))),
                    "--meteor-image" => {
                        let p = PathBuf::from(value(a)?);
                        if !p
                            .extension()
                            .is_some_and(|e| e.eq_ignore_ascii_case("tif") || e.eq_ignore_ascii_case("tiff"))
                        {
                            return Err("--meteor-image must end in .tif (the JPEG goes beside it)".into());
                        }
                        m.image = Some(plain_path(&p));
                    }
                    "--meteor-pick" => {
                        let v = value(a)?;
                        m.pick_all = v == "all";
                        if !m.pick_all && v != "likely" {
                            m.pick = v
                                .split(',')
                                .map(|n| n.trim().parse().ok().filter(|n| *n > 0))
                                .collect::<Option<Vec<usize>>>()
                                .ok_or("--meteor-pick expects likely, all or numbers of the list (2,5,7)")?;
                        }
                    }
                    "--meteor-base" => {
                        m.base = Some(
                            value(a)?
                                .parse()
                                .ok()
                                .filter(|n: &usize| *n > 0)
                                .ok_or("--meteor-base expects a photo's number (from 1)")?,
                        );
                    }
                    "--meteor-still" => m.still = true,
                    _ => {}
                }
            }
            "--denoise-tolerance" => {
                render_only(a)?;
                tolerance = value("--denoise-tolerance")?
                    .parse()
                    .ok()
                    .filter(|t: &f32| (0.25..=4.0).contains(t))
                    .ok_or("--denoise-tolerance expects 0.25 to 4")?;
            }
            s if s.starts_with('-') => return Err(format!("unknown option `{s}`\n{USAGE}")),
            s if folder.is_none() => folder = Some(PathBuf::from(s)),
            s => return Err(format!("unexpected argument `{s}`")),
        }
    }
    if !render && overwrite && meteors.as_ref().is_none_or(|m: &MeteorArgs| m.image.is_none()) {
        return Err("--overwrite belongs to `lapsewerk render` or `--meteor-image`".into());
    }
    let folder = folder.ok_or_else(|| {
        if list_camera_profiles {
            format!(
                "folder missing: lapsewerk {} --camera-profiles FOLDER",
                if render { "render" } else { "analyze" }
            )
        } else {
            USAGE.to_owned()
        }
    })?;
    if !(64..=8192).contains(&edge) {
        return Err("--edge must be between 64 and 8192".into());
    }
    // Only listing the camera profiles (`render … --camera-profiles`): no movie, so no --out needed.
    let render = if render && !list_camera_profiles {
        let out = out.ok_or(if sequence {
            "render needs --out FOLDER (the folder the frames go into)"
        } else {
            "render needs --out FILE.mov (or --sequence --out FOLDER for frames)"
        })?;
        // As a whole path, "." and ".." resolved: the frames are named after the folder (`--out .`
        // inside it named them frame_…, a second sequence beside the first).
        let out = plain_path(&out);
        if let Some(signal) = hdr {
            if transfer_given {
                return Err("--hdr sets the transfer itself; leave out --transfer".into());
            }
            if lively {
                return Err("--lively is made for SDR; leave it out with --hdr".into());
            }
            let most = signal.max_headroom_ev().min(5.0);
            let ev = hdr_peak.unwrap_or(match signal {
                lapsewerk_core::hdr::Signal::Pq => 3.0,
                lapsewerk_core::hdr::Signal::Hlg => most,
            });
            if ev > most + 1e-9 {
                return Err(format!("--hdr-peak: at most {most:.1} stops for this signal"));
            }
            let peak = 2f64.powf(ev) as f32;
            transfer = match signal {
                lapsewerk_core::hdr::Signal::Pq => Transfer::Pq { peak },
                lapsewerk_core::hdr::Signal::Hlg => Transfer::Hlg { peak },
            };
        } else if hdr_peak.is_some() {
            return Err("--hdr-peak belongs to --hdr".into());
        } else if !transfer_given && codec != Codec::Hevc {
            // A ProRes master is for editing and broadcast: Rec. 709 (BT.1886), as the app does.
            transfer = Transfer::Rec709;
        }
        if sky.is_some() && light_pollution.is_none() && star_trails.is_none() {
            return Err("--sky belongs to --light-pollution or --star-trails".into());
        }
        if regional.is_some() && reference.is_some() {
            return Err(
                "--regional and --reference do not combine: regional deflicker measures the whole frame"
                    .into(),
            );
        }
        if regional.is_some() && passes < 2 {
            return Err("--regional needs the check pass (--passes 2)".into());
        }
        if frame_name.is_some() && !sequence {
            return Err("--name names the frames of --sequence (a movie is named by --out)".into());
        }
        let timecode = match &timecode_text {
            Some(_) if sequence && frame_format == lapsewerk_video::frames::FrameFormat::Tiff => {
                return Err("--timecode goes with a movie, or with DPX or EXR frames (--frames dpx|exr): TIFF has no timecode".into());
            }
            Some(t) => Some(lapsewerk_video::parse_timecode_df(t, fps.0, fps.1).ok_or_else(|| {
                // From the project (the app's timecode), not typed here: said, with the way out.
                let from_project = std::env::args().any(|a| a == "--from-project")
                    && !std::env::args().any(|a| a == "--timecode" || a.starts_with("--timecode="));
                let origin = if from_project {
                    " (the timecode comes from the project: give --timecode HH:MM:SS:FF for this rate, or leave --fps as the project has it)"
                } else {
                    ""
                };
                if t.contains(';') {
                    format!(
                        "--timecode {t}: drop-frame (HH:MM:SS;FF) is for 29.97 and 59.94 fps, and frame numbers 0 and 1 (59.94: 0 to 3) do not exist at a minute's start but every tenth{origin}"
                    )
                } else {
                    format!("--timecode {t}: HH:MM:SS:FF within a day, frames below the rate{origin}")
                }
            })?),
            None => None,
        };
        if sequence {
            if out.extension().is_some_and(|e| e.eq_ignore_ascii_case("mov")) {
                return Err("with --sequence, --out is a folder for the frames (not a .mov)".into());
            }
        } else if frame_format != lapsewerk_video::frames::FrameFormat::Tiff {
            return Err("--frames goes with --sequence".into());
        } else if resume
            && !also
                .iter()
                .any(|e| matches!(e.kind, Some(lapsewerk_studio::outputs::Kind::Frames(_))))
        {
            return Err("--resume goes with --sequence (a movie cannot be continued)".into());
        } else if !out.extension().is_some_and(|e| e.eq_ignore_ascii_case("mov")) {
            return Err("--out must end in .mov (or use --sequence for a folder of TIFF frames)".into());
        }
        if hold_disc {
            let not = [
                ("--stabilize", stabilize),
                ("--move-from/--move-to", move_from.is_some() || move_to.is_some()),
                ("--light-pollution", light_pollution.is_some()),
                ("--reduce-stars", reduce_stars.is_some()),
                ("--star-trails", star_trails.is_some()),
                ("--remove-trails/--remove-birds", !transients.is_off()),
            ];
            if let Some((name, _)) = not.iter().find(|n| n.1) {
                return Err(format!(
                    "--hold-disc does not go with {name} (the view follows the sun or the moon, so land and stars move in it)"
                ));
            }
        }
        let rate = f64::from(fps.0) / f64::from(fps.1.max(1));
        for e in &also {
            use lapsewerk_studio::outputs::Kind;
            let kind = e.kind.unwrap_or(if sequence {
                Kind::Frames(frame_format)
            } else {
                Kind::Movie(codec)
            });
            let mov = e.out.extension().is_some_and(|x| x.eq_ignore_ascii_case("mov"));
            match kind {
                Kind::Movie(_) if !mov => {
                    return Err(format!(
                        "--also {}: a movie must end in .mov (codec=tiff, dpx or exr makes a folder of frames)",
                        e.out.display()
                    ));
                }
                Kind::Frames(_) if mov => {
                    return Err(format!(
                        "--also {}: frames go into a folder (codec=hevc or prores… makes a movie)",
                        e.out.display()
                    ));
                }
                _ => {}
            }
        }
        Some(RenderArgs {
            fade: lapsewerk_studio::film::Fade {
                start: (fade_in * rate).round() as usize,
                end: (fade_out * rate).round() as usize,
            },
            out,
            photos: String::new(),
            lens_vignette,
            camera_profile: None,
            auto_size: size.is_none() || fit_orientation,
            position,
            deflicker,
            tween,
            framing: (move_from.is_some() || move_to.is_some()).then(|| {
                let still = lapsewerk_core::framing::View {
                    x: position.0,
                    y: position.1,
                    zoom: 1.0,
                };
                lapsewerk_core::framing::Move {
                    from: move_from.unwrap_or(still),
                    to: move_to.unwrap_or(still),
                }
            }),
            video: VideoSettings {
                width: size.map_or(3840, |s| s.0),
                height: size.map_or(2160, |s| s.1),
                fps_num: fps.0,
                fps_den: fps.1,
                codec,
                bitrate,
                transfer,
                timecode: timecode.map(|(c, _)| c),
                drop_frame: timecode.is_some_and(|(_, d)| d),
            },
            passes,
            verify,
            regional,
            keep_light,
            hold_blacks,
            auto_brightness,
            // (It is made on the base look, and for the same frames.)
            base_look: base_look || lively,
            lively,
            brightness,
            stabilize,
            hold_disc,
            dust,
            blend,
            denoise: (denoise_radius > 0).then_some(lapsewerk_core::temporal::DenoiseParams {
                radius: denoise_radius,
                tolerance,
            }),
            denoise_stars: denoise_stars && denoise_radius > 0,
            astro: lapsewerk_studio::stage::AstroParams {
                light_pollution: light_pollution.and_then(|amount| {
                    Some((
                        sky.or_else(|| lapsewerk_core::deflicker::Rect::new(0.0, 0.0, 1.0, 0.6))?,
                        amount,
                    ))
                }),
                reduce_stars,
                trails: star_trails,
                trails_area: sky,
            },
            transients,
            // Filled in from the analysis (`run`).
            repair: lapsewerk_studio::stage::RepairParams {
                replace: replace_frames,
                fill: Vec::new(),
            },
            replace_outliers,
            fill_gaps,
            jobs: render_jobs.clamp(1, 8),
            overwrite,
            sequence,
            frame_format,
            // (with frames among the --also outputs: they go on, a movie is made anew)
            resume,
            subpixel,
            sharpen,
            sharpen_night,
        })
    } else {
        None
    };
    Ok(Args {
        space_check,
        folder,
        csv,
        edge,
        jobs: jobs.clamp(1, 16),
        look,
        hot_pixels,
        reference,
        write_keyframes,
        frame_name,
        skip,
        lens_vignette,
        wb_smooth,
        skip_foreign,
        series,
        camera_profile,
        list_camera_profiles,
        camera_look_asked: false,
        meteors: meteors.map(|m| MeteorArgs { overwrite, ..m }),
        render,
        also: also_to_make(also, resume && !overwrite),
        auto: None,
    })
}

/// The outputs beside the first without the movies that are there already when stopped frames are gone on with
/// (`resuming`): finished, each is kept as it is.
fn also_to_make(
    also: Vec<lapsewerk_studio::outputs::Extra>,
    resuming: bool,
) -> Vec<lapsewerk_studio::outputs::Extra> {
    also.into_iter()
        .filter(|e| {
            let kept = resuming && e.is_movie() && e.out.exists();
            if kept {
                println!(
                    "kept:          {} is there already and stays as it is (--overwrite instead of --resume makes everything anew)",
                    e.out.display()
                );
            }
            !kept
        })
        .collect()
}

/// Whether `--camera-profile`'s `given` value names a file (a path, or a `.dcp`/`.xmp` file
/// name), not a profile by its name ("Adobe Color") or the camera look.
fn names_a_file(given: &str) -> bool {
    given.contains(std::path::MAIN_SEPARATOR)
        || given.contains('/')
        || Path::new(given)
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("dcp") || e.eq_ignore_ascii_case("xmp"))
}

/// The message when the camera profile a project was set up with is no longer there.
fn project_profile_missing(path: &str, folder: &str) -> String {
    format!(
        "the project's camera profile {path} is missing (raw software updated or removed, or another computer); nothing rendered, \
         as the camera look would change the colours. Install the profile again, pick another (lapsewerk --camera-profiles {folder}, \
         then --camera-profile NAME), or render with the camera look: --camera-profile camera-look"
    )
}

/// `--camera-profiles` and `--camera-profile`: the profiles for the series' camera listed (then
/// `None`: done), or the one asked for resolved to its file, in the render's settings too.
fn camera_profile_chosen(mut args: Args) -> Result<Option<Args>, String> {
    if !args.list_camera_profiles && args.camera_profile.is_none() {
        return Ok(Some(args));
    }
    let given = args.camera_profile.clone().unwrap_or_default();
    // The camera look asked for by name (over a project's profile, `--from-project`).
    if !args.list_camera_profiles && given.eq_ignore_ascii_case(CAMERA_LOOK) {
        args.camera_profile = None;
        args.camera_look_asked = true;
        if let Some(r) = args.render.as_mut() {
            r.camera_profile = None;
        }
        return Ok(Some(args));
    }
    // A file given: no search needed.
    let as_file = Path::new(&given);
    let path = if !args.list_camera_profiles && as_file.is_file() {
        std::path::absolute(as_file).unwrap_or_else(|_| as_file.to_path_buf())
    } else if !args.list_camera_profiles && names_a_file(&given) {
        return Err(format!("--camera-profile {given}: no such file"));
    } else {
        // The series' camera, from its first photo kept.
        let files = lapsewerk_studio::frame_files(&args.folder)?.files;
        let files = series_files(files, &args.folder, args.series.as_deref(), false)?;
        let first = files
            .get(args.skip.0)
            .ok_or("--skip-first leaves no photo")?
            .clone();
        let seq = lapsewerk_develop::Sequence::open(&[first]).map_err(|e| e.to_string())?;
        let (make, model) = seq.camera();
        let camera = lapsewerk_develop::camera_profile::camera_words(&make, &model);
        let found = seq.camera_profiles();
        if args.list_camera_profiles {
            if found.is_empty() {
                println!(
                    "camera profiles: none installed for the {} (a .dcp or profile .xmp file can be given with --camera-profile PATH)",
                    if camera.is_empty() {
                        "unnamed camera"
                    } else {
                        camera.as_str()
                    }
                );
            } else {
                println!(
                    "camera profiles for the {camera} (--camera-profile NAME; without it: the camera look):"
                );
                let wide = found.iter().map(|p| p.name.chars().count()).max().unwrap_or(0);
                for p in &found {
                    println!(
                        "  {:wide$}  {}{}",
                        p.name,
                        p.path.display(),
                        if p.brightness_matched {
                            ""
                        } else {
                            "  (not brightness-matched for this camera yet: can look darker)"
                        }
                    );
                }
            }
            return Ok(None);
        }
        match lapsewerk_develop::camera_profile::named(&found, &given) {
            Some(p) => p.path.clone(),
            None if found.is_empty() => {
                return Err(format!(
                    "--camera-profile {given}: no camera profiles are installed for the {camera}; give a .dcp or profile .xmp file's path"
                ));
            }
            None => {
                return Err(format!(
                    "--camera-profile {given}: no camera profile of that name for the {camera}; installed: {}",
                    found
                        .iter()
                        .map(|p| p.name.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
            }
        }
    };
    // An empty or damaged profile said now, before the photos are opened.
    lapsewerk_develop::camera_profile::check(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    if let Some(r) = args.render.as_mut() {
        r.camera_profile = Some(path.clone());
    }
    args.camera_profile = Some(path.to_string_lossy().into_owned());
    Ok(Some(args))
}

/// `lapsewerk import <folder>`: the project file from the frames' metadata (no rendering).
fn calibrate(args: &[String]) -> Result<(), String> {
    let mut folders = Vec::new();
    let mut out = None;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--out" => out = Some(PathBuf::from(it.next().ok_or("--out needs a folder")?)),
            o if o.starts_with("--") => return Err(format!("unknown option `{o}`\n{USAGE}")),
            f => folders.push(PathBuf::from(f)),
        }
    }
    if folders.is_empty() {
        return Err(format!("calibrate expects folders of raw photos\n{USAGE}"));
    }
    let c = lapsewerk_studio::calibrate(&folders, out.as_deref(), &Console::default())?;
    if c.written.is_empty() {
        return Err(format!(
            "no profile written: at least {} photos of one camera with a usable camera JPEG are needed ({} file(s) could not be used)",
            lapsewerk_develop::calibrate::MIN_PHOTOS,
            c.skipped
        ));
    }
    Ok(())
}

/// Checks a finished frame sequence against its checksums, naming each frame that differs.
fn verify(args: &[String]) -> Result<(), String> {
    let [dir] = args else {
        return Err("verify expects one folder of frames".into());
    };
    // Its checksum list there, but no INFO.txt in full (a full disk or a stop at the very end):
    // not ended either, whatever the frames say.
    let info_whole = lapsewerk_video::frames::read_text(
        std::path::Path::new(dir).join(lapsewerk_video::frames::INFO_FILE),
    )
    .is_ok_and(|t| t.contains("made on"));
    let stopped = lapsewerk_video::frames::stopped_render(std::path::Path::new(dir)) || !info_whole;
    let (ok, bad) = lapsewerk_video::frames::verify_checksums(std::path::Path::new(dir))?;
    println!("verified:      {ok} frame(s) as written");
    let aside = lapsewerk_video::frames::set_aside_files(std::path::Path::new(dir));
    if !aside.is_empty() {
        println!(
            "set aside:     {} (files that were there under frames' names, e.g. edited ones; not part of the delivery)",
            aside.join(", ")
        );
    }
    if stopped {
        println!(
            "stopped:       a render that did not end: its frames checked against the checksums noted as they were written; render … --resume finishes it (and writes SHA256SUMS.txt)"
        );
    }
    let extra = |b: &&String| b.ends_with(lapsewerk_video::frames::EXTRA);
    // A hostile list of a million lines prints a thousand, and says how many more.
    const SHOWN: usize = 1000;
    for b in bad.iter().take(SHOWN) {
        if extra(&b) {
            println!("extra:         {b}");
        } else {
            println!("differs:       {b}");
        }
    }
    // After the list, as "… and N more" reads.
    if bad.len() > SHOWN {
        println!("differs:       … and {} more not shown", bad.len() - SHOWN);
    }
    let extras = bad.iter().filter(extra).count();
    // In one line, by kind and with ranges ("missing 19: 12-30"), not only added up.
    if !bad.is_empty() {
        println!("summary:       {}", verify_summary(&bad));
    }
    if bad.is_empty() && stopped {
        // As written so far, but no delivery yet: a script must not take it for one.
        Err("a render that did not end: its frames are as written so far, but it is no finished delivery yet (render … --resume finishes it)".into())
    } else if bad.is_empty() {
        Ok(())
    } else if extras == bad.len() {
        // The delivery itself is as written; only something beside it would go into an edit too.
        Err(format!(
            "every listed frame is as written, but {extras} picture(s) beside them are not in SHA256SUMS.txt: move them out before the folder goes into an edit (exit code 1 until then)"
        ))
    } else if stopped {
        Err(format!(
            "{} file(s) differ from the checksums noted as the frames were written (a render that did not end): render … --resume makes them again and then the rest",
            bad.len()
        ))
    } else {
        Err(format!(
            "{} file(s) differ from SHA256SUMS.txt: changed or missing frames are made again with render … --resume (movies made along with them stay as they are); pictures not in the list belong elsewhere (move them out)",
            bad.len()
        ))
    }
}

/// `verify`'s findings by kind, each with its frames as ranges: "cut short 1: 7; changed 1: 5;
/// missing 19: 12-30; not in the list 1".
fn verify_summary(bad: &[String]) -> String {
    let number = |b: &str| -> Option<usize> {
        let name = b.split(':').next()?;
        let stem = name.rsplit_once('.')?.0;
        let digits = stem.rsplit_once('_')?.1;
        (digits.len() == 6).then(|| digits.parse().ok()).flatten()
    };
    let ranges = |mut v: Vec<usize>| -> String {
        v.sort_unstable();
        v.dedup();
        let mut out: Vec<String> = Vec::new();
        let mut i = 0;
        while let Some(&a) = v.get(i) {
            let mut j = i;
            while let (Some(next), Some(now)) = (v.get(j + 1), v.get(j))
                && *next == now + 1
            {
                j += 1;
            }
            let b = v.get(j).copied().unwrap_or(a);
            out.push(if a == b { a.to_string() } else { format!("{a}-{b}") });
            i = j + 1;
            if out.len() >= 20 {
                out.push("…".to_owned());
                break;
            }
        }
        out.join(", ")
    };
    let mut parts = Vec::new();
    for (kind, test) in [
        (
            "cut short",
            Box::new(|b: &str| b.contains(": cut short")) as Box<dyn Fn(&str) -> bool>,
        ),
        ("changed", Box::new(|b: &str| b.ends_with(": changed"))),
        ("missing", Box::new(|b: &str| b.ends_with(": missing"))),
    ] {
        let hits: Vec<&String> = bad.iter().filter(|b| test(b)).collect();
        if !hits.is_empty() {
            let frames = ranges(hits.iter().filter_map(|b| number(b)).collect());
            parts.push(if frames.is_empty() {
                format!("{kind} {}", hits.len())
            } else {
                format!("{kind} {}: {frames}", hits.len())
            });
        }
    }
    let extra = bad
        .iter()
        .filter(|b| b.ends_with(lapsewerk_video::frames::EXTRA))
        .count();
    if extra > 0 {
        parts.push(format!("not in the list {extra}"));
    }
    let other = bad.len()
        - bad
            .iter()
            .filter(|b| {
                b.contains(": cut short")
                    || b.ends_with(": changed")
                    || b.ends_with(": missing")
                    || b.ends_with(lapsewerk_video::frames::EXTRA)
            })
            .count();
    if other > 0 {
        parts.push(format!("other {other}"));
    }
    parts.join("; ")
}

/// `p` from the root, with "." and ".." taken out (by the names, not following links).
fn plain_path(p: &Path) -> PathBuf {
    use std::path::Component;
    let whole = std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf());
    let mut out = PathBuf::new();
    for c in whole.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

fn import(args: &[String]) -> Result<(), String> {
    use lapsewerk_develop::project::Project;
    let (folder, given) = match args {
        [f] if !f.starts_with('-') => (PathBuf::from(f), None),
        [f, o, v] | [o, v, f] if !f.starts_with('-') && o == "--skip-foreign" => (
            PathBuf::from(f),
            Some(lapsewerk_studio::SkipForeign::parse(v).ok_or("--skip-foreign expects on, off or auto")?),
        ),
        _ => return Err(format!("import expects one folder\n{USAGE}")),
    };
    let files = frame_files(&folder)?;
    // Photos that do not belong to the series, as render and the app take them: by the project's
    // choice (kept in one from before Lapsewerk 0.4.3), else left out when their time does not fit.
    let before = Project::load(&folder).ok().flatten();
    let (how, old) = lapsewerk_studio::foreign::project_choice(before.as_ref().and_then(|p| p.app.as_ref()));
    let how = given.unwrap_or(how);
    let (foreign, mixed) = lapsewerk_studio::foreign::find_all(&files);
    for line in lapsewerk_studio::foreign::words(&foreign, how, old)
        .into_iter()
        .chain(lapsewerk_studio::foreign::mixed_words(&mixed, files.len()))
        .chain(lapsewerk_studio::foreign::imported_with(
            before.as_ref(),
            &foreign,
            how,
        ))
    {
        println!("{line}");
    }
    let foreign_names: Vec<String> = foreign
        .iter()
        .map(lapsewerk_studio::foreign::ForeignPhoto::name)
        .collect();
    let files = lapsewerk_studio::foreign::without(&files, &foreign, how);
    if files.len() < 2 {
        return Err(
            "fewer than 2 photos are left once the foreign ones are left out (--skip-foreign off keeps them)"
                .into(),
        );
    }
    eprintln!("lapsewerk: reading {} frames …", files.len());
    let seq = Sequence::open(&files).map_err(|e| e.to_string())?;
    if !seq.skipped().is_empty() {
        let names: Vec<String> = seq
            .skipped()
            .iter()
            .map(|p| {
                p.file_name()
                    .map_or_else(|| p.display().to_string(), |n| n.to_string_lossy().into_owned())
            })
            .collect();
        println!(
            "skipped:       {} unreadable file(s), left out (damaged or cut short): {}",
            names.len(),
            names.join(", ")
        );
    }
    // An unreadable old project is set aside (as the app does) and a new one made; one written
    // by a newer Lapsewerk is left as it is.
    let previous = match Project::load(&folder) {
        Ok(p) => p,
        Err(e @ lapsewerk_develop::project::ProjectError::Format { .. })
            if e.to_string().contains("this version reads") =>
        {
            return Err(format!("{e}: written by a newer Lapsewerk, left as it is"));
        }
        Err(e) => {
            let kept = lapsewerk_develop::project::set_aside_damaged(&folder)
                .map_err(|io| format!("{e}; it could not be set aside ({io}), so it is left as it is"))?;
            eprintln!(
                "lapsewerk: the old project could not be read ({e}): kept as {}, a new one is made",
                kept.display()
            );
            None
        }
    };
    let seq_has_exif = seq.frames().iter().any(|f| f.exposure.is_some());
    let mut project = Project::of(seq.frames(), &seq.keyframe_frames()).map_err(|e| e.to_string())?;
    // The app's settings for the sequence stay.
    project.app = previous.as_ref().and_then(|p| p.app.clone());
    let n = project.frames.len();
    println!("frames:        {n}");
    match project.interval_ms {
        Some(ms) => println!("interval:      {:.1} s", ms as f64 / 1000.0),
        None => println!("interval:      unknown (no or identical capture times)"),
    }
    // The frame before each pause, counted from 1 (the index of the frame after it, from 0).
    println!("gaps after:    frame(s) {:?} (from 1)", project.gaps_before);
    println!("out of order:  {:?}", project.out_of_order);
    let exif = project.frames.iter().filter(|f| f.exposure.is_some()).count();
    println!("camera data:   {exif} of {n} frames");
    if seq_has_exif {
        println!("exposure steps: {} (EXIF)", project.exposure_steps.len());
    } else {
        println!(
            "exposure steps: no exposure data in the photos (EXIF): analyze looks for them in the pictures"
        );
    }
    let keys: Vec<usize> = (0..n)
        .filter(|&i| project.frames.get(i).is_some_and(|f| f.keyframe))
        .collect();
    // As render says them: a long list cut short, sidecars holding only the camera's white balance
    // said for what they are (they set no look).
    println!(
        "keyframes:     frame(s) {} (from 1)",
        lapsewerk_studio::frames_said(&keys)
    );
    let camera_only = seq.camera_only_keyframes();
    if !camera_only.is_empty() {
        println!("{}", camera_only_words(camera_only.len()));
    }
    for line in lapsewerk_studio::sidecar_words(&seq) {
        println!("{line}");
    }
    if let Some(old) = previous {
        let mut c = old.changes(&files);
        let skipped = app_skipped(&old, &folder);
        let damaged: Vec<String> = seq
            .skipped()
            .iter()
            .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
            .collect();
        c.added
            .retain(|n| !skipped.contains(n) && !foreign_names.contains(n) && !damaged.contains(n));
        c.removed.retain(|n| !foreign_names.contains(n));
        if !c.is_empty() {
            println!(
                "since the last import: {} added, {} removed",
                c.added.len(),
                c.removed.len()
            );
        }
    }
    let path = project.save(&folder).map_err(|e| e.to_string())?;
    println!("project:       {}", path.display());
    Ok(())
}

/// The log's line for `n` sidecars holding only the camera's white balance (as `render` and `import` say it).
fn camera_only_words(n: usize) -> String {
    format!(
        "keyframes:     {n} sidecar(s) hold only the camera's white balance (\"as shot\"/\"auto\"): not edited, they set no look or brightness; only the white balance follows the camera there"
    )
}

/// The folder's photos the app leaves out as test shots (its `skip`), by name: not "added since
/// the import" (the project lists the photos the app uses).
fn app_skipped(project: &lapsewerk_develop::project::Project, folder: &Path) -> Vec<String> {
    let Some(skip) = project
        .app
        .as_ref()
        .and_then(|a| a.get("skip"))
        .and_then(|v| v.as_array())
    else {
        return Vec::new();
    };
    let at = |k: usize| skip.get(k).and_then(|v| v.as_u64()).unwrap_or(0) as usize;
    let Ok(all) = lapsewerk_studio::frame_files(folder) else {
        return Vec::new();
    };
    let n = all.files.len();
    let (first, last) = (at(0).min(n), at(1).min(n));
    all.files
        .iter()
        .enumerate()
        .filter(|(i, _)| *i < first || *i >= n - last)
        .filter_map(|(_, p)| p.file_name().map(|f| f.to_string_lossy().into_owned()))
        .collect()
}

/// What to say when the folder's frames differ from its project (frames added or removed since the import);
/// `foreign` (photos that do not belong to the series, left out or not) are neither, nor are the photos
/// beside the one series that is worked on (`one_series`).
fn check_project(folder: &Path, files: &[PathBuf], foreign: &[String], one_series: bool) -> Vec<String> {
    let mut said = Vec::new();
    if one_series {
        return said;
    }
    let list = |v: &[String]| {
        let shown: Vec<&str> = v.iter().take(5).map(String::as_str).collect();
        let more = v.len().saturating_sub(shown.len());
        if more > 0 {
            format!("{} and {more} more", shown.join(", "))
        } else {
            shown.join(", ")
        }
    };
    match lapsewerk_develop::project::Project::load(folder) {
        // A project of one series of the folder: the other photos are neither added nor gone.
        Ok(Some(p)) if lapsewerk_studio::series::of_project(p.app.as_ref()).is_some() => {}
        Ok(Some(p)) => {
            let mut c = p.changes(files);
            let skipped = app_skipped(&p, folder);
            c.added.retain(|n| !skipped.contains(n) && !foreign.contains(n));
            c.removed.retain(|n| !foreign.contains(n));
            if !c.added.is_empty() {
                said.push(format!(
                    "not in the project (added since the import): {}",
                    list(&c.added)
                ));
            }
            if !c.removed.is_empty() {
                said.push(format!(
                    "in the project but gone from the folder: {}",
                    list(&c.removed)
                ));
            }
            if !c.is_empty() {
                said.push("run `lapsewerk import` again to update the project".to_owned());
            }
        }
        Ok(None) => {}
        Err(e) => said.push(format!("project file ignored: {e}")),
    }
    said
}

/// The frames in `folder`, saying when JPEGs beside raws were left out.
pub fn frame_files(folder: &Path) -> Result<Vec<PathBuf>, String> {
    let f = lapsewerk_studio::frame_files(folder)?;
    if f.beside_raws > 0 {
        eprintln!(
            "lapsewerk: {} JPEG/TIFF/HEIC beside their raws left out (RAW+JPEG): frames come from the raws",
            f.beside_raws
        );
    }
    Ok(f.files)
}

/// The photos of the series `which` names (`--series`), said when `say`; all of `files` without it (and the
/// series the app works on said, when it does on one).
fn series_files(
    files: Vec<PathBuf>,
    folder: &Path,
    which: Option<&str>,
    say: bool,
) -> Result<Vec<PathBuf>, String> {
    let project = lapsewerk_develop::project::Project::load(folder).ok().flatten();
    let app = project.as_ref().and_then(|p| p.app.as_ref());
    let Some(which) = which else {
        if say && let Some((first, _)) = lapsewerk_studio::series::of_project(app) {
            println!(
                "series:        the app works on one series of this folder, from {first} on; this run takes all photos (--series {first}, or --from-project, as in the app)"
            );
        }
        return Ok(files);
    };
    let own = lapsewerk_studio::series::files_of(&files, which, app)?;
    if say {
        let name = |p: Option<&PathBuf>| {
            p.and_then(|p| p.file_name())
                .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
        };
        println!(
            "series:        {} of the folder's {} photos, {} to {} (--series); frames count from its first",
            own.len(),
            files.len(),
            name(own.first()),
            name(own.last())
        );
    }
    Ok(own)
}

/// `lapsewerk series`: the series in a folder and its single photos, listed.
fn series(args: &[String]) -> Result<(), String> {
    let [folder] = args else {
        return Err(format!("series expects one folder\n{USAGE}"));
    };
    let files = frame_files(Path::new(folder))?;
    let p = lapsewerk_studio::series::propose(&files);
    println!(
        "series:        {} in {} photos, {} single photo(s)",
        p.series.len(),
        files.len(),
        p.singles.len()
    );
    let time = |ms: i64| {
        let (y, m, d) = lapsewerk_core::sequence::day_of(ms);
        let s = ms.div_euclid(1000).rem_euclid(86_400);
        format!("{y}-{m:02}-{d:02} {:02}:{:02}", s / 3600, s / 60 % 60)
    };
    for (k, s) in p.series.iter().enumerate() {
        let last = s
            .files
            .last()
            .and_then(|p| p.file_name())
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        let gear: Vec<String> = [
            s.camera.clone(),
            s.lens.clone(),
            s.focal_tenths.map(|f| format!("{} mm", f64::from(f) / 10.0)),
        ]
        .into_iter()
        .flatten()
        .collect();
        println!(
            "{:>3}  {:>5} photos  {} to {}  every {:.0} s  {} … {last}  {}",
            k + 1,
            s.files.len(),
            time(s.from_ms),
            time(s.to_ms),
            s.interval_ms as f64 / 1000.0,
            s.key(),
            gear.join(", ")
        );
    }
    if !p.singles.is_empty() {
        let names: Vec<String> = p
            .singles
            .iter()
            .take(20)
            .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
            .collect();
        println!(
            "single photos: {}{}",
            names.join(", "),
            if p.singles.len() > 20 {
                format!(" and {} more", p.singles.len() - 20)
            } else {
                String::new()
            }
        );
    }
    if !p.series.is_empty() {
        println!(
            "one of them:   lapsewerk render {folder:?} --series N --out FILE.mov (N, or the name of a photo of it); nothing is moved or copied"
        );
    }
    Ok(())
}

/// `files` without the first and last photos `skip` leaves out (`--skip-first`, `--skip-last`),
/// saying so; at least two must be left.
fn skip_files(files: Vec<PathBuf>, skip: (usize, usize)) -> Result<Vec<PathBuf>, String> {
    if skip == (0, 0) {
        return Ok(files);
    }
    let all = files.len();
    if skip.0 + skip.1 + 2 > all {
        return Err(format!(
            "--skip-first {} and --skip-last {} leave fewer than 2 of the folder's {all} photos",
            skip.0, skip.1
        ));
    }
    let mut out = Vec::new();
    if skip.0 > 0 {
        out.push(format!("the first {}", skip.0));
    }
    if skip.1 > 0 {
        out.push(format!("the last {}", skip.1));
    }
    println!(
        "photos:        {} of the folder's {all}: {} left out (--skip-first, --skip-last); frames count from the first kept",
        all - skip.0 - skip.1,
        out.join(" and ")
    );
    files
        .get(skip.0..all - skip.1)
        .map(<[PathBuf]>::to_vec)
        .ok_or_else(|| "--skip-first/--skip-last: out of range".to_owned())
}

/// A pause as people say it: "40 s", "12 min", "3 h 20 min".
fn pause_words(ms: i64) -> String {
    let s = ms / 1000;
    match s {
        ..120 => format!("{s} s"),
        120..7200 => format!("{} min", (s + 30) / 60),
        _ => format!("{} h {} min", s / 3600, (s % 3600) / 60),
    }
}

/// Sets in `r` what fits the series (`c`) and was not given, and says it.
fn choose_for(
    r: &mut RenderArgs,
    c: &lapsewerk_studio::auto::Choice,
    auto: Auto,
    edited: usize,
) -> Vec<String> {
    use lapsewerk_studio::auto::Light;
    let mut said = vec![
        match c.light {
            Light::Day => "a series by day",
            Light::Night => "night or dusk throughout",
            Light::Changing => "a series between day and night",
        }
        .to_owned(),
    ];
    r.keep_light = r.keep_light.or(c.keep_light);
    if let Some(k) = r.keep_light {
        said.push(format!(
            "{:.0} % of the change between day and night kept, so the night stays readable (--keep-light)",
            k * 100.0
        ));
    }
    if !auto.sharpen_given {
        (r.sharpen, r.sharpen_night) = (c.sharpen, c.sharpen_night);
    }
    said.push(match (r.sharpen > 0.0, r.sharpen_night) {
        (true, Some(n)) => format!("sharpened by {} by day, {n} by night (--sharpen)", r.sharpen),
        (true, None) => format!("sharpened by {} (--sharpen)", r.sharpen),
        (false, _) => "not sharpened, so stars and lights stay clean (--sharpen)".to_owned(),
    });
    if edited > 0 {
        // An edited look says how bright, as in the app.
        r.auto_brightness = false;
        said.push(format!("{edited} keyframe(s) edited by hand: their look is used"));
    }
    said
}

/// What `auto` says of the frames made anew from those beside them (`all`: every one of the `odd` ones, as asked;
/// else `some`) and of those that stand out and stay.
fn replaced_words(all: bool, some: &[usize], odd: &[usize]) -> Vec<String> {
    let mut replaced = some.to_vec();
    if all {
        replaced.extend(odd);
    }
    let left: Vec<usize> = odd.iter().copied().filter(|f| !replaced.contains(f)).collect();
    let mut said = Vec::new();
    if !replaced.is_empty() {
        said.push(format!(
            "frame(s) {} (from 1) made anew from the photos beside them (a flash?); the folder opened in the app can take that back in step 2",
            lapsewerk_studio::frames_said(&replaced)
        ));
    }
    if !left.is_empty() {
        said.push(format!(
            "frame(s) {} (from 1) stand out, but may be clouds or the sun: left as they are (--replace-outliers replaces them)",
            lapsewerk_studio::frames_said(&left)
        ));
    }
    said
}

/// Runs one series: its analysis, and its render when asked for, into `film` when it is one of several.
fn run(args: &Args, film: Option<&mut film::FilmRun>) -> Result<(), String> {
    // What is checked for a series' own output is checked for the film as a whole ([`film::run`]).
    let alone = film.is_none();
    let console = Console::default();
    let started = Instant::now();
    let files = series_files(
        frame_files(&args.folder)?,
        &args.folder,
        args.series.as_deref(),
        true,
    )?;
    let files = skip_files(files, args.skip)?;
    // Photos that do not belong to the series (another shoot's, with the same numbers): left out
    // before anything is opened or measured, so they count nowhere, as --skip-foreign says.
    let shots = lapsewerk_develop::shots(&files);
    let (foreign, mixed) = lapsewerk_studio::foreign::find_all_in(&files, &shots);
    if args.series.is_none()
        && let Some(line) = lapsewerk_studio::series::hint(&shots)
    {
        println!("{line}");
    }
    // The project there: one from before Lapsewerk 0.4.3 counts its frame numbers with the foreign photos.
    let project = if foreign.is_empty() {
        None
    } else {
        lapsewerk_develop::project::Project::load(&args.folder)
            .ok()
            .flatten()
    };
    let (_, old) = lapsewerk_studio::foreign::project_choice(project.as_ref().and_then(|p| p.app.as_ref()));
    for line in lapsewerk_studio::foreign::words(&foreign, args.skip_foreign, old)
        .into_iter()
        .chain(lapsewerk_studio::foreign::mixed_words(&mixed, files.len()))
        .chain(lapsewerk_studio::foreign::imported_with(
            project.as_ref(),
            &foreign,
            args.skip_foreign,
        ))
    {
        println!("{line}");
    }
    let files = lapsewerk_studio::foreign::without(&files, &foreign, args.skip_foreign);
    if files.len() < 2 {
        return Err(
            "fewer than 2 photos are left once the foreign ones are left out (--skip-foreign off keeps them)"
                .into(),
        );
    }
    let foreign_names: Vec<String> = foreign
        .iter()
        .map(lapsewerk_studio::foreign::ForeignPhoto::name)
        .collect();
    // The app leaves test shots out and this render was not told so: said, as the frames then
    // count from another photo than the app's.
    if args.skip == (0, 0)
        && let Ok(Some(p)) = lapsewerk_develop::project::Project::load(&args.folder)
        && let Some(skip) = p
            .app
            .as_ref()
            .and_then(|a| a.get("skip"))
            .and_then(|v| v.as_array())
    {
        let at = |k: usize| skip.get(k).and_then(|v| v.as_u64()).unwrap_or(0);
        if at(0) + at(1) > 0 {
            println!(
                "photos:        the app leaves out {} photo(s) at the start and {} at the end (test shots); this render takes all of them (--skip-first {} --skip-last {} as in the app{})",
                at(0),
                at(1),
                at(0),
                at(1),
                // --from-project only once the app saved render settings (an export there).
                if p.app.as_ref().is_some_and(|a| a.get("render").is_some()) {
                    ", or --from-project"
                } else {
                    ""
                }
            );
        }
    }
    // Everything that can be checked without the frames is checked now, not after hours of measuring.
    // A destination outside the photo folder whose folder is not there (a delivery drive not
    // mounted): stopped, not made on the system disk in its place.
    let outputs = args.outputs();
    if alone {
        lapsewerk_studio::outputs::check_apart(&outputs.iter().collect::<Vec<_>>())?;
    }
    for r in outputs.iter().filter(|_| alone) {
        let abs = |p: &Path| std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf());
        let (out, folder) = (abs(&r.out), abs(&args.folder));
        let parent = out.parent().filter(|d| !d.as_os_str().is_empty());
        if let Some(d) = parent
            && !d.is_dir()
            && !d.starts_with(&folder)
        {
            return Err(format!(
                "{}: the folder for the export is not there (a drive not plugged in?); make it first, or choose another --out",
                d.display()
            ));
        }
    }
    // Room for the export: a night's render that fills the disk at frame 1500 is found out now.
    let room = |r: &RenderArgs| {
        let frames = files.len() as u64 * (r.tween as u64 + 1);
        let there = if r.sequence && r.resume {
            let stem = lapsewerk_video::frames::frame_stem(&r.out);
            lapsewerk_video::frames::finished_frames_as(&r.out, &stem, r.frame_format) as u64
        } else {
            0
        };
        let format = r.sequence.then_some(r.frame_format);
        lapsewerk_video::space::estimate_bytes(&r.video, format, frames.saturating_sub(there))
    };
    if let Some(first) = outputs.first().filter(|_| args.space_check && alone) {
        let needs: Vec<(&Path, u64)> = outputs.iter().map(|r| (r.out.as_path(), room(r))).collect();
        lapsewerk_video::space::check_all(&needs).map_err(|e| {
            format!(
                "{}: {e} (--no-space-check renders anyway)",
                if needs.len() > 1 {
                    format!("{} outputs", needs.len())
                } else {
                    first.out.display().to_string()
                }
            )
        })?;
    }
    for r in &outputs {
        lapsewerk_studio::check_target(&files, &r.out, r.sequence)?;
    }
    for (k, r) in outputs.iter().enumerate().filter(|(_, r)| r.sequence) {
        lapsewerk_video::frames::preflight_named(
            &r.out,
            r.frame_format,
            r.overwrite,
            r.resume,
            matches!(r.video.transfer, lapsewerk_video::Transfer::Pq { .. }),
            args.frame_name.as_deref().filter(|_| k == 0),
        )
        .and_then(|()| {
            // (What the automatic chooses is known only once the series is measured: compared then.)
            if r.resume && args.auto.is_none() {
                lapsewerk_video::frames::resume_preflight(
                    &r.out,
                    r.frame_format,
                    &lapsewerk_studio::export::early_settings_words(&lapsewerk_studio::RenderArgs {
                        photos: lapsewerk_studio::photos_words(&files),
                        ..r.clone()
                    }),
                )
            } else {
                Ok(())
            }
        })
        .map_err(|e| e.to_string())?;
    }
    // Held from now on (measuring takes minutes before the first frame is written): a second
    // render into it is refused at once.
    let _held = outputs
        .iter()
        .filter(|r| r.sequence)
        .map(|r| lapsewerk_video::frames::reserve(&r.out).map_err(|e| format!("{}: {e}", r.out.display())))
        .collect::<Result<Vec<_>, _>>()?;
    for r in outputs.iter().filter(|r| !r.sequence && alone) {
        lapsewerk_video::preflight(&r.out, r.video, r.overwrite).map_err(|e| e.to_string())?;
        for p in lapsewerk_video::stale_partials(&r.out) {
            eprintln!(
                "lapsewerk: {} is left from an earlier render that was killed; delete it unless another render to {} is running",
                p.display(),
                r.out.display()
            );
        }
    }
    if let Some(csv) = &args.csv {
        check_csv_target(csv, &files, args.render.as_ref().map(|r| r.out.as_path()))?;
    }
    eprintln!("lapsewerk: opening {} frames …", files.len());
    let open = OpenSettings {
        look: args.look,
        hot_pixels: args.hot_pixels,
        lens_vignette: args.lens_vignette,
        camera_profile: args.camera_profile.as_ref().map(PathBuf::from),
        camera_look_asked: args.camera_look_asked,
        wb_smooth: (args.wb_smooth, wb_rate(args)),
    };
    let (mut seq, mut plan) = lapsewerk_studio::open(&files, &open, &console)?;
    // The profile the keyframes were edited with (in their sidecars), when another one develops.
    if let Some((name, n)) = seq.keyframes_camera_profile() {
        let using = seq.camera_profile().map(|p| p.name.clone());
        if using.as_deref().is_none_or(|u| !u.eq_ignore_ascii_case(&name)) {
            let installed = lapsewerk_develop::camera_profile::named(&seq.camera_profiles(), &name).is_some();
            println!(
                "colour:        {n} keyframe(s) were edited with the camera profile \"{name}\"{}",
                if installed {
                    format!(
                        " (installed: --camera-profile \"{name}\" develops with it, as the keyframes were seen)"
                    )
                } else {
                    " (not installed here as a profile file: --camera-profiles lists those that are)"
                        .to_owned()
                }
            );
        }
    }
    // `auto` renders what is there and writes nothing beside the photos but its video.
    if args.auto.is_some() {
        seq.leave_sidecars();
    }
    // Auto transition, as the app does it: keyframes made and never edited follow the edited ones.
    let followed = lapsewerk_studio::cache::follow_edited_in(&mut seq, &args.folder)?;
    let kept = lapsewerk_studio::cache::untouched_kept_in(&seq, &args.folder);
    if !kept.is_empty() {
        println!(
            "auto transition: keyframe(s) {:?} (from 1) have read-only or linked XMP: kept as they are, they don't follow the edited ones (make the XMP writable to let them)",
            kept.iter().map(|f| f + 1).collect::<Vec<_>>()
        );
    }
    if !followed.is_empty() {
        println!(
            "auto transition: keyframe(s) {:?} (from 1, never edited): those between edited ones follow them, the others keep their look",
            followed.iter().map(|f| f + 1).collect::<Vec<_>>()
        );
        plan = seq
            .plan(lapsewerk_core::keyframes::Interpolation::Smooth)
            .map_err(|e| e.to_string())?;
    }
    // Against the project: the photos read (damaged ones left out are not "added"), by name (the
    // sequence holds them by their full path, the folder may be given another way).
    let damaged: Vec<&std::ffi::OsStr> = seq.skipped().iter().filter_map(|p| p.file_name()).collect();
    let readable: Vec<PathBuf> = files
        .iter()
        .filter(|f| f.file_name().is_none_or(|n| !damaged.contains(&n)))
        .cloned()
        .collect();
    for line in check_project(&args.folder, &readable, &foreign_names, args.series.is_some()) {
        eprintln!("lapsewerk: {line}");
    }
    // Which keyframes are automatic is kept in lapsewerk.json and marked in their sidecars: with
    // neither (keyframes made elsewhere) all count as edited, and none follows the others; said.
    let keyframes_there = seq.keyframe_frames().len();
    let marked = lapsewerk_develop::project::Project::load(&args.folder)
        .ok()
        .flatten()
        .and_then(|p| p.app)
        .is_some_and(|a| a.get("untouchedKeyframes").is_some())
        || seq
            .keyframe_frames()
            .into_iter()
            .any(|f| seq.automatic_mark(f).is_some());
    // Sidecars holding only the camera's white balance (as shot) edit nothing: they set no look.
    let camera_only = seq.camera_only_keyframes();
    if !camera_only.is_empty() {
        println!("{}", camera_only_words(camera_only.len()));
    }
    let counted = keyframes_there.saturating_sub(camera_only.len());
    if counted > 1 && !marked {
        println!(
            "keyframes:     {counted} keyframes count as edited (no lapsewerk.json here says which were made automatically): none follows the others; the app's \"automatic again\" marks one so"
        );
    }
    let other_editor = seq.other_editor_beside();
    if !other_editor.is_empty() {
        println!(
            "keyframes:     frame(s) {:?} (from 1) were saved by another raw editor too: Lapsewerk develops them with its own settings in the file (lc:settings), so that editor's change does not show; edit them in LightCraft or the app, or remove lc:settings from the XMP to take that editor's values",
            other_editor.iter().map(|f| f + 1).collect::<Vec<_>>()
        );
    }
    for (f, names) in seq.unknown_settings() {
        println!(
            "keyframes:     frame {} holds settings this Lapsewerk does not know ({}; likely from a newer LightCraft): left out of the video until Lapsewerk is updated, and saving that keyframe in Lapsewerk removes them",
            f + 1,
            names.join(", ")
        );
    }
    for line in lapsewerk_studio::sidecar_words(&seq) {
        println!("{line}");
    }
    // (asked before the analysis, which then names this version: said once)
    let app = lapsewerk_develop::project::Project::load(&args.folder)
        .ok()
        .flatten()
        .and_then(|p| p.app);
    if lapsewerk_studio::cache::colours_changed(&seq, &args.folder, app.as_ref()) {
        println!("{}", lapsewerk_studio::COLOURS_CHANGED_WORDS);
    }
    let opened = started.elapsed();
    let n = seq.len();

    if let Some(t) = sequence::timing(seq.frames()) {
        println!("frames:        {n}");
        if t.interval_ms > 0 {
            println!("interval:      {:.1} s", t.interval_ms as f64 / 1000.0);
        } else {
            println!("interval:      unknown (identical capture times)");
        }
        if t.gaps_before.is_empty() {
            println!("gaps in time:  none");
        } else {
            println!(
                "gaps in time:  after frame(s) {:?} (from 1; damaged photos left out are gaps too, see quality)",
                t.gaps_before
            );
        }
        if t.out_of_order.is_empty() {
            println!("out of order:  none");
        } else {
            println!("out of order:  {:?}", t.out_of_order);
        }
        // Foreign photos kept in the series say nothing of its start or end (a photo of another day
        // before the last ones would make those look taken long after the rest); nor does a block too
        // large to be stray photos, said above as such (not again as test shots).
        let kept_foreign: Vec<usize> = seq
            .frames()
            .iter()
            .enumerate()
            .filter(|(_, f)| {
                f.path.file_name().is_some_and(|n| {
                    foreign
                        .iter()
                        .chain(mixed.iter())
                        .any(|p| p.path.file_name() == Some(n))
                })
            })
            .map(|(i, _)| i)
            .collect();
        let stray = sequence::stray_ends_besides(seq.frames(), &kept_foreign);
        if stray.lead > 0 {
            println!(
                "tip:           frame(s) 1-{} were taken {} before the rest (test shots?): --skip-first {} leaves them out",
                stray.lead,
                pause_words(stray.lead_pause_ms),
                stray.lead + args.skip.0
            );
        }
        if stray.trail > 0 {
            println!(
                "tip:           the last {} frame(s) were taken {} after the rest: --skip-last {} leaves them out",
                stray.trail,
                pause_words(stray.trail_pause_ms),
                stray.trail + args.skip.1
            );
        }
    } else {
        println!("frames:        {n} (no capture times)");
    }
    println!(
        "keyframes:     frame(s) {} (from 1)",
        lapsewerk_studio::frames_said(plan.keyframes())
    );

    let measure = MeasureSettings {
        edge: args.edge,
        jobs: args.jobs,
        reference: args.reference,
        stabilize: args.render.as_ref().is_some_and(|r| r.stabilize),
        hold_disc: args.render.as_ref().is_some_and(|r| r.hold_disc),
        dust_hint: false,
    };
    // As measured before when the photos, keyframes and settings are unchanged (the app's analysis too).
    let measuring = std::time::Instant::now();
    let mut a = lapsewerk_studio::cache::analyse_cached(&mut seq, &plan, &measure, &console, &args.folder)?;
    // Without an analysis before, the automatic keyframes followed along time only: now the light is
    // known, they follow along it, as the next run (and the app) would; only the frames that
    // change are measured again.
    let followed_now = lapsewerk_studio::cache::follow_edited_in(&mut seq, &args.folder)?;
    if !followed_now.is_empty() {
        println!(
            "auto transition: keyframe(s) {:?} (from 1) follow along the light now measured",
            followed_now.iter().map(|f| f + 1).collect::<Vec<_>>()
        );
        plan = seq
            .plan(lapsewerk_core::keyframes::Interpolation::Smooth)
            .map_err(|e| e.to_string())?;
        a = lapsewerk_studio::cache::analyse_cached(&mut seq, &plan, &measure, &console, &args.folder)?;
    }
    // Kept from before, it took no measuring now.
    let kept = measuring.elapsed() < a.as_shot.time / 2;
    if let Err(e) = lapsewerk_studio::frame_size(&a.as_shot.sizes) {
        println!("shape:         {e}");
    }
    let q = lapsewerk_studio::quality_with(&a, seq.frames(), &seq.skipped_gaps());
    // The first frame after each gap: the jump across a gap is no flicker (the app says the same).
    let after_gaps: Vec<usize> = q.missing.iter().map(|(i, _)| *i).collect();
    report(&a, n, &after_gaps);
    println!(
        "quality:       {} odd frame(s) {:?}, highlights burnt out in {} frame(s) (up to {:.1} % of the picture), {} gap(s) {:?} (frames counted from 1; a gap as (after frame, frames missing))",
        q.outliers.len(),
        q.outliers.iter().map(|i| i + 1).collect::<Vec<_>>(),
        q.clipped.len(),
        q.clipped_most * 100.0,
        q.missing.len(),
        q.missing.iter().map(|(i, m)| (*i, *m)).collect::<Vec<_>>()
    );
    // What went wrong with the camera: looked for by `analyze` and `auto`, not once more by every `run`.
    if args.render.is_none() || args.auto.is_some() {
        let flaws = lapsewerk_studio::check::check_cached(&seq, &args.folder, 0, &console)?;
        for line in lapsewerk_studio::check::words(&flaws) {
            println!("{line}");
        }
    }
    let (scene_range, video_range) = a.light_ranges();
    // The app keeps 10 % of a large change of light by itself (unless two keyframes edited by hand
    // set the brightness already); say so, so both agree.
    if a.day_to_night()
        && args.render.as_ref().is_none_or(|r| r.keep_light.is_none())
        && args.auto.is_none()
        && lapsewerk_studio::cache::edited_keyframes_in(&seq, &args.folder).len() < 2
    {
        // Which way: the scene's light at the end against the start.
        let first = a.scene.first().copied().unwrap_or(0.0);
        let last = a.scene.last().copied().unwrap_or(0.0);
        let way = if last > first {
            "night to day"
        } else {
            "day to night"
        };
        println!(
            "tip:           the light changes by {scene_range:.1} stops ({way}): --keep-light 0.1 keeps 10 % of it, as the app does by default"
        );
    }
    let suggested = a.suggested_keyframes();
    // As the app lists them: one right beside a saved keyframe adds nothing.
    let saved = seq.keyframe_frames();
    let near = (seq.len() / 50).max(2);
    let to_edit: Vec<usize> = suggested
        .iter()
        .filter(|s| !saved.iter().any(|k| k.abs_diff(**s) <= near && k != *s))
        .map(|k| k + 1)
        .collect();
    // Keyframes edited elsewhere (another raw editor) are the series' look: the suggestions are
    // only that, said so, and the scene's change of light is the light the camera saw.
    let edited = lapsewerk_studio::cache::edited_keyframes_in(&seq, &args.folder);
    let edit_words = if edited.len() >= 2 {
        format!(
            "your edited keyframes {} (from 1) set the look{}",
            lapsewerk_studio::frames_said(&edited),
            {
                // Only places not keyframes already.
                let more: Vec<usize> = to_edit
                    .iter()
                    .copied()
                    .filter(|k| !saved.contains(&(k - 1)))
                    .collect();
                if more.is_empty() {
                    String::new()
                } else {
                    format!("; more could go at {more:?} (optional)")
                }
            }
        )
    } else {
        format!("keyframes to edit (frames from 1): {to_edit:?}")
    };
    // Followed only when the camera changed its exposure; the share said only with --keep-light.
    let followed = if a.ramp.iter().chain(&a.exif_ramp).any(|r| r.abs() > 1e-9) {
        format!(" (the camera followed it: {video_range:.1} stops are left as exposed)")
    } else {
        String::new()
    };
    let share = if args.render.as_ref().is_some_and(|r| r.keep_light.is_some()) {
        "; the video keeps the share --keep-light sets"
    } else {
        ""
    };
    println!(
        "light:         the light of the scene changes by {scene_range:.1} stops{followed}{share}; {edit_words}"
    );
    if args.write_keyframes {
        let made = write_keyframes(&mut seq, &plan, &suggested)?;
        // The app lets these follow the ones you edit (auto transition) until you edit them.
        if let Err(e) = lapsewerk_studio::cache::note_untouched(&seq, &made, &args.folder) {
            eprintln!("lapsewerk: the new keyframes are not noted as automatic in lapsewerk.json: {e}");
        }
        // The app opens them without measuring again: the new keyframes hold what the plan gave there.
        if let Ok(after) = seq.plan(lapsewerk_core::keyframes::Interpolation::Smooth) {
            lapsewerk_studio::cache::carry_over(&seq, &plan, &after, &measure, &args.folder);
        }
        // And they follow the edited ones along the light just measured (not along time), as the
        // app and the next run would: written so now, and measured again where that changes a frame.
        let followed = lapsewerk_studio::cache::follow_edited_in(&mut seq, &args.folder)?;
        if !followed.is_empty() {
            println!(
                "auto transition: new keyframe(s) {:?} (from 1) follow the edited ones along the light",
                followed.iter().map(|f| f + 1).collect::<Vec<_>>()
            );
            let after = seq
                .plan(lapsewerk_core::keyframes::Interpolation::Smooth)
                .map_err(|e| e.to_string())?;
            lapsewerk_studio::cache::analyse_cached(&mut seq, &after, &measure, &console, &args.folder)?;
        }
    }
    if kept {
        println!(
            "time:          open {:.1} s, measure: none (as measured before, {:.1} s then)",
            opened.as_secs_f64(),
            a.as_shot.time.as_secs_f64()
        );
    } else {
        println!(
            "time:          open {:.1} s, measure {:.1} s ({:.0} ms/frame with {} measuring job(s), --jobs)",
            opened.as_secs_f64(),
            a.as_shot.time.as_secs_f64(),
            a.as_shot.time.as_secs_f64() * 1000.0 / n as f64,
            args.jobs
        );
    }

    if let Some(m) = &args.meteors {
        meteors(m, &mut seq, &plan, &a, &files, args.jobs, &console)?;
    }

    if let Some(r) = &args.render {
        let mut r = r.clone();
        if let Some(auto) = args.auto.filter(|a| !a.own) {
            let edited = lapsewerk_studio::cache::edited_keyframes_in(&seq, &args.folder).len();
            let c = lapsewerk_studio::auto::choose(&seq, &a, edited);
            for line in choose_for(&mut r, &c, auto, edited) {
                println!("auto:          {line}");
            }
            if !auto.dust_given {
                r.dust = lapsewerk_studio::auto::DUST;
            }
            if !auto.lively_given {
                r.lively = lapsewerk_studio::auto::LIVELY && r.base_look && !r.video.transfer.is_hdr();
            }
            if !r.replace_outliers {
                r.repair
                    .replace
                    .extend(lapsewerk_studio::auto::replaced(&a, edited));
                r.repair.replace.sort_unstable();
                r.repair.replace.dedup();
            }
        }
        if args.auto.is_some() {
            for line in replaced_words(r.replace_outliers, &r.repair.replace, &q.outliers) {
                println!("auto:          {line}");
            }
        }
        r.photos = lapsewerk_studio::photos_words(&files);
        // The base look is for a sequence nobody edited, as in the app: an edited keyframe's look
        // is what it says.
        if r.base_look {
            let edited = lapsewerk_studio::cache::edited_keyframes_in(&seq, &args.folder);
            if !edited.is_empty() {
                println!(
                    "base look:     left out: keyframe(s) {} (from 1) are edited (here, in LightCraft or another raw editor), their look is used as it is",
                    lapsewerk_studio::frames_said(&edited)
                );
                (r.base_look, r.lively) = (false, false);
            } else {
                // Said when it acts too: a delivery's log tells what made the look.
                let look: Vec<String> = lapsewerk_studio::BASE_LOOK
                    .iter()
                    .map(|(k, v)| format!("{k} {v:+}"))
                    .collect();
                println!(
                    "base look:     on every frame ({}); from day into night the dark tones deepen with the night",
                    look.join(", ")
                );
            }
        }
        if let Some(f) = r.repair.replace.iter().find(|f| **f >= seq.len()) {
            return Err(format!(
                "--replace-frames {}: the series has {} frames",
                f + 1,
                seq.len()
            ));
        }
        if r.replace_outliers {
            // Found ones, and those named (--replace-frames).
            let mut all: Vec<usize> = q.outliers.iter().chain(&r.repair.replace).copied().collect();
            all.sort_unstable();
            all.dedup();
            r.repair.replace = all;
        }
        if r.fill_gaps {
            r.repair.fill.clone_from(&q.missing);
        }
        let r = &r;
        let c = lapsewerk_studio::cache::correct_cached(
            &mut seq,
            &plan,
            &a,
            &measure,
            r,
            &console,
            &args.folder,
        )?;
        if args.auto.is_some()
            && r.dust == lapsewerk_studio::Dust::Clear
            && let Some(n) = c.dust.as_ref().map(|m| m.spots.len()).filter(|n| *n > 0)
        {
            println!(
                "auto:          {n} dust spot(s) removed, plain to see at the same place in every photo (--no-dust leaves them in)"
            );
        }
        if args.auto.is_some() && c.lively.is_some() {
            println!(
                "auto:          lively look: contrast and colour by the light of the scene (--no-lively leaves the natural look)"
            );
        }
        // The check pass's time beside the measuring's (on a long series it is most of it).
        if let Some((check, _)) = &c.second {
            println!(
                "time:          check pass {:.1} s ({:.0} ms/frame)",
                check.time.as_secs_f64(),
                check.time.as_secs_f64() * 1000.0 / seq.len().max(1) as f64
            );
        }
        // The analysis is kept even if the movie fails.
        if let Some(path) = &args.csv {
            write_csv(
                path,
                &seq,
                &a,
                c.second.as_ref(),
                c.verified.as_deref(),
                &c.offsets,
            )?;
            println!("csv:           {}", path.display());
        }
        match film {
            Some(film) => film.scene(&mut seq, &plan, &a, &c, &console)?,
            None => {
                lapsewerk_studio::render_many(&mut seq, &plan, &a, &measure, &c, &args.also, &console)?;
            }
        }
        println!("total:         {:.1} s", started.elapsed().as_secs_f64());
        if args.auto.is_some() {
            println!(
                "auto:          to change something, open the folder in the app; the photos, their keyframes, the project and earlier videos are as they were"
            );
        }
    } else if let Some(path) = &args.csv {
        write_csv(path, &seq, &a, None, None, &a.offsets())?;
        println!("csv:           {}", path.display());
    }
    Ok(())
}

/// `analyze --meteors`: the possible shooting stars listed, and the picture of them when asked for.
fn meteors(
    want: &MeteorArgs,
    seq: &mut lapsewerk_develop::Sequence,
    plan: &lapsewerk_develop::DevelopPlan,
    a: &lapsewerk_studio::Analysis,
    files: &[PathBuf],
    jobs: usize,
    console: &Console,
) -> Result<(), String> {
    use lapsewerk_core::meteor::Chance;
    use lapsewerk_studio::meteors;
    // Before the search takes minutes.
    if let Some(p) = &want.image {
        for p in [p.clone(), meteors::jpeg_beside(p)] {
            lapsewerk_studio::check_target(files, &p, false)?;
            if p.exists() && !want.overwrite {
                return Err(format!(
                    "{} exists already (--overwrite replaces it)",
                    p.display()
                ));
            }
        }
    }
    if let Some(b) = want.base.filter(|b| *b > seq.len()) {
        return Err(format!("--meteor-base {b}: the series has {} photos", seq.len()));
    }
    let offsets = a.offsets();
    let started = Instant::now();
    let found = meteors::find(seq, plan, &offsets, jobs, console)?;
    for line in meteor_words(&found, seq.len()) {
        println!("{line}");
    }
    println!(
        "time:          shooting stars {:.1} s ({:.0} ms/photo)",
        started.elapsed().as_secs_f64(),
        started.elapsed().as_secs_f64() * 1000.0 / seq.len().max(1) as f64
    );
    let names: Vec<PathBuf> = seq.frames().iter().map(|f| f.path.clone()).collect();
    if let Some(dir) = &want.list {
        let made = meteors::write_list(&found, &names, dir)?;
        println!(
            "list:          {}{}",
            made.display(),
            if made == *dir {
                ""
            } else {
                " (a list lies in the folder named: kept)"
            }
        );
    }
    let Some(out) = &want.image else { return Ok(()) };
    let mut chosen: Vec<usize> = Vec::new();
    for n in &want.pick {
        if *n > found.list.len() {
            return Err(format!("--meteor-pick {n}: the list has {}", found.list.len()));
        }
        chosen.push(n - 1);
    }
    if want.pick.is_empty() {
        chosen = (0..found.list.len())
            .filter(|i| want.pick_all || found.list.get(*i).is_some_and(|m| m.rating() == Chance::Likely))
            .collect();
    }
    if chosen.is_empty() {
        println!(
            "picture:       none made: no likely shooting star (--meteor-pick all or numbers of the list take others)"
        );
        return Ok(());
    }
    // The photo with the most of them near it in time: the middle one.
    let base = want.base.map_or_else(
        || {
            chosen
                .get(chosen.len() / 2)
                .and_then(|i| found.list.get(*i))
                .map_or(0, |m| m.frame)
        },
        |b| b - 1,
    );
    let done = meteors::composite(
        seq,
        plan,
        &offsets,
        &found,
        &meteors::Composite {
            chosen,
            base,
            follow: !want.still,
            out: out.clone(),
            overwrite: want.overwrite,
        },
        console,
    )?;
    println!("{}", composite_words(&done, base));
    Ok(())
}

/// The list in words.
fn meteor_words(found: &lapsewerk_studio::meteors::Found, n: usize) -> Vec<String> {
    if found.no_sky {
        return vec!["shooting stars: no sky was found in these photos: nothing looked for".into()];
    }
    if found.looked == 0 {
        return vec!["shooting stars: the sky is not dark in any photo: nothing looked for".into()];
    }
    let mut lines = vec![format!(
        "shooting stars: {} possible in {} of {n} photos looked through; something flying in {} photo(s); left out: {} trail(s) on the line of another, {} at the same place in several photos, {} in photos full of trails, {} too wide, unsteady or faint",
        found.list.len(),
        found.looked,
        found.flying,
        found.left_out.flying,
        found.left_out.same_place,
        found.left_out.crowd,
        found.left_out.shape,
    )];
    for (i, m) in found.list.iter().enumerate() {
        lines.push(format!(
            "  {:>3}  photo {:>5}  {}  {}  ({:.0} px long)",
            i + 1,
            m.frame + 1,
            m.clock().unwrap_or_else(|| "--:--:--".into()),
            lapsewerk_studio::meteors::rating_word(m.rating()),
            m.streak.length()
        ));
    }
    lines
}

fn composite_words(done: &lapsewerk_studio::meteors::Placed, base: usize) -> String {
    let mut s = format!(
        "picture:       a composite of {} possible shooting star(s) from {} photo(s) on photo {}: {} and {}",
        done.shown,
        done.photos,
        base + 1,
        done.tiff.display(),
        done.jpeg
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
    );
    if done.outside > 0 {
        s += &format!("; {} not in its sky (behind the land or outside)", done.outside);
    }
    if done.lost > 0 {
        s += &format!(
            "; {} left out: the stars could not be followed to it (clouds)",
            done.lost
        );
    }
    s
}

/// Refuses a CSV path that would overwrite a frame, the movie or a file that is not a CSV.
fn check_csv_target(csv: &Path, frames: &[PathBuf], movie: Option<&Path>) -> Result<(), String> {
    let same = |a: &Path, b: &Path| match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    };
    let refuse = |why: &str| Err(format!("--csv {}: {why}", csv.display()));
    if frames.iter().any(|f| same(f, csv)) {
        return refuse("is one of the frames");
    }
    if movie.is_some_and(|m| same(m, csv)) {
        return refuse("is the movie's path");
    }
    if !csv.extension().is_some_and(|e| e.eq_ignore_ascii_case("csv")) {
        return refuse("must end in .csv");
    }
    if csv.is_dir() {
        return refuse("is a folder");
    }
    Ok(())
}

/// Writes `data` beside `path` and renames it into place: an interrupted write leaves the old file.
fn write_replacing(path: &Path, data: &[u8]) -> std::io::Result<()> {
    use std::io::Write as _;
    let dir = match path.parent() {
        Some(d) if !d.as_os_str().is_empty() => d.to_path_buf(),
        _ => PathBuf::from("."),
    };
    let name = path
        .file_name()
        .map_or_else(|| "out".into(), |n| n.to_string_lossy().into_owned());
    let tmp = dir.join(format!(".{name}.{}.tmp", std::process::id()));
    let _ = std::fs::remove_file(&tmp);
    let result = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)
        .and_then(|mut f| f.write_all(data).and_then(|()| f.sync_all()))
        .and_then(|()| std::fs::rename(&tmp, path));
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

/// Writes sidecars for the `suggested` keyframes and reports each one.
/// Writes the suggested keyframes; the frames written.
fn write_keyframes(
    seq: &mut Sequence,
    plan: &DevelopPlan,
    suggested: &[usize],
) -> Result<Vec<usize>, String> {
    use lapsewerk_develop::KeyframeWrite;
    let done = seq.write_keyframes(plan, suggested).map_err(|e| e.to_string())?;
    let name = |p: &Path| {
        p.file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
    };
    let mut failed = 0;
    for w in &done {
        match w {
            KeyframeWrite::Written { frame, sidecar } => {
                println!("  keyframe {:>5}: written {}", frame + 1, name(sidecar));
            }
            KeyframeWrite::Existing { frame, sidecar } => {
                println!(
                    "  keyframe {:>5}: has {} already, left as it is",
                    frame + 1,
                    name(sidecar)
                );
            }
            KeyframeWrite::Failed { frame, reason } => {
                failed += 1;
                println!("  keyframe {:>5}: not written: {reason}", frame + 1);
            }
        }
    }
    let written = done
        .iter()
        .filter(|w| matches!(w, KeyframeWrite::Written { .. }))
        .count();
    println!("new keyframes: {written} written; edit them in LightCraft, then render");
    if failed > 0 {
        return Err(format!("{failed} keyframe sidecar(s) could not be written"));
    }
    Ok(done
        .iter()
        .filter_map(|w| match w {
            KeyframeWrite::Written { frame, .. } => Some(*frame),
            _ => None,
        })
        .collect())
}

fn report(a: &Analysis, n: usize, after_gaps: &[usize]) {
    // Steps seen in the pictures (no EXIF: reported 0) are no sensor checks.
    let seen = |c: &&lapsewerk_core::exposure::StepCheck| c.reported == 0.0;
    let with_sensor = a
        .checks
        .iter()
        .filter(|c| c.measured.is_some() && !seen(c))
        .count();
    let confirmed = a
        .checks
        .iter()
        .filter(|c| c.measured.is_some() && !seen(c) && (c.used - c.reported).abs() < 1e-9)
        .count();
    if with_sensor == 0 {
        println!(
            "steps:         {} ({})",
            a.checks.len(),
            if a.disc.as_ref().is_some_and(|d| d.by_light) {
                "the camera's exposure is in the disc's brightness, evened with it"
            } else if a.checks.is_empty() {
                "the exposure stays the same: nothing to check"
            } else if a.checks.iter().all(|c| c.reported == 0.0) {
                "seen in the pictures, no EXIF"
            } else {
                "not checked: no raw sensor data (e.g. JPEG) or too few frames around each step; the EXIF steps are used"
            }
        );
    } else {
        println!(
            "steps:         {with_sensor} change(s) of the camera's exposure measured in the photos: {confirmed} as the camera noted them, {} different (normal: cameras note rounded steps, at times one the picture does not show). The measured value is used, so the brightness stays smooth{}",
            with_sensor - confirmed,
            {
                // Those without sensor data: the EXIF step unless the pictures showed none.
                let without: Vec<_> = a
                    .checks
                    .iter()
                    .filter(|c| c.measured.is_none() && !seen(c))
                    .collect();
                let exif = without
                    .iter()
                    .filter(|c| (c.used - c.reported).abs() < 1e-9)
                    .count();
                match (without.len(), exif) {
                    (0, _) => String::new(),
                    (n, e) if e == n => format!(" ({n} without sensor data use EXIF)"),
                    (n, e) => format!(
                        " ({n} without sensor data: {e} use EXIF, {} the step the pictures show)",
                        n - e
                    ),
                }
            }
        );
    }
    // Only those that say something: a step as the camera noted it is no news.
    const LISTED: usize = 10;
    let told: Vec<_> = a
        .checks
        .iter()
        .filter(|c| seen(c) || (c.used - c.reported).abs() >= 1e-9)
        .collect();
    for c in told.iter().copied().take(LISTED) {
        if seen(&c) {
            println!(
                "  frame {:>5}: seen in the pictures, used {:+.2}",
                c.frame + 1,
                c.used
            );
        } else {
            println!(
                "  frame {:>5}: noted {:+.2} stops, measured {}, used {:+.2}",
                c.frame + 1,
                c.reported,
                c.measured.map_or("–".into(), |m| format!("{m:+.2}")),
                c.used
            );
        }
    }
    if told.len() > LISTED {
        println!("  … and {} more", told.len() - LISTED);
    }
    println!(
        "measured:      {}/{n} frames ({} failed)",
        a.compensated.iter().flatten().count(),
        a.as_shot.failures.len()
    );
    for (i, e) in a.as_shot.failures.iter().take(5) {
        println!("  frame {}: {e}", i + 1);
    }
    // Odd frames (a flash) are replaced in the movie and would dominate the figure: left out,
    // as the app does.
    let odd = lapsewerk_studio::odd_frames(a);
    let steady: Vec<Option<f64>> = a
        .compensated
        .iter()
        .enumerate()
        .map(|(i, v)| {
            if odd.contains(&i) || after_gaps.contains(&i) {
                None
            } else {
                *v
            }
        })
        .collect();
    let whole = jitter(&a.compensated);
    println!(
        "flicker:       {:.4} stops frame-to-frame (RMS of second differences{})",
        jitter(&steady),
        if odd.is_empty() {
            String::new()
        } else {
            format!("; without {} odd frame(s), {whole:.4} with them", odd.len())
        }
    );
    println!(
        "after deflicker (predicted from the measurements; the check pass corrects what the tone curve leaves, --verify measures it): {:.4} stops",
        jitter(&apply(&steady, &a.corrections))
    );
    let largest = a.corrections.iter().fold(0.0f64, |m, c| m.max(c.abs()));
    println!("largest correction: {largest:.3} stops");
}

fn write_csv(
    path: &Path,
    seq: &Sequence,
    a: &Analysis,
    second: Option<&(Pass, Vec<f64>)>,
    verified: Option<&[Option<f64>]>,
    offsets: &[f64],
) -> Result<(), String> {
    let opt = |v: Option<f64>| v.map(|v| format!("{v:.4}")).unwrap_or_default();
    let mut out = String::from(
        "frame,file,captured_ms,shutter_s,aperture,iso,exif_ramp_stops,raw_stops,ramp_stops,as_shot_stops,\
         compensated_stops,deflicker_stops,checked_stops,second_deflicker_stops,offset_stops,verified_stops,\
         scene_stops,video_trend_stops\n",
    );
    for (i, f) in seq.frames().iter().enumerate() {
        let e = f.exposure;
        let _ = writeln!(
            out,
            "{i},{},{},{},{},{},{:.4},{},{:.4},{},{},{:.4},{},{},{:.4},{},{:.4},{:.4}",
            csv_field(
                &f.path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default()
            ),
            f.captured_ms.map(|v| v.to_string()).unwrap_or_default(),
            e.map(|e| e.shutter_s.to_string()).unwrap_or_default(),
            e.map(|e| e.aperture.to_string()).unwrap_or_default(),
            e.map(|e| e.iso.to_string()).unwrap_or_default(),
            a.exif_ramp.get(i).copied().unwrap_or(0.0),
            opt(a.as_shot.raw.get(i).copied().flatten()),
            a.ramp.get(i).copied().unwrap_or(0.0),
            opt(a.as_shot.stops.get(i).copied().flatten()),
            opt(a.compensated.get(i).copied().flatten()),
            a.corrections.get(i).copied().unwrap_or(0.0),
            opt(second.and_then(|s| s.0.stops.get(i).copied().flatten())),
            opt(second.and_then(|s| s.1.get(i).copied())),
            offsets.get(i).copied().unwrap_or(0.0),
            opt(verified.and_then(|v| v.get(i).copied().flatten())),
            a.scene.get(i).copied().unwrap_or(f64::NAN),
            a.video_trend.get(i).copied().unwrap_or(f64::NAN),
        );
    }
    write_replacing(path, out.as_bytes()).map_err(|e| format!("{}: {e}", path.display()))
}

/// A CSV field, quoted when it holds a comma, quote or line break, and defused when a spreadsheet
/// would read it as a formula.
fn csv_field(s: &str) -> String {
    let defused = if s.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        format!("'{s}")
    } else {
        s.to_owned()
    };
    if defused.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", defused.replace('"', "\"\""))
    } else {
        defused
    }
}

/// The white balance smoothing reaches over about two seconds of the video: its photos a second
/// (the frame rate over each photo's frames, in-between frames counted), as the app works it out
/// from the same `--fps` and `--tween`; 25 without a render (`analyze`).
fn wb_rate(args: &Args) -> f64 {
    args.render.as_ref().map_or(25.0, |r| {
        f64::from(r.video.fps_num) / f64::from(r.video.fps_den.max(1)) / (r.tween + 1) as f64
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_series_taken_by_hand_misses_nothing_of_the_projects_photos() {
        let dir = std::env::temp_dir().join(format!("lapsewerk-series-project-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("lapsewerk.json"),
            r#"{"lapsewerk":1,"frames":[{"file":"a.ARW"},{"file":"b.ARW"}]}"#,
        )
        .unwrap();
        let one = [dir.join("a.ARW")];
        // (--series A6700850.ARW beside a project of the whole folder)
        assert!(check_project(&dir, &one, &[], true).is_empty());
        let said = check_project(&dir, &one, &[], false);
        assert!(said[0].contains("gone from the folder: b.ARW"), "{said:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_white_balance_smoothing_follows_the_frame_rate_given() {
        let dir = std::env::temp_dir().join(format!("lapsewerk-wb-rate-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let folder = dir.to_string_lossy().into_owned();
        let rate = |extra: &[&str]| {
            let args: Vec<String> = [folder.as_str(), "--out", "x.mov"]
                .iter()
                .chain(extra)
                .map(|s| (*s).to_owned())
                .collect();
            wb_rate(&parse(&args, true).unwrap())
        };
        assert!((rate(&[]) - 25.0).abs() < 1e-9);
        assert!((rate(&["--fps", "50"]) - 50.0).abs() < 1e-9);
        assert!((rate(&["--fps", "30000/1001"]) - 30_000.0 / 1001.0).abs() < 1e-9);
        // An in-between frame after each photo: half the photos a second.
        assert!((rate(&["--fps", "50", "--tween", "1"]) - 25.0).abs() < 1e-9);
        // From the project: the rate the app saved, or the one given over it.
        let _ = std::fs::write(
            dir.join("lapsewerk.json"),
            r#"{"lapsewerk":1,"frames":[{"file":"a.ARW"}],"app":{"render":["--out","x.mov","--fps","50"]}}"#,
        );
        let project = |extra: &[&str]| {
            let args = ["render", folder.as_str(), "--from-project"]
                .iter()
                .chain(extra)
                .map(|s| (*s).to_owned())
                .collect::<Vec<_>>();
            let args = from_project(args).unwrap();
            wb_rate(&parse(&args[1..], true).unwrap())
        };
        assert!((project(&[]) - 50.0).abs() < 1e-9);
        assert!((project(&["--fps", "24"]) - 24.0).abs() < 1e-9);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn foreign_photos_are_left_out_as_asked_or_as_the_app_chose() {
        let dir = std::env::temp_dir().join(format!("lapsewerk-skip-foreign-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let folder = dir.to_string_lossy().into_owned();
        let how = |extra: &[&str]| {
            let args: Vec<String> = [folder.as_str(), "--out", "x.mov"]
                .iter()
                .chain(extra)
                .map(|s| (*s).to_owned())
                .collect();
            parse(&args, true).map(|a| a.skip_foreign)
        };
        use lapsewerk_studio::SkipForeign;
        assert_eq!(how(&[]), Ok(SkipForeign::Auto));
        assert_eq!(how(&["--skip-foreign", "off"]), Ok(SkipForeign::Off));
        assert_eq!(how(&["--skip-foreign", "on"]), Ok(SkipForeign::On));
        assert!(how(&["--skip-foreign", "maybe"]).is_err_and(|e| e.contains("on, off or auto")));
        // From the project: the app's choice, or the one given over it.
        let _ = std::fs::write(
            dir.join("lapsewerk.json"),
            r#"{"lapsewerk":1,"frames":[{"file":"a.ARW"}],"app":{"render":["--out","x.mov","--skip-foreign","on"]}}"#,
        );
        let project = |extra: &[&str]| {
            let args = ["render", folder.as_str(), "--from-project"]
                .iter()
                .chain(extra)
                .map(|s| (*s).to_owned())
                .collect::<Vec<_>>();
            let args = from_project(args).unwrap();
            parse(&args[1..], true).map(|a| a.skip_foreign)
        };
        assert_eq!(project(&[]), Ok(SkipForeign::On));
        assert_eq!(project(&["--skip-foreign", "off"]), Ok(SkipForeign::Off));
        // Saved by this version while there were none: the choice in its settings.
        let _ = std::fs::write(
            dir.join("lapsewerk.json"),
            r#"{"lapsewerk":1,"frames":[{"file":"a.ARW"}],"app":{"skipForeign":false,"render":["--out","x.mov"]}}"#,
        );
        assert_eq!(project(&[]), Ok(SkipForeign::Off));
        let _ = std::fs::write(
            dir.join("lapsewerk.json"),
            r#"{"lapsewerk":1,"frames":[{"file":"a.ARW"}],"app":{"skipForeign":null,"render":["--out","x.mov"]}}"#,
        );
        assert_eq!(project(&[]), Ok(SkipForeign::Auto));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_project_from_before_foreign_photos_keeps_them_and_says_why() {
        use lapsewerk_studio::SkipForeign;
        let found = vec!["A_107476.ARW".to_owned(), "A_107504.ARW".to_owned()];
        // Saved before 0.4.3, foreign photos in the folder: kept, said with what leaving them out does.
        let (add, say) = old_project_foreign(SkipForeign::Off, true, &found, None);
        assert_eq!(add, ["--skip-foreign", "off"]);
        let say = say.unwrap_or_default();
        assert!(
            say.contains("2 photo(s)")
                && say.contains("A_107476.ARW, A_107504.ARW")
                && say.contains("frame numbers"),
            "{say}"
        );
        // Asked to leave them out all the same: done, with the numbers' shift said.
        let (add, say) = old_project_foreign(SkipForeign::Off, true, &found, Some(SkipForeign::On));
        assert!(add.is_empty() && say.is_some_and(|s| s.contains("point to later photos")));
        // Kept as asked, or none there: nothing to say.
        assert_eq!(
            old_project_foreign(SkipForeign::Off, true, &found, Some(SkipForeign::Off)),
            (Vec::new(), None)
        );
        assert_eq!(
            old_project_foreign(SkipForeign::Off, true, &[], None),
            (Vec::new(), None)
        );
        // A new project: the command line's own default.
        assert_eq!(
            old_project_foreign(SkipForeign::Auto, false, &[], None),
            (Vec::new(), None)
        );
    }

    #[test]
    fn listing_profiles_without_a_folder_says_so_briefly() {
        for render in [true, false] {
            let e = parse(&["--camera-profiles".to_owned()], render)
                .err()
                .unwrap_or_default();
            assert!(e.starts_with("folder missing") && !e.contains("usage"), "{e}");
        }
        // Without --camera-profiles a missing folder still gives the usage.
        assert!(parse(&[], true).err().unwrap_or_default().contains("usage"));
    }

    #[test]
    fn a_projects_missing_camera_profile_is_not_rendered_quietly() {
        let dir = std::env::temp_dir().join(format!("lapsewerk-missing-profile-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(
            dir.join("lapsewerk.json"),
            r#"{"lapsewerk":1,"frames":[{"file":"a.ARW"}],"app":{"render":["--out","x.mov","--camera-profile","/nonexistent/x.dcp"]}}"#,
        );
        let folder = dir.to_string_lossy().into_owned();
        let args = |extra: &[&str]| {
            ["render", folder.as_str(), "--from-project"]
                .iter()
                .chain(extra)
                .map(|s| (*s).to_owned())
                .collect::<Vec<_>>()
        };
        // the saved profile is gone: an error that says how to go on, not the camera look
        assert!(
            from_project(args(&[]))
                .err()
                .is_some_and(|e| e.contains("--camera-profile camera-look"))
        );
        // the camera look asked for: the project's profile left out
        let given = from_project(args(&["--camera-profile", "camera-look"]));
        assert!(given.is_ok_and(
            |a| !a.iter().any(|s| s.contains("nonexistent")) && a.iter().any(|s| s == "camera-look")
        ));
        // a profile by its name, not a path: passed on to be resolved as on the command line
        let _ = std::fs::write(
            dir.join("lapsewerk.json"),
            r#"{"lapsewerk":1,"frames":[{"file":"a.ARW"}],"app":{"render":["--out","x.mov","--camera-profile","Adobe Color"]}}"#,
        );
        let named = from_project(args(&[]));
        assert!(named.is_ok_and(|a| a.windows(2).any(|w| w == ["--camera-profile", "Adobe Color"])));
        let _ = std::fs::write(
            dir.join("lapsewerk.json"),
            r#"{"lapsewerk":1,"frames":[{"file":"a.ARW"}],"app":{"render":["--out","x.mov"],"finish":{"cameraProfile":"Adobe Color"}}}"#,
        );
        let named = from_project(args(&[]));
        assert!(named.is_ok_and(|a| a.windows(2).any(|w| w == ["--camera-profile", "Adobe Color"])));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn verify_says_each_kind_with_its_frames() {
        let bad: Vec<String> = [
            "s_000005.dpx: changed".to_owned(),
            "s_000007.dpx: cut short (10 of about 20 bytes)".to_owned(),
        ]
        .into_iter()
        .chain((12..=30).map(|i| format!("s_{i:06}.dpx: missing")))
        .collect();
        assert_eq!(
            verify_summary(&bad),
            "cut short 1: 7; changed 1: 5; missing 19: 12-30"
        );
    }

    #[test]
    fn an_option_and_its_value_may_be_joined_by_an_equals_sign() {
        let args = |v: &[&str]| v.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        assert_eq!(
            split_equals(args(&[
                "render",
                "A",
                "--name=SHOT",
                "--size",
                "1x1",
                "--",
                "x=y"
            ])),
            args(&["render", "A", "--name", "SHOT", "--size", "1x1", "--", "x=y"])
        );
    }

    #[test]
    fn the_csv_never_replaces_a_frame_or_the_movie() {
        let frames = vec![PathBuf::from("/seq/a.arw")];
        assert!(check_csv_target(Path::new("/seq/a.arw"), &frames, None).is_err());
        assert!(
            check_csv_target(
                Path::new("/seq/film.mov"),
                &frames,
                Some(Path::new("/seq/film.mov"))
            )
            .is_err()
        );
        assert!(check_csv_target(Path::new("/seq/lapsewerk.json"), &frames, None).is_err());
        assert!(check_csv_target(Path::new("/seq/analyse.CSV"), &frames, None).is_ok());
    }

    #[test]
    fn csv_fields_are_quoted_and_defused() {
        assert_eq!(csv_field("a.arw"), "a.arw");
        assert_eq!(csv_field("a,b"), "\"a,b\"");
        assert_eq!(csv_field("=1+1"), "'=1+1");
        assert_eq!(csv_field("\t=1"), "'\t=1");
        assert_eq!(csv_field("\r=1"), "\"'\r=1\"");
    }
}
