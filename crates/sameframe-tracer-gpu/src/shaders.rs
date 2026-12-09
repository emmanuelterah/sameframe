//! WGSL sources, embedded at compile time so the binary and the shaders can never drift apart.

pub const RNG: &str = include_str!("../shaders/rng.wgsl");
pub const REDUCE: &str = include_str!("../shaders/reduce.wgsl");
pub const FILM_FIXED: &str = include_str!("../shaders/film_fixed.wgsl");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shaders_define_expected_entry_points() {
        assert!(RNG.contains("fn pcg_hash"));
        assert!(REDUCE.contains("@compute") && REDUCE.contains("fn reduce_block"));
        assert!(FILM_FIXED.contains("fn splat_fixed"));
    }
}
