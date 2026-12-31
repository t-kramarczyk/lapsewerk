//! One render, several outputs: further movies or frame sequences of the same series in another size,
//! crop or format, made in the same go as the first.
//!
//! What the look and the light are made of (deflicker, day to night, repairs, noise reduction …) is the
//! same for all of them; an [`Extra`] says only what its file has of its own. As text (`--also`):
//! `size=1080x1920,position=0.4:0.5,codec=hevc,out=FILE.mov`; `out` comes last and takes the rest.

use std::path::{Path, PathBuf};

use lapsewerk_develop::{DevelopPlan, Sequence};
use lapsewerk_video::frames::FrameFormat;
use lapsewerk_video::{Codec, Transfer};

use crate::{Analysis, Corrected, MeasureSettings, RenderArgs, Reporter};

/// An output besides the first; what is `None` is as in the first.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Extra {
    pub out: PathBuf,
    pub size: Option<(usize, usize)>,
    /// Crop position, 0..1 from the left and from the top.
    pub position: Option<(f64, f64)>,
    pub kind: Option<Kind>,
    /// Bits a second (HEVC only).
    pub bitrate: Option<u64>,
    /// The curve when it is not the usual one of the format (Rec. 709 for ProRes and frames, sRGB for
    /// HEVC). An HDR render is HDR in every output.
    pub curve: Option<Transfer>,
    /// A movie lying there is replaced even where the first output goes on after stopped frames (the app,
    /// which asked; not part of the text).
    pub replace: bool,
}

/// A movie by its codec or a folder of frames by their format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Movie(Codec),
    Frames(FrameFormat),
}

impl Kind {
    /// As `--also` has it.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Movie(Codec::ProRes422Hq) => "prores422hq",
            Self::Movie(Codec::ProRes422) => "prores422",
            Self::Movie(Codec::ProRes4444) => "prores4444",
            Self::Movie(Codec::Hevc) => "hevc",
            Self::Frames(FrameFormat::Tiff) => "tiff",
            Self::Frames(FrameFormat::Dpx) => "dpx",
            Self::Frames(FrameFormat::Exr) => "exr",
        }
    }

    /// Parses [`Self::word`].
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        Codec::parse(s)
            .map(Self::Movie)
            .or_else(|| FrameFormat::parse(s).map(Self::Frames))
    }

    /// What a render makes.
    #[must_use]
    pub fn of(args: &RenderArgs) -> Self {
        if args.sequence {
            Self::Frames(args.frame_format)
        } else {
            Self::Movie(args.video.codec)
        }
    }

    fn usual_curve(self) -> Transfer {
        match self {
            Self::Movie(Codec::Hevc) => Transfer::Srgb,
            _ => Transfer::Rec709,
        }
    }
}

impl Extra {
    /// Reads `size=WxH,position=X:Y,codec=…,bitrate=…,curve=srgb|709,out=PATH` (`out` last; all but it
    /// may be left out).
    ///
    /// # Errors
    /// What is wrong, in words.
    pub fn parse(spec: &str) -> Result<Self, String> {
        let mut e = Self::default();
        let mut rest = spec;
        loop {
            let (key, after) = rest.split_once('=').ok_or_else(|| {
                format!(
                    "--also {spec}: expects such as size=1080x1920,position=0.5:0.5,codec=hevc,out=FILE.mov (out last)"
                )
            })?;
            let key = key.trim();
            if key == "out" {
                if after.is_empty() {
                    return Err(format!("--also {spec}: out needs a file or folder"));
                }
                e.out = PathBuf::from(after);
                break;
            }
            let (value, next) = after
                .split_once(',')
                .ok_or_else(|| format!("--also {spec}: out=FILE.mov is missing (it comes last)"))?;
            let value = value.trim();
            let wrong = |what: &str| format!("--also {key}={value}: {what}");
            match key {
                "size" => {
                    e.size = Some(
                        value
                            .split_once(['x', 'X', '×'])
                            .and_then(|(w, h)| Some((w.trim().parse().ok()?, h.trim().parse().ok()?)))
                            .ok_or_else(|| wrong("expects WIDTHxHEIGHT, such as 1080x1920"))?,
                    );
                }
                "position" => {
                    e.position = Some(
                        value
                            .split_once(':')
                            .and_then(|(x, y)| Some((x.trim().parse().ok()?, y.trim().parse().ok()?)))
                            .filter(|(x, y)| (0.0..=1.0).contains(x) && (0.0..=1.0).contains(y))
                            .ok_or_else(|| wrong("expects X:Y between 0 and 1, such as 0.5:0.3"))?,
                    );
                }
                "codec" => {
                    e.kind = Some(Kind::parse(value).ok_or_else(|| {
                        wrong("prores422hq, prores422, prores4444, hevc, or frames: tiff, dpx, exr")
                    })?);
                }
                "bitrate" => {
                    e.bitrate = Some(value.parse().map_err(|_| wrong("expects bits per second"))?);
                }
                "curve" => {
                    e.curve = Some(match value {
                        "srgb" => Transfer::Srgb,
                        "709" | "rec709" => Transfer::Rec709,
                        _ => return Err(wrong("srgb or 709")),
                    });
                }
                _ => {
                    return Err(format!(
                        "--also: `{key}` is not known (size, position, codec, bitrate, curve, out)"
                    ));
                }
            }
            rest = next;
        }
        if let Some(Kind::Frames(_)) = e.kind {
            if e.out.extension().is_some_and(|x| x.eq_ignore_ascii_case("mov")) {
                return Err(format!(
                    "--also {}: frames go into a folder (not a .mov)",
                    e.out.display()
                ));
            }
            if e.bitrate.is_some() {
                return Err("--also: bitrate belongs to codec=hevc".into());
            }
        }
        Ok(e)
    }

    /// Whether it is a movie by itself (beside frames, one without a codec is frames too).
    #[must_use]
    pub fn is_movie(&self) -> bool {
        matches!(self.kind, Some(Kind::Movie(_)))
    }

    /// As [`Self::parse`] reads it.
    #[must_use]
    pub fn text(&self) -> String {
        let mut s = String::new();
        if let Some((w, h)) = self.size {
            s.push_str(&format!("size={w}x{h},"));
        }
        if let Some((x, y)) = self.position {
            s.push_str(&format!("position={x}:{y},"));
        }
        if let Some(k) = self.kind {
            s.push_str(&format!("codec={},", k.word()));
        }
        if let Some(b) = self.bitrate {
            s.push_str(&format!("bitrate={b},"));
        }
        match self.curve {
            Some(Transfer::Srgb) => s.push_str("curve=srgb,"),
            Some(Transfer::Rec709) => s.push_str("curve=709,"),
            _ => {}
        }
        s.push_str(&format!("out={}", self.out.display()));
        s
    }

    /// The render arguments of this output: `first`'s but for what it has of its own. `first`'s in turn
    /// are those a render of this output alone would be given.
    #[must_use]
    pub fn args(&self, first: &RenderArgs) -> RenderArgs {
        let mut r = first.clone();
        r.out.clone_from(&self.out);
        if let Some((w, h)) = self.size {
            (r.video.width, r.video.height) = (w, h);
            r.auto_size = false;
        }
        if let Some(p) = self.position {
            r.position = p;
        }
        let kind = self.kind.unwrap_or_else(|| Kind::of(first));
        match kind {
            Kind::Movie(c) => {
                r.sequence = false;
                r.frame_format = FrameFormat::Tiff;
                r.video.codec = c;
                r.resume = false;
                r.overwrite |= self.replace;
            }
            Kind::Frames(f) => {
                r.sequence = true;
                r.frame_format = f;
                if f == FrameFormat::Tiff {
                    (r.video.timecode, r.video.drop_frame) = (None, false);
                }
            }
        }
        r.video.bitrate = match (self.bitrate, kind) {
            (Some(b), Kind::Movie(Codec::Hevc)) => Some(b),
            _ if kind == Kind::of(first) && self.size.is_none() => first.video.bitrate,
            _ => None,
        };
        if matches!(first.video.transfer, Transfer::Srgb | Transfer::Rec709) {
            r.video.transfer = self.curve.unwrap_or_else(|| {
                if kind == Kind::of(first) {
                    first.video.transfer
                } else {
                    kind.usual_curve()
                }
            });
        }
        r
    }
}

/// Whether the outputs go to places of their own; the first that does not, in words.
///
/// # Errors
/// When two write to the same file or folder, or one into another's folder of frames.
pub fn check_apart(outputs: &[&RenderArgs]) -> Result<(), String> {
    let whole = |p: &Path| std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf());
    // (a Mac's usual disk takes A.mov and a.mov for one file)
    let small = |p: &Path| PathBuf::from(whole(p).to_string_lossy().to_lowercase());
    for (k, a) in outputs.iter().enumerate() {
        for b in outputs.iter().skip(k + 1) {
            let (p, q) = (small(&a.out), small(&b.out));
            if p == q || (a.sequence && q.starts_with(&p)) || (b.sequence && p.starts_with(&q)) {
                return Err(format!(
                    "{} and {}: each output needs a file or folder of its own",
                    a.out.display(),
                    b.out.display()
                ));
            }
        }
    }
    Ok(())
}

/// The corrections for the output `render`, given those for the first output, `c`: the same ones, the way
/// a render of it alone would work them out. Only a crop set in the keyframes, cut differently for another
/// shape of video, needs them measured anew; dust is looked for at the output's own size.
///
/// # Errors
/// As [`crate::correct`].
pub fn corrected_for(
    seq: &mut Sequence,
    plan: &DevelopPlan,
    a: &Analysis,
    opts: &MeasureSettings,
    c: &Corrected,
    render: &RenderArgs,
    rep: &dyn Reporter,
) -> Result<Corrected, String> {
    let mut r = render.clone();
    let look = c.render.base_look;
    let first = crate::framed_plan(seq, plan, look, (c.render.video.width, c.render.video.height));
    crate::upright(&mut r, c.size);
    let own = crate::framed_plan(seq, plan, look, (r.video.width, r.video.height));
    let same = plan
        .keyframes()
        .iter()
        .all(|&k| format!("{:?}", first.settings(k, 0.0)) == format!("{:?}", own.settings(k, 0.0)));
    if !same {
        r.verify = false;
        return crate::correct(seq, plan, a, opts, &r, rep);
    }
    // The automatic lift, as worked out.
    r.brightness.clone_from(&c.render.brightness);
    rep.note(&format!(
        "video:         {}×{}, position {:.2},{:.2} (corrections of the first output)",
        r.video.width, r.video.height, r.position.0, r.position.1
    ));
    crate::note_upscale(seq, &r, rep);
    let dust = if r.dust == crate::Dust::Off {
        None
    } else if r.dust == c.render.dust
        && (r.video.width, r.video.height) == (c.render.video.width, c.render.video.height)
    {
        c.dust.clone()
    } else {
        crate::dust::find(
            seq,
            &c.lively
                .as_ref()
                .map_or_else(|| own.clone(), |l| l.on(own.clone())),
            &c.offsets,
            r.jobs,
            (r.video.width, r.video.height),
            r.dust,
            rep,
        )?
    };
    Ok(Corrected {
        verified: None,
        verified_seen: None,
        dust,
        render: r,
        ..c.clone()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_output_is_read_as_it_is_written() {
        let e = Extra::parse(
            "size=1080x1920, position=0.4:0.5,codec=hevc,bitrate=20000000,out=/a b/tall, late=1.mov",
        )
        .unwrap();
        assert_eq!(e.size, Some((1080, 1920)));
        assert_eq!(e.position, Some((0.4, 0.5)));
        assert_eq!(e.kind, Some(Kind::Movie(Codec::Hevc)));
        assert_eq!(e.out, PathBuf::from("/a b/tall, late=1.mov"));
        assert_eq!(Extra::parse(&e.text()), Ok(e));
        let f = Extra::parse("codec=dpx,out=frames").unwrap();
        assert_eq!(f.kind, Some(Kind::Frames(FrameFormat::Dpx)));
        assert_eq!(Extra::parse(&f.text()), Ok(f));
        for wrong in [
            "tall.mov",
            "size=1080x1920",
            "size=big,out=a.mov",
            "position=2:0,out=a.mov",
            "codec=gif,out=a.mov",
            "codec=tiff,out=a.mov",
            "fps=30,out=a.mov",
            "out=",
        ] {
            assert!(Extra::parse(wrong).is_err(), "{wrong}");
        }
    }
}
