# Reproducible rendering, from first principles to a working tool

*First written on 9 December 2026 in response to the project brief "Same
Scene, Same Pixels", and updated as results come in. This document explains
the reasoning behind the design of this repository; the records in
`docs/adr/` capture the individual decisions.*

## 1. Summary

The brief's central claim is that renderers often fail to reproduce the
same frame, and that nobody offers a good way to find out why. The evidence
supports it. Blender's own issue tracker holds a confirmed report that
Cycles does not render exactly the same image twice, which in practice means
its path guiding cannot be made deterministic, along with a long series of
reports of CPU and GPU renders that disagree, in volumes, smoke, denoising
and hybrid rendering [B1–B5]. Our own first study has since confirmed the
effect directly: Blender 5.3.1 on the CPU gives different pixels from run to
run whenever it uses more than one thread (section 7).

The numerical remedies are not new. Reproducible summation (ReproBLAS and
its binned numbers), deterministic GPU reductions (the determinism levels in
NVIDIA's CUB and CCCL) and the automatic rewriting of atomics into
reproducible reductions (NVIDIA Warp) all exist [N1–N5]. What is missing is
what the brief identifies: a way to *measure* reproducibility in renderers
and to *locate* where it breaks.

Image-comparison tools don't fill that gap. `idiff`, pixelmatch and NVIDIA's
FLIP all quantify or visualise how two images differ [I1], but none of them
can say at which point in the rendering pipeline the difference began.

That is why the bisector is the heart of the product. Render passes give a
free, causal and renderer-independent view of a renderer's pipeline, and
ordering them by stage turns "thirteen passes differ" into "the difference
begins in `diffuse_indirect`; the other twelve inherit it".

The tool already works on the project's own control experiment
(`experiments/000-native-control.toml`). It reproduces the problem, the
bisector traces it to the right stage and to the tile seams where floating
point atomics collide, and the reproducible mode costs between 5% and 13% of
render time on the reference scene, measured on Linux and Windows. That sits
inside the brief's estimate of 5–20%.

## 2. First principles: where the bits of a pixel come from

A pixel's value is the end of a long chain of floating-point operations.
For two renders to agree bit for bit, every one of those operations must
receive the same operands, in the same order, rounded under the same rules.
Each way that can fail is a separate source of nondeterminism, and they fall
into three groups.

### 2.1 Arithmetic

| Source | What happens | Remedy |
|---|---|---|
| Addition is not associative | once intermediate results are rounded, `(a + b) + c` can differ from `a + (b + c)`. Demmel's classic example: `(−1 + 1) + 2⁻⁵³ ≠ −1 + (1 + 2⁻⁵³)` [N1] | fix the order, or use a sum whose result doesn't depend on it |
| Fused multiply-add | `a*b + c` computed with one rounding instead of two | never fuse implicitly; fuse everywhere or nowhere |
| Transcendental functions | `sin`, `cos`, `pow` and `exp` need not be correctly rounded, so results depend on the maths library or GPU intrinsic | keep them off reproducible paths, or ship one software implementation |
| Subnormal numbers | flush-to-zero modes replace very small numbers with zero | fix the processor flags; avoid code that is sensitive to subnormals |
| Code generated per processor | `-march=native` or `target-cpu=native` changes the SIMD width and the instructions chosen | build for a portable baseline |
| Shader compilers | WGSL does not require compilers to preserve each individual f32 rounding [W1] | combine results across invocations in integers; keep float work per pixel |

### 2.2 Scheduling

| Source | What happens | Remedy |
|---|---|---|
| Floating-point atomics | values are added in whatever order they arrive [N4] | fixed-point integer atomics, or record first and reduce afterwards [N5] |
| Work-stealing reductions | `rayon::sum` and OpenMP reductions split the work differently each time | trees of fixed shape over fixed blocks |
| Random-number state per thread | the stream a pixel gets depends on what its thread did before | counter-based random numbers keyed by pixel, sample and dimension |
| Stopping rules based on data or time | adaptive sampling and time limits stop at different points | disable them for audits; use deterministic noise estimates |
| Online learning | path guiding learns from samples drawn by a nondeterministic renderer, so it learns a different guiding field and produces different noise each time [B1] | train in a deterministic order, or on a reproducible subset of samples |

### 2.3 Algorithms and data structures

| Source | What happens | Remedy |
|---|---|---|
| Parallel BVH construction | the order of writes during partitioning, ties when choosing splits, and atomic node allocation all vary | stable partitioning, a strict order for split choices, an ordered merge of subtrees |
| Hits at equal distance | whichever primitive was visited first wins | break ties by primitive id |
| Unordered containers | a hash map's iteration order reaches the output | ordered maps, sorted output |
| Separate kernels per device | CPU and GPU implement "the same" maths differently, and Blender reports many such cases [B2–B5] | one kernel source compiled for both, checked against shared reference models |
| Machine-learned denoisers | convolution algorithms chosen by autotuning; nondeterministic atomic operations [D1] | report determinism up to the denoising stage, or fix the algorithms |

### 2.4 What "the same pixels" can mean

NVIDIA's CCCL distinguishes three levels of determinism for its reductions:
none guaranteed, run to run, and GPU to GPU. It reaches the stronger levels
by replacing atomics with a fixed hierarchical reduction tree [N2]. NVIDIA
Warp offers the same three-way choice and implements it by rewriting atomic
patterns into reproducible reductions when it compiles a kernel [N4][N5].
We extend the idea to five levels: run to run, any thread count, any
machine, any platform and any device. `docs/determinism-contract.md`
defines them, and every claim this project makes names one of them.

## 3. Evidence that shipping renderers have the problem

The issue trackers of production renderers record the problem in several
forms:

| What was reported | Where |
|---|---|
| Cycles does not render exactly the same image twice, which prevents deterministic path guiding because each run trains on different samples | Blender issue #101726 [B1] |
| CPU and GPU tiles differ in noise and brightness, especially with volumes and translucency | #78432 [B2] |
| Smoke renders differently on CPU and GPU, and so do OIDN-denoised results | #83170 [B3] |
| Rendering on CPU and GPU together produces visibly different tiles | T53452, T85226 [B4] |
| Differences in shader-node float precision show up as visible tile seams | T67448 [B5] |

The brief assumed that Cycles on the CPU is deterministic once the seed and
the thread count are fixed. That was plausible for simple scenes, but
Blender never documented it as a guarantee, and #101726 already contradicted
it. Our first study (section 7) measured it before building anything
further, and found the opposite: with more than one thread, the same render
gives different pixels from one run to the next.

## 4. Prior work

### 4.1 Reproducible arithmetic

**ReproBLAS and binned summation**, by Demmel, Ahrens and Nguyen, give sums
whose result does not depend on order, using only standard IEEE operations.
With a six-word accumulator the reported cost is roughly 7n additions for n
values (later work puts it at about 9n operations), with an error bound far
tighter than ordinary summation [N1][N3].

**Long accumulators**, in the style of Kulisch, are exact. Collange and
colleagues proposed wide accumulators for reproducible floating-point
atomics on GPUs, at some cost in chip area and speed [N6].

**Deterministic GPU atomics in hardware** were proposed at MICRO 2020 for
reduction workloads, motivated by the variation between runs of GPU
programs and by how much easier deterministic programs are to debug [N6].

**Shanmugavelu and colleagues (2024)** characterised statistically how much
floating-point non-associativity varies results across modern parallel
programming models, and what it costs to replace atomics with deterministic
alternatives [N7].

`sameframe-numeric` draws on this work. It provides fixed-point
accumulation (which suits atomics), an exact long accumulator that is
independent of order and of how partial sums are merged, a reduction tree of
fixed shape, and Neumaier summation, which is accurate but *not* independent
of order.

### 4.2 Frameworks with a determinism mode

CUB and CCCL reductions offer three levels of determinism, chosen by the
caller [N2]. NVIDIA Warp offers `NOT_GUARANTEED`, `RUN_TO_RUN` and
`GPU_TO_GPU`, and rewrites atomic patterns into reproducible reductions
[N4][N5]. PyTorch's `torch.use_deterministic_algorithms` switches to
deterministic implementations where they exist and raises an error where
they don't. Its documentation is candid that this is slower, and it also
turns off autotuning that could change numerical results in Inductor [D1].

The common pattern across all three is an explicit mode that you opt into,
with a named guarantee and a documented cost. The brief's "reproducible mode
with a measured performance cost" follows that same pattern, which suggests
it is the right shape for the product.

### 4.3 Image comparison

OpenImageIO's `idiff`, pixelmatch and the screenshot testers built into
game engines compare images against thresholds and produce difference
images. NVIDIA's FLIP, presented at HPG 2020, is a perceptual difference
measure designed around how people compare rendered images by flipping
between them; it has Python, C++ and Rust (`nv-flip`) implementations [I1].

None of these tools locates a divergence at a stage of the pipeline,
attributes it to a setting such as the thread count, or produces a command
that reproduces it.

### 4.4 Renderers and their components

**Cycles** offers a seed, an "animated seed" option, adaptive sampling with
a noise threshold, and time limits. An audit has to pin every one of these
[R1].

**Blender's command line** provides `-t` (or `--threads`), `--python` and
`-f`, and accepts Cycles options after `--`, such as `--cycles-device` with
CPU, CUDA, OPTIX, HIP, ONEAPI or METAL [R2]. Note that `-t` sets the thread
count for all of Blender, not only for Cycles.

**Embree's** `RTC_SCENE_FLAG_ROBUST` avoids optimisations that reduce
accuracy, to make traversal robust. It is a precision setting, not a
promise of determinism [R3].

**Mitsuba 3 and Dr.Jit** compile kernels just in time through LLVM or
CUDA/OptiX. Mitsuba is the obvious second renderer for comparing renderers
against each other [R4].

**OIDN** runs on both CPUs and GPUs. In our pipeline model the denoiser is a
separate stage, so its contribution to any difference is measured rather
than assumed [R5].

### 4.5 Constraints from WebGPU and WGSL

These constraints apply to the planned GPU backend. WGSL's core language
offers only 32-bit integer atomics, with no floating-point and no 64-bit
atomics. Reproducible splatting on the GPU therefore splits a 64-bit fixed
point value into high and low `u32` words with an explicit carry
(`shaders/film_fixed.wgsl`, checked against `SplitAtomicU64` on the CPU).
WGSL compilers may also not preserve individual f32 roundings [W1]. The
WebGPU conformance test suite has a thorough approach to testing floating
point behaviour that is worth reusing [W2].

## 5. From principles to architecture

Each of the design's main features follows from one principle:

| Principle | What it means in the code |
|---|---|
| The product must work on renderers we don't control | audit and bisect depend only on render passes; each renderer is a driver (`sameframe-audit/src/driver/`) |
| A fingerprint must belong to the *image*, not the file | fingerprints are taken over decoded pixels, under an explicit policy (`sameframe-hash`) |
| Locating a difference must be cheap before it is precise | first the stage (from the manifests), then the tile (from stored fingerprints), then the pixel (ULP statistics) |
| Explaining *why* needs the setting that changed | renders are grouped and each setting (threads, seed, device, host, repeat) is tested against the grouping (`bisect/matrix.rs`) |
| Every number must be reproducible | each run's manifest records the renderer version, command, scene checksum, host and `sameframe` commit |
| The claims must be falsifiable | the reproducible mode is checked by tests and by cross-platform CI, and the fast mode is kept as a known positive case |
| The GPU port must not fork the maths | each WGSL kernel has a CPU model in the same crate |

## 6. How experiments are run

The unit of observation is one render pass of one run. A run is completely
described by the renderer, its version, the scene's checksum, the variation
(the thread count, seed, device and repeat number) and the host it ran on.

Five measures describe the results. A pass's **divergence rate** is the
fraction of runs that fall outside the largest group of identical results.
A renderer shows **run-to-run nondeterminism** if any two runs with
identical settings produce different results. A setting **explains** a
split if the grouping of runs is a function of that setting alone. The
**magnitude** of a difference is described by the share of pixels that
differ, the largest difference in ULPs, the ULP histogram and the largest
absolute difference. And the **cost of determinism** is the reproducible
render time divided by the fast render time, on the same scene and
hardware, with warm caches and at least three repetitions.

Several settings would make renders differ for reasons that have nothing to
do with what we are testing. `scripts/blender/sameframe_setup.py` pins all
of them: adaptive sampling, time limits, the animated seed, the compositor
and sequencer, half-float or lossy EXR compression, persistent data and the
resolution. A scene can also animate these settings itself, which overrides
whatever value a script sets: the classroom demo file keys its own seed. The
setup script therefore removes any animation on the settings it pins, and
checks after evaluating the frame that they held.

Three threats to validity remain. Thermal throttling and turbo boost change
timing but not bits, except where a feature turns timing into bits, as a
time limit does; that is why time limits are disabled. Different builds of
Blender, official or from a Linux distribution, may be compiled with
different flags, so every run records `blender --version` and the build
hash. And GPU drivers can update themselves in the middle of an experiment,
so every run records the driver version.

## 7. Results so far

### 7.1 The control experiment

The reference scene `builtin:cornell` was rendered at 128 × 128 pixels with
8 samples per pixel and a tent filter of radius 1.5. These numbers come from
a Linux x86-64 virtual machine in the cloud, and were later reproduced on a
Windows machine.

With the fast film, which adds light using floating-point atomics, we
rendered the scene at three thread counts, three times each:

| Passes | Groups of identical results | Divergence rate | Varies from run to run |
|---|--:|--:|:-:|
| depth, normal, albedo, emission | 1 | 0% | no |
| diffuse direct, diffuse indirect, beauty | 5 | 66.7% | **yes** |

The single-threaded runs agreed with one another. The two-threaded runs
happened to agree with one another but not with the single-threaded ones.
Every eight-threaded run disagreed with every other run. Bisecting two of
the eight-threaded renders placed the root at the `lighting` stage
(`diffuse_direct` and `diffuse_indirect`), with `beauty` correctly reported
as fallout. About 5.5% of pixels differed, by at most 14 ULPs. The
difference image (`docs/img/control-mosaic.png`) shows the differences only
along the seams between tiles, exactly where neighbouring tiles' filter
footprints overlap and their float atomics race. That is the causal story
the tool exists to surface, and it surfaced it without any help. On Windows
the same audit and bisect gave the same pattern: five groups, 66.7%
divergence, a root at `lighting` and at most 14 ULPs.

With the reproducible film, every pass produced identical fingerprints at
1, 2, 3, 4 and 8 threads, and across repeats (`cargo xtask determinism`).

### 7.2 The cost of determinism

`cargo xtask bench` renders the scene at 256 × 256 pixels with 16 samples
per pixel, in both modes:

| Host | Fast | Reproducible | Cost |
|---|--:|--:|--:|
| Linux x86-64 virtual machine | 1.28 s | 1.34 s | **+4.7%** |
| Windows x86-64, 8 threads, run 1 | 0.539 s | 0.581 s | +7.8% |
| Windows x86-64, 8 threads, run 2 | 0.539 s | 0.607 s | +12.6% |
| Windows x86-64, 8 threads, run 3 | 0.729 s | 0.784 s | +7.6% |

A single run of the benchmark times only three frames in each mode, and on
Windows the fast mode on its own varied from 0.54 to 1.01 seconds between
runs. The cost should therefore be read from several runs, as section 6
asks.

The Windows figure was at first a startling **+415%**. The reproducible film
converts each contribution to fixed point, rounding half to even. Because
the project builds for a portable x86-64 baseline (with no
`target-cpu=native`, as `.cargo/config.toml` explains), the processor has
no single instruction for that rounding, so `f64::round_ties_even` became a
call into the C library. That call took about 28 nanoseconds on Windows,
against about 2 on Linux. `to_fixed` now rounds by adding and then
subtracting 1.5 × 2⁵², which rounds in exactly the same way under IEEE 754's
default rounding mode and costs about 3 nanoseconds. The new conversion
gives the same integer as the old one for all 2³² possible `f32` inputs,
which an exhaustive test in `sameframe-numeric` checks, and
`cargo xtask determinism` writes the same fingerprints as before. The lesson
is a general one: a determinism mechanism whose cost depends on the
platform's maths library needs to be measured on every platform it targets.

### 7.3 Cycles

The Cycles thread-count study rendered Blender's *classroom* scene with
Blender 5.3.1 on the CPU, twelve times: with 1, 2, 4 and 8 threads, three
times each. The single-threaded renders were identical in every pass. The
multithreaded renders differed from one another almost every time; the
final image came out nine different ways in twelve renders.

Bisect placed the start of the divergence at the first surface hit: depth
was identical, but the surface normals and colours on the classroom's
furniture differed by about 10⁻⁶. The differences survived with a single
sample per pixel, so they arise before samples are added together. Blender's
evaluated geometry was identical at every thread count, so they arise inside
Cycles. Shading every mesh flat removed them entirely: with no smooth vertex
normals to compute, one-thread and eight-thread renders were bit-identical
in every pass, at one sample per pixel and at 64. In this scene, the
multithreaded computation of smooth vertex normals is the whole cause, as
Blender issue #101726 suspected [B1].

The full write-up, with the reports, bisect results and difference image,
is in [`docs/report/cycles-threads/`](report/cycles-threads/README.md).

## 8. The brief's risks, revisited

**The audit might find nothing.** It didn't: section 7.3 shows Cycles
varying from run to run on the CPU. Even had it found nothing there, the
CPU-versus-GPU comparison would remain, and the issue tracker shows that
comparison is far from clean.

**Reproducibility might seem dull.** The difference images make it
concrete: the seams in the control experiment and the furniture in the
Cycles study show at a glance where renders part ways.

**Denoisers might defeat the point.** The pipeline model treats denoising
as a separate stage, so a result can be reported as "deterministic up to
the denoiser" rather than not at all.

**The field might be crowded by projects such as Vello or Mitsuba.** None
of them locates a divergence at a stage of the pipeline across renderers.

**The project might over-claim.** Every claim names a level from the
determinism contract (L1 to L5), which keeps each one specific and
checkable.

## 9. References

- **[B1]** Blender issue #101726: Cycles does not generate the exact same images when a scene is rendered twice. https://projects.blender.org/blender/blender/issues/101726
- **[B2]** Blender issue #78432: Inconsistency in render output between CPU and GPU. https://projects.blender.org/blender/blender/issues/78432
- **[B3]** Blender issue #83170: Smoke render on CPU is different from GPU. https://projects.blender.org/blender/blender/issues/83170
- **[B4]** Blender T53452 and T85226: CPU and GPU produce different results; OptiX CPU+GPU bucket differences. https://developer.blender.org/T53452 · https://developer.blender.org/T85226
- **[B5]** Blender T67448: Shader node float precision issue causes different results on CPU and GPU. https://developer.blender.org/T67448
- **[N1]** Demmel, Nguyen. Efficient Reproducible Floating-Point Reduction Operations on Large Scale Systems (SIAM AN13). https://bebop.cs.berkeley.edu/reproblas/docs/talks/SIAM_AN13.pdf · ReproBLAS: https://bebop.cs.berkeley.edu/reproblas
- **[N2]** NVIDIA. Controlling Floating-Point Determinism in NVIDIA CCCL. https://developer.nvidia.com/blog/controlling-floating-point-determinism-in-nvidia-cccl
- **[N3]** Ahrens, Demmel, Nguyen. Algorithms for Efficient Reproducible Floating Point Summation. ACM TOMS, 2020 (doi:10.1145/3389360); technical report UCB/EECS-2016-121.
- **[N4]** NVIDIA Warp: Deterministic Execution. https://nvidia.github.io/warp/v1.20/user_guide/execution_and_performance/deterministic_execution.html
- **[N5]** NVIDIA Warp v1.19 documentation (details of deterministic lowering). https://nvidia.github.io/warp/v1.19/user_guide/execution_and_performance/deterministic_execution.html
- **[N6]** Deterministic GPU atomics for reduction workloads. MICRO-53, 2020. https://microarch.org/micro53/papers/738300a981.pdf
- **[N7]** Shanmugavelu et al. Impacts of floating-point non-associativity on reproducibility for HPC and deep learning applications (arXiv:2408.05148). https://arxiv.org/abs/2408.05148
- **[D1]** PyTorch: Reproducibility notes and `torch.use_deterministic_algorithms`. https://docs.pytorch.org/docs/main/notes/randomness.html
- **[I1]** Andersson et al. FLIP: A Difference Evaluator for Alternating Images. HPG 2020. https://research.nvidia.com/publication/flip · Rust binding: https://docs.rs/nv-flip
- **[R1]** Blender manual: Cycles sampling settings (seed, animated seed, adaptive sampling, time limit). https://docs.blender.org/manual/en/dev/render/cycles/render_settings/sampling.html
- **[R2]** Blender manual: Command line arguments. https://docs.blender.org/manual/en/4.5/advanced/command_line/arguments.html
- **[R3]** Embree: `rtcSetSceneFlags`. https://www.mankier.com/3/rtcSetSceneFlags.3embree4
- **[R4]** Jakob et al. Dr.Jit: A Just-In-Time Compiler for Differentiable Rendering (arXiv:2202.01284); Mitsuba 3. https://github.com/mitsuba-renderer/mitsuba3
- **[R5]** Intel Open Image Denoise. https://github.com/RenderKit/oidn
- **[W1]** luma.gl: GPU floating-point precision techniques (notes on WGSL rounding guarantees). https://luma.gl/docs/api-guide/shaders/gpu-floating-point-precision
- **[W2]** WebGPU CTS floating-point primer. https://github.com/gpuweb/cts/blob/main/docs/fp_primer.md
- Jarzynski, Olano. Hash Functions for GPU Rendering. JCGT 9(3), 2020.
- Salmon et al. Parallel Random Numbers: As Easy as 1, 2, 3 (Random123). SC 2011.
- Wald. On fast construction of SAH-based bounding volume hierarchies. IEEE Symposium on Interactive Ray Tracing, 2007.
- Duff et al. Building an Orthonormal Basis, Revisited. JCGT 6(1), 2017.
