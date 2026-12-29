//! Photos that do not belong to the series: from another shoot (another day, the same file numbers),
//! or taken with another camera or lens. Found before the photos are opened, so a photo left out
//! counts nowhere: not in the deflicker, the keyframes, the white balance smoothing or the
//! video's length. The originals are never touched.

use std::path::{Path, PathBuf};

pub use lapsewerk_core::sequence::ForeignWhy;
use lapsewerk_core::sequence::{self, Shot};

/// Whether the photos found are left out (`--skip-foreign`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SkipForeign {
    /// Those whose capture time does not fit the series are left out (another day, another shoot:
    /// they would flash up in the video); those only taken with another camera or lens (their time
    /// fits, maybe on purpose) are said and kept.
    #[default]
    Auto,
    /// Every photo found is left out.
    On,
    /// None is left out; they are said.
    Off,
}

impl SkipForeign {
    /// `auto`, `on` or `off`.
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "auto" => Some(Self::Auto),
            "on" => Some(Self::On),
            "off" => Some(Self::Off),
            _ => None,
        }
    }

    /// The word [`Self::parse`] reads.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::On => "on",
            Self::Off => "off",
        }
    }

    /// Whether `photo` is left out.
    #[must_use]
    pub fn leaves_out(self, photo: &ForeignPhoto) -> bool {
        match self {
            Self::On => true,
            Self::Off => false,
            Self::Auto => photo.why == ForeignWhy::Time,
        }
    }
}

/// A photo that does not belong to the series.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForeignPhoto {
    pub path: PathBuf,
    pub why: ForeignWhy,
    /// When it was taken (camera clock).
    pub captured_ms: Option<i64>,
    /// Its camera, and its lens, as recorded.
    pub camera: Option<String>,
    pub lens: Option<String>,
}

impl ForeignPhoto {
    /// The file's name.
    #[must_use]
    pub fn name(&self) -> String {
        name_of(&self.path)
    }
}

fn name_of(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

/// The photos among `files` (in the series' order) that do not belong to it
/// ([`sequence::foreign`]), their EXIF read.
#[must_use]
pub fn find(files: &[PathBuf]) -> Vec<ForeignPhoto> {
    found_in(files, &lapsewerk_develop::shots(files))
}

/// [`find`], and the photos that differ as foreign ones do but are too many to be stray ones
/// ([`sequence::mixed`]: a second series, or a mix-up): never left out, only said ([`mixed_words`]).
#[must_use]
pub fn find_all(files: &[PathBuf]) -> (Vec<ForeignPhoto>, Vec<ForeignPhoto>) {
    find_all_in(files, &lapsewerk_develop::shots(files))
}

/// [`find_all`] with the EXIF already read (`shots` beside `files`).
#[must_use]
pub fn find_all_in(files: &[PathBuf], shots: &[Shot]) -> (Vec<ForeignPhoto>, Vec<ForeignPhoto>) {
    (
        found_in(files, shots),
        photos_of(files, shots, sequence::mixed(shots)),
    )
}

/// What a project's app settings (`lapsewerk.json` `app`) chose for the foreign photos, and whether
/// the project is from before Lapsewerk 0.4.3 (`true`). `skipForeign` true leaves them out, false keeps
/// them, null (not chosen) is `auto`, as on the command line. A project the app saved before it knew
/// foreign photos has no such entry: they were in its video, and what it sets by frame number
/// (frames to replace, brightness points, keyframes left automatic) counts with them, so they are
/// kept (`off`) rather than the numbers moving to other photos unseen.
#[must_use]
pub fn project_choice(app: Option<&serde_json::Value>) -> (SkipForeign, bool) {
    let Some(app) = app.and_then(serde_json::Value::as_object) else {
        return (SkipForeign::Auto, false);
    };
    match app.get("skipForeign") {
        // Saved by the app (it always notes the step reached, and its export's command); the command
        // line alone notes only which keyframes are automatic.
        None if app.contains_key("reached") || app.contains_key("render") => (SkipForeign::Off, true),
        None => (SkipForeign::Auto, false),
        Some(v) => (
            match v.as_bool() {
                Some(true) => SkipForeign::On,
                Some(false) => SkipForeign::Off,
                None => SkipForeign::Auto,
            },
            false,
        ),
    }
}

/// [`find`] with the EXIF already read (`shots` beside `files`).
#[must_use]
pub fn found_in(files: &[PathBuf], shots: &[Shot]) -> Vec<ForeignPhoto> {
    photos_of(files, shots, sequence::foreign(shots))
}

fn photos_of(files: &[PathBuf], shots: &[Shot], found: Vec<sequence::Foreign>) -> Vec<ForeignPhoto> {
    found
        .into_iter()
        .filter_map(|f| {
            let s = shots.get(f.at)?;
            Some(ForeignPhoto {
                path: files.get(f.at)?.clone(),
                why: f.why,
                captured_ms: s.captured_ms,
                camera: s.camera.clone(),
                lens: s.lens.clone(),
            })
        })
        .collect()
}

/// `files` without the photos of `found` that `how` leaves out.
#[must_use]
pub fn without(files: &[PathBuf], found: &[ForeignPhoto], how: SkipForeign) -> Vec<PathBuf> {
    files
        .iter()
        .filter(|f| !found.iter().any(|p| &p.path == *f && how.leaves_out(p)))
        .cloned()
        .collect()
}

/// The days the photos were taken on, each once, in order: (year, month, day).
#[must_use]
pub fn days(photos: &[&ForeignPhoto]) -> Vec<(i64, u32, u32)> {
    let mut d: Vec<(i64, u32, u32)> = photos
        .iter()
        .filter_map(|p| p.captured_ms.map(sequence::day_of))
        .collect();
    d.sort_unstable();
    d.dedup();
    d
}

/// Why `these` (all for `why`, not empty) differ, as the log says it; their first names, and how many more.
fn what_and_names(why: ForeignWhy, these: &[&ForeignPhoto]) -> (String, Vec<String>, String) {
    let names: Vec<String> = these.iter().take(10).map(|p| p.name()).collect();
    let more = if these.len() > 10 {
        format!(" and {} more", these.len() - 10)
    } else {
        String::new()
    };
    let first = these.first();
    let what = match why {
        ForeignWhy::Time => {
            let on: Vec<String> = days(these)
                .iter()
                .map(|(y, m, d)| format!("{y}-{m:02}-{d:02}"))
                .collect();
            format!(
                "do not fit the series in time{}",
                if on.is_empty() {
                    String::new()
                } else {
                    format!(" (taken on {})", on.join(", "))
                }
            )
        }
        ForeignWhy::Camera => format!(
            "were taken with another camera ({})",
            first.and_then(|f| f.camera.as_deref()).unwrap_or("unnamed")
        ),
        ForeignWhy::Lens => format!(
            "were taken with another lens ({})",
            first.and_then(|f| f.lens.as_deref()).unwrap_or("unnamed")
        ),
    };
    (what, names, more)
}

/// What leaving foreign photos out does to a project from before Lapsewerk 0.4.3, as the log says it.
pub const OLD_NUMBERS: &str = "the frame numbers the project sets (--replace-frames, --brightness, keyframes left automatic) point to other photos: better leave them out in the app, which moves those along";

/// For a project the command line alone made (`import`, no choice of the app's saved) whose frame list
/// holds photos `how` now leaves out: `import` before Lapsewerk 0.4.3 took them in, so from the first of
/// them on the frame numbers are lower than in that list (and than a script of then counts). Said, not
/// kept: such a project's keyframes and their automatic mark are in the sidecars, with their photo, and
/// the video should not flash; a script of then gets its numbers back with `off`.
#[must_use]
pub fn imported_with(
    project: Option<&lapsewerk_develop::project::Project>,
    found: &[ForeignPhoto],
    how: SkipForeign,
) -> Option<String> {
    let project = project?;
    if let Some(app) = project.app.as_ref().and_then(serde_json::Value::as_object)
        && (app.contains_key("skipForeign") || app.contains_key("reached") || app.contains_key("render"))
    {
        return None;
    }
    let out: Vec<String> = found
        .iter()
        .filter(|p| how.leaves_out(p))
        .map(ForeignPhoto::name)
        .collect();
    let at: Vec<usize> = project
        .frames
        .iter()
        .enumerate()
        .filter(|(_, f)| out.contains(&f.file))
        .map(|(i, _)| i)
        .collect();
    let first = *at.first()?;
    Some(format!(
        "foreign photos: the project's frame list (made by import before Lapsewerk 0.4.3, or with --skip-foreign off) holds {} of them as frames: left out now, so from frame {} on the frame numbers are up to {} lower than there; a script of then with --replace-frames or --brightness counts with them (--skip-foreign off keeps them, as then)",
        at.len(),
        first + 1,
        at.len()
    ))
}

/// The log's `foreign photos:` lines for photos that differ but are too many to be stray ones
/// ([`find_all`]): kept, and asked whether on purpose.
#[must_use]
pub fn mixed_words(mixed: &[ForeignPhoto], all: usize) -> Vec<String> {
    let mut lines = Vec::new();
    for why in [ForeignWhy::Time, ForeignWhy::Camera, ForeignWhy::Lens] {
        let these: Vec<&ForeignPhoto> = mixed.iter().filter(|p| p.why == why).collect();
        if these.is_empty() {
            continue;
        }
        let (what, names, more) = what_and_names(why, &these);
        lines.push(format!(
            "foreign photos: {} of the {all} photos {what}: {}{more}; too many to be stray photos (more than 1 in 20), so kept as part of the series: on purpose? (if not, move them out of the folder)",
            these.len(),
            names.join(", ")
        ));
    }
    lines
}

/// The log's `foreign photos:` lines, one for each reason: which photos, why, and whether they are
/// left out (`how`). In a project from before Lapsewerk 0.4.3 (`old`, [`project_choice`]) those kept
/// are not simply offered to `auto`: what the project sets by frame number counts with them.
#[must_use]
pub fn words(found: &[ForeignPhoto], how: SkipForeign, old: bool) -> Vec<String> {
    let mut lines = Vec::new();
    for why in [ForeignWhy::Time, ForeignWhy::Camera, ForeignWhy::Lens] {
        let these: Vec<&ForeignPhoto> = found.iter().filter(|p| p.why == why).collect();
        let Some(first) = these.first() else { continue };
        let (what, names, more) = what_and_names(why, &these);
        let left_out = how.leaves_out(first);
        let then = match (left_out, how) {
            (true, SkipForeign::On) => "left out (--skip-foreign on; off keeps them)".to_owned(),
            (true, _) => "left out (--skip-foreign off keeps them)".to_owned(),
            (false, SkipForeign::Off) if old => format!(
                "kept (--skip-foreign off), as in the video of this project saved before Lapsewerk 0.4.3: they flash up in the video; --skip-foreign auto leaves them out, but then {OLD_NUMBERS}"
            ),
            (false, SkipForeign::Off) => {
                "kept (--skip-foreign off): they flash up in the video; --skip-foreign auto leaves them out"
                    .to_owned()
            }
            (false, _) => "kept, their time fits the series (--skip-foreign on leaves them out)".to_owned(),
        };
        lines.push(format!(
            "foreign photos: {} photo(s) {what}: {}{more}; {then}",
            these.len(),
            names.join(", ")
        ));
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    fn photo(name: &str, why: ForeignWhy, ms: i64) -> ForeignPhoto {
        ForeignPhoto {
            path: PathBuf::from(name),
            why,
            captured_ms: Some(ms),
            camera: Some("SONY ILCE-7M3".into()),
            lens: None,
        }
    }

    #[test]
    fn auto_leaves_out_by_time_and_says_the_rest() {
        let sept = 19_978 * 86_400_000 + 21 * 3_600_000;
        let found = vec![
            photo("a.arw", ForeignWhy::Time, sept),
            photo("b.arw", ForeignWhy::Time, sept + 600_000),
            photo("d.arw", ForeignWhy::Camera, sept),
        ];
        let files: Vec<PathBuf> = ["a.arw", "b.arw", "c.arw", "d.arw"]
            .iter()
            .map(PathBuf::from)
            .collect();
        assert_eq!(
            without(&files, &found, SkipForeign::Auto),
            vec![PathBuf::from("c.arw"), PathBuf::from("d.arw")]
        );
        assert_eq!(
            without(&files, &found, SkipForeign::On),
            vec![PathBuf::from("c.arw")]
        );
        assert_eq!(without(&files, &found, SkipForeign::Off), files);
        let lines = words(&found, SkipForeign::Auto, false);
        assert_eq!(
            lines.first().map(String::as_str),
            Some(
                "foreign photos: 2 photo(s) do not fit the series in time (taken on 2024-09-12): a.arw, b.arw; left out (--skip-foreign off keeps them)"
            )
        );
        assert!(
            lines
                .get(1)
                .is_some_and(|l| l.contains("another camera (SONY ILCE-7M3): d.arw; kept")),
            "{lines:?}"
        );
        assert!(
            words(&found, SkipForeign::Off, false)
                .iter()
                .all(|l| l.contains("kept"))
        );
        assert!(words(&[], SkipForeign::Auto, false).is_empty());
        let mixed = mixed_words(&found[..2], 254);
        assert_eq!(mixed.len(), 1);
        assert!(
            mixed[0].starts_with("foreign photos: 2 of the 254 photos do not fit the series in time (taken on 2024-09-12): a.arw, b.arw; too many"),
            "{mixed:?}"
        );
        assert_eq!(project_choice(None), (SkipForeign::Auto, false));
        let old = serde_json::json!({"skip": [0, 0], "render": ["--out", "x.mov"]});
        assert_eq!(project_choice(Some(&old)), (SkipForeign::Off, true));
        let cli = serde_json::json!({"untouchedKeyframes": [], "editedSeen": ""});
        assert_eq!(project_choice(Some(&cli)), (SkipForeign::Auto, false));
        for (v, how) in [
            (serde_json::Value::Null, SkipForeign::Auto),
            (serde_json::json!(true), SkipForeign::On),
            (serde_json::json!(false), SkipForeign::Off),
        ] {
            let app = serde_json::json!({ "skipForeign": v });
            assert_eq!(project_choice(Some(&app)), (how, false));
        }
        assert_eq!(SkipForeign::parse("AUTO"), Some(SkipForeign::Auto));
        assert_eq!(SkipForeign::parse("x"), None);
    }
}
