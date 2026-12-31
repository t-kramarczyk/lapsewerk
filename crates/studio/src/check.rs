//! The series looked over for what went wrong with the camera (a lens fogging up, the focus slipping, the
//! tripod knocked, blurred photos; see [`lapsewerk_core::check`]), on the pictures the camera made
//! itself: no development, so nothing set in the keyframes changes what is found.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::{Value, json};

use lapsewerk_core::check::{EDGE, Flaw, FlawKind, Look, Pair, Seen, flaws};
use lapsewerk_core::sequence::{self, Frame};
use lapsewerk_develop::Sequence;

use crate::{Reporter, Step};

/// What was found, kept beside the photos.
pub const FILE: &str = ".lapsewerk-check.json";

/// Pictures smaller than this show too little (a tiny preview in the file).
const SMALLEST: usize = 800;

/// A pause this many intervals long (and this long) may hold anything: not compared across.
const LONG_PAUSE: i64 = 10;
const LONG_PAUSE_MS: i64 = 120_000;

/// What is wrong with the photos of a series, in their order; kept in `folder` and read from there
/// while the photos stay the same.
///
/// # Errors
/// When stopped.
pub fn check_cached(
    seq: &Sequence,
    folder: &Path,
    jobs: usize,
    rep: &dyn Reporter,
) -> Result<Vec<Flaw>, String> {
    let key = crate::cache::photos_key(seq);
    let path = folder.join(FILE);
    let kept = std::fs::read_to_string(&path)
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .filter(|v| v.get("key").and_then(Value::as_str) == Some(key.as_str()))
        .and_then(|v| from_json(&v));
    if let Some(k) = kept {
        return Ok(k);
    }
    let found = check(seq.frames(), jobs, rep)?;
    let text = json!({"key": key, "flaws": found.iter().map(|f| json!([word(f.kind), f.from, f.to])).collect::<Vec<_>>()});
    // Only a saving of time: a folder that cannot be written to is looked over again next time.
    let _ = lapsewerk_video::frames::write_whole(&path, &text.to_string());
    Ok(found)
}

fn word(k: FlawKind) -> &'static str {
    match k {
        FlawKind::Fogged => "fogged",
        FlawKind::Focus => "focus",
        FlawKind::Knocked => "knocked",
        FlawKind::Blurred => "blurred",
    }
}

fn from_json(v: &Value) -> Option<Vec<Flaw>> {
    v.get("flaws")?
        .as_array()?
        .iter()
        .map(|f| {
            let kind = match f.get(0)?.as_str()? {
                "fogged" => FlawKind::Fogged,
                "focus" => FlawKind::Focus,
                "knocked" => FlawKind::Knocked,
                "blurred" => FlawKind::Blurred,
                _ => return None,
            };
            Some(Flaw {
                kind,
                from: usize::try_from(f.get(1)?.as_u64()?).ok()?,
                to: usize::try_from(f.get(2)?.as_u64()?).ok()?,
            })
        })
        .collect()
}

/// The photos looked at, each compared with the next.
///
/// # Errors
/// When stopped.
pub fn check(frames: &[Frame], jobs: usize, rep: &dyn Reporter) -> Result<Vec<Flaw>, String> {
    let paths: Vec<&PathBuf> = frames.iter().map(|f| &f.path).collect();
    let n = paths.len();
    let jobs = if jobs == 0 {
        std::thread::available_parallelism().map_or(4, std::num::NonZero::get)
    } else {
        jobs
    };
    // Every worker takes stretches of photos: the last of one is read again as the first of the next.
    const STRETCH: usize = 12;
    let stretches: Vec<usize> = (0..n).step_by(STRETCH).collect();
    let (next, done) = (AtomicUsize::new(0), AtomicUsize::new(0));
    rep.progress(Step::Flaws, 0, n);
    let mut seen: Vec<Option<Seen>> = vec![None; n];
    let mut pairs: Vec<Option<Pair>> = vec![None; n.saturating_sub(1)];
    std::thread::scope(|s| {
        let workers: Vec<_> = (0..jobs.clamp(1, 16).min(stretches.len().max(1)))
            .map(|_| {
                s.spawn(|| {
                    let mut out = Vec::new();
                    while let Some(&from) = stretches.get(next.fetch_add(1, Ordering::Relaxed)) {
                        let mut before: Option<Look> = None;
                        for i in from..(from + STRETCH + 1).min(n) {
                            if rep.cancelled() {
                                return out;
                            }
                            let look = paths.get(i).and_then(|p| look_at(p));
                            let pair = before
                                .as_ref()
                                .zip(look.as_ref())
                                .and_then(|(a, b)| a.with_next(b));
                            let own = i < from + STRETCH;
                            out.push((i, own.then(|| look.as_ref().map(Look::seen)).flatten(), pair));
                            before = look;
                            if own {
                                rep.progress(Step::Flaws, done.fetch_add(1, Ordering::Relaxed) + 1, n);
                            }
                        }
                    }
                    out
                })
            })
            .collect();
        for (i, own, pair) in workers.into_iter().flat_map(|w| w.join().unwrap_or_default()) {
            if let (Some(slot), Some(own)) = (seen.get_mut(i), own) {
                *slot = Some(own);
            }
            if let (Some(slot), Some(pair)) = (i.checked_sub(1).and_then(|p| pairs.get_mut(p)), pair) {
                *slot = Some(pair);
            }
        }
    });
    if rep.cancelled() {
        return Err(crate::CANCELLED.to_owned());
    }
    // More light in the scene, the less the camera takes in: known for all photos or not used.
    let light: Vec<f64> = frames
        .iter()
        .map(|f| {
            f.exposure
                .map(|e| -e.stops(lapsewerk_core::exposure::StepGrid::Exact))
        })
        .collect::<Option<_>>()
        .unwrap_or_default();
    Ok(flaws(&seen, &pairs, &light, &breaks(frames)))
}

/// The pairs of photos with a long pause or another aperture between them.
fn breaks(frames: &[Frame]) -> Vec<usize> {
    let interval = sequence::timing(frames).map_or(0, |t| t.interval_ms);
    frames
        .windows(2)
        .enumerate()
        .filter(|(_, w)| match w {
            [a, b] => {
                let paused = a
                    .captured_ms
                    .zip(b.captured_ms)
                    .is_some_and(|(a, b)| b < a || (b - a > LONG_PAUSE_MS && b - a > LONG_PAUSE * interval));
                let stopped = a
                    .exposure
                    .zip(b.exposure)
                    .is_some_and(|(a, b)| (a.aperture / b.aperture).log2().abs() > 0.1);
                paused || stopped
            }
            _ => false,
        })
        .map(|(i, _)| i)
        .collect()
}

fn look_at(path: &Path) -> Option<Look> {
    let (w, h, rgba) = lapsewerk_develop::camera_picture(path, EDGE)?;
    if w.max(h) < SMALLEST {
        return None;
    }
    let grey: Vec<f32> = rgba
        .as_chunks::<4>()
        .0
        .iter()
        .map(|p| (0.299 * f32::from(p[0]) + 0.587 * f32::from(p[1]) + 0.114 * f32::from(p[2])) / 255.0)
        .collect();
    Look::new(&grey, w, h)
}

/// The findings of each kind with the photos they are at (from 0), in the order they are said.
#[must_use]
pub fn by_kind(found: &[Flaw]) -> Vec<(FlawKind, Vec<Flaw>)> {
    [
        FlawKind::Fogged,
        FlawKind::Focus,
        FlawKind::Knocked,
        FlawKind::Blurred,
    ]
    .into_iter()
    .filter_map(|k| {
        let of: Vec<Flaw> = found.iter().copied().filter(|f| f.kind == k).collect();
        (!of.is_empty()).then_some((k, of))
    })
    .collect()
}

/// What the command line says of them (photos from 1).
#[must_use]
pub fn words(found: &[Flaw]) -> Vec<String> {
    if found.is_empty() {
        return vec![
            "camera:        nothing found (looked for a lens fogging up, focus slipping, a knocked tripod, blurred photos)"
                .to_owned(),
        ];
    }
    by_kind(found)
        .into_iter()
        .map(|(kind, of)| {
            let from: Vec<usize> = of.iter().map(|f| f.from + 1).collect();
            let places = from.iter().map(ToString::to_string).collect::<Vec<_>>().join(", ");
            match kind {
                FlawKind::Fogged => {
                    format!("camera:        the lens may have fogged up (still on trial): slowly softer and flatter, clearly from photo {places}")
                }
                FlawKind::Focus => {
                    format!("camera:        the focus may have slipped: softer from photo {places} on")
                }
                FlawKind::Knocked => {
                    format!("camera:        the tripod may have been knocked: the picture lies elsewhere from photo {places} on")
                }
                FlawKind::Blurred => {
                    let all: Vec<usize> = of.iter().flat_map(|f| f.from..=f.to).collect();
                    format!(
                        "camera:        blurred photo(s): {} (run --replace-frames fills their places from the photos beside them)",
                        crate::frames_said(&all)
                    )
                }
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `LAPSEWERK_CHECK=folder[:folder…] cargo test -p lapsewerk-studio check_folders -- --ignored --nocapture`.
    #[test]
    #[ignore = "looks over the folders named in LAPSEWERK_CHECK"]
    fn check_folders() {
        for d in std::env::var("LAPSEWERK_CHECK").unwrap_or_default().split(':') {
            let mut files: Vec<PathBuf> = std::fs::read_dir(d)
                .unwrap()
                .flatten()
                .map(|e| e.path())
                .filter(|p| {
                    p.extension()
                        .and_then(|e| e.to_str())
                        .is_some_and(|e| ["arw", "jpg", "tif"].contains(&e.to_lowercase().as_str()))
                })
                .collect();
            files.sort();
            // With their exposures where they are known; every n-th photo too (LAPSEWERK_THIN=1,4,8).
            let all: Vec<Frame> = Sequence::open(&files).map_or_else(
                |_| {
                    files
                        .into_iter()
                        .map(|path| Frame {
                            path,
                            captured_ms: None,
                            exposure: None,
                        })
                        .collect()
                },
                |s| s.frames().to_vec(),
            );
            let thin = std::env::var("LAPSEWERK_THIN").unwrap_or_else(|_| "1".to_owned());
            for n in thin.split(',').map(|n| n.parse::<usize>().unwrap()) {
                for from in [0, n / 2].iter().take(n.min(2)) {
                    let frames: Vec<Frame> = all.iter().skip(*from).step_by(n).cloned().collect();
                    let t = std::time::Instant::now();
                    let f = check(&frames, 0, &crate::Quiet).unwrap();
                    println!(
                        "{} 1/{n}+{from} {} photos {:.1} s: {:?}",
                        Path::new(d).file_name().unwrap().to_string_lossy(),
                        frames.len(),
                        t.elapsed().as_secs_f64(),
                        f.iter()
                            .map(|f| (f.kind, f.from + 1, f.to + 1))
                            .collect::<Vec<_>>()
                    );
                }
            }
        }
    }

    #[test]
    fn kept_findings_read_back() {
        let f = vec![
            Flaw {
                kind: FlawKind::Focus,
                from: 3,
                to: 9,
            },
            Flaw {
                kind: FlawKind::Blurred,
                from: 12,
                to: 12,
            },
        ];
        let v = json!({"flaws": f.iter().map(|f| json!([word(f.kind), f.from, f.to])).collect::<Vec<_>>()});
        assert_eq!(from_json(&v), Some(f.clone()));
        assert_eq!(words(&f).len(), 2);
        assert!(words(&[])[0].contains("nothing found"));
    }
}
