//! What is chosen for a series nobody has set anything for: once for the app (its recommendations after
//! the analysis and its one-click video) and for `lapsewerk auto`, so both make the same video.
//!
//! Only what is chosen here is; nothing still on trial is ever among it, and a project worked on keeps
//! its own settings ([`worked_on`]).

use std::path::{Path, PathBuf};

use lapsewerk_develop::Sequence;

use crate::Analysis;

/// The share of a day to night's change of light that is kept.
pub const KEEP_LIGHT: f64 = 0.1;
/// Output sharpening by day.
pub const SHARPEN: f64 = 0.3;

/// The sensor dust taken out without asking: only spots anyone would see as such in the video. A spot taken
/// for dust that is none (a rock, a crane, a gap between stars) spoils a video more than a faint one left.
pub const DUST: crate::Dust = crate::Dust::Clear;

/// The lively look ([`crate::look`]), so that the video can be shared as it is; only where no keyframe was edited
/// by hand ([`crate::RenderArgs::base_look`]).
pub const LIVELY: bool = true;

/// What a series shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Light {
    Day,
    /// Night or dusk throughout.
    Night,
    /// Day into night, or night into day.
    Changing,
}

/// The settings that depend on the series.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Choice {
    pub light: Light,
    /// A night under a dark sky (stars, moonlight), not dusk or a lit city.
    pub dark_sky: bool,
    pub keep_light: Option<f64>,
    /// 0: none (stars and lights without faint seams).
    pub sharpen: f64,
    /// The sharpening at the darkest, when it follows the light.
    pub sharpen_night: Option<f64>,
}

/// The frames made anew from those beside them without asking: only light added for a moment beyond doubt (a
/// flash, headlights; [`lapsewerk_core::quality::surely_odd`]), and none where keyframes were `edited` by hand.
/// What else stands out ([`crate::odd_frames`]) may be a cloud or the sun: said, and left as it is.
#[must_use]
pub fn replaced(a: &Analysis, edited: usize) -> Vec<usize> {
    if edited > 0 {
        return Vec::new();
    }
    lapsewerk_core::quality::surely_odd(&crate::steady_brightness(a), crate::OUTLIER_STOPS)
}

/// The sharpening by night when it fades along the light: a third of the day's, rounded to
/// hundredths as saved (0.1 for 0.3; 0 leaves a dawn shown bright too soft).
#[must_use]
pub fn night_sharpen(amount: f64) -> f64 {
    (amount * 100.0 / 3.0).round() / 100.0
}

/// What fits `seq` by its analysis; `edited` keyframes edited by hand (two or more say themselves how bright
/// each part is).
#[must_use]
pub fn choose(seq: &Sequence, a: &Analysis, edited: usize) -> Choice {
    // A night throughout only if the light does not go from day into night (a holy grail mostly at
    // night is still day into night: its day keeps the sharpening).
    let light = if a.day_to_night() {
        Light::Changing
    } else if crate::night_series(seq) {
        Light::Night
    } else {
        Light::Day
    };
    Choice {
        light,
        dark_sky: light == Light::Night && crate::night_sky_series(seq),
        keep_light: (light == Light::Changing && edited < 2).then_some(KEEP_LIGHT),
        sharpen: if light == Light::Night { 0.0 } else { SHARPEN },
        sharpen_night: (light == Light::Changing).then(|| night_sharpen(SHARPEN)),
    }
}

/// Whether the project `app` (its app settings) was worked on: past the first step, with settings of its
/// own for the video.
#[must_use]
pub fn worked_on(app: Option<&serde_json::Value>) -> bool {
    app.is_some_and(|a| {
        a.get("render").is_some()
            && a.get("reached")
                .and_then(serde_json::Value::as_u64)
                .is_some_and(|r| r > 1)
    })
}

/// `out`, or with a number after its name the first that is not `taken`: an earlier video is never replaced.
#[must_use]
pub fn free_name(out: &Path, mut taken: impl FnMut(&Path) -> bool) -> PathBuf {
    let stem = out
        .file_stem()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
    let ext = out
        .extension()
        .map_or_else(String::new, |e| format!(".{}", e.to_string_lossy()));
    if !taken(out) {
        return out.to_path_buf();
    }
    // A number given here before is counted on (`a-2` to `a-3`, not `a-2-2`).
    let base = stem
        .rsplit_once('-')
        .filter(|(b, k)| {
            k.parse::<u32>().is_ok_and(|k| k > 1) && taken(&out.with_file_name(format!("{b}{ext}")))
        })
        .map_or(stem.as_str(), |(b, _)| b);
    (2..10_000)
        .map(|k| out.with_file_name(format!("{base}-{k}{ext}")))
        .find(|p| !taken(p))
        .unwrap_or_else(|| out.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_earlier_video_keeps_its_name() {
        let there = ["a.mov", "a-2.mov"].map(PathBuf::from);
        let free = |out: &str| free_name(Path::new(out), |p| there.iter().any(|t| t == p));
        assert_eq!(free("a.mov"), PathBuf::from("a-3.mov"));
        assert_eq!(free("a-2.mov"), PathBuf::from("a-3.mov"));
        assert_eq!(free("b-2.mov"), PathBuf::from("b-2.mov"));
        assert_eq!(free("b.mov"), PathBuf::from("b.mov"));
        assert_eq!(free("dir/a.mov"), PathBuf::from("dir/a.mov"));
        assert_eq!(free("frames"), PathBuf::from("frames"));
    }

    #[test]
    fn only_a_project_past_the_first_step_was_worked_on() {
        let app = |t: &str| serde_json::from_str::<serde_json::Value>(t).ok();
        assert!(!worked_on(None));
        assert!(!worked_on(app(r#"{"reached":1,"render":[]}"#).as_ref()));
        assert!(!worked_on(app(r#"{"reached":4}"#).as_ref()));
        assert!(worked_on(
            app(r#"{"reached":2,"render":["--out","a.mov"]}"#).as_ref()
        ));
    }
}
