//! Neumaier (improved Kahan–Babuška) compensated summation.
//!
//! Reduces rounding error dramatically, which makes divergence *smaller*,
//! but it is **not** order-independent: a different insertion order can still
//! change the last bit. Use it inside a fixed-order loop, never behind atomics.

use super::Accumulator;

#[derive(Debug, Default, Clone, Copy)]
pub struct Neumaier {
    sum: f64,
    comp: f64,
}

impl Neumaier {
    fn add_f64(&mut self, x: f64) {
        let t = self.sum + x;
        if self.sum.abs() >= x.abs() {
            self.comp += (self.sum - t) + x;
        } else {
            self.comp += (x - t) + self.sum;
        }
        self.sum = t;
    }
}

impl Accumulator for Neumaier {
    const ORDER_INDEPENDENT: bool = false;

    fn add(&mut self, x: f32) {
        self.add_f64(f64::from(x));
    }

    fn merge(&mut self, other: &Self) {
        self.add_f64(other.sum);
        self.add_f64(other.comp);
    }

    fn value(&self) -> f64 {
        self.sum + self.comp
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn beats_naive_on_cancellation() {
        let mut n = Neumaier::default();
        for x in [1.0e8_f32, 1.0, -1.0e8, 1.0] {
            n.add(x);
        }
        assert_eq!(n.value(), 2.0);
    }
}
