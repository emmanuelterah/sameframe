//! Exact, order-independent accumulation of `f32` values.
//!
//! Every finite `f32` is `m · 2^e` with a 24-bit integer `m` and
//! `e ∈ [-149, 104]`. All of them therefore fit on one fixed grid of 2^-149
//! spanning 278 bits. A [`LongAccumulator`] is that grid stored as signed
//! 32-bit limbs inside `i64` cells (the spare 32 bits absorb carries), in the
//! spirit of Kulisch's long accumulator and Demmel–Nguyen's binned sums
//! (ReproBLAS).
//!
//! Because the representation is an exact integer, the sum is bit-identical
//! for every insertion order and every merge tree. The final conversion to
//! `f64` is a fixed-order walk over normalised limbs, so it is deterministic
//! too (faithful, not necessarily correctly rounded).

use super::Accumulator;

const LIMB_BITS: u32 = 32;
const LIMBS: usize = 10; // 320 bits ≥ 278 bits + headroom
const BIAS: i32 = 149; // grid unit is 2^-149
/// Normalise carries before any cell could overflow `i64`.
const NORMALISE_EVERY: u32 = 1 << 30;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LongAccumulator {
    limbs: [i64; LIMBS],
    pending: u32,
    nan: bool,
    pos_inf: bool,
    neg_inf: bool,
}

impl Default for LongAccumulator {
    fn default() -> Self {
        Self {
            limbs: [0; LIMBS],
            pending: 0,
            nan: false,
            pos_inf: false,
            neg_inf: false,
        }
    }
}

impl LongAccumulator {
    /// Propagate carries so every limb but the top is in `[0, 2^32)`.
    fn normalise(&mut self) {
        for i in 0..LIMBS - 1 {
            let carry = self.limbs[i] >> LIMB_BITS; // arithmetic shift
            self.limbs[i] -= carry << LIMB_BITS;
            self.limbs[i + 1] += carry;
        }
        self.pending = 0;
    }

    /// Canonical form, used for equality across differently-built sums.
    #[must_use]
    pub fn canonical(&self) -> [i64; LIMBS] {
        let mut c = self.clone();
        c.normalise();
        c.limbs
    }
}

impl Accumulator for LongAccumulator {
    const ORDER_INDEPENDENT: bool = true;

    fn add(&mut self, x: f32) {
        if !x.is_finite() {
            if x.is_nan() {
                self.nan = true;
            } else if x > 0.0 {
                self.pos_inf = true;
            } else {
                self.neg_inf = true;
            }
            return;
        }
        let bits = x.to_bits();
        let neg = bits >> 31 == 1;
        let exp_field = i32::try_from((bits >> 23) & 0xff).unwrap_or(0);
        let frac = i64::from(bits & 0x7f_ffff);
        let (mant, exp) = if exp_field == 0 {
            (frac, -149)
        } else {
            (frac | 0x80_0000, exp_field - 150)
        };
        if mant == 0 {
            return;
        }
        let pos = u32::try_from(exp + BIAS).unwrap_or(0); // 0..=253
        let limb = (pos / LIMB_BITS) as usize;
        let shift = pos % LIMB_BITS;
        let wide = i128::from(mant) << shift; // ≤ 55 bits
        #[allow(clippy::cast_possible_truncation)]
        let lo = (wide & 0xffff_ffff) as i64;
        #[allow(clippy::cast_possible_truncation)]
        let hi = (wide >> LIMB_BITS) as i64;
        if neg {
            self.limbs[limb] -= lo;
            self.limbs[limb + 1] -= hi;
        } else {
            self.limbs[limb] += lo;
            self.limbs[limb + 1] += hi;
        }
        self.pending += 1;
        if self.pending >= NORMALISE_EVERY {
            self.normalise();
        }
    }

    fn merge(&mut self, other: &Self) {
        let mut o = other.clone();
        o.normalise();
        self.normalise();
        for (a, b) in self.limbs.iter_mut().zip(o.limbs) {
            *a += b;
        }
        self.normalise();
        self.nan |= other.nan;
        self.pos_inf |= other.pos_inf;
        self.neg_inf |= other.neg_inf;
    }

    fn value(&self) -> f64 {
        if self.nan || (self.pos_inf && self.neg_inf) {
            return f64::NAN;
        }
        if self.pos_inf {
            return f64::INFINITY;
        }
        if self.neg_inf {
            return f64::NEG_INFINITY;
        }
        let limbs = self.canonical();
        // Fixed order: most significant first.
        let mut v = 0.0_f64;
        for (i, &l) in limbs.iter().enumerate().rev() {
            #[allow(clippy::cast_possible_wrap, clippy::cast_possible_truncation)]
            let e = (i as i32) * LIMB_BITS as i32 - BIAS;
            #[allow(clippy::cast_precision_loss)]
            {
                v += (l as f64) * 2f64.powi(e);
            }
        }
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn exact_on_catastrophic_cancellation() {
        let mut a = LongAccumulator::default();
        for x in [1.0e30_f32, 1.0, -1.0e30, 1.0] {
            a.add(x);
        }
        assert_eq!(a.value(), 2.0);
    }

    #[test]
    fn handles_subnormals_and_extremes() {
        let mut a = LongAccumulator::default();
        a.add(f32::MIN_POSITIVE / 4.0);
        a.add(f32::MAX);
        a.add(-f32::MAX);
        assert_eq!(a.value(), f64::from(f32::MIN_POSITIVE / 4.0));
    }

    proptest! {
        #[test]
        fn order_and_merge_independent(xs in proptest::collection::vec(any::<f32>().prop_filter("finite", |x| x.is_finite()), 0..300), split in 0usize..300) {
            let mut fwd = LongAccumulator::default();
            xs.iter().for_each(|&x| fwd.add(x));
            let mut rev = LongAccumulator::default();
            xs.iter().rev().for_each(|&x| rev.add(x));
            let k = split.min(xs.len());
            let (l, r) = xs.split_at(k);
            let mut a = LongAccumulator::default();
            l.iter().for_each(|&x| a.add(x));
            let mut b = LongAccumulator::default();
            r.iter().for_each(|&x| b.add(x));
            b.merge(&a);
            prop_assert_eq!(fwd.canonical(), rev.canonical());
            prop_assert_eq!(fwd.canonical(), b.canonical());
            prop_assert_eq!(fwd.value().to_bits(), b.value().to_bits());
        }
    }
}
