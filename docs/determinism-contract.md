# Determinism contract

"Deterministic" is not one property. Following the vocabulary NVIDIA CCCL
uses for reductions (`not_guaranteed`, `run_to_run`, `gpu_to_gpu`), sameframe
names five levels and states which ones each component claims.

| Level | Same bits when… | Breaks because of |
|---|---|---|
| **L0 none** | — | everything below |
| **L1 run-to-run** | same binary, same machine, same settings, run again | atomics, work stealing, timing-based stopping rules |
| **L2 thread-invariant** | L1 + any worker count | grouping of float sums depends on how work is split |
| **L3 machine-invariant** | L2 + another machine of the same ISA/OS | libm transcendentals, `target-cpu=native`, FTZ/DAZ, SIMD-width-dependent reductions |
| **L4 cross-platform** | L3 + other ISA/OS/compiler | different libm, different FMA contraction defaults |
| **L5 cross-device** | L4 + CPU ↔ GPU, vendor ↔ vendor, driver ↔ driver | shader compiler reassociation/contraction, approximate intrinsics, float atomics |

## What sameframe claims today

| Component | Level | Notes |
|---|---|---|
| `sameframe-tracer-cpu`, `film = reproducible` | **L2 verified**; L4 targeted | L2 asserted by tests; L4 gated by the cross-OS CI job (first run pending) |
| `sameframe-tracer-cpu`, `film = fast` | **L1 only with 1 thread**; L0 otherwise | intentional: known-positive control |
| `sameframe-bvh` | L4 | stable partition, total-order split choice, ordered merge |
| `sameframe-rng` | L5 | `u32` wrapping ops only; WGSL twin |
| `sameframe-numeric::LongAccumulator` / `FixedPoint` | L5 (order-independent by construction) | |
| `sameframe-numeric::reduce::sum_fixed_tree` | L4 | |
| `sameframe-tracer-gpu` | L5 *target* — not yet claimed | phase 3 |

## Rules that make the claims true

1. **Only correctly-rounded operations on reproducible paths**: `+ − × ÷ √`
   and comparisons. IEEE-754 fixes their results; it does not fix `sin`,
   `cos`, `tan`, `pow`, `exp`, `log`.
2. **No FMA unless every backend uses it identically.** Rust/LLVM does not
   contract `a*b+c` into FMA unless asked (`mul_add`), so we never ask.
3. **Fixed evaluation order** for every multi-term expression that crosses
   a parallel boundary: integer accumulation or fixed-shape trees.
4. **Randomness is a pure function** of `(seed, pixel, sample, dimension)`.
5. **No data- or time-dependent stopping rules** (adaptive sampling, time
   limits) in audit runs.
6. **Defined iteration order** everywhere output is produced.
7. **Output stored as 32-bit float, lossless.** Half floats or lossy EXR
   codecs (DWAA/DWAB/B44) can hide or create differences.

## Hash policy

Digests are computed under `HashPolicy::Canonical` by default: all NaN
payloads collapse to one quiet NaN and `-0.0` folds to `+0.0`. Anything that
still differs is a numeric difference a user could, in principle, observe.
`BitExact` is available for compiler/driver investigations.
