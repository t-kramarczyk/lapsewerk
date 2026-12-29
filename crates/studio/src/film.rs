//! Several series in one film, one after the other: a hard cut or a soft transition between them,
//! and a fade from and to black at its start and end (a single series can have those too).
//!
//! Each series renders as it would by itself, its frames going into one [`Film`] instead of a movie
//! of its own. A transition overlaps the last frames of one series with the first of the next, mixed
//! in linear light, as two lights add up: a mix of the encoded values would dip in brightness halfway.

use std::collections::VecDeque;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use lapsewerk_core::hdr::{LightLevel, Signal, encode_frame, linear_table, signal_table};
use lapsewerk_video::frames::FrameFormat;
use lapsewerk_video::{Encoder, FrameWriter, Transfer, VideoSettings};

/// A fade from black at the start and to black at the end, in video frames (0: none).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Fade {
    pub start: usize,
    pub end: usize,
}

impl Fade {
    #[must_use]
    pub fn is_off(self) -> bool {
        self == Self::default()
    }

    /// How bright frame `i` of `total` shows: 0 (black: the first of a fade in, the last of a fade
    /// out) to 1. Fades longer than the film together are shortened to meet.
    #[must_use]
    pub fn level(self, i: usize, total: usize) -> f32 {
        let (mut a, mut b) = (self.start as f64, self.end as f64);
        let room = total as f64;
        if a + b > room {
            let k = room / (a + b);
            (a, b) = (a * k, b * k);
        }
        let up = if a > 0.0 { i as f64 / a } else { 1.0 };
        let left = total.saturating_sub(i + 1) as f64;
        let down = if b > 0.0 { left / b } else { 1.0 };
        up.min(down).clamp(0.0, 1.0) as f32
    }
}

/// A frame at `level` of its brightness: the encoded values scaled, which the eye sees as an even
/// fade (scaled in linear light it would stay bright for long and then drop).
#[must_use]
pub fn dimmed(rgb: &[u16], level: f32) -> Vec<u16> {
    let k = (f64::from(level.clamp(0.0, 1.0)) * 65536.0).round() as u64;
    rgb.iter()
        .map(|v| ((u64::from(*v) * k + 32768) >> 16) as u16)
        .collect()
}

/// Dims frames for a fade in the video's curve. SDR frames are scaled as they are encoded ([`dimmed`]). An HDR
/// frame is carried as light by its peak on the sRGB curve, whose foot is a straight line: scaled there, the
/// dark tones would drop to black at once in the HDR signal. So its signal is scaled instead.
pub struct Dimmer {
    /// Carried value to HDR signal, rising.
    signal: Option<Vec<u16>>,
}

impl Dimmer {
    #[must_use]
    pub fn new(transfer: Transfer) -> Self {
        Self {
            signal: match transfer {
                Transfer::Pq { peak } => Some(signal_table(Signal::Pq, peak)),
                Transfer::Hlg { peak } => Some(signal_table(Signal::Hlg, peak)),
                _ => None,
            },
        }
    }

    /// The frame at `level` (0..1) of its brightness.
    #[must_use]
    pub fn at(&self, rgb: &[u16], level: f32) -> Vec<u16> {
        let Some(signal) = &self.signal else {
            return dimmed(rgb, level);
        };
        if level >= 1.0 {
            return rgb.to_vec();
        }
        let level = f64::from(level.max(0.0));
        // The carried value for each: the one whose signal comes nearest.
        let table: Vec<u16> = signal
            .iter()
            .map(|s| {
                let wanted = f64::from(*s) * level;
                let i = signal.partition_point(|x| f64::from(*x) < wanted);
                let far = |i: usize| signal.get(i).map_or(f64::MAX, |x| (f64::from(*x) - wanted).abs());
                let i = if i > 0 && far(i - 1) <= far(i) { i - 1 } else { i };
                u16::try_from(i).unwrap_or(u16::MAX)
            })
            .collect();
        rgb.iter()
            .map(|v| table.get(usize::from(*v)).copied().unwrap_or(0))
            .collect()
    }
}

/// `seconds` in frames at the video's rate, rounded.
#[must_use]
pub fn seconds_to_frames(seconds: f64, v: &VideoSettings) -> usize {
    let n = seconds.max(0.0) * f64::from(v.fps_num) / f64::from(v.fps_den.max(1));
    if n.is_finite() { n.round() as usize } else { 0 }
}

/// How a film of several series is made.
#[derive(Clone, Debug)]
pub struct FilmSettings {
    pub out: PathBuf,
    pub video: VideoSettings,
    /// A folder of frames instead of a movie.
    pub sequence: bool,
    pub frame_format: FrameFormat,
    pub overwrite: bool,
    /// The transition between two series in frames (0: a hard cut).
    pub transition: usize,
    pub fade: Fade,
}

enum Target {
    Movie(Encoder),
    Frames(FrameWriter),
}

/// A frame waiting for the next series, in memory or in the film's own file.
enum Held {
    Memory(Vec<u16>),
    File(u64),
}

/// The most memory the frames of a transition take; those beyond wait in a file.
const HELD_BYTES: usize = 1_500_000_000;

/// A series in the film: its first and last frame there (from 0), the transition into it included.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scene {
    pub from: usize,
    pub to: usize,
    /// Frames it shares with the series before.
    pub overlap: usize,
}

/// A film being written.
pub struct Film {
    target: Target,
    set: FilmSettings,
    /// Encoded value to linear light, for the video's curve.
    linear: Vec<f32>,
    peak: f32,
    dimmer: Dimmer,
    held: VecDeque<Held>,
    spool: Option<std::fs::File>,
    spooled: u64,
    written: usize,
    /// The film's length, once its last series has begun.
    total: Option<usize>,
    fade_out: usize,
    scenes: Vec<Scene>,
    /// The series now: its length, the frames of it so far, those mixed with the one before and
    /// those held back for the one after.
    len: usize,
    at: usize,
    lead: usize,
    hold: usize,
    /// The first value of each frame written.
    #[cfg(test)]
    seen: Vec<u16>,
}

impl Film {
    /// # Errors
    /// When the movie or the folder cannot be written.
    pub fn create(set: FilmSettings) -> Result<Self, String> {
        let target = if set.sequence {
            // Told apart from the frames of any series alone: a film does not go on from them.
            let text = format!("film of several series {:?}\n\n", set.video);
            Target::Frames(
                FrameWriter::create_as(&set.out, set.video, set.frame_format, set.overwrite, false, &text)
                    .map_err(|e| e.to_string())?,
            )
        } else {
            if let Some(d) = set.out.parent().filter(|d| !d.as_os_str().is_empty()) {
                std::fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
            }
            Target::Movie(Encoder::create(&set.out, set.video, set.overwrite).map_err(|e| e.to_string())?)
        };
        let peak = match set.video.transfer {
            Transfer::Pq { peak } | Transfer::Hlg { peak } => peak,
            _ => 1.0,
        };
        Ok(Self {
            target,
            linear: linear_table(peak),
            peak,
            dimmer: Dimmer::new(set.video.transfer),
            held: VecDeque::new(),
            spool: None,
            spooled: 0,
            written: 0,
            total: None,
            fade_out: 0,
            scenes: Vec::new(),
            len: 0,
            at: 0,
            lead: 0,
            hold: 0,
            #[cfg(test)]
            seen: Vec::new(),
            set,
        })
    }

    #[must_use]
    pub fn settings(&self) -> &FilmSettings {
        &self.set
    }

    #[must_use]
    pub fn scenes(&self) -> &[Scene] {
        &self.scenes
    }

    /// The next series, of `frames` video frames; `last` when none follows. A transition takes at
    /// most half of either series.
    ///
    /// # Errors
    /// When a frame held back cannot be written.
    pub fn begin(&mut self, frames: usize, last: bool) -> Result<(), String> {
        self.lead = self.held.len().min(frames / 2);
        while self.held.len() > self.lead {
            self.write_held()?;
        }
        self.hold = if last {
            0
        } else {
            self.set.transition.min(frames / 2)
        };
        (self.len, self.at) = (frames, 0);
        if let Some(s) = self.scenes.last_mut() {
            s.to = (self.written + self.lead).saturating_sub(1);
        }
        self.scenes.push(Scene {
            from: self.written,
            to: (self.written + frames).saturating_sub(1),
            overlap: self.lead,
        });
        if last {
            self.total = Some(self.written + frames);
            // Only within the last series: its length alone is known by now.
            self.fade_out = self.set.fade.end.min(frames);
        }
        Ok(())
    }

    /// Frames of the series now so far.
    #[must_use]
    pub fn in_scene(&self) -> usize {
        self.at
    }

    /// The next frame of the series now.
    ///
    /// # Errors
    /// When it cannot be written.
    pub fn push(&mut self, rgb: &[u16], width: usize) -> Result<(), String> {
        let v = self.set.video;
        if width != v.width || rgb.len() != v.width * v.height * 3 {
            return Err(format!(
                "a frame does not have the film's size {}x{}",
                v.width, v.height
            ));
        }
        let i = self.at;
        self.at += 1;
        if i < self.lead
            && let Some(h) = self.held.pop_front()
        {
            let before = self.take(h)?;
            // Even steps, none of them a repeat of either side.
            let w = (i + 1) as f32 / (self.lead + 1) as f32;
            let mixed = self.mix(&before, rgb, w);
            return self.write(&mixed);
        }
        if i + self.hold >= self.len {
            let h = self.hold_back(rgb)?;
            self.held.push_back(h);
            return Ok(());
        }
        self.write(rgb)
    }

    fn mix(&self, a: &[u16], b: &[u16], w: f32) -> Vec<u16> {
        let at = |v: u16| self.linear.get(usize::from(v)).copied().unwrap_or(0.0);
        let mixed: Vec<f32> = a
            .iter()
            .zip(b)
            .map(|(a, b)| at(*a) * (1.0 - w) + at(*b) * w)
            .collect();
        encode_frame(&mixed, self.peak)
    }

    fn hold_back(&mut self, rgb: &[u16]) -> Result<Held, String> {
        let bytes = rgb.len() * 2;
        if (self.held.len() + 1) * bytes <= HELD_BYTES {
            return Ok(Held::Memory(rgb.to_vec()));
        }
        let io = |e: std::io::Error| format!("the film's transition: {e}");
        if self.spool.is_none() {
            self.spool = Some(own_file(&self.set.out).map_err(io)?);
        }
        let at = self.spooled;
        self.spooled += 1;
        let data: Vec<u8> = rgb.iter().flat_map(|v| v.to_le_bytes()).collect();
        if let Some(f) = &mut self.spool {
            f.seek(SeekFrom::Start(at * bytes as u64)).map_err(io)?;
            f.write_all(&data).map_err(io)?;
        }
        Ok(Held::File(at))
    }

    fn take(&mut self, h: Held) -> Result<Vec<u16>, String> {
        let at = match h {
            Held::Memory(v) => return Ok(v),
            Held::File(at) => at,
        };
        let v = self.set.video;
        let mut data = vec![0u8; v.width * v.height * 6];
        let io = |e: std::io::Error| format!("the film's transition: {e}");
        let f = self.spool.as_mut().ok_or("the film's transition is gone")?;
        f.seek(SeekFrom::Start(at * data.len() as u64)).map_err(io)?;
        f.read_exact(&mut data).map_err(io)?;
        // All read: the next transition starts the file again.
        if at + 1 == self.spooled {
            self.spooled = 0;
        }
        Ok(data
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_le_bytes(*c))
            .collect())
    }

    fn write_held(&mut self) -> Result<(), String> {
        match self.held.pop_front() {
            Some(h) => {
                let f = self.take(h)?;
                self.write(&f)
            }
            None => Ok(()),
        }
    }

    fn write(&mut self, rgb: &[u16]) -> Result<(), String> {
        let fade = Fade {
            start: self.set.fade.start,
            end: self.fade_out,
        };
        // Its end not known yet: far away.
        let level = fade.level(self.written, self.total.unwrap_or(usize::MAX / 4));
        self.written += 1;
        let width = self.set.video.width;
        let dim;
        let rgb = if level < 1.0 {
            dim = self.dimmer.at(rgb, level);
            &dim
        } else {
            rgb
        };
        #[cfg(test)]
        self.seen.push(rgb.first().copied().unwrap_or(0));
        match &mut self.target {
            Target::Movie(e) => e.push(rgb, width, 0, 0),
            Target::Frames(w) => w.push(rgb, width, 0, 0),
        }
        .map_err(|e| e.to_string())
    }

    /// Ends the film: its path, its frames and, for PQ, its light level.
    ///
    /// # Errors
    /// When it cannot be written to the end.
    pub fn finish(mut self) -> Result<(PathBuf, usize, Option<LightLevel>), String> {
        while !self.held.is_empty() {
            self.write_held()?;
        }
        let light = match &self.target {
            Target::Movie(e) => e.light_level(),
            Target::Frames(w) => w.light_level(),
        };
        let path = match self.target {
            Target::Movie(e) => e.finish().map_err(|e| e.to_string())?,
            Target::Frames(w) => w.finish_checked().map_err(|e| e.to_string())?,
        };
        Ok((path, self.written, light))
    }
}

/// A file of the film's own beside it, without a name where the system allows it: gone with the
/// process, however that ends.
fn own_file(out: &Path) -> std::io::Result<std::fs::File> {
    let dir = out
        .parent()
        .filter(|d| !d.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let path = dir.join(format!(".lapsewerk-film-{}.tmp", std::process::id()));
    let mut open = std::fs::OpenOptions::new();
    open.read(true).write(true).create_new(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // FILE_FLAG_DELETE_ON_CLOSE
        open.custom_flags(0x0400_0000);
    }
    let f = open.open(&path)?;
    #[cfg(unix)]
    std::fs::remove_file(&path)?;
    Ok(f)
}

#[cfg(test)]
mod tests {
    use super::*;
    use lapsewerk_core::regional::{linear_to_srgb, srgb_to_linear};

    fn video() -> VideoSettings {
        VideoSettings {
            width: 32,
            height: 16,
            fps_num: 25,
            fps_den: 1,
            codec: lapsewerk_video::Codec::Hevc,
            bitrate: None,
            transfer: Transfer::Srgb,
            timecode: None,
            drop_frame: false,
        }
    }

    fn film(name: &str, transition: usize, fade: Fade) -> (Film, PathBuf) {
        let out = std::env::temp_dir().join(format!("lapsewerk-film-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&out);
        let f = Film::create(FilmSettings {
            out: out.clone(),
            video: video(),
            sequence: true,
            frame_format: FrameFormat::Tiff,
            overwrite: true,
            transition,
            fade,
        })
        .unwrap();
        (f, out)
    }

    fn scene(f: &mut Film, frames: usize, value: u16, last: bool) {
        f.begin(frames, last).unwrap();
        for _ in 0..frames {
            f.push(&vec![value; 32 * 16 * 3], 32).unwrap();
        }
    }

    #[test]
    fn a_fade_starts_and_ends_black_and_never_jumps() {
        let f = Fade { start: 10, end: 20 };
        let v: Vec<f32> = (0..100).map(|i| f.level(i, 100)).collect();
        assert_eq!((v[0], v[10], v[79], v[99]), (0.0, 1.0, 1.0, 0.0));
        assert!(v.windows(2).all(|w| (w[0] - w[1]).abs() < 0.11));
        // Longer than the film: they meet.
        let v: Vec<f32> = (0..9).map(|i| f.level(i, 9)).collect();
        assert!(v[0] == 0.0 && v[8] == 0.0 && v.iter().all(|x| *x <= 1.0));
        assert_eq!(Fade::default().level(5, 9), 1.0);
        assert_eq!(dimmed(&[65535, 1000], 1.0), [65535, 1000]);
        assert_eq!(dimmed(&[65535, 1000], 0.0), [0, 0]);
    }

    #[test]
    fn an_hdr_fade_is_as_even_as_an_sdr_one() {
        // A dark and a middle tone and the light of a lamp, in the signal the viewer gets.
        for transfer in [Transfer::Pq { peak: 8.0 }, Transfer::Hlg { peak: 4.0 }] {
            let (signal, peak) = match transfer {
                Transfer::Hlg { peak } => (Signal::Hlg, peak),
                Transfer::Pq { peak } => (Signal::Pq, peak),
                _ => unreachable!(),
            };
            let table = signal_table(signal, peak);
            let dimmer = Dimmer::new(transfer);
            for light in [0.01f32, 0.1, 1.0, 3.0] {
                let v = encode_frame(&[light], peak);
                let full = f32::from(table[usize::from(v[0])]);
                let mut last = 0.0;
                for i in 0..=12u8 {
                    let level = f32::from(i) / 12.0;
                    let share = f32::from(table[usize::from(dimmer.at(&v, level)[0])]) / full;
                    assert!(
                        (share - level).abs() < 0.04,
                        "{transfer:?} {light}: {share} at {level}"
                    );
                    assert!(share >= last);
                    last = share;
                }
                assert_eq!(dimmer.at(&v, 0.0), [0]);
                assert_eq!(dimmer.at(&v, 1.0), v);
            }
        }
        // SDR as it was.
        assert_eq!(
            Dimmer::new(Transfer::Srgb).at(&[40_000, 7], 0.3),
            dimmed(&[40_000, 7], 0.3)
        );
    }

    #[test]
    fn a_cut_keeps_every_frame_as_it_is() {
        let (mut f, out) = film("cut", 0, Fade::default());
        scene(&mut f, 5, 10_000, false);
        scene(&mut f, 4, 40_000, true);
        assert_eq!(f.scenes()[1].from, 5);
        let v = f.seen.clone();
        let (_, n, _) = f.finish().unwrap();
        assert_eq!(n, 9);
        assert_eq!(v, [vec![10_000; 5], vec![40_000; 4]].concat());
        let _ = std::fs::remove_dir_all(out);
    }

    #[test]
    fn a_transition_mixes_light_and_shortens_the_film_by_its_length() {
        let (mut f, out) = film("mix", 4, Fade::default());
        scene(&mut f, 10, 10_000, false);
        scene(&mut f, 10, 40_000, false);
        // Shorter than twice the transition: half of it.
        scene(&mut f, 5, 40_000, true);
        assert_eq!(f.scenes()[2].overlap, 2);
        let v = f.seen.clone();
        let (_, n, _) = f.finish().unwrap();
        assert_eq!(n, 10 + 10 + 5 - 4 - 2);
        let light = |v: u16| srgb_to_linear(f32::from(v) / 65535.0);
        for i in 0..4 {
            let w = (i + 1) as f32 / 5.0;
            let expected = linear_to_srgb(light(10_000) * (1.0 - w) + light(40_000) * w) * 65535.0;
            assert!((f32::from(v[6 + i]) - expected).abs() < 20.0, "{i}: {}", v[6 + i]);
        }
        // The same light on both sides: no dip in the middle.
        assert!(v[10..].iter().all(|x| x.abs_diff(40_000) < 20), "{v:?}");
        let _ = std::fs::remove_dir_all(out);
    }

    #[test]
    fn the_film_ends_black() {
        let (mut f, out) = film("fade", 2, Fade { start: 3, end: 4 });
        scene(&mut f, 8, 30_000, false);
        scene(&mut f, 8, 30_000, true);
        let v = f.seen.clone();
        f.finish().unwrap();
        assert_eq!((v.len(), v[0], v[13]), (14, 0, 0));
        assert!(v[4..9].iter().all(|x| x.abs_diff(30_000) < 20), "{v:?}");
        assert!(v[9..].windows(2).all(|w| w[1] <= w[0]));
        let _ = std::fs::remove_dir_all(out);
    }

    #[test]
    fn frames_held_in_a_file_come_back_as_they_were() {
        let (mut f, out) = film("spool", 3, Fade::default());
        f.spool = Some(own_file(&out).unwrap());
        let frame: Vec<u16> = (0..32 * 16 * 3).map(|i| i as u16 * 40).collect();
        let bytes: Vec<u8> = frame.iter().flat_map(|v| v.to_le_bytes()).collect();
        f.spool.as_mut().unwrap().write_all(&bytes).unwrap();
        f.spooled = 1;
        assert_eq!(f.take(Held::File(0)).unwrap(), frame);
        assert_eq!(f.spooled, 0);
        drop(f);
        let _ = std::fs::remove_dir_all(out);
    }
}
