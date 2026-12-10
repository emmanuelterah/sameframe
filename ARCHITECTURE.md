# Architecture

This document explains how `sameframe` is put together and, more
practically, where to go to make a given change.

## How the crates are layered

The code is split into crates, one per concern, arranged in layers.
Dependencies only ever point downwards: a crate may use the crates beneath
it, but never one on its own level or above. Cargo already refuses cycles;
keeping the direction right is the reviewers' job.

```
                    ┌──────────────────────── apps ─────────────────────────┐
                    │  sameframe-cli  (bin: sameframe)        xtask (repo)  │
                    └───────────────────────────────────────────────────────┘
                                   │                    │
        ┌──────────────── product ─┴────────────────────┴───────────────────┐
        │  sameframe-audit   →  sameframe-bisect  →  sameframe-report       │
        └───────────────────────────────────────────────────────────────────┘
                                   │
        ┌──────────────── renderers ────────────────────────────────────────┐
        │  sameframe-tracer-cpu          sameframe-tracer-gpu (WGSL + models)
        │  sameframe-bvh                 sameframe-scene                     │
        └───────────────────────────────────────────────────────────────────┘
                                   │
        ┌──────────────── foundations (no knowledge of rendering) ──────────┐
        │  sameframe-image   sameframe-hash   sameframe-numeric   sameframe-rng
        └───────────────────────────────────────────────────────────────────┘
                                   │
        ┌──────────────── shared vocabulary ────────────────────────────────┐
        │  sameframe-core  (PassName, Pipeline, Variation, RunManifest, Digest)
        └───────────────────────────────────────────────────────────────────┘
```

At the bottom, `sameframe-core` defines the words every other crate shares:
what a render pass is, what a pipeline of stages looks like, how a single
run is described. Above it sit the foundations, which know about numbers,
images and fingerprints but nothing about rendering. The renderers come
next: our own CPU path tracer, its BVH and scene description, and the GPU
kernels. The product layer, `audit`, `bisect` and `report`, sits on top of
those, and the command-line tool on top of everything.

The most important property of this arrangement is that **the product layer
does not depend on our renderer**. The audit and the bisector work with any
renderer that can write out its render passes. Our tracer is simply one
driver (`driver/native.rs`) alongside Blender's (`driver/blender.rs`), and
adding a third renderer means adding a third driver.

## Where to make a change

| To change… | Look in |
|---|---|
| how a run is laid out on disk | `crates/sameframe-audit/src/store.rs` |
| what a run records about the machine and the scene file | `crates/sameframe-audit/src/host.rs` |
| the format of an experiment file | `crates/sameframe-audit/src/plan.rs` |
| support for another renderer (Arnold, RenderMan, Mitsuba, Filament…) | a new `crates/sameframe-audit/src/driver/<renderer>.rs`, plus one arm in `plan::DriverConfig` |
| how Cycles' pass names map to ours | `crates/sameframe-audit/src/driver/blender.rs`, `canonical_pass` |
| the Blender settings fixed for every audit | `scripts/blender/sameframe_setup.py` |
| the order of stages the bisector walks | `crates/sameframe-core/src/pipeline.rs` |
| the run manifest's contents | `crates/sameframe-core/src/manifest.rs` (and increase `SCHEMA_VERSION`) |
| what counts as "the same value" (NaN, ±0, tolerances) | `crates/sameframe-hash/src/policy.rs` |
| finding differences tile by tile | `crates/sameframe-hash/src/tiles.rs`, `crates/sameframe-bisect/src/tiles.rs` |
| deciding which passes are causes and which are consequences | `crates/sameframe-bisect/src/stage.rs` |
| ULP statistics and histograms | `crates/sameframe-bisect/src/pixels.rs`, `crates/sameframe-numeric/src/ulp.rs` |
| grouping identical renders, and which setting explains a split | `crates/sameframe-bisect/src/matrix.rs` |
| the Markdown report | `crates/sameframe-report/src/markdown.rs` |
| the difference image | `crates/sameframe-report/src/mosaic.rs` |
| reading and writing EXR, PFM and raw files | `crates/sameframe-image/src/io/` |
| ways of summing that don't depend on order | `crates/sameframe-numeric/src/accumulate/`, `reduce.rs` |
| random-number generation | `crates/sameframe-rng/src/lib.rs` **and** `crates/sameframe-tracer-gpu/shaders/rng.wgsl`, which must stay in step |
| the Owen-scrambled Sobol sequence | `crates/sameframe-rng/src/sobol.rs` (no WGSL version yet) |
| smooth vertex normals (computed the same at any thread count) | `crates/sameframe-scene/src/normals.rs` |
| the built-in test scenes | `crates/sameframe-scene/src/builtin.rs` |
| importing OBJ models and MTL materials | `crates/sameframe-scene/src/obj/` (`mtl.rs` for materials) |
| sampling textures and cut-out masks | `crates/sameframe-scene/src/texture.rs` |
| the sky and the sun | `crates/sameframe-scene/src/environment.rs`, used in `crates/sameframe-tracer-cpu/src/integrator.rs` |
| reading PNG and JPEG images | `crates/sameframe-image/src/io/png.rs`, `jpeg.rs`, and `texture.rs`, which tells them apart |
| importing glTF models | `crates/sameframe-scene/src/gltf/` (`transform.rs` for node transforms, `materials.rs` for how materials map to surfaces) |
| how a scene is named and loaded (built-in, `.obj`, `.gltf`, `.glb`, `.json`) | `crates/sameframe-scene/src/load.rs` |
| building and traversing the BVH, and skipping cut-out hits | `crates/sameframe-bvh/src/build.rs`, `traverse.rs` |
| the path-tracing integrator, and which pass each path's light goes to | `crates/sameframe-tracer-cpu/src/integrator.rs` |
| glossy and glass scattering (GGX, Fresnel) | `crates/sameframe-tracer-cpu/src/bsdf.rs`; the material parameters are in `crates/sameframe-scene/src/material.rs` |
| how the reproducible and fast films add up light | `crates/sameframe-tracer-cpu/src/film.rs` |
| how the CPU tracer splits work into tiles and threads | `crates/sameframe-tracer-cpu/src/render.rs` |
| GPU kernels | `crates/sameframe-tracer-gpu/shaders/*.wgsl`, and their CPU models in `src/reference.rs` |
| a command-line option or subcommand | `crates/sameframe-cli/src/cli.rs`, and `src/commands/<name>.rs` |
| CI and the cross-platform determinism check | `.github/workflows/ci.yml`, `xtask/src/main.rs` |
| the experiments themselves | `experiments/*.toml` |
| where scenes come from, and their checksums | `scenes/catalog.toml` |

## Conventions

Each crate owns one concern, and each module within it one part of that
concern. Every `lib.rs` opens with a short table of its modules and what each
one is responsible for, so the crate can be understood from its first
screen.

Libraries return typed errors, built with `thiserror`; the binaries use
`anyhow`. There is no `unsafe` code anywhere: the workspace forbids it.

Some constants decide the exact bits of the output, such as `FRAC_BITS`,
`reduce::BLOCK`, `reference::WORKGROUP` and the PCG multipliers. These are
written as constants, never as runtime options, because changing one changes
every reference fingerprint. A change to any of them needs a new decision
record.

Code on a reproducible path never calls transcendental functions such as
`sin`, `cos`, `tan`, `pow` or `exp`. Their results depend on the maths
library of the platform, so they would quietly break agreement between
machines; [`docs/determinism-contract.md`](docs/determinism-contract.md)
explains the rule. For the same reason, the build never uses
`target-cpu=native` (see `.cargo/config.toml`), which would let the compiler
generate different instructions on different machines.

Finally, every collection that reaches the output is iterated in a defined
order: `BTreeMap` rather than `HashMap`, ordered `collect`, sorted directory
listings. A hash map's iteration order must never decide what gets written.

## What the tests guarantee

Each of the following properties has a test that fails if it stops being
true.

| Property | Test |
|---|---|
| Reproducible-mode render passes are identical for any number of threads | `crates/sameframe-tracer-cpu/tests/determinism.rs` |
| Smooth vertex normals are identical for any number of threads, and equal to a plain sequential loop | `sameframe-scene`, `normals::tests` |
| Smooth shading leaves the render identical for any number of threads | `crates/sameframe-tracer-cpu/tests/determinism.rs`, `smooth_shading_is_thread_count_invariant` |
| OBJ import reads back exactly what `write_obj` wrote, and the example OBJ scene equals the built-in one | `sameframe-scene`, `obj::tests`, `load::tests` |
| The sRGB table matches the sRGB formula, and a uniform texture returns its value exactly at every coordinate | `sameframe-scene`, `texture::tests` |
| A floor under a uniform sky reflects exactly albedo × sky; the sun lights it by the cosine of its height; sky and sun leave the render identical for any number of threads | `crates/sameframe-tracer-cpu/tests/environment.rs` |
| glTF import composes node transforms, keeps mirrored triangles facing out, maps materials to surfaces, refuses what it cannot honour, and does not depend on thread count; GLB and embedded glTF give the same model | `sameframe-scene`, `gltf::tests`, `load::tests` |
| A JPEG decodes to the same bytes everywhere | `sameframe-image`, `io::jpeg::tests` (a pinned hash, checked by CI on every operating system) |
| GGX integrates to one, its sampling agrees with its evaluation, and glass obeys Fresnel's and Snell's laws | `sameframe-tracer-cpu`, `bsdf::tests` |
| A white mirror shows the sky exactly; clear glass under a uniform sky passes it all on; glossy and glass scenes are identical for any number of threads | `crates/sameframe-tracer-cpu/tests/materials.rs` |
| A white texture, or a surface cut away entirely, leaves the render bit-identical; textured scenes with cut-outs are identical for any number of threads | `crates/sameframe-tracer-cpu/tests/determinism.rs`, `textures` |
| The BVH has the same layout for any number of threads | `sameframe-bvh`, `structure_identical_across_thread_counts` |
| Fixed-point and long accumulators give the same result in any order | property tests in `sameframe-numeric` |
| The fixed-shape reduction gives the same result for any thread-pool size | `sameframe-numeric::reduce` |
| Fixed-point conversion gives the same integers as `round_ties_even` for every `f32` | `sameframe-numeric`, `same_as_round_ties_even_everywhere` (run with `--release -- --ignored`) |
| The PCG hash produces its known answers | `sameframe-rng`, `known_answer` |
| Every power-of-two prefix of the scrambled Sobol sequence is a (0, m, 2)-net, and its values match an independent implementation | `sameframe-rng`, `sobol::tests` |
| Sobol renders are identical for any number of threads, and less noisy than independent sampling | `crates/sameframe-tracer-cpu/tests/sobol.rs` |
| The split 32-bit atomic model equals a 64-bit sum in any order | `sameframe-tracer-gpu::reference` |
| Reference fingerprints agree on Linux, Windows and macOS, for the Cornell box and for Crytek Sponza (fetched and checked against its SHA-256 by the CI job `sponza`) | the CI job `compare` |
