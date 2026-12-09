//! # sameframe-bvh
//!
//! Where BVH nondeterminism comes from in production builders:
//! 1. **parallel partitioning** that writes primitives in thread-completion order;
//! 2. **SAH ties** broken by whichever thread finished first;
//! 3. **node allocation** from a shared atomic counter, so node indices depend
//!    on scheduling (harmless for correctness, fatal for hashing and for
//!    traversal order when hit distances tie).
//!
//! This builder removes all three:
//! - partitioning is a *stable* sequential partition per node;
//! - the split choice is a pure function of `(cost, axis, bin)` with a total order;
//! - subtrees are built in parallel with `rayon::join` but each returns a
//!   local node vector, concatenated left-then-right — a deterministic layout.
//!
//! [`Bvh::structure_digest`] hashes the finished tree so tests (and the audit)
//! can assert the structure is identical across thread counts.

mod build;
mod traverse;

pub use build::{BuildOptions, Bvh, Node};
