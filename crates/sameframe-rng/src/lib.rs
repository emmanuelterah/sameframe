//! # sameframe-rng
//!
//! Why not a per-thread PRNG? Because then the random number a pixel receives
//! depends on *which thread* rendered it and *how many* samples that thread
//! drew before — i.e. on scheduling. A counter-based generator is a pure
//! function `f(seed, pixel, sample, dimension) → u32`, so every sample is
//! reproducible regardless of thread count, tile order or device.
//!
//! The hash is PCG's output permutation applied as a 32-bit integer hash
//! (Jarzynski & Olano, "Hash Functions for GPU Rendering", JCGT 2020). It uses
//! only wrapping `u32` multiply/xor/shift, which WGSL implements bit-exactly;
//! the WGSL twin lives in `crates/sameframe-tracer-gpu/shaders/rng.wgsl` and
//! the parity test vectors are in [`test_vectors`].

/// PCG-based 32-bit integer hash.
#[inline]
#[must_use]
pub const fn pcg_hash(v: u32) -> u32 {
    let state = v.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
    let word = ((state >> ((state >> 28) + 4)) ^ state).wrapping_mul(277_803_737);
    (word >> 22) ^ word
}

/// Key of one random stream (one pixel sample).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StreamKey {
    pub seed: u64,
    pub pixel: u32,
    pub sample: u32,
}

impl StreamKey {
    /// The `dim`-th random `u32` of this stream.
    #[inline]
    #[must_use]
    #[allow(clippy::cast_possible_truncation)]
    pub const fn u32_at(&self, dim: u32) -> u32 {
        let seed_lo = self.seed as u32;
        let seed_hi = (self.seed >> 32) as u32;
        pcg_hash(
            seed_lo
                ^ pcg_hash(seed_hi ^ pcg_hash(self.pixel ^ pcg_hash(self.sample ^ pcg_hash(dim)))),
        )
    }
}

/// Sequential view of one stream: each call consumes the next dimension.
#[derive(Debug, Clone)]
pub struct Sampler {
    key: StreamKey,
    dim: u32,
}

impl Sampler {
    #[must_use]
    pub const fn new(seed: u64, pixel: u32, sample: u32) -> Self {
        Self {
            key: StreamKey {
                seed,
                pixel,
                sample,
            },
            dim: 0,
        }
    }

    #[inline]
    pub fn next_u32(&mut self) -> u32 {
        let v = self.key.u32_at(self.dim);
        self.dim += 1;
        v
    }

    /// Uniform in `[0, 1)` with 24 bits — exact conversion, so identical on every IEEE-754 target.
    #[inline]
    #[allow(clippy::cast_precision_loss)]
    pub fn next_f32(&mut self) -> f32 {
        (self.next_u32() >> 8) as f32 * (1.0 / 16_777_216.0)
    }

    #[inline]
    pub fn next_2d(&mut self) -> (f32, f32) {
        (self.next_f32(), self.next_f32())
    }

    /// Dimensions consumed so far (useful when bisecting sampler drift).
    #[must_use]
    pub const fn dimension(&self) -> u32 {
        self.dim
    }
}

/// Golden values shared with the WGSL implementation's parity test.
pub mod test_vectors {
    /// `(input, pcg_hash(input))`
    pub const PCG: [(u32, u32); 4] = [
        (0, super::pcg_hash(0)),
        (1, super::pcg_hash(1)),
        (0xdead_beef, super::pcg_hash(0xdead_beef)),
        (u32::MAX, super::pcg_hash(u32::MAX)),
    ];
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_answer() {
        // Pinned output: if this changes, every reference image changes.
        assert_eq!(pcg_hash(0), 129_708_002);
        assert_eq!(pcg_hash(1), 2_831_084_092);
    }

    #[test]
    fn streams_are_pure_functions() {
        let mut a = Sampler::new(42, 1234, 7);
        let mut b = Sampler::new(42, 1234, 7);
        for _ in 0..64 {
            assert_eq!(a.next_u32(), b.next_u32());
        }
    }

    #[test]
    fn uniform_in_unit_interval() {
        let mut s = Sampler::new(0, 0, 0);
        let mut mean = 0.0_f64;
        for _ in 0..100_000 {
            let x = s.next_f32();
            assert!((0.0..1.0).contains(&x));
            mean += f64::from(x);
        }
        mean /= 100_000.0;
        assert!((mean - 0.5).abs() < 0.01, "mean={mean}");
    }
}
