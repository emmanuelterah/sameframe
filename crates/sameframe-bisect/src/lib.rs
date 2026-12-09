//! # sameframe-bisect (`bisect-render`)
//!
//! The product. Given two runs, answer **"which stage first produced
//! divergent values?"** — not merely "the final hash differs". Localisation
//! narrows in four steps, each cheaper than the next:
//!
//! 1. [`stage`] — walk the pipeline in topological order using manifest
//!    digests only; the first stage with a differing pass is the *root*
//!    stage, everything downstream of it is *expected* fallout.
//! 2. [`tiles`] — within a root pass, compare per-tile digests to get a
//!    spatial mask without loading pixels.
//! 3. [`pixels`] — load only the root pass and compute ULP/absolute error
//!    statistics, a bounding box and a ULP histogram.
//! 4. [`matrix`] — across *many* runs, group digests into equivalence
//!    classes and test which variation axis (threads, seed, device, repeat)
//!    explains the split. A split along `repeat` means true run-to-run
//!    nondeterminism; along `threads` means order-dependent accumulation.

pub mod matrix;
pub mod pixels;
pub mod stage;
pub mod tiles;

pub use matrix::{AxisExplanation, PassClasses, classify};
pub use pixels::{PassDiffLine, PixelDiff, pixel_diff};
pub use stage::{BisectReport, PassStatus, bisect_manifests};
pub use tiles::tile_mask;
