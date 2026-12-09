# ADR 0002 — Fixed-point integer accumulation for splatting films

**Status:** accepted · 2026-12-09

## Context
Any film where samples write to pixels other than "their own" (wide
reconstruction filters, light tracing, photon splatting, BDPT) needs
concurrent accumulation. Float atomics make the result depend on arrival
order. Options considered:

| Option | Order-independent | GPU (WGSL) friendly | Cost |
|---|---|---|---|
| float atomics | no | no (WGSL has no float atomics) | low |
| per-tile buffers + ordered merge | yes | awkward (memory × tiles) | medium |
| exact long accumulator per pixel | yes | no (too wide) | high |
| **fixed-point integer atomics** | **yes** | **yes** (two `atomic<u32>` with carry) | **low** |

## Decision
`FRAC_BITS = 24` fixed point in `i64` on CPU; split `u32` hi/lo with explicit
carry on GPU. Conversion uses round-half-to-even and saturates.

## Consequences
+ Measured cost on the reference scene: ~5% (see `cargo xtask bench`).
+ Same code path on CPU and GPU → L5 is reachable.
− Quantisation at 2^-24 (~6e-8) and a bounded range; documented, and
  irrelevant for radiance at audit sample counts.
