# Cycles thread-count study

**Question.** Does Blender's Cycles, on the CPU, give the same pixels for the
same scene when only the number of render threads changes, or when the same
render is simply run again?

**Answer.** No. With one thread, every pass is bit-identical across repeats.
With 2, 4 or 8 threads, the pixels change from run to run: `beauty` falls
into 9 different results across 12 renders. The divergence starts at the
first surface hit (the `primary` stage): depth is identical, but the shading
normal and the colour passes on the classroom's furniture differ by about
10⁻⁶. Blender's own evaluated geometry is identical at every thread count, so
the variation arises inside Cycles, in its multithreaded preparation of the
meshes. This matches an open Blender report ([#101726]).

**Decision.** Proceed: there is a reproducible, localisable effect in a
shipping renderer for `sameframe` to measure.

[#101726]: https://projects.blender.org/blender/blender/issues/101726

## Setup

| | |
|---|---|
| Renderer | Blender 5.3.1, build hash `6dba84d904e6`, official Windows build (compiled with `-ffp-contract=off`) |
| Device | CPU (`--cycles-device CPU`) |
| Host | Windows, x86-64, 8 hardware threads |
| Scene | `classroom` demo file, `classroom.blend` SHA-256 `5c526ea3f280566e80253673c9955640527cd0f247ea41b1742620b5bc39f7a4` (see `scenes/catalog.toml`) |
| Settings | frame 1, 64 samples, seed 0, 50% resolution (960×540), no denoising, adaptive sampling and time limit off, compositor and sequencer off, 32-bit float multilayer EXR (`scripts/blender/sameframe_setup.py`) |
| Matrix | threads 1, 2, 4, 8 × 3 repeats = 12 renders (`experiments/001-cycles-threads.toml`) |
| sameframe | commit `0a4dd06` |

## Results

### 1. Audit: 12 renders, 17 passes ([audit.md](audit.md))

- **1 thread:** all three repeats identical in every pass.
- **2, 4, 8 threads:** run-to-run nondeterministic. `beauty`, `normal`, the
  glossy passes and `diffuse_indirect` have 9 classes in 12 runs;
  `diffuse_color` and `diffuse_direct` 7; `transmission_direct` and
  `transmission_indirect` 5.
- **Always identical:** depth, ambient occlusion, emission, environment,
  object index, sample count, transmission colour.
- **One exception:** `cpu-t4-s0-r2` matched the 1-thread renders in every
  pass. It was also the slowest render of the 12 (463 s, against 330–384 s
  for 1 thread). A plausible reading is that its threads barely overlapped;
  it was not investigated further.

### 2. Bisect: where two renders first differ

| Pair | First divergent stage | Root passes | Pixels differing (normal) | Max abs (normal) |
|---|---|---|--:|--:|
| 1 thread vs 8 threads ([bisect](bisect-1-vs-8-threads.md)) | `primary` | normal, diffuse_color, glossy_color | 0.59% | 1.0×10⁻⁶ |
| 8 threads, repeat 0 vs 1 ([bisect](bisect-8-threads-repeats.md)) | `primary` | normal, diffuse_color, glossy_color | 0.60% | 1.0×10⁻⁶ |
| 1 thread vs 2 threads, repeat 1 ([bisect](bisect-1-vs-2-threads.md)) | `primary` | normal, glossy_color | 0.13% | 1.3×10⁻⁷ |

Depth is identical in every pair: the rays hit the same points, but the
normal computed there differs slightly. The tile masks place the differences
on the chairs, desks and their metal legs in the lower half of the frame,
and on the wall clock. All of these come from linked asset files
(`chairs.blend`, `desks.blend`, `wallClock.blend`). The large ULP counts for
`normal` (up to 16384) come from components close to zero, where one ULP is
a very small absolute amount.

![beauty, two 8-thread repeats: render on the left, differing pixels in red on the right](mosaic-beauty-8-threads-repeats.png)

In the `beauty` mosaic above, most differing pixels sit on the furniture.
About 6% are scattered across walls, ceiling and windows, almost all in
tiles where no `primary` pass differs. So the lighting passes also diverge on their own,
and bisect's reading of every later stage as "fallout" of `primary` is only
partly right for Cycles. Bisect's causal model fits renderers whose passes
derive from one another; here, each pass is affected directly as well.

### 3. One sample per pixel ([one-sample.md](one-sample.md))

The same matrix at 1 and 8 threads, 3 repeats each, with **1 sample** per
pixel. With a single sample there is no per-pixel summation, so a
summation-order effect would vanish. It does not: the 1-thread renders are
identical, the three 8-thread renders all differ from one another and from 1
thread, in the same passes as at 64 samples. The cause precedes the
accumulation of samples.

### 4. Blender's evaluated geometry ([geometry-digest.tsv](geometry-digest.tsv))

`scripts/blender/geometry_digest.py` loads the scene without rendering and
hashes every mesh as Cycles receives it: vertex positions, per-corner
normals, active UVs and world matrix. Run twice at 1 thread and twice at 8
threads, all four digests of the 854 meshes are identical. Blender's
modifiers and normal evaluation are therefore deterministic here, and the
variation arises after the meshes are handed to Cycles.

## Interpretation

Four observations line up:

1. depth identical, normals off by about 10⁻⁶,
2. concentrated on the furniture,
3. present at 1 sample,
4. absent from Blender's evaluated geometry.

Together they point to Cycles' own multithreaded mesh preprocessing (vertex
normals, and the tangents used by normal maps), where accumulating floats
in a thread-dependent order gives slightly different results. Every later
bounce then starts from a slightly different direction, which explains the
scattered differences in the lighting passes.

The Blender report [#101726] describes the same behaviour in another scene:
multithreaded preprocessing in Cycles that accumulates floats atomically,
small normal differences that propagate along the path, and exact results
with `blender -t 1`. It lists vertex normal and possibly tangent calculation
as the suspects, with normal-map tangents unresolved, and was still open at
the time of this study. The remedies proposed there (fixed-point or integer
accumulation) are the approach `sameframe`'s own reproducible mode takes.

**Not yet confirmed:** which of normals or normal-map tangents is
responsible in this scene. Muting the furniture's normal-map nodes and
repeating the 1-sample test would separate them.

## Limitations

- One machine, one scene, one Blender build, CPU only.
- The run manifests record `scene.sha256` and the host CPU model as empty;
  the scene's checksum is in `scenes/catalog.toml`, but the audit does not
  yet copy it into each run.
- Four passes (the three transmission passes and environment) are not placed
  in the Cycles pipeline's stages, so bisect does not consider them.

## Reproduce

```sh
# scene: download.blender.org/demo/test/classroom.zip → scenes/cache/classroom/
cargo run --release -p sameframe-cli -- audit experiments/001-cycles-threads.toml
cargo run --release -p sameframe-cli -- bisect \
    runs/001-cycles-threads-classroom/cpu-t1-s0-r0 runs/001-cycles-threads-classroom/cpu-t8-s0-r0 --pixels
# geometry check, at -t 1 and -t 8:
blender -b scenes/cache/classroom/classroom.blend -t 8 --python-exit-code 1 \
    --python scripts/blender/geometry_digest.py -- geometry-t8.tsv
```

The rendered pixels are not committed (`runs/` is git-ignored); the reports,
bisect outputs and the mosaic here are the record.
