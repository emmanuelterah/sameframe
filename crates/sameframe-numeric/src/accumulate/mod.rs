//! Sequential accumulators sharing one interface so that renderers and
//! benchmarks can swap strategies with a type parameter.

pub mod fixed_point;
pub mod long;
pub mod neumaier;

/// A running sum of `f32` samples.
///
/// `merge` must be such that, for order-independent accumulators,
/// `a.merge(b)` yields the same bits as adding all of `b`'s inputs to `a`.
pub trait Accumulator: Default + Clone + Send {
    fn add(&mut self, x: f32);
    fn merge(&mut self, other: &Self);
    fn value(&self) -> f64;

    /// Whether the result is independent of insertion order and merge tree.
    const ORDER_INDEPENDENT: bool;
}

/// Plain `f64` summation; the baseline for benchmarks.
#[derive(Debug, Default, Clone, Copy)]
pub struct Naive(pub f64);

impl Accumulator for Naive {
    const ORDER_INDEPENDENT: bool = false;

    fn add(&mut self, x: f32) {
        self.0 += f64::from(x);
    }
    fn merge(&mut self, other: &Self) {
        self.0 += other.0;
    }
    fn value(&self) -> f64 {
        self.0
    }
}
