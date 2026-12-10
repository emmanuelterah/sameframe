# ADR 0003: Random numbers keyed by seed, pixel, sample and dimension

**Status:** accepted, 9 December 2026

## Decision

Every random number is a pure function of four values: the seed, the pixel,
the sample index and the dimension. It is computed by chaining `pcg_hash`
over those values, using PCG's output permutation as an integer hash, as
evaluated by Jarzynski and Olano (JCGT, 2020). The hash uses only wrapping
32-bit integer arithmetic, so the WGSL version on the GPU produces exactly
the same bits.

## Alternatives we considered

A random-number generator with per-thread state was rejected: the stream a
pixel receives would depend on which thread rendered it and what that
thread did before.

Philox, from the Random123 family, has stronger statistical properties but
needs 32 × 32 → 64-bit multiplication, which WGSL lacks (it can be
emulated). It remains the candidate if statistical testing ever calls for
something stronger.

Owen-scrambled Sobol sequences converge faster, and are planned for the
sturdier CPU tracer as a sampler built on top of this same key, rather than
as a replacement for it.

## Consequences

Changing the hash, or the order in which dimensions are used, changes every
reference image. The `known_answer` test guards against that happening by
accident.
