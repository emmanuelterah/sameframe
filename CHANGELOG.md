# Changelog

## [Unreleased]

### Added
- glTF 2.0 import, from `.gltf` (external or embedded buffers) and `.glb`.
  A scene can be a glTF file, framed automatically, or a JSON file with
  `"gltf"` in place of `"obj"`. The default scene's node tree is walked in
  file order, with transforms combined by the importer's own matrix code;
  mirroring transforms keep triangles facing out. Materials map to
  diffuse, glossy or glass surfaces, with base-colour textures, `MASK`
  cut-outs at their own cutoff, emission and `KHR_materials_transmission`,
  `_ior` and `_emissive_strength`. What cannot be honoured is refused
  (points and lines, a second texture-coordinate set, required extensions
  such as Draco); what is approximated (textures varying metallic or
  roughness, which are averaged; normal maps, which are left out; glTF's
  specular layer on non-metals) is printed as a warning. Khronos's glTF
  Sponza, `scenes/examples/sponza-gltf/`, loads in about half a second and
  renders identically at 1 and 8 threads.
- JPEG textures, for glTF files and MTL files alike. They are decoded by
  `jpeg-decoder` without its SIMD code, so a file gives the same bytes on
  every platform; a test pins the decoded bytes of a sample. Textures are
  recognised by their first bytes, not their file names.
- A Sobol sampler. `--sampler sobol` (or `sampler = "sobol"` in an audit
  plan) draws each pixel's samples from an Owen-scrambled Sobol sequence,
  after Burley's "Practical Hash-based Owen Scrambling" (2020), instead of
  independent random numbers. Each pair of dimensions is a (0, m, 2)-net at
  every power of two, so images converge faster: at 16 samples, the
  squared error of the Cornell box's direct light is about 40% of the
  independent sampler's. It uses only 32-bit integer arithmetic, so it is
  as reproducible as before. The independent sampler stays the default,
  and its images are unchanged; `cargo xtask determinism` checks both.
- Glossy and glass materials. A material's `surface` can be `glossy`, a
  metal-like mirror, or `glass`, which reflects and refracts; both take a
  `roughness` from 0 (perfectly smooth) to 1, and glass an `ior`, as in
  `"surface": { "glass": { "roughness": 0, "ior": 1.5 } }`. Rough surfaces
  use GGX, sampled from its visible normals with a disk point found by
  rejection instead of with `sin` and `cos`, so nothing on the path uses
  trigonometry. Light is split as Cycles splits it, by what the first
  surface did: the new `glossy_direct`, `glossy_indirect`,
  `transmission_direct` and `transmission_indirect` passes sit beside the
  diffuse ones. Diffuse scenes render bit for bit as before.
  Not yet: multiple importance sampling, so small bright lights seen in
  smooth surfaces, and light focused through glass, are noisy; the sun is
  not seen in perfect mirrors or through smooth glass; and MTL and glTF
  material parameters are not yet read into these surfaces.
- CI checks Crytek Sponza on every operating system. A new job downloads
  the archive once (and caches it), checks the archive and the model against
  their SHA-256 values, and hands the files to the determinism jobs, which
  render it at 1, 2, 4 and 8 threads on Linux, Windows and macOS; the
  compare job then requires the three to agree. `cargo xtask determinism`
  takes `--scene`, and `compare-digests` refuses to compare digests of
  different scenes.
- A sky and a sun. A scene file can add an `environment`: a sky that
  blends from a horizon colour to a zenith colour, with one colour below
  the horizon, and optionally a sun, a distant light from one direction
  that casts hard shadows. Both use only arithmetic that is the same on
  every platform. Sky seen straight from the camera goes to a new
  `environment` pass, as it does in Cycles; light from sky and sun after
  one surface goes to `diffuse_direct`, after more to `diffuse_indirect`.
  Scenes without an environment render as before, apart from the new pass,
  which is black. `scenes/examples/sponza/` lights Crytek Sponza this way,
  and renders identically at 1, 2 and 8 threads.

- Textures and cut-outs. MTL `map_Kd` colour textures and `map_d` masks are
  read from PNG files and sampled bilinearly; where a mask is below one
  half, rays pass through, which is how Sponza's plants and chains get their
  shape. sRGB is decoded with a table of correctly rounded values rather
  than `pow`, whose result differs between maths libraries. Texture options
  and textured faces without texture coordinates are errors, not guesses.
  Untextured scenes render exactly as before. Crytek Sponza now imports with
  all 27 of the textures its materials use and renders identically at 1, 2
  and 8 threads; it still needs a sky to be lit, which comes next.
- OBJ and MTL import (`sameframe-scene::obj`). Scenes can be a `.obj` file,
  framed by an automatic camera, or a JSON file naming an OBJ model and
  giving the camera. Faces of any size, every corner form, negative indices,
  smoothing groups, and diffuse and emissive materials are read; smooth
  normals the file doesn't supply are computed the same way at any thread
  count. Every mistake is an error with its file and line. `write_obj`
  writes a scene back out, and `scenes/examples/cornell-spheres/` is
  `builtin:cornell-spheres` as OBJ, which loads back bit for bit.
- Smooth shading in the reference tracer. Vertex normals are computed in
  parallel but identically at any thread count: each vertex adds up its own
  faces' normals in face order (`sameframe-scene::normals`), instead of faces
  adding into vertices with atomics, which is what makes Cycles vary. A new
  built-in scene, `builtin:cornell-spheres`, puts a smooth and a flat sphere
  in the Cornell box.
- Workspace of 13 crates + `xtask`; CI with cross-OS determinism gate.
- `sameframe audit` with Blender/Cycles and native drivers; run store and manifests.
- `sameframe bisect`: stage-ordered root-cause analysis, tile masks, ULP stats, diff mosaics.
- `sameframe report`: Markdown hash matrix with equivalence classes and axis attribution.
- Reference CPU path tracer with reproducible (fixed-point) and fast (float-atomic) films.
- Deterministic parallel BVH; counter-based RNG; exact long accumulator.
- WGSL kernels (RNG, fixed-tree reduction, split 64-bit fixed-point atomics) with CPU oracles.
- Research document, determinism contract, roadmap, ADRs 0001–0005.
- Cycles thread-count study (`docs/report/cycles-threads/`): Blender 5.3.1
  Cycles on CPU is run-to-run nondeterministic with more than one thread,
  starting at the first surface hit on the classroom scene's furniture;
  Blender's evaluated geometry is identical at every thread count.
- `scripts/blender/geometry_digest.py`: digests of every evaluated mesh, to
  tell Blender's geometry evaluation apart from the renderer's.
- The Blender setup script works on Blender 5 (multilayer EXR as a media
  type; absolute output path).

### Fixed
- Tracing a scene with no triangles no longer loops forever: the empty
  bounding box of an empty tree counted as hit.
- The Blender setup script removes animation on the settings it pins and
  checks they hold once the frame is evaluated. The classroom demo file
  animates its own seed, so every earlier Cycles render used seed 1 whatever
  seed was asked for; the thread-count study's conclusions are unaffected.

### Changed
- Experiment 005 shows every seed behaves alike: one thread repeats exactly,
  eight threads vary from run to run.
- The Cycles thread-count study names its cause: with every mesh shaded flat
  (`scripts/blender/variant_flat_shading.py`, experiments 004 and 006),
  multithreaded renders are bit-identical to single-threaded ones, so Cycles'
  multithreaded computation of smooth vertex normals is the whole source of
  the variation in the classroom scene.
- Audit runs record the scene file's SHA-256 and the processor's name in
  their manifests (`sameframe-audit::host`), so runs from different machines
  can be told apart and a changed scene file is visible.
- The Cycles pipeline places every pass the audit records: transmission in
  the primary, direct and indirect stages, environment and ambient occlusion
  with direct light, and the object index with the first hit. Blender 4's
  short pass names (`AO`, `TransCol`, `IndexOB`) now map to the same names
  Blender 5 writes.
- Reproducible film is about 5× faster on Windows: `to_fixed` rounds by adding
  and subtracting `1.5 × 2^52` instead of calling `f64::round_ties_even`,
  which on the portable x86-64 baseline is a library call (28 ns on Windows,
  against 3 ns). Same integer for all 2^32 `f32` inputs (an exhaustive
  `--ignored` test) and the same digests from `cargo xtask determinism`.
  On an 8-thread Windows machine at 16 spp, reproducible mode went from
  2.96 to 0.58–0.78 s/frame; the cost of determinism went from +415% to
  +7.6%, +7.8% and +12.6% in three runs. Single runs vary (fast mode, which
  this does not touch, measured 0.54 to 1.01 s/frame), so take several.
