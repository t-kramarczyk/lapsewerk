//! Coloured noise smoothed away in the dark parts of a finished frame: brightening a night and giving it colour also
//! brings out the speckles of the sensor's colour noise. Only the colour is smoothed, never the brightness, so
//! stars, leaves and edges stay as sharp as they are; and along the brightness (a guided filter), so the colour of
//! one thing does not run into the next.

/// Long edge of the smaller copy the smoothing is worked out in: as fine as speckles are seen in the video.
const EDGE: usize = 1280;
/// Radius of the averaging there (pixels).
const RADIUS: usize = 7;
/// Differences in brightness (encoded) below this are noise, not an edge.
const EVEN: f32 = 0.03;
/// Encoded brightness up to which all of it is smoothed, and from which nothing is (lamps, bright stars, the moon).
const DARK: (f32, f32) = (0.30, 0.55);

/// Smooths the colour of the dark parts of a 16-bit encoded frame (3 samples a pixel, `width` a row) by `amount`
/// (0..1). Its brightness stays.
pub fn calm(rgb: &mut [u16], width: usize, amount: f64) {
    let amount = amount.clamp(0.0, 1.0) as f32;
    let (px, _) = rgb.as_chunks_mut::<3>();
    let height = px.len().checked_div(width).unwrap_or(0);
    if amount <= 0.0 || !amount.is_finite() || width < 16 || height < 16 {
        return;
    }
    let step = width.max(height).div_ceil(EDGE).max(1);
    let (w, h) = (width.div_ceil(step), height.div_ceil(step));
    let parts = |p: &[u16; 3]| {
        let [r, g, b] = p.map(|v| f32::from(v) / 65535.0);
        let y = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        [y, r - y, b - y]
    };
    // The smaller copy: brightness, red and blue against it, averaged.
    let mut small = vec![[0.0f32; 3]; w * h];
    each_row(&mut small, w, |row, out| {
        let mut count = vec![0u32; w];
        for line in px.chunks(width).skip(row * step).take(step) {
            for (cell, n) in line.chunks(step).zip(out.iter_mut().zip(&mut count)) {
                for p in cell {
                    for (o, v) in n.0.iter_mut().zip(parts(p)) {
                        *o += v;
                    }
                    *n.1 += 1;
                }
            }
        }
        for (o, n) in out.iter_mut().zip(count) {
            *o = o.map(|v| v / n.max(1) as f32);
        }
    });
    // Colour as a straight line of the brightness around every pixel: its slope and its height, for both colours.
    let sums: Vec<[f32; 6]> = small
        .iter()
        .map(|&[y, r, b]| [y, r, b, y * y, y * r, y * b])
        .collect();
    let lines: Vec<[f32; 4]> = averaged(&sums, w)
        .iter()
        .map(|&[y, r, b, yy, yr, yb]| {
            let spread = (yy - y * y).max(0.0) + EVEN * EVEN;
            let (sr, sb) = ((yr - y * r) / spread, (yb - y * b) / spread);
            [sr, r - sr * y, sb, b - sb * y]
        })
        .collect();
    let lines = averaged(&lines, w);
    let at = |x: usize, y: usize| {
        lines
            .get(y.min(h - 1) * w + x.min(w - 1))
            .copied()
            .unwrap_or_default()
    };
    // Back at full size, between the lines around each pixel.
    each_row(px, width, |row, out| {
        let fy = ((row as f32 + 0.5) / step as f32 - 0.5).max(0.0);
        let (y0, ty) = (fy as usize, fy.fract());
        for (x, p) in out.iter_mut().enumerate() {
            let [y, r, b] = parts(p);
            let keep = ((y - DARK.0) / (DARK.1 - DARK.0)).clamp(0.0, 1.0);
            let much = amount * (1.0 - keep);
            if much <= 0.0 {
                continue;
            }
            let fx = ((x as f32 + 0.5) / step as f32 - 0.5).max(0.0);
            let (x0, tx) = (fx as usize, fx.fract());
            let corners = [at(x0, y0), at(x0 + 1, y0), at(x0, y0 + 1), at(x0 + 1, y0 + 1)];
            let weights = [(1.0 - tx) * (1.0 - ty), tx * (1.0 - ty), (1.0 - tx) * ty, tx * ty];
            let mut l = [0.0f32; 4];
            for (c, k) in corners.iter().zip(weights) {
                for (o, v) in l.iter_mut().zip(c) {
                    *o += v * k;
                }
            }
            let [sr, hr, sb, hb] = l;
            let r = r + (sr * y + hr - r) * much;
            let b = b + (sb * y + hb - b) * much;
            let g = -(0.2126 * r + 0.0722 * b) / 0.7152;
            *p = [r, g, b].map(|c| ((y + c) * 65535.0).round().clamp(0.0, 65535.0) as u16);
        }
    });
}

/// `f` for every row of `data` (`width` a row), on several threads.
fn each_row<T: Send>(data: &mut [T], width: usize, f: impl Fn(usize, &mut [T]) + Sync) {
    let threads = std::thread::available_parallelism().map_or(1, usize::from).min(8);
    let rows = data.len().div_ceil(width.max(1)).div_ceil(threads).max(1);
    std::thread::scope(|scope| {
        for (k, part) in data.chunks_mut(rows * width.max(1)).enumerate() {
            let f = &f;
            scope.spawn(move || {
                for (j, row) in part.chunks_mut(width.max(1)).enumerate() {
                    f(k * rows + j, row);
                }
            });
        }
    });
}

/// Every value averaged over the square of [`RADIUS`] around it (what of it lies in the frame), `w` a row.
fn averaged<const N: usize>(data: &[[f32; N]], w: usize) -> Vec<[f32; N]> {
    let h = data.len().checked_div(w).unwrap_or(0);
    let mut across = vec![[0.0f32; N]; data.len()];
    each_row(&mut across, w, |y, out| {
        let row = data.get(y * w..(y + 1) * w).unwrap_or_default();
        let mut sum = [0.0f64; N];
        let mut n = 0usize;
        let mut add = |v: Option<&[f32; N]>, sign: f64, n: &mut usize| {
            if let Some(v) = v {
                sum.iter_mut()
                    .zip(v)
                    .for_each(|(s, v)| *s += sign * f64::from(*v));
                *n = if sign > 0.0 { *n + 1 } else { *n - 1 };
            }
            sum
        };
        for x in 0..RADIUS {
            add(row.get(x), 1.0, &mut n);
        }
        for (x, o) in out.iter_mut().enumerate() {
            let mut sum = add(row.get(x + RADIUS), 1.0, &mut n);
            if let Some(gone) = x.checked_sub(RADIUS + 1) {
                sum = add(row.get(gone), -1.0, &mut n);
            }
            *o = sum.map(|s| (s / n.max(1) as f64) as f32);
        }
    });
    let mut out = vec![[0.0f32; N]; data.len()];
    each_row(&mut out, w, |y, out| {
        let (from, to) = (y.saturating_sub(RADIUS), (y + RADIUS + 1).min(h));
        for row in across.get(from * w..to * w).unwrap_or_default().chunks(w.max(1)) {
            for (o, v) in out.iter_mut().zip(row) {
                o.iter_mut().zip(v).for_each(|(o, v)| *o += v);
            }
        }
        let n = (to - from).max(1) as f32;
        for o in out.iter_mut() {
            *o = o.map(|v| v / n);
        }
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: usize = 96;
    const H: usize = 64;

    fn luma(p: &[u16; 3]) -> f64 {
        0.2126 * f64::from(p[0]) + 0.7152 * f64::from(p[1]) + 0.0722 * f64::from(p[2])
    }

    /// A dark frame, left half bluish and dark, right half reddish and lighter, with speckles of colour.
    fn speckled() -> Vec<u16> {
        let mut seed = 7u32;
        (0..W * H)
            .flat_map(|k| {
                let mut noise = || {
                    seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    f64::from(seed >> 16) / 65535.0 * 3000.0 - 1500.0
                };
                let base = if k % W < W / 2 {
                    [4000.0, 5000.0, 8000.0]
                } else {
                    [16000.0, 13000.0, 11000.0]
                };
                base.map(|b: f64| (b + noise()) as u16)
            })
            .collect()
    }

    fn spread(rgb: &[u16], cols: std::ops::Range<usize>) -> f64 {
        let v: Vec<f64> = rgb
            .as_chunks::<3>()
            .0
            .iter()
            .enumerate()
            .filter(|(k, _)| cols.contains(&(k % W)))
            .map(|(_, p)| f64::from(p[0]) - luma(p))
            .collect();
        let mean = v.iter().sum::<f64>() / v.len() as f64;
        (v.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / v.len() as f64).sqrt()
    }

    #[test]
    fn speckles_go_and_the_brightness_stays() {
        let before = speckled();
        let mut after = before.clone();
        calm(&mut after, W, 1.0);
        assert!(spread(&after, 4..40) < 0.4 * spread(&before, 4..40));
        for (a, b) in before.as_chunks::<3>().0.iter().zip(after.as_chunks::<3>().0) {
            assert!((luma(a) - luma(b)).abs() < 2.0, "{a:?} {b:?}");
        }
    }

    #[test]
    fn colours_do_not_run_over_an_edge() {
        let mut after = speckled();
        calm(&mut after, W, 1.0);
        let red = |x: usize| {
            (8..H - 8)
                .filter_map(|y| after.as_chunks::<3>().0.get(y * W + x))
                .map(|p| f64::from(p[0]) - luma(p))
                .sum::<f64>()
                / (H - 16) as f64
        };
        assert!((red(W / 2 - 2) - red(10)).abs() < 700.0);
        assert!((red(W / 2 + 1) - red(W - 10)).abs() < 700.0);
    }

    #[test]
    fn nothing_asked_for_and_bright_parts_stay_as_they_are() {
        let before = speckled();
        let mut after = before.clone();
        calm(&mut after, W, 0.0);
        assert_eq!(before, after);
        let bright: Vec<u16> = before.iter().map(|v| v + 40_000).collect();
        let mut after = bright.clone();
        calm(&mut after, W, 1.0);
        assert_eq!(bright, after);
    }
}
