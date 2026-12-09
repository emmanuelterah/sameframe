//! # sameframe-hash
//!
//! Hashing floats naively is subtly wrong: a NaN has 2^23 bit patterns,
//! `+0.0 == -0.0` but their bits differ, and file formats differ in channel
//! order and padding. This crate defines one **canonical byte stream** per
//! pixel buffer and hashes it with BLAKE3:
//!
//! ```text
//! "sameframe/aov/v1" ‖ policy-tag ‖ width:u32le ‖ height:u32le ‖ channels:u32le ‖ samples:f32le…
//! ```
//!
//! Samples are row-major, top-left origin, interleaved channels. Readers in
//! `sameframe-image` are responsible for converting into that layout.
//!
//! [`tiles`] computes per-tile digests so the bisector can localise a
//! divergence spatially from hashes alone, without keeping full images.

pub mod policy;
pub mod tiles;

use sameframe_core::Digest;

pub use policy::HashPolicy;
pub use tiles::{TileDigests, tile_digests};

/// Borrowed view of an interleaved, row-major `f32` buffer.
#[derive(Debug, Clone, Copy)]
pub struct PixelView<'a> {
    pub width: u32,
    pub height: u32,
    pub channels: u32,
    pub data: &'a [f32],
}

impl PixelView<'_> {
    /// Number of samples implied by the dimensions.
    #[must_use]
    pub fn expected_len(&self) -> usize {
        self.width as usize * self.height as usize * self.channels as usize
    }
}

const DOMAIN: &[u8] = b"sameframe/aov/v1";

/// Canonical digest of a whole buffer.
///
/// # Panics
/// If `view.data.len()` does not match the dimensions — a programming error
/// in the caller, not a data condition.
#[must_use]
pub fn hash_pixels(view: PixelView<'_>, policy: HashPolicy) -> Digest {
    assert_eq!(
        view.data.len(),
        view.expected_len(),
        "pixel buffer length/dimension mismatch"
    );
    let mut h = blake3::Hasher::new();
    h.update(DOMAIN);
    h.update(policy.tag().as_bytes());
    h.update(&view.width.to_le_bytes());
    h.update(&view.height.to_le_bytes());
    h.update(&view.channels.to_le_bytes());
    // Stream in chunks to avoid allocating a second copy of the image.
    let mut buf = [0u8; 4 * 1024];
    for chunk in view.data.chunks(1024) {
        let n = chunk.len() * 4;
        for (dst, &x) in buf.chunks_exact_mut(4).zip(chunk) {
            dst.copy_from_slice(&policy.canonicalise(x).to_le_bytes());
        }
        h.update(&buf[..n]);
    }
    Digest(*h.finalize().as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view(data: &[f32]) -> PixelView<'_> {
        PixelView {
            width: 2,
            height: 1,
            channels: 1,
            data,
        }
    }

    #[test]
    fn nan_payloads_hash_equal_under_canonical() {
        let a = [f32::from_bits(0x7fc0_0001), 1.0];
        let b = [f32::from_bits(0x7f80_0042), 1.0];
        assert_eq!(
            hash_pixels(view(&a), HashPolicy::Canonical),
            hash_pixels(view(&b), HashPolicy::Canonical)
        );
        assert_ne!(
            hash_pixels(view(&a), HashPolicy::BitExact),
            hash_pixels(view(&b), HashPolicy::BitExact)
        );
    }

    #[test]
    fn signed_zero() {
        let a = [0.0, 1.0];
        let b = [-0.0, 1.0];
        assert_eq!(
            hash_pixels(view(&a), HashPolicy::Canonical),
            hash_pixels(view(&b), HashPolicy::Canonical)
        );
        assert_ne!(
            hash_pixels(view(&a), HashPolicy::BitExact),
            hash_pixels(view(&b), HashPolicy::BitExact)
        );
    }

    #[test]
    fn dimensions_are_part_of_identity() {
        let d = [1.0, 2.0];
        let a = PixelView {
            width: 2,
            height: 1,
            channels: 1,
            data: &d,
        };
        let b = PixelView {
            width: 1,
            height: 2,
            channels: 1,
            data: &d,
        };
        assert_ne!(
            hash_pixels(a, HashPolicy::Canonical),
            hash_pixels(b, HashPolicy::Canonical)
        );
    }

    #[test]
    fn quantised_tolerates_low_bits() {
        let a = [1.0_f32, 2.0];
        let b = [f32::from_bits(1.0_f32.to_bits() + 3), 2.0];
        let p = HashPolicy::Quantised {
            drop_mantissa_bits: 4,
        };
        assert_eq!(hash_pixels(view(&a), p), hash_pixels(view(&b), p));
    }
}
