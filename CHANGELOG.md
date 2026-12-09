# Changelog

## [Unreleased]

### Added
- Workspace of 13 crates + `xtask`; CI with cross-OS determinism gate.
- `sameframe audit` with Blender/Cycles and native drivers; run store and manifests.
- `sameframe bisect`: stage-ordered root-cause analysis, tile masks, ULP stats, diff mosaics.
- `sameframe report`: Markdown hash matrix with equivalence classes and axis attribution.
- Reference CPU path tracer with reproducible (fixed-point) and fast (float-atomic) films.
- Deterministic parallel BVH; counter-based RNG; exact long accumulator.
- WGSL kernels (RNG, fixed-tree reduction, split 64-bit fixed-point atomics) with CPU oracles.
- Research document, determinism contract, roadmap, ADRs 0001–0005.

### Changed
- Reproducible film is about 5× faster on Windows: `to_fixed` rounds by adding
  and subtracting `1.5 × 2^52` instead of calling `f64::round_ties_even`,
  which on the portable x86-64 baseline is a library call (28 ns on Windows,
  against 3 ns). Same integer for all 2^32 `f32` inputs (an exhaustive
  `--ignored` test) and the same digests from `cargo xtask determinism`.
  On an 8-thread Windows machine at 16 spp, reproducible mode went from
  2.96 to 0.58–0.78 s/frame; the cost of determinism went from +415% to
  +7.6%, +7.8% and +12.6% in three runs. Single runs vary (fast mode, which
  this does not touch, measured 0.54 to 1.01 s/frame), so take several.
