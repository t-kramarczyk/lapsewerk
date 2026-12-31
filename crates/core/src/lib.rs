//! Lapsewerk core: the parts of a time-lapse workflow that do not depend on how a frame is developed.
//!
//! - [`sequence`]: frames, capture times, interval statistics and gaps.
//! - [`disc`]: the sun’s or the moon’s disc found in every frame, to hold it still.
//! - [`series`]: the series in a folder that holds more than one.
//! - [`exposure`]: exposure values from camera settings and the compensation that cancels the camera's
//!   exposure steps during a day-to-night ("holy grail") ramp.
//! - [`keyframes`]: develop settings set on a few frames, interpolated over every frame.
//! - [`deflicker`]: brightness measurement of developed frames and the per-frame correction that removes
//!   flicker while keeping the slow, intended change of light.
//! - [`starfield`]: temporal noise reduction of a night sky, following the stars.
//! - [`smooth`]: robust smoothing used by the above.
//! - [`whitebalance`]: the white balance smoothed over the frames (a camera's auto white balance
//!   flickers in colour).
//!
//! Every brightness quantity is in stops (log2), so corrections add up: the exposure of a frame is its
//! interpolated keyframe exposure, plus its ramp compensation, plus its deflicker correction.

pub mod astro;
pub mod blacks;
pub mod check;
pub mod chroma;
pub mod daynight;
pub mod defects;
pub mod deflicker;
pub mod disc;
pub mod dust;
pub mod exposure;
pub mod framing;
pub mod hdr;
pub mod keyframes;
pub mod meteor;
pub mod quality;
pub mod regional;
pub mod sequence;
pub mod series;
pub mod sharpen;
pub mod skymask;
pub mod smooth;
pub mod stabilize;
pub mod starfield;
pub mod temporal;
pub mod transient;
pub mod tween;
pub mod whitebalance;
