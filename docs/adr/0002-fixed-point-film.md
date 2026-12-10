# ADR 0002: Fixed-point integer accumulation for splatting films

**Status:** accepted, 9 December 2026

## Context

Some films let a sample add light to pixels other than its own: wide
reconstruction filters do, and so do light tracing, photon splatting and
bidirectional path tracing. When several threads do this at once they need
some form of concurrent accumulation, and with floating-point atomics the
result depends on the order in which the additions happen to arrive.

We considered four ways to accumulate:

| Approach | Independent of order | Works in WGSL on the GPU | Cost |
|---|---|---|---|
| floating-point atomics | no | no (WGSL has no float atomics) | low |
| a buffer per tile, merged in a fixed order | yes | awkwardly (memory grows with the tile count) | medium |
| an exact long accumulator per pixel | yes | no (too wide) | high |
| **fixed-point integer atomics** | **yes** | **yes** (two `atomic<u32>` with a carry) | **low** |

## Decision

On the CPU, each contribution is converted to a fixed-point number with 24
fractional bits (`FRAC_BITS = 24`) and added to an `i64`. On the GPU, the
same 64-bit value is split into high and low `u32` words with an explicit
carry. Conversion rounds half to even and saturates at the edges of the
range.

## Consequences

Integer addition gives the same answer in any order, so the film is
reproducible at any thread count. Because the CPU and GPU use the same
representation, agreement between devices (level L5 in the determinism
contract) is within reach.

The measured cost on the reference scene is between 5% and 13% of render
time (`docs/research.md`, section 7). On Windows it was first far higher,
until the conversion stopped calling the C library's rounding function; the
same section explains why.

Values are quantised to steps of 2⁻²⁴, about 6 × 10⁻⁸, and the range is
bounded. Both limits are documented, and neither matters for radiance at the
sample counts audits use.
