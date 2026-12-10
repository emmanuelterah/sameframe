//! An Owen-scrambled Sobol sequence, computed from integers alone.
//!
//! Independent random numbers leave clumps and gaps: the error of an
//! estimate falls as `1/√n`. A Sobol sequence places its points so that,
//! for every power of two `n = 2^m`, the first `n` points of each pair of
//! dimensions put exactly one point in every box of a `2^a × 2^b` grid with
//! `a + b = m` (a "(0, m, 2)-net"). Owen scrambling randomises the points
//! while keeping that property, which keeps estimates unbiased and makes the
//! error fall faster on smooth integrands.
//!
//! This follows Burley, "Practical Hash-based Owen Scrambling" (JCGT 9(4),
//! 2020):
//!
//! - Only the first two Sobol dimensions are used: the first is the binary
//!   radical inverse of the index, the second comes from the primitive
//!   polynomial `x + 1`. Their direction numbers follow from a one-line
//!   recurrence, so no table is needed.
//! - Higher dimensions are made by *padding*: each pair of dimensions gets
//!   its own seed, which shuffles the order of the points (by Owen-
//!   scrambling the index) and scrambles their values.
//! - Owen scrambling is the Laine–Karras hash applied to the bit-reversed
//!   value, with the constants from Burley's paper.
//!
//! Every step is wrapping `u32` arithmetic, bit reversal, `xor` and shifts,
//! which every platform and WGSL compute identically.

/// The Laine–Karras permutation with Burley's constants. Each output bit
/// depends only on the same and lower input bits.
#[inline]
#[must_use]
pub const fn laine_karras(mut x: u32, seed: u32) -> u32 {
    x = x.wrapping_add(seed);
    x ^= x.wrapping_mul(0x6c50_b47c);
    x ^= x.wrapping_mul(0xb82f_1e52);
    x ^= x.wrapping_mul(0xc7af_e638);
    x ^= x.wrapping_mul(0x8d22_f6e6);
    x
}

/// Owen's nested uniform scramble of a 32-bit fraction: each bit is flipped
/// or not depending on the seed and on the bits above it.
#[inline]
#[must_use]
pub const fn owen_scramble(x: u32, seed: u32) -> u32 {
    laine_karras(x.reverse_bits(), seed).reverse_bits()
}

/// The first two dimensions of the Sobol sequence at `index`, as 32-bit
/// fractions.
#[inline]
#[must_use]
pub const fn sobol_2d(index: u32) -> (u32, u32) {
    let x = index.reverse_bits();
    // Direction numbers of the second dimension: v₁ = ½ and
    // vₖ₊₁ = vₖ xor vₖ/2, i.e. m = 1, 3, 5, 15, 17, 51, …
    let mut y = 0u32;
    let mut v = 1u32 << 31;
    let mut i = index;
    while i != 0 {
        if i & 1 != 0 {
            y ^= v;
        }
        i >>= 1;
        v ^= v >> 1;
    }
    (x, y)
}

/// Point `index` of a shuffled, Owen-scrambled 2D Sobol sequence; `seed`
/// selects the shuffle and the scramble.
#[inline]
#[must_use]
pub const fn scrambled_2d(index: u32, seed: u32) -> (u32, u32) {
    let (x, y) = sobol_2d(owen_scramble(index, seed));
    (
        owen_scramble(x, crate::pcg_hash(seed ^ 0x6a09_e667)),
        owen_scramble(y, crate::pcg_hash(seed ^ 0xbb67_ae85)),
    )
}

/// Point `index` of a shuffled, Owen-scrambled 1D Sobol sequence (the
/// radical inverse of the index).
#[inline]
#[must_use]
pub const fn scrambled_1d(index: u32, seed: u32) -> u32 {
    owen_scramble(
        owen_scramble(index, seed).reverse_bits(),
        crate::pcg_hash(seed ^ 0x6a09_e667),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whether `points` (as 32-bit fractions) put exactly one point in each
    /// box of every `2^a × 2^b` grid with `a + b = m`, where `2^m` is their
    /// number.
    fn is_02_net(points: &[(u32, u32)]) -> bool {
        let m = points.len().trailing_zeros();
        assert_eq!(points.len(), 1 << m);
        (0..=m).all(|a| {
            let b = m - a;
            let mut seen = vec![false; points.len()];
            points.iter().all(|&(x, y)| {
                let cx = if a == 0 { 0 } else { x >> (32 - a) } as usize;
                let cy = if b == 0 { 0 } else { y >> (32 - b) } as usize;
                let cell = (cx << b) | cy;
                !std::mem::replace(&mut seen[cell], true)
            })
        })
    }

    #[test]
    fn the_first_points_are_the_textbook_ones() {
        let firsts: Vec<(f64, f64)> = (0..8)
            .map(|i| {
                let (x, y) = sobol_2d(i);
                (
                    f64::from(x) / 4_294_967_296.0,
                    f64::from(y) / 4_294_967_296.0,
                )
            })
            .collect();
        assert_eq!(
            firsts,
            [
                (0.0, 0.0),
                (0.5, 0.5),
                (0.25, 0.75),
                (0.75, 0.25),
                (0.125, 0.625),
                (0.625, 0.125),
                (0.375, 0.375),
                (0.875, 0.875),
            ]
        );
    }

    #[test]
    fn every_power_of_two_prefix_is_a_net_before_and_after_scrambling() {
        for m in 0..=10 {
            let n = 1u32 << m;
            let plain: Vec<_> = (0..n).map(sobol_2d).collect();
            assert!(is_02_net(&plain), "plain, 2^{m}");
            for seed in [0, 1, 0xdead_beef, 123_456_789] {
                let scrambled: Vec<_> = (0..n).map(|i| scrambled_2d(i, seed)).collect();
                assert!(is_02_net(&scrambled), "seed {seed}, 2^{m}");
            }
        }
    }

    #[test]
    fn one_dimension_is_stratified_too() {
        for seed in [0, 7, 0xfeed_f00d] {
            let n = 256u32;
            let mut seen = vec![false; n as usize];
            for i in 0..n {
                let cell = (scrambled_1d(i, seed) >> 24) as usize;
                assert!(!std::mem::replace(&mut seen[cell], true), "seed {seed}");
            }
        }
    }

    #[test]
    fn owen_scrambling_is_a_permutation_that_keeps_leading_bits_nested() {
        // Values sharing their top k bits still share them after scrambling.
        for seed in [3u32, 0x1234_5678] {
            let a = owen_scramble(0b1011 << 28, seed);
            let b = owen_scramble((0b1011 << 28) | 0x0123_4567, seed);
            assert_eq!(a >> 28, b >> 28);
            let mut seen = std::collections::BTreeSet::new();
            for x in 0..4096u32 {
                assert!(seen.insert(owen_scramble(x << 20, seed) >> 20));
            }
        }
    }

    #[test]
    fn known_answers() {
        // Pinned, and computed independently in Python from the paper's
        // definitions: if these change, every Sobol render changes.
        assert_eq!(laine_karras(1, 2), 0x80c6_71d7);
        assert_eq!(scrambled_2d(0, 0), (0x651c_bc28, 0x230d_f1a2));
        assert_eq!(scrambled_2d(5, 42), (0x25f8_39ce, 0x0045_4455));
        assert_eq!(scrambled_1d(5, 42), 0x25f8_39ce);
    }
}
