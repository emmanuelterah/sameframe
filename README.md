# sameframe

**Same scene, same pixels.** Render a scene twice with the same settings and
you would expect the same image back, bit for bit. Many renderers don't give
you that. `sameframe` measures how often they don't, finds where in the
render the two images first part ways, and shows what it costs to make the
result repeatable.

![Two eight-thread renders of the built-in scene. Left: the image. Right: the pixels that differ between the two runs, in red, along the seams between tiles.](docs/img/control-mosaic.png)

*Two renders of the same frame, made with the same settings and eight
threads. The red pixels differ between them. They sit on the seams between
tiles, where neighbouring threads add light into the same pixels in
whichever order they finish.*

## What it does

`sameframe` is one command with three jobs.

**`sameframe audit`** renders a scene many times with an unmodified
renderer, varying one thing at a time: the number of threads, the random
seed, the device, or nothing at all, just running it again. It records a
fingerprint of every render pass (depth, normals, each lighting component,
the final image) and groups the renders that came out identical. Blender's
Cycles renderer is supported today.

**`sameframe bisect`** takes two renders that differ and works out where the
difference starts. It walks the passes in the order a renderer produces
them and reports the first stage that disagrees, which passes are the cause
and which merely inherit the difference, where in the image it is, how large
it is, and a picture of it.

**`sameframe render`** is a small reference path tracer with a reproducible
mode. In that mode its output is bit-identical whatever the number of
threads, which the test suite checks, and a CI job compares its results
across Linux, Windows and macOS, on the built-in Cornell box and on Crytek
Sponza. It serves both as proof that reproducible
rendering is achievable and as a way to measure what it costs.

## Getting started

You need Rust 1.85 or later.

```sh
# build and run the tests
cargo test --workspace

# see the problem on the built-in scene: the "fast" film adds light with
# floating-point atomics, so results depend on thread timing
cargo run --release -p sameframe-cli -- audit experiments/000-native-control.toml
cat runs/000-native-control-fast/report.md

# find where two of those renders first differ
cargo run --release -p sameframe-cli -- bisect \
    runs/000-native-control-fast/cpu-t8-s0-r0 runs/000-native-control-fast/cpu-t8-s0-r1 \
    --pixels --mosaic-pass beauty

# measure the cost of determinism, and check that the reproducible mode
# really is the same at every thread count
cargo run --release -p xtask -- bench
cargo run --release -p xtask -- determinism
```

To audit Blender itself you also need Blender and the scene files; see
[`scenes/README.md`](scenes/README.md). Each experiment in `experiments/`
can be previewed with `--dry-run`, which prints every Blender command it
would run without running them.

## What we have found so far

The first study, [Does Cycles render the same image
twice?](docs/report/cycles-threads/README.md), audited Blender 5.3.1 on the
CPU. With one thread, Cycles repeats itself exactly. With more than one, it
doesn't: the same render, run again, produced a different image almost every
time. The differences begin at the first surface a camera ray hits, as tiny
changes in the surface normal on some of the scene's objects, and trace back
to multithreaded work Cycles does while preparing the scene's meshes.

## Finding your way around

```
sameframe/
├── crates/
│   ├── sameframe-core/        shared vocabulary: passes, pipelines, variations, manifests, digests
│   ├── sameframe-numeric/     order-independent arithmetic: fixed-point atomics, exact sums, ULPs
│   ├── sameframe-rng/         counter-based random numbers (CPU twin of shaders/rng.wgsl)
│   ├── sameframe-hash/        fingerprints of render passes, whole and per tile
│   ├── sameframe-image/       render pass buffers; EXR, PFM, raw and PPM files
│   ├── sameframe-scene/       scene description and the built-in test scenes
│   ├── sameframe-bvh/         a parallel BVH that is identical for any thread count
│   ├── sameframe-tracer-cpu/  the reference path tracer (reproducible and fast films)
│   ├── sameframe-tracer-gpu/  GPU kernels in WGSL, with CPU models to test them against
│   ├── sameframe-audit/       renders a scene under many variations and records the results
│   ├── sameframe-bisect/      finds where two renders first differ
│   ├── sameframe-report/      Markdown reports and difference images
│   └── sameframe-cli/         the `sameframe` command
├── xtask/                     repository tasks: determinism check, cross-OS comparison, benchmark
├── experiments/               audit plans; each file is one repeatable experiment
├── scripts/blender/           scripts Blender runs during an audit
├── scenes/                    where each scene comes from, with checksums (downloads are not committed)
├── docs/
│   ├── research.md            the reasoning: sources of nondeterminism, prior work, measurements
│   ├── determinism-contract.md  what "the same" means, at five levels, and who promises what
│   ├── roadmap.md             what is done and what comes next
│   ├── report/                write-ups of the studies
│   └── adr/                   records of the main design decisions
└── ARCHITECTURE.md            how the crates fit together, and where to make a given change
```

Before changing code, read [`ARCHITECTURE.md`](ARCHITECTURE.md). For the
reasoning behind the design, read [`docs/research.md`](docs/research.md).

## Status

The foundations are in place: the reference tracer, and the audit, bisect
and report commands working end to end. The first Cycles study is complete
and found a real, localisable effect. Next comes a broader Cycles audit
across devices, seeds, machines and Blender versions; see
[`docs/roadmap.md`](docs/roadmap.md).

## Licence

MIT; see [`LICENSE`](LICENSE).
