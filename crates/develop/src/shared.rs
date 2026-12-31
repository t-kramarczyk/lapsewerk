//! One photo developed for several outputs: read and decoded once where the outputs allow it, and each
//! render still the very one it would be by itself.
//!
//! The loader takes a raw apart into its full picture, colours it and only then shrinks it (a box
//! average) to the size a render needs; most of the time goes into the part before. That part is the
//! same for every size, so it is done once and the shrinking for each. A size small enough that the
//! loader bins the mosaic instead goes its own way (it is quick), as does anything but a plain raw.

use std::sync::{Arc, Mutex};

use lightcraft_engine::RenderJob;
use lightcraft_engine::media::{DecodedSource, SourceRef};
use lightcraft_engine::pipeline::Rendered;
use lightcraft_geom::Orientation;
use lightcraft_raster::resample::{Filter, fit};

/// Below this the loader takes another demosaic.
const SMALL: usize = 600;

/// Runs `jobs`, all of one photo, one after the other; the results in their order. Each is what
/// [`RenderJob::run`] gives for it alone.
#[must_use]
pub fn run_together(jobs: Vec<RenderJob>) -> Vec<Result<Rendered, String>> {
    let mut jobs = jobs;
    if jobs.len() > 1 {
        share(&mut jobs);
    }
    jobs.into_iter().map(|j| j.run().rendered).collect()
}

/// The file a job reads and the size it reads it at.
fn wanted(job: &RenderJob) -> Option<(&str, usize)> {
    match &job.source {
        SourceRef::File {
            path,
            max_edge,
            denoise: None,
            reduced: None,
            ..
        } => Some((path, *max_edge)),
        _ => None,
    }
}

/// Whether two jobs read the file the same way but for the size (the camera profile is the one thing
/// that may differ between outputs).
fn alike(a: &RenderJob, b: &RenderJob) -> bool {
    let profile = |j: &RenderJob| match &j.source {
        SourceRef::File {
            camera_profile,
            outliers,
            infrared,
            ..
        } => Some((
            camera_profile.as_ref().map(|(id, _)| id.clone()),
            *outliers,
            *infrared,
        )),
        _ => None,
    };
    profile(a) == profile(b) && wanted(a).map(|w| w.0) == wanted(b).map(|w| w.0)
}

fn share(jobs: &mut [RenderJob]) {
    let Some(first) = jobs.first() else { return };
    if wanted(first).is_none() || !jobs.iter().all(|j| alike(first, j)) {
        return;
    }
    let sizes: Vec<usize> = jobs.iter().filter_map(|j| wanted(j).map(|w| w.1)).collect();
    if sizes.iter().all(|s| Some(s) == sizes.first()) {
        // All of one size: read once.
        if let Ok(s) = first.source.load_source() {
            for j in jobs {
                j.source = SourceRef::Loaded(Box::new(s.clone()));
            }
        }
        return;
    }
    let Some((long, orientation)) = wanted(first).and_then(|(path, _)| plain_raw(path)) else {
        return;
    };
    let whole: Vec<bool> = sizes.iter().map(|s| *s > SMALL && !may_bin(long, *s)).collect();
    if whole.iter().filter(|w| **w).count() < 2 {
        return;
    }
    let mut full = first.source.clone();
    if let SourceRef::File { max_edge, .. } = &mut full {
        *max_edge = usize::MAX;
    }
    // (a file that cannot be read fails in each render by itself, with its own words)
    let Ok(full) = full.load_source() else { return };
    if full.image.width.max(full.image.height) != long || full.denoised.is_some() {
        return;
    }
    // As the sensor lies: that is how the loader shrinks it.
    let lying = (orientation != Orientation::Normal && sizes.iter().any(|s| *s < long))
        .then(|| full.image.oriented(orientation.inverse()));
    let mut made: Vec<(usize, DecodedSource)> = Vec::new();
    for ((job, size), whole) in jobs.iter_mut().zip(sizes).zip(whole) {
        if !whole {
            continue;
        }
        let source = match made.iter().find(|(s, _)| *s == size) {
            Some((_, m)) => m.clone(),
            None => {
                let image = if size >= long {
                    full.image.clone()
                } else {
                    let from = lying.as_ref().unwrap_or(&full.image);
                    Arc::new(fit(from, size, size, Filter::Box).into_oriented(orientation))
                };
                let m = DecodedSource {
                    image,
                    ..full.clone()
                };
                made.push((size, m.clone()));
                m
            }
        };
        job.source = SourceRef::Loaded(Box::new(source));
    }
}

/// The long edge of a raw's picture and how the camera was held, for a raw the loader treats alike at every
/// size (a DNG may bring a profile measured on the shrunk picture).
fn plain_raw(path: &str) -> Option<(usize, Orientation)> {
    let bytes = std::fs::read(path).ok()?;
    lightcraft_raw::probe(&bytes)?;
    let info = lightcraft_raw::probe_info(&bytes).ok()?;
    if info.format == lightcraft_raw::RawFormat::Dng || (info.pixel_aspect - 1.0).abs() > 1e-6 {
        return None;
    }
    let (w, h) = info.developed_size();
    Some((w.max(h), info.orientation))
}

/// Whether the loader might bin the mosaic of a raw `long` pixels across for `max_edge`, whatever its filter
/// pattern (`lightcraft_engine::files::bin_factor`): rather yes than wrongly no.
fn may_bin(long: usize, max_edge: usize) -> bool {
    let need = max_edge.saturating_mul(3) / 4;
    [2usize, 3, 4, 6, 8].into_iter().any(|k| {
        let binned = long / k;
        binned >= max_edge.saturating_mul(9) / 10 || (k == 3 && binned >= need)
    })
}

/// The small pictures of a series as they were decoded, kept while the same frames are developed again and again
/// with other settings: decoding is most of the time for a small render. A render from one is the very one it
/// would be from the file.
pub struct Kept {
    frames: Vec<Mutex<Option<(usize, DecodedSource)>>>,
    /// Bytes left for them.
    room: Mutex<usize>,
}

impl Kept {
    /// For a series of `frames`, in at most `bytes` of memory; frames beyond that are decoded every time.
    #[must_use]
    pub fn new(frames: usize, bytes: usize) -> Self {
        Self {
            frames: (0..frames).map(|_| Mutex::new(None)).collect(),
            room: Mutex::new(bytes),
        }
    }

    /// Lets `job` (of `frame`) start from the decoded picture: the one kept, or the file's, kept from now on.
    pub fn load(&self, frame: usize, job: &mut RenderJob) {
        let Some((_, size)) = wanted(job) else { return };
        let Some(Ok(mut slot)) = self.frames.get(frame).map(Mutex::lock) else {
            return;
        };
        let source = match &*slot {
            Some((s, source)) if *s == size => source.clone(),
            _ => {
                // (a file that cannot be read fails in the render, with its own words)
                let Ok(source) = job.source.load_source() else {
                    return;
                };
                let bytes = source.image.width * source.image.height * 12;
                if let Ok(mut room) = self.room.lock()
                    && let Some(left) = room.checked_sub(bytes)
                {
                    *room = left;
                    *slot = Some((size, source.clone()));
                }
                source
            }
        };
        job.source = SourceRef::Loaded(Box::new(source));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_the_loader_bins_for_go_their_own_way() {
        // 24 MP: 4K asks for 4802, an upright Full HD for 3602, a small one for 2002.
        assert!(!may_bin(6000, 4802));
        assert!(!may_bin(6000, 3602));
        assert!(may_bin(6000, 2002));
        assert!(may_bin(6000, 3000));
    }
}
