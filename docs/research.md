# Research: reproducible rendering, from first principles to a usable tool

*Prepared 9 December 2026 against the project brief "Same Scene, Same Pixels".
This document justifies the architecture in this repository; ADRs record the
individual decisions.*

---

## 1. Summary

- **The thesis holds up against the evidence.** Blender's own issue tracker
  contains a confirmed report that Cycles is not fully deterministic, with the
  practical consequence that path guiding cannot be made deterministic, plus a
  long series of CPU-vs-GPU output differences (volumes, smoke, OIDN results,
  hybrid tiles). [B1–B5]
- **The numerical remedies are solved problems in isolation.** Reproducible
  summation (ReproBLAS / binned numbers), deterministic GPU reductions
  (CUB/CCCL determinism levels), and deterministic-atomic rewriting (NVIDIA
  Warp) all exist. [N1–N5] What is missing is exactly what the brief says:
  *measurement and localisation for renderers*.
- **Image-diff tools stop at "these images differ".** idiff, pixelmatch and
  NVIDIA FLIP quantify or visualise differences between two images; none
  attributes a difference to a pipeline stage. [I1]
- **The bisector is defensible as the product.** AOVs give a free, causal,
  renderer-agnostic view of pipeline stages; stage ordering turns "13 passes
  differ" into "the root is `diffuse_indirect`, the other 12 are fallout".
- **A working baseline already exists in this repo.** The control experiment
  (`experiments/000-native-control.toml`) reproduces the phenomenon, the
  bisector localises it to the right stage and to the exact tile seams where
  concurrent float atomics collide, and the reproducible mode costs **~5–13%**
  on the reference scene (Linux and Windows, §7) — inside the brief's 5–20%
  estimate.

---

## 2. First principles: where output bits come from

A pixel value is the result of a long chain of floating-point operations. For
two renders to agree bit-for-bit, *every* operation must receive the same
operands, in the same order, under the same rounding rules. Each way that can
fail is a distinct source of nondeterminism.

### 2.1 Arithmetic sources

| Source | Mechanism | Remedy |
|---|---|---|
| Non-associativity | `(a+b)+c ≠ a+(b+c)` once intermediates round; Demmel's canonical example: `(−1+1)+2⁻⁵³ ≠ −1+(1+2⁻⁵³)` [N1] | fix the order, or make the sum order-independent |
| FMA contraction | `a*b+c` computed with one rounding instead of two | never contract implicitly; use FMA everywhere or nowhere |
| Transcendentals | `sin/cos/pow/exp` are not required to be correctly rounded; results depend on the libm or GPU intrinsic | avoid on reproducible paths, or ship one software implementation |
| Denormal handling | FTZ/DAZ modes flush subnormals | fixed CPU flags; avoid subnormal-sensitive code |
| Codegen per CPU | `-march=native` / `target-cpu=native` changes SIMD width and instruction selection | portable baseline target |
| Shader compilers | WGSL does not require compilers to preserve individual f32 rounding points [W1] | integer combination across invocations; per-pixel float work only |

### 2.2 Scheduling sources

| Source | Mechanism | Remedy |
|---|---|---|
| Float atomics | update order = arrival order [N4] | fixed-point integer atomics, or record-then-reduce [N5] |
| Work-stealing reductions | `rayon::sum`, OpenMP `reduction` split adaptively | fixed-shape trees over fixed blocks |
| Per-thread RNG state | random stream depends on which thread did what before | counter-based RNG keyed by pixel/sample/dimension |
| Data-/time-dependent stopping | adaptive sampling, time limits | disable for audits; deterministic noise estimators |
| Online learning | path guiding trains on samples from a nondeterministic renderer → different guiding field → different noise pattern [B1] | deterministic training order, or train on a reproducible subset |

### 2.3 Algorithmic & data-structure sources

| Source | Mechanism | Remedy |
|---|---|---|
| Parallel BVH builds | partition write order, SAH tie-breaks, atomic node allocation | stable partitions, total-order split choice, ordered subtree merge |
| Equal-distance hits | first-visited primitive wins | tie-break on primitive id |
| Unordered containers | hash-map iteration order reaches output | ordered maps / sorted output |
| Different kernels per device | CPU and GPU paths implement "the same" math differently; Blender reports many such cases [B2–B5] | one kernel source compiled for both; parity oracles |
| ML denoisers | convolution algorithm autotuning; non-deterministic backward/atomic ops [D1] | report determinism *up to* the denoise stage; or fix algorithms |

### 2.4 What "same pixels" can mean

NVIDIA CCCL distinguishes `not_guaranteed`, `run_to_run` and `gpu_to_gpu`
determinism for its reductions, with the stronger levels obtained by a fixed
hierarchical reduction tree rather than atomics. [N2] NVIDIA Warp exposes the
same three-way choice and implements it by rewriting atomic patterns into
reproducible reductions at compile time. [N4][N5] We extend this to five
levels (run-to-run → thread-invariant → machine → platform → device); see
`docs/determinism-contract.md`. Every claim this project makes names a level.

---

## 3. Evidence that the problem exists in shipping renderers

| Finding | Source |
|---|---|
| Cycles does not produce exactly the same image on re-render; this blocks deterministic path guiding because training samples differ per run | Blender issue #101726 [B1] |
| CPU and GPU tiles differ in noise and brightness, especially with volumetrics and translucency | #78432 [B2] |
| CPU vs GPU smoke renders differ, and OIDN denoising results also differ | #83170 [B3] |
| CPU+GPU hybrid rendering produces visibly different tiles | T53452, T85226 [B4] |
| Shader-node float precision differences show up as visible tile seams | T67448 [B5] |

The brief's claim that Cycles is deterministic on CPU with fixed seed and
thread count is plausible for simple scenes but **not documented as a
guarantee** and contradicted for features with online learning (guiding).
That is precisely why phase 1 measures before building.

---

## 4. Prior art and baselines

### 4.1 Reproducible arithmetic
- **ReproBLAS / binned summation** (Demmel, Ahrens, Nguyen). A
  "binned" reproducible accumulator gives order-independent sums using only
  standard IEEE operations; with a 6-word accumulator the reported cost is
  roughly 7n additions for n summands (later work: ~9n operations), with an
  error bound far below conventional summation. [N1][N3]
- **Long (Kulisch) accumulators / wide accumulators.** Exact; Collange et al.
  proposed wide accumulators for reproducible GPU float atomics, at an
  area/performance cost. [N6]
- **Deterministic GPU atomics in hardware** — MICRO 2020 work targeting
  reduction workloads, motivated by the run-to-run variance of GPU programs
  and the debugging value of determinism. [N6]
- **Empirical FPNA study** (Shanmugavelu et al., 2024) — statistical
  characterisation of floating-point non-associativity variability in modern
  parallel programming models and the cost of replacing atomics with
  deterministic alternatives. [N7]

*Used here:* `sameframe-numeric` provides fixed-point (atomics-friendly),
an exact long accumulator (Kulisch-style, order- and merge-independent), a
fixed-shape tree, and Neumaier (accurate but *not* order-independent).

### 4.2 Frameworks with determinism modes
- **CUB/CCCL** reductions: three determinism levels, opt-in. [N2]
- **NVIDIA Warp**: `NOT_GUARANTEED` / `RUN_TO_RUN` / `GPU_TO_GPU`;
  atomic patterns are rewritten into reproducible reductions. [N4][N5]
- **PyTorch** `torch.use_deterministic_algorithms`: uses deterministic
  implementations where they exist, raises errors where they don't, and is
  documented as slower; it also turns off numerics-affecting autotuning in
  Inductor. [D1]

*Lesson:* the industry pattern is an **explicit, opt-in mode with a named
guarantee and a documented cost** — the brief's "reproducible mode with a
measured performance cost" is the right product shape.

### 4.3 Image comparison
- **OpenImageIO `idiff`, pixelmatch, engine screenshot testers** — thresholds
  and difference images.
- **NVIDIA FLIP** (HPG 2020) — a perceptual difference evaluator designed
  around how people compare rendered images by flipping between them; Python,
  C++ and a Rust binding (`nv-flip`) exist. [I1]

*Gap:* none of them localises a divergence to a *pipeline stage*, none
attributes it to a variation axis, none produces a reproduction command.

### 4.4 Renderers and components
- **Cycles**: seed and "animated seed" controls; adaptive sampling with noise
  threshold; time limits — all confounds the audit must pin. [R1]
- **Blender CLI**: `-t/--threads`, `--python`, `-f`, and Cycles options after
  `--` such as `--cycles-device` (CPU, CUDA, OPTIX, HIP, ONEAPI, METAL). [R2]
- **Embree**: `RTC_SCENE_FLAG_ROBUST` avoids accuracy-reducing optimisations
  for robust traversal — a precision flag, not a determinism guarantee. [R3]
- **Mitsuba 3 / Dr.Jit**: JIT-compiled kernels through LLVM or CUDA/OptiX;
  the obvious second renderer for a cross-renderer audit. [R4]
- **OIDN**: CPU and GPU devices; denoiser output is a separate stage in our
  pipeline model so its contribution is measured, not assumed. [R5]

### 4.5 WebGPU / WGSL constraints (phase 3)
- WGSL core provides 32-bit integer atomics only; no float atomics, no
  64-bit atomics → reproducible splatting uses split hi/lo `u32` with carry
  (`shaders/film_fixed.wgsl`, oracle `SplitAtomicU64`).
- Compilers may not preserve individual f32 rounding points [W1]; the WebGPU
  CTS has an extensive floating-point test methodology worth reusing. [W2]

---

## 5. From first principles to architecture

| Principle | Consequence in the codebase |
|---|---|
| The product must work on renderers we don't control | audit/bisect depend only on AOVs; renderers are drivers (`sameframe-audit/src/driver/`) |
| A digest must be a property of the *image*, not the file | canonical decoded-pixel hashing with explicit policy (`sameframe-hash`) |
| Localisation must be cheap before it is precise | stage (manifest) → tile (digests) → pixel (ULP) |
| "Why" needs the variation axis | equivalence classes tested against threads/seed/device/host/repeat (`bisect/matrix.rs`) |
| Every number must be reproducible | manifests record renderer version, command, scene hash, host, sameframe commit |
| The proof must be falsifiable | reproducible mode asserted in tests and cross-OS CI; fast mode kept as positive control |
| GPU port must not fork the math | WGSL kernels have CPU oracles in the same crate |

---

## 6. Experimental methodology

**Unit of observation:** one *pass* of one *run*. A run is fully described by
`(renderer, version, scene sha256, variation, host)`.

**Metrics**
- *Divergence rate* of a pass: fraction of runs outside the majority class.
- *Run-to-run nondeterminism*: any two runs with identical configuration in
  different classes.
- *Axis attribution*: an axis "explains" a split if class membership is a
  function of that axis.
- *Magnitude*: % pixels differing, max ULP, ULP histogram, max abs error.
- *Cost of determinism*: wall time reproducible ÷ fast, same scene/hardware,
  warm caches, ≥3 repetitions.

**Confounds to pin** (enforced by `scripts/blender/sameframe_setup.py`):
adaptive sampling, time limits, animated seed, compositor/sequencer, half
float or lossy EXR codecs, persistent data, resolution.

**Threats to validity**
- Thermal throttling and turbo change timing, not bits — but time-based
  features (time limit) convert timing into bits. Disabled.
- Different Blender builds (official vs distro) can differ in compiler flags;
  record `blender --version` and the binary hash.
- GPU driver auto-updates mid-experiment; record driver version per run.

---

## 7. Baseline results from this repository

Reference scene `builtin:cornell`, 128×128, 8 spp, tent filter radius 1.5,
cloud Linux x86-64 VM (indicative only; rerun on target hardware).

**Control audit (fast film, float atomics)** — 3 thread counts × 3 repeats:

| pass | classes | divergence rate | run-to-run nondeterministic |
|---|--:|--:|:-:|
| depth / normal / albedo / emission | 1 | 0% | no |
| diffuse_direct / diffuse_indirect / beauty | 5 | 66.7% | **yes** |

1-thread runs agree with each other; 2-thread runs happened to agree with
each other but not with 1-thread; 8-thread runs disagreed with every other
run. Bisecting two 8-thread repeats: root stage `lighting`
(`diffuse_direct`, `diffuse_indirect`), `beauty` correctly reported as
fallout, ~5.5% of pixels differing by at most 14 ULP. The mosaic
(`docs/img/control-mosaic.png`) shows divergence only along tile seams —
exactly where neighbouring tiles' filter footprints overlap and float
atomics race. This is the causal story the tool is meant to surface, and it
surfaced it unaided.

**Reproducible film** — identical digests for every pass at 1, 2, 3, 4, 8
threads and across repeats (`cargo xtask determinism`).

**Cost of determinism** (`cargo xtask bench`, 256², 16 spp):

| host | fast | reproducible | cost |
|---|--:|--:|--:|
| cloud Linux x86-64 VM | 1.28 s | 1.34 s | **+4.7%** |
| Windows x86-64, 8 threads, run 1 | 0.539 s | 0.581 s | +7.8% |
| Windows x86-64, 8 threads, run 2 | 0.539 s | 0.607 s | +12.6% |
| Windows x86-64, 8 threads, run 3 | 0.729 s | 0.784 s | +7.6% |

A single `bench` run times three frames per mode, and on Windows the fast
mode alone ranged from 0.54 to 1.01 s across runs, so read the cost from
several runs, as §6's protocol says.

The control audit and the bisector reproduced on the Windows host as on
Linux: the same class pattern (5 classes, 66.7% divergence), the root stage
`lighting`, and at most 14 ULP.

The Windows figure was first **+415%**. Each splat converts its value to
fixed point with round-half-to-even, and the portable x86-64 baseline this
project builds for (no `target-cpu=native`, see `.cargo/config.toml`) has no
rounding instruction, so `f64::round_ties_even` became a library call: about
28 ns per call on Windows, against 2 ns on Linux. `to_fixed` now rounds by
adding and subtracting `1.5 × 2^52`, which rounds the same way in IEEE 754's
default mode and costs about 3 ns there. The integers are identical for all
2^32 `f32` inputs (an exhaustive test in `sameframe-numeric`) and
`cargo xtask determinism` writes the same digests as before. A determinism
mechanism whose cost depends on the C runtime's maths library is worth
checking on each target platform.

---

## 8. Risks revisited

| Risk (brief §7) | Update from research |
|---|---|
| Audit finds nothing | Mitigated by evidence above; also, even a null CPU result leaves the CPU↔GPU axis, which the tracker shows is far from null |
| Reproducibility reads as boring | The mosaic is a strong visual; seams are intuitive |
| Denoisers defeat the point | Modelled as a separate `denoise` stage; report "deterministic up to denoise" |
| Crowded by Vello/Mitsuba | No existing tool does stage-level localisation across renderers |
| Over-claiming | Every claim carries a determinism level (L1–L5) |

---

## 9. References

- **[B1]** Blender issue #101726 — Cycles does not generate the exact same images when a scene is rendered twice. https://projects.blender.org/blender/blender/issues/101726
- **[B2]** Blender issue #78432 — Inconsistency in render output between CPU and GPU. https://projects.blender.org/blender/blender/issues/78432
- **[B3]** Blender issue #83170 — Smoke render on CPU is different from GPU. https://projects.blender.org/blender/blender/issues/83170
- **[B4]** Blender T53452 / T85226 — CPU and GPU produce different results / OptiX CPU+GPU bucket differences. https://developer.blender.org/T53452 · https://developer.blender.org/T85226
- **[B5]** Blender T67448 — Shader node float precision issue causes different results on CPU and GPU. https://developer.blender.org/T67448
- **[N1]** Demmel, Nguyen — Efficient Reproducible Floating-Point Reduction Operations on Large Scale Systems (SIAM AN13). https://bebop.cs.berkeley.edu/reproblas/docs/talks/SIAM_AN13.pdf · ReproBLAS: https://bebop.cs.berkeley.edu/reproblas
- **[N2]** NVIDIA — Controlling Floating-Point Determinism in NVIDIA CCCL. https://developer.nvidia.com/blog/controlling-floating-point-determinism-in-nvidia-cccl
- **[N3]** Ahrens, Demmel, Nguyen — Algorithms for Efficient Reproducible Floating Point Summation, ACM TOMS 2020 (doi:10.1145/3389360); tech report UCB/EECS-2016-121.
- **[N4]** NVIDIA Warp — Deterministic Execution. https://nvidia.github.io/warp/v1.20/user_guide/execution_and_performance/deterministic_execution.html
- **[N5]** NVIDIA Warp v1.19 docs (deterministic lowering details). https://nvidia.github.io/warp/v1.19/user_guide/execution_and_performance/deterministic_execution.html
- **[N6]** Deterministic GPU atomics for reduction workloads, MICRO-53 (2020). https://microarch.org/micro53/papers/738300a981.pdf
- **[N7]** Shanmugavelu et al. — Impacts of floating-point non-associativity on reproducibility for HPC and deep learning applications (arXiv:2408.05148). https://arxiv.org/abs/2408.05148
- **[D1]** PyTorch — Reproducibility notes and `torch.use_deterministic_algorithms`. https://docs.pytorch.org/docs/main/notes/randomness.html
- **[I1]** Andersson et al. — FLIP: A Difference Evaluator for Alternating Images, HPG 2020. https://research.nvidia.com/publication/flip · Rust binding: https://docs.rs/nv-flip
- **[R1]** Blender manual — Cycles sampling settings (seed, animated seed, adaptive sampling, time limit). https://docs.blender.org/manual/en/dev/render/cycles/render_settings/sampling.html
- **[R2]** Blender manual — Command line arguments. https://docs.blender.org/manual/en/4.5/advanced/command_line/arguments.html
- **[R3]** Embree — `rtcSetSceneFlags`. https://www.mankier.com/3/rtcSetSceneFlags.3embree4
- **[R4]** Jakob et al. — Dr.Jit: A Just-In-Time Compiler for Differentiable Rendering (arXiv:2202.01284); Mitsuba 3. https://github.com/mitsuba-renderer/mitsuba3
- **[R5]** Intel Open Image Denoise. https://github.com/RenderKit/oidn
- **[W1]** luma.gl — GPU floating-point precision techniques (notes on WGSL rounding guarantees). https://luma.gl/docs/api-guide/shaders/gpu-floating-point-precision
- **[W2]** WebGPU CTS floating-point primer. https://github.com/gpuweb/cts/blob/main/docs/fp_primer.md
- Jarzynski, Olano — Hash Functions for GPU Rendering, JCGT 9(3), 2020.
- Salmon et al. — Parallel Random Numbers: As Easy as 1, 2, 3 (Random123), SC 2011.
- Wald — On fast construction of SAH-based bounding volume hierarchies, IEEE RT 2007.
- Duff et al. — Building an Orthonormal Basis, Revisited, JCGT 6(1), 2017.
