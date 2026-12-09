//! CPU oracles for the WGSL kernels. A GPU result is correct iff it matches
//! these bit-for-bit.

use sameframe_numeric::accumulate::fixed_point::to_fixed;

/// Workgroup size used by `reduce.wgsl`. Part of the determinism contract.
pub const WORKGROUP: usize = 256;

/// Strided-halving tree over one workgroup's slice (zero-padded to `WORKGROUP`),
/// exactly as `reduce_block` in `reduce.wgsl` performs it.
#[must_use]
pub fn workgroup_tree_sum(block: &[f32]) -> f32 {
    let mut s = [0.0f32; WORKGROUP];
    s[..block.len().min(WORKGROUP)].copy_from_slice(&block[..block.len().min(WORKGROUP)]);
    let mut stride = WORKGROUP / 2;
    while stride > 0 {
        for i in 0..stride {
            s[i] += s[i + stride];
        }
        stride /= 2;
    }
    s[0]
}

/// Multi-pass reduction: apply the workgroup tree repeatedly until one value remains.
#[must_use]
pub fn gpu_sum(xs: &[f32]) -> f32 {
    if xs.is_empty() {
        return 0.0;
    }
    let mut level: Vec<f32> = xs.to_vec();
    while level.len() > 1 {
        level = level.chunks(WORKGROUP).map(workgroup_tree_sum).collect();
    }
    level[0]
}

/// Model of a 64-bit fixed-point accumulator stored as two `atomic<u32>` words.
///
/// Each add performs `old = atomicAdd(lo, v_lo)`, detects unsigned wrap, and
/// adds `v_hi + carry` to `hi`. The pair therefore equals the exact sum
/// modulo 2^64 after all invocations complete, in any interleaving.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct SplitAtomicU64 {
    pub lo: u32,
    pub hi: u32,
}

impl SplitAtomicU64 {
    #[allow(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
    pub fn add_fixed(&mut self, v: i64) {
        let v = v as u64;
        let (v_lo, v_hi) = (v as u32, (v >> 32) as u32);
        let old = self.lo;
        self.lo = old.wrapping_add(v_lo);
        let carry = u32::from(self.lo < old);
        self.hi = self.hi.wrapping_add(v_hi).wrapping_add(carry);
    }

    pub fn add(&mut self, x: f32) {
        self.add_fixed(to_fixed(x));
    }

    #[must_use]
    #[allow(clippy::cast_possible_wrap)]
    pub fn as_i64(&self) -> i64 {
        ((u64::from(self.hi) << 32) | u64::from(self.lo)) as i64
    }
}

#[cfg(test)]
mod tests {
    use sameframe_numeric::{Accumulator, FixedPoint};

    use super::*;

    #[test]
    fn split_atomic_matches_i64_in_any_order() {
        let xs: Vec<f32> = (0..10_000)
            .map(|i| (i as f32 * 0.37).sin() * 50.0)
            .collect();
        let mut reference = FixedPoint::default();
        xs.iter().for_each(|&x| reference.add(x));
        let mut fwd = SplitAtomicU64::default();
        xs.iter().for_each(|&x| fwd.add(x));
        let mut rev = SplitAtomicU64::default();
        xs.iter().rev().for_each(|&x| rev.add(x));
        assert_eq!(fwd.as_i64(), reference.0);
        assert_eq!(rev, fwd);
    }

    #[test]
    fn gpu_sum_is_a_pure_function_of_input() {
        let xs: Vec<f32> = (0..70_001).map(|i| (i % 113) as f32 * 0.01).collect();
        assert_eq!(gpu_sum(&xs).to_bits(), gpu_sum(&xs).to_bits());
        let naive: f64 = xs.iter().map(|&x| f64::from(x)).sum();
        assert!((f64::from(gpu_sum(&xs)) - naive).abs() / naive < 1e-5);
    }
}
