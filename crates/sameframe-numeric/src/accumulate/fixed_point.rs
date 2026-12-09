//! Fixed-point accumulation.
//!
//! Integer addition **is** associative, so converting each contribution to a
//! scaled integer once (deterministically) and summing integers gives the
//! same bits in any order — including through hardware atomics. This is the
//! cheapest way to make a splatting film (light tracing, wide pixel filters,
//! photon mapping) reproducible on both CPU and GPU (`atomicAdd` on `i32`/`u32`
//! in WGSL).
//!
//! Trade-offs: values are quantised to `2^-FRAC_BITS` and the range is
//! bounded. With `FRAC_BITS = 24` and `i64` storage the representable range is
//! about ±5.5e11, with a resolution of ~6e-8 — ample for radiance.

use std::sync::atomic::{AtomicI64, Ordering};

use super::Accumulator;

/// Number of fractional bits. Part of the determinism contract: changing it
/// changes output bits, so it is a constant, not a runtime option.
pub const FRAC_BITS: u32 = 24;
const SCALE: f64 = (1u64 << FRAC_BITS) as f64;

/// `1.5 × 2^52`. Added to an `f64` below `2^51` in magnitude, it leaves no
/// mantissa bits for the fraction, so the addition itself rounds to an
/// integer, to nearest with ties to even (IEEE 754's default, the only mode
/// Rust uses); subtracting it again is exact.
const ROUNDER: f64 = 6_755_399_441_055_744.0;
/// `2^51`: below it, `ROUNDER` rounds exactly as `round_ties_even` does.
const ROUNDER_LIMIT: f64 = 2_251_799_813_685_248.0;

/// Deterministic conversion of one sample to fixed point.
/// Round-half-to-even, saturating at the range.
///
/// The rounding adds and subtracts [`ROUNDER`] instead of calling
/// `f64::round_ties_even`: the result is the same integer for every `f32`
/// (checked for all 2^32 of them, see `same_as_round_ties_even_everywhere`),
/// but on the portable x86-64 baseline this project builds for there is no
/// rounding instruction, and `round_ties_even` becomes a library call, about
/// 28 ns each on Windows against 3 ns for two additions. That call was most
/// of reproducible mode's cost there.
#[inline]
#[must_use]
#[allow(clippy::cast_possible_truncation)]
pub fn to_fixed(x: f32) -> i64 {
    if x.is_nan() {
        return 0;
    }
    let v = f64::from(x) * SCALE;
    let r = if v.abs() < ROUNDER_LIMIT {
        (v + ROUNDER) - ROUNDER
    } else {
        // Already a whole number this large (from |x| >= 2^27).
        v.round_ties_even()
    };
    // `as` from f64 to i64 saturates in Rust, which is deterministic.
    r as i64
}

#[inline]
#[must_use]
#[allow(clippy::cast_precision_loss)]
pub fn from_fixed(v: i64) -> f64 {
    v as f64 / SCALE
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct FixedPoint(pub i64);

impl Accumulator for FixedPoint {
    const ORDER_INDEPENDENT: bool = true;

    fn add(&mut self, x: f32) {
        self.0 = self.0.wrapping_add(to_fixed(x));
    }
    fn merge(&mut self, other: &Self) {
        self.0 = self.0.wrapping_add(other.0);
    }
    fn value(&self) -> f64 {
        from_fixed(self.0)
    }
}

/// Lock-free, order-independent concurrent accumulator.
///
/// Wrapping addition keeps the result a pure function of the multiset of
/// inputs even if an intermediate overflows (the final value is still exact
/// modulo 2^64; it is only *meaningful* if the true sum is in range).
#[derive(Debug, Default)]
pub struct AtomicFixed(AtomicI64);

impl AtomicFixed {
    #[must_use]
    pub const fn new() -> Self {
        Self(AtomicI64::new(0))
    }

    #[inline]
    pub fn add(&self, x: f32) {
        self.0.fetch_add(to_fixed(x), Ordering::Relaxed);
    }

    #[must_use]
    pub fn load(&self) -> f64 {
        from_fixed(self.0.load(Ordering::Relaxed))
    }

    #[must_use]
    pub fn raw(&self) -> i64 {
        self.0.load(Ordering::Relaxed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    /// What `to_fixed` was before the faster rounding, and must stay.
    #[allow(clippy::cast_possible_truncation)]
    fn reference(x: f32) -> i64 {
        if x.is_nan() {
            0
        } else {
            (f64::from(x) * SCALE).round_ties_even() as i64
        }
    }

    #[test]
    fn same_as_round_ties_even_at_the_edges() {
        let tie = 1.0 / SCALE as f32; // one step of the fixed-point grid
        let mut xs = vec![
            0.0,
            -0.0,
            f32::MIN_POSITIVE,
            -f32::MIN_POSITIVE,
            f32::MAX,
            f32::MIN,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::NAN,
            f32::EPSILON,
        ];
        for k in -8i16..=8 {
            for half in [0.5f32, 1.5, 2.5] {
                xs.push((f32::from(k) + half) * tie);
            }
        }
        for e in -149i32..=127 {
            let p = 2f32.powi(e);
            xs.extend([p, -p, p * 1.5, -p * 1.5, f32::from_bits(p.to_bits() + 1)]);
        }
        for x in xs {
            assert_eq!(to_fixed(x), reference(x), "x = {x:e}");
        }
    }

    /// Every one of the 2^32 `f32` values. Slow unoptimised, so run it with
    /// `cargo test --release -p sameframe-numeric -- --ignored`.
    #[test]
    #[ignore = "all 2^32 f32 values; run with --release -- --ignored"]
    fn same_as_round_ties_even_everywhere() {
        for bits in 0..=u32::MAX {
            let x = f32::from_bits(bits);
            assert_eq!(to_fixed(x), reference(x), "x = {x:e} ({bits:#x})");
        }
    }

    proptest! {
        #[test]
        fn permutation_invariant(mut xs in proptest::collection::vec(-1.0e4f32..1.0e4, 0..512), seed in any::<u64>()) {
            let mut a = FixedPoint::default();
            for &x in &xs { a.add(x); }
            // deterministic shuffle
            let mut s = seed | 1;
            for i in (1..xs.len()).rev() {
                s ^= s << 13; s ^= s >> 7; s ^= s << 17;
                let j = usize::try_from(s % (i as u64 + 1)).unwrap_or(0);
                xs.swap(i, j);
            }
            let mut b = FixedPoint::default();
            for &x in &xs { b.add(x); }
            prop_assert_eq!(a, b);
        }
    }

    #[test]
    fn atomic_matches_sequential_under_threads() {
        let xs: Vec<f32> = (0..100_000)
            .map(|i| ((i * 7919) % 1000) as f32 * 0.001 - 0.3)
            .collect();
        let mut seq = FixedPoint::default();
        xs.iter().for_each(|&x| seq.add(x));

        let acc = AtomicFixed::new();
        std::thread::scope(|s| {
            for chunk in xs.chunks(997) {
                let acc = &acc;
                s.spawn(move || chunk.iter().for_each(|&x| acc.add(x)));
            }
        });
        assert_eq!(acc.raw(), seq.0);
    }
}
