//! Fixed-shape parallel reductions.
//!
//! `rayon`'s `sum()`/`reduce()` split work adaptively, so the grouping of a
//! float sum can change with thread count and load. The functions here fix
//! the tree shape as a function of the *input length only*: the input is cut
//! into blocks of [`BLOCK`] elements (summed left-to-right), and block results
//! are combined by a balanced pairwise tree. Any number of threads may compute
//! the blocks; the bits do not change.
//!
//! This is the CPU reference for the GPU workgroup reduction in
//! `sameframe-tracer-gpu` — both must produce identical bits.

use rayon::prelude::*;

/// Elements per leaf block. Part of the determinism contract.
pub const BLOCK: usize = 256;

/// Balanced pairwise sum with a shape that depends only on `xs.len()`.
#[must_use]
pub fn pairwise(xs: &[f32]) -> f32 {
    match xs.len() {
        0 => 0.0,
        1 => xs[0],
        n => {
            let mid = n.next_power_of_two() / 2;
            pairwise(&xs[..mid]) + pairwise(&xs[mid..])
        }
    }
}

fn leaf(xs: &[f32]) -> f32 {
    xs.iter().fold(0.0, |a, &b| a + b)
}

/// Deterministic sum: identical bits for any rayon pool size.
#[must_use]
pub fn sum_fixed_tree(xs: &[f32]) -> f32 {
    let blocks: Vec<f32> = xs.par_chunks(BLOCK).map(leaf).collect(); // collect preserves order
    pairwise(&blocks)
}

/// Sequential reference with the identical tree; used in tests and by the GPU parity check.
#[must_use]
pub fn sum_fixed_tree_seq(xs: &[f32]) -> f32 {
    let blocks: Vec<f32> = xs.chunks(BLOCK).map(leaf).collect();
    pairwise(&blocks)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data() -> Vec<f32> {
        (0..1_000_003u32)
            .map(|i| ((i.wrapping_mul(2_654_435_761) >> 8) as f32) * 1e-6 - 3.0)
            .collect()
    }

    #[test]
    fn invariant_across_thread_counts() {
        let xs = data();
        let reference = sum_fixed_tree_seq(&xs).to_bits();
        for threads in [1, 2, 3, 4, 7, 16] {
            let pool = rayon::ThreadPoolBuilder::new()
                .num_threads(threads)
                .build()
                .expect("pool");
            let got = pool.install(|| sum_fixed_tree(&xs)).to_bits();
            assert_eq!(got, reference, "threads={threads}");
        }
    }
}
