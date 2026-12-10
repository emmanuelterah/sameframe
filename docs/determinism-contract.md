# The determinism contract

"Deterministic" is not a single property. A program can give the same
result every time you run it on your machine and still give a different one
on your colleague's, or on a GPU. This document defines the levels of
sameness `sameframe` talks about, says which level each part of the project
promises, and lists the rules that keep those promises true.

## Five levels of "the same"

NVIDIA's CCCL library distinguishes three kinds of determinism for its
reductions: none guaranteed, run to run, and GPU to GPU. We extend that idea
to five levels. Each level includes everything below it and adds one more
thing that may change without changing the result.

| Level | The bits are the same when… | What usually breaks it |
|---|---|---|
| **L0, none** | there is no promise | anything listed below |
| **L1, run to run** | the same program runs again on the same machine with the same settings | atomics, work stealing, stopping rules based on time |
| **L2, any thread count** | the number of worker threads also changes | how a floating-point sum is grouped depends on how the work was split |
| **L3, any machine** | it runs on another machine with the same processor architecture and OS | maths-library functions such as `sin`, `target-cpu=native`, flush-to-zero modes, reductions whose shape depends on SIMD width |
| **L4, any platform** | it runs on another architecture, OS or compiler | a different maths library, different defaults for fusing multiplies and adds (FMA) |
| **L5, any device** | it moves between CPU and GPU, or between GPU vendors and drivers | shader compilers reordering or fusing arithmetic, approximate built-in functions, floating-point atomics |

Every claim `sameframe` makes about reproducibility names one of these
levels.

## What each part of sameframe promises today

| Component | Level | Notes |
|---|---|---|
| `sameframe-tracer-cpu`, reproducible film | **L2, tested**; aiming for L4 | the test suite checks L2; the cross-platform CI job checks L4 on the Cornell box and on Crytek Sponza |
| `sameframe-tracer-cpu`, fast film | L1 with one thread, L0 otherwise | deliberately nondeterministic, so the tools have a known positive case to find |
| `sameframe-scene`, smooth vertex normals | **L2, tested**; aiming for L4 | each vertex sums its faces in face order, so no sum depends on scheduling |
| `sameframe-scene`, texture sampling | **L2, tested**; aiming for L4 | sRGB decoding is a table of correctly rounded values, not `pow`; bilinear filtering uses only `+ − ×` and `floor` |
| `sameframe-scene`, sky and sun | **L2, tested**; aiming for L4 | the sky is a linear blend in height, with no `exp` or `pow`; the sun is sampled with one shadow ray and no random numbers |
| `sameframe-tracer-cpu`, glossy and glass scattering | **L2, tested**; aiming for L4 | GGX visible normals are sampled from a disk by rejection instead of with `sin` and `cos`; Fresnel needs only `√` and a fifth power written as multiplications |
| `sameframe-scene`, glTF import | **L2, tested**; aiming for L4 | node transforms use this crate's own matrix code in a fixed order, and quaternions become matrices without trigonometry; normals use the cofactor matrix, with no division |
| `sameframe-image`, JPEG decoding | L4 by a pinned test | `jpeg-decoder` built with `platform_independent`, which leaves out its SIMD code; the test checks the decoded bytes' hash on every CI operating system |
| `sameframe-bvh` | L4 | stable partitioning, a strict order for choosing splits, an ordered merge |
| `sameframe-rng` | L5 | only wrapping 32-bit integer arithmetic, with an identical WGSL version |
| `sameframe-rng`, Sobol sequence | L4, aiming for L5 | integer arithmetic only, as above; the WGSL version, which would make it L5, is not written yet |
| `sameframe-numeric`, `LongAccumulator` and `FixedPoint` | L5 | independent of order by construction |
| `sameframe-numeric`, `reduce::sum_fixed_tree` | L4 | |
| `sameframe-tracer-gpu` | L5 is the aim; nothing is claimed yet | arrives with the GPU backend |

## The rules that keep these promises

1. **Reproducible code uses only correctly rounded operations**: addition,
   subtraction, multiplication, division, square root and comparisons. IEEE
   754 fixes the result of each of these exactly. It does not fix the
   results of `sin`, `cos`, `tan`, `pow`, `exp` or `log`, so those stay off
   reproducible paths.
2. **Multiplies and adds are never fused unless every backend fuses them
   the same way.** Rust and LLVM don't turn `a*b + c` into a fused
   multiply-add unless the code asks for it with `mul_add`, so we never ask.
3. **Any sum that crosses a parallel boundary is computed in a fixed
   order**, either in integers or along a tree whose shape never changes.
4. **Random numbers depend only on the seed, the pixel, the sample and the
   dimension**, never on which thread happened to draw them.
5. **Audit renders have no stopping rules that depend on the data or the
   clock**, such as adaptive sampling or time limits.
6. **Everything that produces output iterates in a defined order.**
7. **Output is stored as lossless 32-bit floating point.** Half floats and
   lossy EXR compression (DWAA, DWAB, B44) can hide differences, or invent
   them.

## How fingerprints treat special values

Fingerprints are computed under `HashPolicy::Canonical` by default. Under
that policy, every NaN counts as the same NaN, whatever its payload, and
`-0.0` counts as `+0.0`. Any difference that remains is a numerical
difference someone could, at least in principle, observe in the image.
The `BitExact` policy keeps every bit as it is, for investigations of
compilers and drivers where those distinctions matter.
