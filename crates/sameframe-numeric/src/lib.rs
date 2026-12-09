//! # sameframe-numeric
//!
//! Floating-point addition is not associative, so any parallel sum whose
//! grouping depends on scheduling (atomics, work stealing, warp order) can
//! produce different bits from run to run. This crate provides the three
//! standard remedies, each with a different cost/guarantee trade-off:
//!
//! | Strategy | Module | Guarantee | Cost |
//! |---|---|---|---|
//! | Fixed-shape reduction tree | [`reduce`] | same bits for any thread count, *given the same input order* | ~free |
//! | Fixed-point integer accumulation | [`accumulate::fixed_point`] | same bits for **any** order, incl. concurrent atomics | quantisation, range limit |
//! | Exact long accumulator (Kulisch-style) | [`accumulate::long`] | same bits for any order, no quantisation | ~10 integer ops / add |
//! | Compensated (Neumaier) | [`accumulate::neumaier`] | *more accurate*, **not** order-independent | 4 flops / add |
//!
//! [`ulp`] provides the metrics the bisector uses to describe *how far* two
//! divergent buffers are apart.

pub mod accumulate;
pub mod reduce;
pub mod ulp;

pub use accumulate::{
    Accumulator, fixed_point::AtomicFixed, fixed_point::FixedPoint, long::LongAccumulator,
    neumaier::Neumaier,
};
