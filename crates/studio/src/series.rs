//! The series in a folder of mixed photos: proposed from capture times, camera, lens and focal length
//! ([`lapsewerk_core::series`]), and at the pauses where those leave it open from the pictures. One is
//! chosen by a photo of it (`--series`, or the project's `app.series`); the others stay where they are,
//! nothing is moved or copied.

use std::path::{Path, PathBuf};

use lapsewerk_core::sequence::Shot;
use lapsewerk_core::series;

/// A series proposed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Series {
    /// Its photos, in the folder's order.
    pub files: Vec<PathBuf>,
    pub interval_ms: i64,
    /// Capture time of its earliest and latest photo (ms, camera clock).
    pub from_ms: i64,
    pub to_ms: i64,
    pub camera: Option<String>,
    pub lens: Option<String>,
    pub focal_tenths: Option<u32>,
}

impl Series {
    /// What it is chosen by and kept as: its first photo's name.
    #[must_use]
    pub fn key(&self) -> String {
        self.files.first().map_or_else(String::new, |p| name_of(p))
    }
}

/// What a folder holds.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Proposal {
    /// By the time they start.
    pub series: Vec<Series>,
    /// Photos in no series.
    pub singles: Vec<PathBuf>,
    /// Whether it is worth asking which series is meant ([`series::worth_asking`]).
    pub ask: bool,
}

fn name_of(p: &Path) -> String {
    p.file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
}

/// The series among `files` (a folder's photos, [`crate::frame_files`]).
#[must_use]
pub fn propose(files: &[PathBuf]) -> Proposal {
    propose_of(files, &lapsewerk_develop::shots(files))
}

/// [`propose`] with the EXIF already read (`shots` beside `files`).
#[must_use]
pub fn propose_of(files: &[PathBuf], shots: &[Shot]) -> Proposal {
    let found = series::find(shots, &mut |a, b| same_view(files.get(a)?, files.get(b)?));
    let ask = series::worth_asking(&found);
    let of = |at: &[usize]| at.iter().filter_map(|&i| files.get(i).cloned()).collect();
    Proposal {
        series: found
            .series
            .iter()
            .map(|s| {
                let first =
                    |f: &dyn Fn(&Shot) -> Option<String>| s.photos.iter().find_map(|&i| f(shots.get(i)?));
                Series {
                    files: of(&s.photos),
                    interval_ms: s.interval_ms,
                    from_ms: s.from_ms,
                    to_ms: s.to_ms,
                    camera: first(&|s| s.camera.clone()),
                    lens: first(&|s| s.lens.clone()),
                    focal_tenths: s.photos.iter().find_map(|&i| shots.get(i)?.focal_tenths),
                }
            })
            .collect(),
        singles: of(&found.singles),
        ask,
    }
}

/// A line for the log when a folder rendered whole looks like several series (`shots` beside its photos;
/// the pictures are not looked at for this), `None` when it does not.
#[must_use]
pub fn hint(shots: &[Shot]) -> Option<String> {
    let found = series::find(shots, &mut |_, _| None);
    (found.series.len() > 1).then(|| {
        format!(
            "series:        the photos look like {} series ({} photos); all are taken as one here: lapsewerk series FOLDER lists them, --series takes one",
            found.series.len(),
            found
                .series
                .iter()
                .map(|s| s.photos.len().to_string())
                .collect::<Vec<_>>()
                .join(", ")
        )
    })
}

/// A project's chosen series (its app settings' `series`): its first photo's name, and its photos' names.
#[must_use]
pub fn of_project(app: Option<&serde_json::Value>) -> Option<(String, Vec<String>)> {
    let s = app?.get("series")?;
    let first = s.get("first")?.as_str()?.to_owned();
    let files = s
        .get("files")?
        .as_array()?
        .iter()
        .filter_map(|f| f.as_str().map(str::to_owned))
        .collect();
    Some((first, files))
}

/// `files` with only those named in `names` (a project's chosen series), in their order.
#[must_use]
pub fn only(files: &[PathBuf], names: &[String]) -> Vec<PathBuf> {
    let names: std::collections::BTreeSet<&str> = names.iter().map(String::as_str).collect();
    files
        .iter()
        .filter(|f| names.contains(name_of(f).as_str()))
        .cloned()
        .collect()
}

/// The photos of the series `which` names ([`pick`]); when it is the one `app` (the project's app
/// settings) has chosen, just the photos chosen there.
///
/// # Errors
/// When there is no such series.
pub fn files_of(
    files: &[PathBuf],
    which: &str,
    app: Option<&serde_json::Value>,
) -> Result<Vec<PathBuf>, String> {
    if let Some((first, names)) = of_project(app)
        && first.eq_ignore_ascii_case(which)
    {
        let own = only(files, &names);
        if own.len() > 1 {
            return Ok(own);
        }
    }
    pick(files, which).map(|s| s.files)
}

/// The photos of the series `which` names: a photo of it (the project keeps its first), or its number
/// in the order [`propose`] gives them, from 1.
///
/// # Errors
/// When there is no such series.
pub fn pick(files: &[PathBuf], which: &str) -> Result<Series, String> {
    let proposal = propose(files);
    let n = proposal.series.len();
    if let Some(s) = which
        .parse::<usize>()
        .ok()
        .and_then(|k| proposal.series.get(k.checked_sub(1)?))
    {
        return Ok(s.clone());
    }
    let named = |s: &&Series| s.files.iter().any(|f| name_of(f).eq_ignore_ascii_case(which));
    if let Some(s) = proposal.series.iter().find(named) {
        return Ok(s.clone());
    }
    let list = "lapsewerk series FOLDER lists them";
    Err(
        if proposal
            .singles
            .iter()
            .any(|f| name_of(f).eq_ignore_ascii_case(which))
        {
            format!("--series {which}: a single photo, in none of the folder's {n} series ({list})")
        } else if which.parse::<usize>().is_ok() {
            format!("--series {which}: the folder has {n} series ({list})")
        } else {
            format!("--series {which}: no series of the folder has a photo of that name ({list})")
        },
    )
}

/// Edge of the pictures compared.
const VIEW: usize = 48;

/// Whether two photos show the same picture: the camera not moved between them. Compared by their
/// edges, each picture's own contrast taken out, so the light may have changed. `None` when a picture
/// cannot be read or shows next to nothing (a dark night).
#[must_use]
pub fn same_view(a: &Path, b: &Path) -> Option<bool> {
    let picture = |p: &Path| {
        let (w, h, rgba) = lapsewerk_develop::camera_picture(p, 480)?;
        edges(&small(w, h, &rgba)?)
    };
    let l = likeness(&picture(a)?, &picture(b)?)?;
    (l >= SAME || l <= DIFFERENT).then_some(l >= SAME)
}

/// From this likeness on two photos show the same picture, up to that one another; between them it stays
/// open. (Of eleven series the first and any later photo: 0.6 to 0.96, of two from day into the night
/// 0.26 to 0.56; two photos of different series: 55 pairs, -0.1 to 0.28, all but seven below 0.2.)
const SAME: f32 = 0.32;
const DIFFERENT: f32 = 0.2;

/// `rgba` shrunk to [`VIEW`] × [`VIEW`] grey values (the shape does not matter: both are of one camera).
fn small(w: usize, h: usize, rgba: &[u8]) -> Option<Vec<f32>> {
    if w < VIEW || h < VIEW {
        return None;
    }
    let mut sum = vec![0.0f32; VIEW * VIEW];
    let mut count = vec![0.0f32; VIEW * VIEW];
    for (y, row) in rgba.chunks_exact(w * 4).take(h).enumerate() {
        for (x, p) in row.as_chunks::<4>().0.iter().enumerate() {
            let at = (y * VIEW / h) * VIEW + x * VIEW / w;
            if let ([r, g, b, _], Some(s), Some(c)) = (p, sum.get_mut(at), count.get_mut(at)) {
                *s += (f32::from(*r) + 2.0 * f32::from(*g) + f32::from(*b)) / 4.0;
                *c += 1.0;
            }
        }
    }
    Some(sum.iter().zip(&count).map(|(s, c)| s / c.max(1.0)).collect())
}

/// The picture's differences to its right and lower neighbour, square-rooted so one bright lamp does
/// not speak for all; `None` when it shows next to nothing.
fn edges(grey: &[f32]) -> Option<Vec<f32>> {
    let at = |x: usize, y: usize| grey.get(y * VIEW + x).copied().unwrap_or(0.0);
    let mut out = Vec::with_capacity(2 * VIEW * VIEW);
    for y in 0..VIEW - 1 {
        for x in 0..VIEW - 1 {
            for d in [at(x + 1, y) - at(x, y), at(x, y + 1) - at(x, y)] {
                out.push(d.signum() * d.abs().sqrt());
            }
        }
    }
    // A moon alone in the dark wanders through the picture: that says nothing of the camera.
    let shows = out.iter().filter(|d| d.abs() > 1.0).count();
    (shows * 12 > out.len()).then_some(out)
}

/// The correlation of two pictures' [`edges`], the best of small shifts (a gust, a knock).
fn likeness(a: &[f32], b: &[f32]) -> Option<f32> {
    let (w, n) = (VIEW - 1, a.len().min(b.len()));
    let mut best = None;
    for dy in -1_isize..=1 {
        for dx in -1_isize..=1 {
            let shift = (dy * w as isize + dx) * 2;
            let (mut ab, mut aa, mut bb) = (0.0f32, 0.0f32, 0.0f32);
            for i in 0..n {
                let (Some(x), Some(y)) = (a.get(i), i.checked_add_signed(shift).and_then(|j| b.get(j)))
                else {
                    continue;
                };
                ab += x * y;
                aa += x * x;
                bb += y * y;
            }
            let l = ab / (aa * bb).sqrt().max(1e-6);
            if best.is_none_or(|b| l > b) {
                best = Some(l);
            }
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wall(seed: usize, light: f32) -> Vec<f32> {
        (0..VIEW * VIEW)
            .map(|i| {
                let (x, y) = (i % VIEW, i / VIEW);
                let block = (x / 5 * 31 + y / 7 * 17 + seed * 13) * 7_919 % 200;
                block as f32 * light
            })
            .collect()
    }

    #[test]
    fn the_same_picture_in_other_light_is_told_from_another() {
        let a = edges(&wall(0, 1.0)).unwrap();
        assert!(likeness(&a, &edges(&wall(0, 0.3)).unwrap()).unwrap() > 0.9);
        assert!(likeness(&a, &edges(&wall(5, 1.0)).unwrap()).unwrap() < DIFFERENT);
        // A lamp in the dark, or nothing: no telling.
        let mut dark = vec![2.0; VIEW * VIEW];
        dark[1000] = 200.0;
        assert!(edges(&dark).is_none());
    }

    #[test]
    fn a_series_is_taken_by_its_number_a_photo_of_it_or_as_the_project_keeps_it() {
        let dir = std::env::temp_dir().join(format!("lw-series-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // Only the times are read: a picture that is none does.
        let jpeg = [0xff, 0xd8, 0xff, 0xd9];
        for k in 0..45 {
            let (h, m, s) = match k {
                0..20 => (10, k / 6, k % 6 * 10),
                20..25 => (12, k * k % 50, k),
                _ => (18, (k - 25) / 4, (k - 25) % 4 * 15),
            };
            let when = format!("2026:06:01 {h:02}:{m:02}:{s:02}");
            let bytes = lapsewerk_develop::jpeg_taken_at(&jpeg, &when, "TEST");
            std::fs::write(dir.join(format!("p{k:02}.jpg")), bytes).unwrap();
        }
        let files = crate::frame_files(&dir).unwrap().files;
        let p = propose(&files);
        assert!(p.ask);
        assert_eq!((p.series.len(), p.singles.len()), (2, 5));
        assert_eq!(p.series[1].key(), "p25.jpg");
        assert_eq!(pick(&files, "2").unwrap(), p.series[1]);
        assert_eq!(pick(&files, "P30.JPG").unwrap(), p.series[1]);
        for (which, why) in [
            ("3", "has 2 series"),
            ("p22.jpg", "a single photo"),
            ("x.jpg", "no series"),
        ] {
            let e = pick(&files, which).unwrap_err();
            assert!(e.contains(why), "{e}");
        }
        // What the project keeps counts, as chosen then.
        let app = serde_json::json!({ "series": { "first": "p25.jpg", "files": ["p25.jpg", "p26.jpg", "p27.jpg", "gone.jpg"] } });
        assert_eq!(files_of(&files, "p25.jpg", Some(&app)).unwrap().len(), 3);
        assert_eq!(files_of(&files, "1", Some(&app)).unwrap().len(), 20);
        assert!(
            hint(&lapsewerk_develop::shots(&files))
                .unwrap()
                .contains("2 series")
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
