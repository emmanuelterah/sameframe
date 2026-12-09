//! Pixel-level divergence statistics for one pass.

use sameframe_hash::HashPolicy;
use sameframe_image::Aov;
use sameframe_numeric::ulp::ulp_distance;
use serde::{Deserialize, Serialize};

/// ULP histogram buckets: 0, 1, 2–3, 4–15, 16–255, 256–65535, ≥65536.
pub const ULP_BUCKETS: [&str; 7] = ["0", "1", "2-3", "4-15", "16-255", "256-65535", ">=65536"];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PixelDiff {
    pub width: u32,
    pub height: u32,
    pub channels: u32,
    pub differing_samples: u64,
    pub differing_pixels: u64,
    pub fraction_pixels: f64,
    pub max_ulp: u32,
    pub max_abs: f64,
    pub mean_abs: f64,
    /// Inclusive bounding box `(x0, y0, x1, y1)` of differing pixels.
    pub bbox: Option<(u32, u32, u32, u32)>,
    pub ulp_histogram: [u64; 7],
}

fn bucket(u: u32) -> usize {
    match u {
        0 => 0,
        1 => 1,
        2..=3 => 2,
        4..=15 => 3,
        16..=255 => 4,
        256..=65_535 => 5,
        _ => 6,
    }
}

/// Compares two same-shaped AOVs under `policy` (so ±0 / NaN payloads are
/// treated consistently with the digests). Returns `None` on shape mismatch.
#[must_use]
#[allow(clippy::cast_precision_loss)]
pub fn pixel_diff(a: &Aov, b: &Aov, policy: HashPolicy) -> Option<PixelDiff> {
    if !a.same_shape(b) {
        return None;
    }
    let ch = a.channels as usize;
    let mut d = PixelDiff {
        width: a.width,
        height: a.height,
        channels: a.channels,
        differing_samples: 0,
        differing_pixels: 0,
        fraction_pixels: 0.0,
        max_ulp: 0,
        max_abs: 0.0,
        mean_abs: 0.0,
        bbox: None,
        ulp_histogram: [0; 7],
    };
    let mut sum_abs = 0.0f64;
    for (p, (pa, pb)) in a
        .data
        .chunks_exact(ch)
        .zip(b.data.chunks_exact(ch))
        .enumerate()
    {
        let mut pixel_differs = false;
        for (&x, &y) in pa.iter().zip(pb) {
            if policy.canonicalise(x) == policy.canonicalise(y) {
                d.ulp_histogram[0] += 1;
                continue;
            }
            pixel_differs = true;
            d.differing_samples += 1;
            let u = ulp_distance(x, y);
            d.ulp_histogram[bucket(u)] += 1;
            d.max_ulp = d.max_ulp.max(u);
            let abs = (f64::from(x) - f64::from(y)).abs();
            if abs.is_finite() {
                d.max_abs = d.max_abs.max(abs);
                sum_abs += abs;
            }
        }
        if pixel_differs {
            d.differing_pixels += 1;
            let p = u32::try_from(p).unwrap_or(u32::MAX);
            let (x, y) = (p % a.width, p / a.width);
            d.bbox = Some(match d.bbox {
                None => (x, y, x, y),
                Some((x0, y0, x1, y1)) => (x0.min(x), y0.min(y), x1.max(x), y1.max(y)),
            });
        }
    }
    let n_px = u64::from(a.width) * u64::from(a.height);
    d.fraction_pixels = if n_px > 0 {
        d.differing_pixels as f64 / n_px as f64
    } else {
        0.0
    };
    d.mean_abs = if d.differing_samples > 0 {
        sum_abs / d.differing_samples as f64
    } else {
        0.0
    };
    Some(d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stats_and_bbox() {
        let a = Aov::new(4, 2, 1, vec![1.0; 8]).expect("a");
        let mut b = a.clone();
        b.data[5] = f32::from_bits(1.0f32.to_bits() + 2); // (1,1), 2 ULP
        let d = pixel_diff(&a, &b, HashPolicy::Canonical).expect("same shape");
        assert_eq!(d.differing_pixels, 1);
        assert_eq!(d.max_ulp, 2);
        assert_eq!(d.bbox, Some((1, 1, 1, 1)));
        assert_eq!(d.ulp_histogram[2], 1);
    }
}

/// A pixel diff labelled with its pass, for reports.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PassDiffLine {
    pub pass: sameframe_core::PassName,
    pub diff: PixelDiff,
}
