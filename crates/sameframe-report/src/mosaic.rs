//! Diff mosaic: left half = run A tone-mapped; right half = the same image
//! desaturated where pixels are bit-stable, and coloured by log₂(ULP) where
//! they "shimmer". The single visual the brief asks for.

use sameframe_hash::HashPolicy;
use sameframe_image::Aov;
use sameframe_numeric::ulp::ulp_distance;

/// Returns `(width, height, rgb8)` with width = 2 × input width.
#[must_use]
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]
pub fn diff_mosaic(a: &Aov, b: &Aov, policy: HashPolicy) -> Option<(u32, u32, Vec<u8>)> {
    if !a.same_shape(b) {
        return None;
    }
    let (w, h, ch) = (a.width, a.height, a.channels as usize);
    let tonemap = |v: f32| -> u8 {
        let x = v.max(0.0);
        let x = x / (1.0 + x); // Reinhard
        (x.powf(1.0 / 2.2) * 255.0).round().clamp(0.0, 255.0) as u8 // preview only; not a reproducible path
    };
    let mut out = vec![0u8; (2 * w * h * 3) as usize];
    for y in 0..h {
        for x in 0..w {
            let pa = a.pixel(x, y);
            let pb = b.pixel(x, y);
            let rgb: [u8; 3] = std::array::from_fn(|c| tonemap(pa[c.min(ch - 1)]));
            let max_ulp = pa
                .iter()
                .zip(pb)
                .filter(|(p, q)| policy.canonicalise(**p) != policy.canonicalise(**q))
                .map(|(p, q)| ulp_distance(*p, *q))
                .max()
                .unwrap_or(0);
            let li = ((y * 2 * w + x) * 3) as usize;
            out[li..li + 3].copy_from_slice(&rgb);
            let ri = ((y * 2 * w + w + x) * 3) as usize;
            let right = if max_ulp == 0 {
                let g = ((u16::from(rgb[0]) + u16::from(rgb[1]) + u16::from(rgb[2])) / 6) as u8; // dim grey
                [g, g, g]
            } else {
                let t = ((32 - max_ulp.leading_zeros()) as f32 / 32.0).clamp(0.15, 1.0); // log2 scale
                [255, (60.0 * (1.0 - t)) as u8, (255.0 * t) as u8] // magenta → hot pink as ULP grows
            };
            out[ri..ri + 3].copy_from_slice(&right);
        }
    }
    Some((2 * w, h, out))
}
