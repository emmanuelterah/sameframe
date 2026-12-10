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
//!
//! A [`Sampler`] can also draw from an Owen-scrambled Sobol sequence
//! ([`sobol`]), which spreads each pixel's samples more evenly, so images
//! converge faster. It is just as reproducible: still a pure function of
//! seed, pixel, sample and dimension, in integer arithmetic. It has no WGSL
//! twin yet.

pub mod sobol;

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

impl StreamKey {
    /// The seed of dimension `dim`'s sample pattern in this pixel. Unlike
    /// [`StreamKey::u32_at`], it does not depend on the sample, so that all
    /// of a pixel's samples are points of one sequence.
    #[inline]
    #[must_use]
    #[allow(clippy::cast_possible_truncation)]
    pub const fn pattern_seed(&self, dim: u32) -> u32 {
        let seed_lo = self.seed as u32;
        let seed_hi = (self.seed >> 32) as u32;
        pcg_hash(seed_lo ^ pcg_hash(seed_hi ^ pcg_hash(self.pixel ^ pcg_hash(dim ^ 0x5bd1_e995))))
    }
}

/// Where a [`Sampler`]'s numbers come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Sequence {
    /// Independent hashed numbers for every dimension.
    #[default]
    Independent,
    /// An Owen-scrambled Sobol sequence, padded: each call to
    /// [`Sampler::next_2d`] draws a 2D point, and each call to
    /// [`Sampler::next_f32`] a 1D point, from a pattern of its own.
    Sobol,
}

/// Sequential view of one stream: each call consumes the next dimension.
#[derive(Debug, Clone)]
pub struct Sampler {
    key: StreamKey,
    dim: u32,
    sequence: Sequence,
}

impl Sampler {
    #[must_use]
    pub const fn new(seed: u64, pixel: u32, sample: u32) -> Self {
        Self::with_sequence(Sequence::Independent, seed, pixel, sample)
    }

    #[must_use]
    pub const fn with_sequence(sequence: Sequence, seed: u64, pixel: u32, sample: u32) -> Self {
        Self {
            key: StreamKey {
                seed,
                pixel,
                sample,
            },
            dim: 0,
            sequence,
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
    pub fn next_f32(&mut self) -> f32 {
        let bits = match self.sequence {
            Sequence::Independent => self.next_u32(),
            Sequence::Sobol => {
                let d = self.dim;
                self.dim += 1;
                sobol::scrambled_1d(self.key.sample, self.key.pattern_seed(d))
            }
        };
        unit_f32(bits)
    }

    #[inline]
    pub fn next_2d(&mut self) -> (f32, f32) {
        match self.sequence {
            Sequence::Independent => (self.next_f32(), self.next_f32()),
            Sequence::Sobol => {
                let d = self.dim;
                self.dim += 2;
                let (x, y) = sobol::scrambled_2d(self.key.sample, self.key.pattern_seed(d));
                (unit_f32(x), unit_f32(y))
            }
        }
    }

    /// Dimensions consumed so far (useful when bisecting sampler drift).
    #[must_use]
    pub const fn dimension(&self) -> u32 {
        self.dim
    }
}

/// The top 24 bits of `bits` as a fraction in `[0, 1)`; the conversion is
/// exact.
#[inline]
#[allow(clippy::cast_precision_loss)]
fn unit_f32(bits: u32) -> f32 {
    (bits >> 8) as f32 * (1.0 / 16_777_216.0)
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
    fn sobol_samples_of_a_pixel_are_stratified_in_every_dimension_pair() {
        // The first two 2D draws of 64 samples: one point in each 8×8 cell.
        for pair in 0..2 {
            let mut seen = [false; 64];
            for sample in 0..64 {
                let mut s = Sampler::with_sequence(Sequence::Sobol, 3, 77, sample);
                for _ in 0..pair {
                    let _ = s.next_2d();
                }
                let (x, y) = s.next_2d();
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let cell = (x * 8.0) as usize * 8 + (y * 8.0) as usize;
                assert!(!std::mem::replace(&mut seen[cell], true), "pair {pair}");
            }
        }
    }

    #[test]
    fn sobol_estimates_converge_faster() {
        // ∫∫ x·y over the unit square is 1/4. Average the error over many
        // pixels: Sobol's should be far below the independent sampler's.
        let error = |sequence| {
            let mut total = 0.0f64;
            for pixel in 0..200 {
                let mut sum = 0.0f64;
                for sample in 0..64 {
                    let (x, y) = Sampler::with_sequence(sequence, 1, pixel, sample).next_2d();
                    sum += f64::from(x) * f64::from(y);
                }
                total += (sum / 64.0 - 0.25).abs();
            }
            total / 200.0
        };
        let (independent, sobol) = (error(Sequence::Independent), error(Sequence::Sobol));
        assert!(
            sobol * 4.0 < independent,
            "sobol {sobol}, independent {independent}"
        );
    }

    #[test]
    fn the_independent_sequence_is_unchanged() {
        let mut a = Sampler::new(9, 8, 7);
        let mut b = Sampler::with_sequence(Sequence::Independent, 9, 8, 7);
        for _ in 0..16 {
            assert_eq!(a.next_2d(), b.next_2d());
        }
        let k = StreamKey {
            seed: 9,
            pixel: 8,
            sample: 7,
        };
        assert_eq!(Sampler::new(9, 8, 7).next_f32(), unit_f32(k.u32_at(0)));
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
