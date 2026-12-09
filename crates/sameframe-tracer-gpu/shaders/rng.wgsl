// Counter-based RNG — WGSL twin of crates/sameframe-rng/src/lib.rs.
// Only u32 wrapping arithmetic: bit-identical to the CPU on every backend.

fn pcg_hash(v: u32) -> u32 {
    let state = v * 747796405u + 2891336453u;
    let word = ((state >> ((state >> 28u) + 4u)) ^ state) * 277803737u;
    return (word >> 22u) ^ word;
}

struct StreamKey {
    seed_lo: u32,
    seed_hi: u32,
    pixel: u32,
    sample: u32,
}

fn stream_u32(k: StreamKey, dim: u32) -> u32 {
    return pcg_hash(k.seed_lo ^ pcg_hash(k.seed_hi ^ pcg_hash(k.pixel ^ pcg_hash(k.sample ^ pcg_hash(dim)))));
}

// Uniform [0,1) with 24 bits; the u32 -> f32 conversion of a 24-bit integer is exact.
fn stream_f32(k: StreamKey, dim: u32) -> f32 {
    return f32(stream_u32(k, dim) >> 8u) * (1.0 / 16777216.0);
}
