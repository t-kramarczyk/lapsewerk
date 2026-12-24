//! White balance over time.
//!
//! A camera on auto white balance sets each photo's white a little differently: a time-lapse made
//! of them flickers in colour, warmer and cooler from frame to frame. [`smooth`] evens the
//! temperature and tint along the frames as the deflicker evens the brightness: a robust local
//! linear fit over about two seconds of video ([`sigma_for_fps`]), so a slow change (day into
//! dusk into night) stays and a frame whose white jumped is pulled back to its neighbours. Frames
//! whose white balance was set by hand (anchors) keep exactly their value; the frames between
//! follow.
//!
//! Temperature is smoothed in mired (1 000 000 / kelvin), where equal steps look about equally
//! large: 100 K at 3000 K is a far larger change of colour than 100 K at 7000 K.

use crate::smooth;

/// Whether the white balance is smoothed over the frames.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WbSmooth {
    /// Smoothed when it changes from frame to frame (the camera's auto white balance), else left.
    #[default]
    Auto,
    /// Always smoothed where it follows the camera.
    On,
    /// Never: each frame as its settings say.
    Off,
}

impl WbSmooth {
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
}

/// The span of video (seconds) the smoothing reaches over: as long as a viewer takes in a change
/// of colour as one movement rather than a flicker.
pub const WINDOW_SECONDS: f64 = 2.0;

/// Below this frame-to-frame jitter (RMS of second differences) the temperature counts as steady,
/// in mired: keyframes blended smoothly stay far below it (under a hundredth), a camera's auto
/// white balance is far above (a few mired).
pub const STEADY_MIRED: f64 = 0.5;

/// The same for the tint (its slider's units).
pub const STEADY_TINT: f64 = 0.5;

/// Gaussian width (frames) of the smoothing for a video of `fps` frames a second: the kernel's
/// ±2 sigma span [`WINDOW_SECONDS`].
#[must_use]
pub fn sigma_for_fps(fps: f64) -> f64 {
    let fps = if fps.is_finite() && fps > 0.0 { fps } else { 25.0 };
    (fps * WINDOW_SECONDS / 4.0).max(1.0)
}

/// Kelvin to mired and back (the same formula both ways).
#[must_use]
pub fn mired(v: f64) -> f64 {
    1.0e6 / v
}

/// Frame-to-frame jitter: RMS of second differences (a steady trend contributes nothing); 0 for
/// fewer than three values.
#[must_use]
pub fn jitter(values: &[f64]) -> f64 {
    let d2: Vec<f64> = values
        .windows(3)
        .filter_map(|w| match w {
            [a, b, c] if a.is_finite() && b.is_finite() && c.is_finite() => Some(a - 2.0 * b + c),
            _ => None,
        })
        .collect();
    if d2.is_empty() {
        return 0.0;
    }
    (d2.iter().map(|v| v * v).sum::<f64>() / d2.len() as f64).sqrt()
}

/// `values` (one per frame) smoothed with a Gaussian width of `sigma` frames, robust against
/// single frames that jumped (two rounds of bisquare weights), each frame in `anchors` kept at
/// exactly its value: the smoothing's change is taken back there and, between two anchors, by
/// as much as a straight line between them says (before the first and after the last: as much
/// as at it). Without anchors the smoothed line itself.
#[must_use]
pub fn smooth(values: &[f64], anchors: &[usize], sigma: f64) -> Vec<f64> {
    let fit = smooth::robust_local_linear(values, sigma, 2);
    pin(values, &fit, anchors)
}

/// `fit` moved so it meets `values` at every anchor (see [`smooth`]).
fn pin(values: &[f64], fit: &[f64], anchors: &[usize]) -> Vec<f64> {
    let mut at: Vec<(usize, f64)> = anchors
        .iter()
        .filter_map(|&a| Some((a, fit.get(a)? - values.get(a)?)))
        .filter(|(_, d)| d.is_finite())
        .collect();
    at.sort_by_key(|(a, _)| *a);
    at.dedup_by_key(|(a, _)| *a);
    let (Some(&first), Some(&last)) = (at.first(), at.last()) else {
        return fit.to_vec();
    };
    let mut seg = 0;
    fit.iter()
        .enumerate()
        .map(|(i, f)| {
            let back = if i <= first.0 {
                first.1
            } else if i >= last.0 {
                last.1
            } else {
                while at.get(seg + 1).is_some_and(|(a, _)| *a < i) {
                    seg += 1;
                }
                match (at.get(seg), at.get(seg + 1)) {
                    (Some(&(a, da)), Some(&(b, db))) if b > a => {
                        da + (db - da) * (i - a) as f64 / (b - a) as f64
                    }
                    _ => last.1,
                }
            };
            f - back
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A slow drift with a frame-to-frame jitter on top (deterministic).
    fn drift_with_jitter(n: usize, jitter_size: f64) -> (Vec<f64>, Vec<f64>) {
        let slow: Vec<f64> = (0..n).map(|i| 180.0 + 60.0 * i as f64 / n as f64).collect();
        let mut s = 0x9e37_79b9_u64;
        let noisy = slow
            .iter()
            .map(|v| {
                s = s
                    .wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1_442_695_040_888_963_407);
                let u = (s >> 11) as f64 / (1_u64 << 53) as f64 * 2.0 - 1.0;
                v + jitter_size * u
            })
            .collect();
        (slow, noisy)
    }

    #[test]
    fn jitter_goes_and_the_slow_change_stays() {
        let (slow, noisy) = drift_with_jitter(400, 6.0);
        let out = smooth(&noisy, &[], sigma_for_fps(25.0));
        assert!(jitter(&out) < jitter(&noisy) / 20.0);
        let worst = out
            .iter()
            .zip(&slow)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0, f64::max);
        // Far closer to the slow drift than the jitter's size, ends included.
        assert!(worst < 2.0, "{worst}");
    }

    #[test]
    fn a_single_jump_is_pulled_back() {
        let mut v = vec![200.0; 200];
        if let Some(x) = v.get_mut(100) {
            *x = 240.0;
        }
        let out = smooth(&v, &[], 12.5);
        assert!(out.iter().all(|x| (x - 200.0).abs() < 0.5));
    }

    #[test]
    fn anchors_keep_their_value() {
        let (_, noisy) = drift_with_jitter(300, 6.0);
        let anchors = [0, 120, 299];
        let out = smooth(&noisy, &anchors, 12.5);
        for a in anchors {
            assert_eq!(out.get(a), noisy.get(a));
        }
        assert!(jitter(&out) < jitter(&noisy) / 5.0);
    }

    #[test]
    fn a_steady_or_straight_course_is_left_as_it_is() {
        let straight: Vec<f64> = (0..100).map(|i| 150.0 + 0.3 * f64::from(i)).collect();
        let out = smooth(&straight, &[], 12.5);
        assert!(out.iter().zip(&straight).all(|(a, b)| (a - b).abs() < 1e-9));
        assert!(jitter(&straight) < STEADY_MIRED);
    }
}
