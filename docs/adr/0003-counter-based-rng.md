# ADR 0003 — Counter-based RNG keyed by (seed, pixel, sample, dimension)

**Status:** accepted · 2026-12-09

## Decision
Random numbers are `pcg_hash` chains over the key (PCG output permutation used
as an integer hash, as evaluated in Jarzynski & Olano, JCGT 2020). Only
wrapping `u32` arithmetic, so the WGSL twin is bit-identical.

## Alternatives
- Per-thread PRNG state: scheduling-dependent streams. Rejected.
- Philox (Random123): stronger statistics, needs 32×32→64 multiplies (WGSL
  lacks `mulhi`; emulable). Candidate if statistical tests demand it.
- Sobol/owen-scrambled: better convergence; planned for phase 2 as a
  *sampler* layered on top of this key.

## Consequences
Changing the hash or the dimension order changes every golden image; guarded
by the `known_answer` test.
