//! Units-in-the-last-place distance: the bisector's measure of *how much*
//! two bit-different values disagree. 0 ULP = identical bits (modulo ±0).

/// Maps an `f32` to an integer whose ordering matches the float ordering,
/// so that adjacent floats map to adjacent integers.
#[inline]
#[must_use]
pub fn ordered_bits(x: f32) -> i64 {
    let b = i64::from(x.to_bits());
    if b & 0x8000_0000 != 0 {
        0x8000_0000 - b
    } else {
        b
    }
}

/// ULP distance between two finite `f32`s. NaN vs anything returns `u32::MAX`
/// unless both are NaN (then 0, since canonical hashing treats NaNs as equal).
#[must_use]
pub fn ulp_distance(a: f32, b: f32) -> u32 {
    match (a.is_nan(), b.is_nan()) {
        (true, true) => 0,
        (true, false) | (false, true) => u32::MAX,
        _ => u32::try_from((ordered_bits(a) - ordered_bits(b)).unsigned_abs()).unwrap_or(u32::MAX),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adjacent_is_one() {
        let x = 1.0_f32;
        assert_eq!(ulp_distance(x, f32::from_bits(x.to_bits() + 1)), 1);
        assert_eq!(ulp_distance(0.0, -0.0), 0);
        assert_eq!(ulp_distance(f32::from_bits(1), -f32::from_bits(1)), 2);
    }
}
