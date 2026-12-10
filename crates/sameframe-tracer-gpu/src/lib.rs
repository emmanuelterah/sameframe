//! # sameframe-tracer-gpu
//!
//! Groundwork for the roadmap's GPU backend, which will port the reproducible
//! mode to WebGPU through `wgpu`. This crate already holds the parts that
//! define *correctness*:
//!
//! | Module        | Owns |
//! |---------------|------|
//! | [`shaders`]   | WGSL sources (`shaders/*.wgsl`): RNG, fixed-tree reduction, split 64-bit fixed-point atomics |
//! | [`reference`] | bit-exact CPU models of those kernels — the oracle for GPU parity tests |
//!
//! Design constraints that come from the WGSL/WebGPU spec, not from taste:
//! - WGSL core has **only 32-bit atomics** (`atomic<i32>`, `atomic<u32>`) and
//!   no float atomics. Reproducible splatting therefore uses a 64-bit fixed
//!   point value split across two `atomic<u32>` words with explicit carry
//!   (see [`reference::SplitAtomicU64`]). Integer addition commutes, so the
//!   final value is exact regardless of invocation order.
//! - WGSL does not guarantee that the compiler preserves individual `f32`
//!   rounding points (contraction/reassociation may occur in backend
//!   compilers), so reproducible kernels keep float work per-pixel and do
//!   cross-invocation combination in integers wherever possible.
//! - Workgroup reductions use a fixed strided-halving tree whose shape is a
//!   function of the workgroup size only; [`reference::workgroup_tree_sum`]
//!   reproduces it on the CPU.

pub mod reference;
pub mod shaders;
