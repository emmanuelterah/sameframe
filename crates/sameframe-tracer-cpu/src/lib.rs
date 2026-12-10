//! # sameframe-tracer-cpu
//!
//! The *proof* half of the project: a small unidirectional path tracer whose
//! reproducible mode produces bit-identical AOVs for any thread count.
//!
//! | Module         | Owns |
//! |----------------|------|
//! | [`settings`]   | [`RenderSettings`], [`FilmMode`], [`SamplerKind`] |
//! | [`film`]       | splatting film: fixed-point atomics (reproducible) vs float CAS (fast) |
//! | [`sampling`]   | trig-free disk, hemisphere and triangle sampling |
//! | [`bsdf`]       | GGX glossy and glass scattering, without trigonometry |
//! | [`integrator`] | path tracing with next-event estimation; per-sample pass split |
//! | [`render`]     | tiling, thread pool, AOV assembly → [`RenderOutput`] |
//!
//! Sources of nondeterminism and how each is neutralised:
//!
//! | Source | Fast mode | Reproducible mode |
//! |---|---|---|
//! | RNG stream depends on thread | — (counter-based in both) | counter-based `(seed,pixel,sample,dim)` |
//! | BVH layout depends on thread | — (deterministic builder in both) | stable partition + ordered merge |
//! | Cross-tile splat accumulation | `f32` CAS add, order = scheduling | `i64` fixed-point atomic add |
//! | Transcendentals differ per libm | — | none used on the sample path |
//!
//! Fast mode deliberately keeps one realistic nondeterminism source
//! (float atomics) so the audit and bisector have a known-positive target.

pub mod bsdf;
pub mod film;
pub mod integrator;
pub mod render;
pub mod sampling;
pub mod settings;

pub use render::{RenderOutput, render};
pub use settings::{FilmMode, RenderSettings, SamplerKind};
