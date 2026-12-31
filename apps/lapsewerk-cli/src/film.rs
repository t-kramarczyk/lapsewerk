//! `lapsewerk film`: several series in one film, each with its own settings.

use std::path::PathBuf;

use lapsewerk_studio::film::{Fade, Film, FilmSettings, seconds_to_frames};
use lapsewerk_studio::{Analysis, Corrected, RenderArgs, Reporter};

/// What belongs to the whole film, with a value and without: a series' own of these is not used.
const FILM_VALUES: [&str; 15] = [
    "--also",
    "--out",
    "--size",
    "--fps",
    "--codec",
    "--bitrate",
    "--transfer",
    "--hdr",
    "--hdr-peak",
    "--frames",
    "--name",
    "--timecode",
    "--fade-in",
    "--fade-out",
    "--transition",
];
const FILM_FLAGS: [&str; 6] = [
    "--sequence",
    "--movie",
    "--resume",
    "--overwrite",
    "--no-space-check",
    "--fit-orientation",
];
/// Options that only make sense together: one of them given for the film leaves the first series'
/// others out.
const TOGETHER: [&[&str]; 3] = [
    &["--codec", "--bitrate", "--transfer", "--hdr", "--hdr-peak"],
    &["--size", "--fit-orientation"],
    &["--sequence", "--movie", "--frames", "--name", "--timecode"],
];

/// Those that settle the curve: a series given one of them, and no `--hdr`, is SDR by choice.
const CURVE: [&str; 3] = ["--codec", "--transfer", "--bitrate"];

/// An option and its value.
type Given = (String, Option<String>);

/// The film while its series render one after the other.
pub struct FilmRun {
    set: FilmSettings,
    transition: f64,
    fade: (f64, f64),
    film: Option<Film>,
    /// The series now (from 0) and how many there are.
    index: usize,
    count: usize,
    names: Vec<String>,
}

impl FilmRun {
    /// The video every series renders for: the film's, once the first series has settled it.
    pub fn fit(&self, r: &mut RenderArgs) {
        if let Some(f) = &self.film {
            r.video = f.settings().video;
            r.auto_size = false;
        }
        r.out.clone_from(&self.set.out);
        (r.sequence, r.resume) = (false, false);
        r.frame_format = lapsewerk_video::frames::FrameFormat::Tiff;
        r.fade = Fade::default();
    }

    /// Renders the series now into the film.
    pub fn scene(
        &mut self,
        seq: &mut lapsewerk_develop::Sequence,
        plan: &lapsewerk_develop::DevelopPlan,
        a: &Analysis,
        c: &Corrected,
        rep: &dyn Reporter,
    ) -> Result<(), String> {
        let v = c.render.video;
        if self.film.is_none() {
            self.set.video = v;
            self.set.transition = seconds_to_frames(self.transition, &v);
            self.set.fade = Fade {
                start: seconds_to_frames(self.fade.0, &v),
                end: seconds_to_frames(self.fade.1, &v),
            };
            self.film = Some(Film::create(self.set.clone())?);
        }
        let Some(film) = self.film.as_mut() else {
            return Err("no film".into());
        };
        let frames = lapsewerk_studio::export::video_frames(&c.render, seq.len());
        film.begin(frames, self.index + 1 == self.count)?;
        if let Some(s) = film.scenes().last()
            && self.index > 0
            && s.overlap < self.set.transition
        {
            println!(
                "note:          the transition into series {} takes {} instead of {} frames (at most half of either series)",
                self.index + 1,
                s.overlap,
                self.set.transition
            );
        }
        lapsewerk_studio::render_into(seq, plan, a, c, Some(film), rep).map(|_| ())
    }

    /// Ends the film and says what it is.
    fn finish(mut self) -> Result<(), String> {
        let film = self.film.take().ok_or("no film")?;
        let scenes = film.scenes().to_vec();
        let v = film.settings().video;
        let (path, frames, light) = film.finish()?;
        let mut lines = Vec::new();
        for (k, (s, name)) in scenes.iter().zip(&self.names).enumerate() {
            lines.push(format!(
                "series {}: frames {}-{}{}, {name}",
                k + 1,
                s.from + 1,
                s.to + 1,
                if s.overlap > 0 {
                    format!(" (the first {} mixed with the series before)", s.overlap)
                } else {
                    String::new()
                }
            ));
        }
        if self.set.sequence {
            let info = path.join(lapsewerk_video::frames::INFO_FILE);
            if let Ok(mut text) = lapsewerk_video::frames::read_text(&info) {
                text.push_str(&format!("film       {} series\n", self.count));
                for l in &lines {
                    text.push_str(&format!("           {l}\n"));
                }
                text.push_str(&format!("made by    Lapsewerk {}\n", env!("CARGO_PKG_VERSION")));
                lapsewerk_video::frames::write_whole(&info, &text)
                    .map_err(|e| format!("{}: {e}", info.display()))?;
            }
        }
        if let Some(l) = light {
            println!(
                "HDR10 light:   MaxCLL {} cd/m², MaxFALL {} cd/m² (measured over the whole film)",
                l.max_cll, l.max_fall
            );
        }
        println!(
            "film:          {} ({}x{}, {} series, {frames} frames, {:.1} s)",
            path.display(),
            v.width,
            v.height,
            self.count,
            frames as f64 * f64::from(v.fps_den) / f64::from(v.fps_num)
        );
        for l in &lines {
            println!("               {l}");
        }
        println!(
            "delivery:      {}",
            if self.set.sequence {
                format!(
                    "{} frames; all details in {} beside them",
                    self.set.frame_format.name(),
                    lapsewerk_video::frames::INFO_FILE
                )
            } else {
                lapsewerk_studio::export::movie_delivery(&v, frames)
            }
        );
        Ok(())
    }
}

/// The words of a render apart: those of the film as a whole, and the rest.
fn apart(words: &[String]) -> (Vec<Given>, Vec<String>) {
    let (mut film, mut own) = (Vec::new(), Vec::new());
    let mut it = words.iter();
    while let Some(w) = it.next() {
        if FILM_VALUES.contains(&w.as_str()) {
            film.push((w.clone(), it.next().cloned()));
        } else if FILM_FLAGS.contains(&w.as_str()) {
            film.push((w.clone(), None));
        } else {
            own.push(w.clone());
        }
    }
    (film, own)
}

fn value_of<'a>(given: &'a [Given], name: &str) -> Option<&'a str> {
    given
        .iter()
        .rev()
        .find(|g| g.0 == name)
        .and_then(|g| g.1.as_deref())
}

/// The film's options: those given, and the first series' where none is given.
fn options(given: &[Given], first: &[Given]) -> Vec<Given> {
    let mut all: Vec<Given> = given.to_vec();
    for g in first {
        let name = g.0.as_str();
        // Where it goes and what it replaces is the film's own business.
        if [
            "--out",
            "--also",
            "--overwrite",
            "--resume",
            "--no-space-check",
            "--name",
        ]
        .contains(&name)
            || ["--fade-in", "--fade-out", "--transition"].contains(&name)
        {
            continue;
        }
        let group = TOGETHER.iter().find(|t| t.contains(&name));
        let settled = given
            .iter()
            .any(|o| o.0 == name || group.is_some_and(|t| t.contains(&o.0.as_str())));
        if !settled {
            all.push(g.clone());
        }
    }
    all
}

fn seconds(given: &[Given], name: &str, most: f64) -> Result<f64, String> {
    match value_of(given, name) {
        None if given.iter().any(|g| g.0 == name) => Err(format!("{name} needs a value")),
        None => Ok(0.0),
        Some(v) => v
            .replace(',', ".")
            .parse()
            .ok()
            .filter(|s: &f64| (0.0..=most).contains(s))
            .ok_or_else(|| format!("{name} expects seconds from 0 to {most}")),
    }
}

/// What a series was set to by itself and the film makes otherwise, in words. What was not set is no choice:
/// without `--hdr` a series is SDR only when its codec or curve was set at all.
fn differences(own: &[Given], film: &[Given]) -> Vec<String> {
    let settled = own.iter().any(|g| CURVE.contains(&g.0.as_str()));
    let said = |g: &[Given], name: &str| -> Option<String> {
        match (name, value_of(g, name)) {
            ("--hdr", None) => settled.then(|| "no HDR".into()),
            ("--hdr", Some(v)) => Some(format!("HDR ({v})")),
            (_, v) => v.map(str::to_owned),
        }
    };
    [
        ("--size", "size"),
        ("--fps", "frames a second"),
        ("--hdr", "curve"),
    ]
    .iter()
    .filter_map(|(name, what)| {
        let (o, f) = (
            said(own, name)?,
            said(film, name).or_else(|| (*name == "--hdr").then(|| "no HDR".into()))?,
        );
        (o != f).then(|| format!("{what} {f} instead of {o}"))
    })
    .collect()
}

/// `lapsewerk film --out FILM.mov [OPTIONS] --scene FOLDER [OPTIONS] --scene FOLDER [OPTIONS] …`
///
/// # Errors
/// When the arguments are wrong or a series cannot be rendered (the partial film is deleted).
pub fn run(args: &[String]) -> Result<(), String> {
    let mut parts = args.split(|a| a == "--scene");
    let (given, rest) = apart(parts.next().unwrap_or_default());
    if let Some(w) = rest.first() {
        return Err(if w.starts_with("--") {
            format!("{w} belongs to a series: give it after its --scene FOLDER")
        } else {
            format!("`{w}`: give each series as --scene FOLDER")
        });
    }
    let scenes: Vec<&[String]> = parts.collect();
    if scenes.len() < 2 {
        return Err("a film needs at least two series: --scene FOLDER --scene FOLDER (a single one: lapsewerk render, which fades too: --fade-in, --fade-out)".into());
    }
    if given.iter().any(|g| g.0 == "--also") {
        return Err("--also belongs to `lapsewerk render` (a film is one output)".into());
    }
    if given.iter().any(|g| g.0 == "--resume") {
        return Err("a film of several series cannot be continued (--resume): it is made in one go".into());
    }
    let out = value_of(&given, "--out")
        .ok_or("film needs --out FILE.mov (or --sequence --out FOLDER for frames)")?;
    let out = super::plain_path(std::path::Path::new(out));
    let transition = seconds(&given, "--transition", 10.0)?;
    let fade = (
        seconds(&given, "--fade-in", 30.0)?,
        seconds(&given, "--fade-out", 30.0)?,
    );
    // Each series' own words, a project's settings filled in, without what is the film's.
    let mut own = Vec::new();
    for (k, s) in scenes.iter().enumerate() {
        let which = |e: String| format!("series {}: {e}", k + 1);
        if s.first().is_none_or(|f| f.starts_with("--")) {
            return Err(which("--scene needs the series' folder first".into()));
        }
        let mut words = vec!["render".to_owned()];
        words.extend(s.iter().cloned());
        let words = super::from_project(words).map_err(which)?;
        own.push(apart(words.get(1..).unwrap_or_default()));
    }
    let first = own.first().map(|o| o.0.clone()).unwrap_or_default();
    let film = options(&given, &first);
    let mut runs = Vec::new();
    for (k, (theirs, words)) in own.iter().enumerate() {
        let which = |e: String| format!("series {}: {e}", k + 1);
        let mut all = words.clone();
        for (name, v) in film
            .iter()
            .filter(|g| !["--fade-in", "--fade-out", "--transition"].contains(&g.0.as_str()))
        {
            all.push(name.clone());
            all.extend(v.clone());
        }
        let a = super::parse(&all, true)
            .and_then(super::camera_profile_chosen)
            .map_err(which)?
            .ok_or_else(|| which("--camera-profiles only lists them".into()))?;
        let differ = if k == 0 {
            Vec::new()
        } else {
            differences(theirs, &film)
        };
        if !differ.is_empty() {
            println!(
                "note:          series {} was set otherwise; in the film: {}",
                k + 1,
                differ.join(", ")
            );
        }
        runs.push(a);
    }
    let base = runs
        .first()
        .and_then(|a| a.render.clone())
        .ok_or("the film has no first series")?;
    // Everything known before the first photo is measured is checked now, for every series.
    let mut expected = 0u64;
    for (k, a) in runs.iter().enumerate() {
        let which = |e: String| format!("series {} ({}): {e}", k + 1, a.folder.display());
        let files = super::frame_files(&a.folder)
            .and_then(|f| super::series_files(f, &a.folder, a.series.as_deref(), false))
            .and_then(|f| super::skip_files(f, a.skip))
            .map_err(which)?;
        if files.len() < 2 {
            return Err(which("fewer than 2 photos".into()));
        }
        lapsewerk_studio::check_target(&files, &out, base.sequence).map_err(which)?;
        expected += files.len() as u64 * (a.render.as_ref().map_or(0, |r| r.tween) as u64 + 1);
    }
    if let Some(d) = out.parent().filter(|d| !d.as_os_str().is_empty())
        && !d.is_dir()
    {
        return Err(format!(
            "{}: the folder for the film is not there (a drive not plugged in?); make it first, or choose another --out",
            d.display()
        ));
    }
    let overlaps = seconds_to_frames(transition, &base.video) as u64 * (runs.len() as u64 - 1);
    if runs.iter().all(|a| a.space_check) {
        let needed = lapsewerk_video::space::estimate_bytes(
            &base.video,
            base.sequence.then_some(base.frame_format),
            expected.saturating_sub(overlaps),
        );
        lapsewerk_video::space::check(&out, needed)
            .map_err(|e| format!("{}: {e} (--no-space-check renders anyway)", out.display()))?;
    }
    let _held = if base.sequence {
        lapsewerk_video::frames::preflight_named(
            &out,
            base.frame_format,
            base.overwrite,
            false,
            matches!(base.video.transfer, lapsewerk_video::Transfer::Pq { .. }),
            value_of(&given, "--name"),
        )
        .map_err(|e| e.to_string())?;
        Some(lapsewerk_video::frames::reserve(&out).map_err(|e| format!("{}: {e}", out.display()))?)
    } else {
        lapsewerk_video::preflight(&out, base.video, base.overwrite).map_err(|e| e.to_string())?;
        None
    };
    let mut film = FilmRun {
        set: FilmSettings {
            out: out.clone(),
            video: base.video,
            sequence: base.sequence,
            frame_format: base.frame_format,
            overwrite: base.overwrite,
            transition: 0,
            fade: Fade::default(),
        },
        transition,
        fade,
        film: None,
        index: 0,
        count: runs.len(),
        names: runs
            .iter()
            .map(|a| {
                let p: PathBuf = std::path::absolute(&a.folder).unwrap_or_else(|_| a.folder.clone());
                p.file_name()
                    .map_or_else(|| p.display().to_string(), |n| n.to_string_lossy().into_owned())
            })
            .collect(),
    };
    for (k, a) in runs.iter_mut().enumerate() {
        println!("series {} of {}: {}", k + 1, film.count, a.folder.display());
        if std::env::var_os("LAPSEWERK_PROGRESS_LINES").is_some() {
            eprintln!("series {}/{}", k + 1, film.count);
        }
        film.index = k;
        if let Some(r) = a.render.as_mut() {
            film.fit(r);
        }
        super::run(a, Some(&mut film))
            .map_err(|e| format!("series {} ({}): {e}", k + 1, a.folder.display()))?;
    }
    film.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(s: &str) -> Vec<String> {
        s.split_whitespace().map(str::to_owned).collect()
    }

    #[test]
    fn a_series_own_output_is_not_the_films() {
        let (film, own) = apart(&words(
            "/a --out x.mov --size 1920x1080 --dust --fps 25 --keep-light 0.1 --overwrite",
        ));
        assert_eq!(own, words("/a --dust --keep-light 0.1"));
        assert_eq!(value_of(&film, "--fps"), Some("25"));
    }

    #[test]
    fn what_the_film_leaves_open_is_as_in_the_first_series() {
        let (first, _) = apart(&words(
            "/a --out x.mov --size 1920x1080 --fps 25 --codec hevc --transfer srgb --bitrate 9 --fade-out 2",
        ));
        let (given, _) = apart(&words("--out film.mov --codec prores422hq"));
        let all = options(&given, &first);
        assert_eq!(value_of(&all, "--out"), Some("film.mov"));
        assert_eq!(value_of(&all, "--size"), Some("1920x1080"));
        assert_eq!(value_of(&all, "--fps"), Some("25"));
        // The codec given settles its own curve and bit rate.
        assert_eq!(value_of(&all, "--transfer"), None);
        assert_eq!(value_of(&all, "--bitrate"), None);
        assert_eq!(value_of(&all, "--fade-out"), None);
    }

    #[test]
    fn what_differs_is_said() {
        let (film, _) = apart(&words("--fps 25 --size 1920x1080"));
        let (own, _) = apart(&words("--fps 24 --size 1920x1080 --hdr pq"));
        assert_eq!(
            differences(&own, &film),
            [
                "frames a second 25 instead of 24",
                "curve no HDR instead of HDR (pq)"
            ]
        );
        assert!(differences(&film, &film).is_empty());
        // Nothing set of its own: nothing to say, whatever the film is.
        let (hdr, _) = apart(&words("--fps 25 --hdr pq"));
        let (none, _) = apart(&words("--fade-out 2"));
        assert!(differences(&none, &hdr).is_empty() && differences(&[], &hdr).is_empty());
        let (sdr, _) = apart(&words("--fps 25 --codec hevc"));
        assert_eq!(differences(&sdr, &hdr), ["curve HDR (pq) instead of no HDR"]);
    }

    #[test]
    fn wrong_films_are_refused_in_words() {
        let e = |s: &str| run(&words(s)).unwrap_err();
        assert!(e("--out f.mov --scene /a").contains("at least two series"));
        assert!(e("--out f.mov --dust --scene /a --scene /b").contains("belongs to a series"));
        assert!(e("--scene /a --scene /b").contains("needs --out"));
        assert!(e("--out f.mov --resume --scene /a --scene /b").contains("cannot be continued"));
        assert!(e("--out f.mov --transition 99 --scene /a --scene /b").contains("0 to 10"));
    }
}
