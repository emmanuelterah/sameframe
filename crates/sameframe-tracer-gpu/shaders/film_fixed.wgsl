// Reproducible splatting film for WGSL, which has no 64-bit and no float atomics.
// Each channel is a 64-bit fixed-point value split into two atomic<u32> words.
// Integer addition commutes, so the final (hi, lo) is exact in any order.
// CPU oracle: reference::SplitAtomicU64. FRAC_BITS must match sameframe-numeric.

const FRAC_BITS: f32 = 16777216.0; // 2^24

struct Accum {
    lo: atomic<u32>,
    hi: atomic<u32>,
}

@group(0) @binding(0) var<storage, read_write> film: array<Accum>;

// Deterministic f32 -> i64 split. Assumes |x * 2^24| < 2^62 (radiance range).
// round-half-even is emulated explicitly so no backend rounding mode is assumed.
fn to_fixed_split(x: f32) -> vec2<u32> {
    let scaled = x * FRAC_BITS;
    let neg = scaled < 0.0;
    let a = abs(scaled);
    let hi_f = floor(a / 4294967296.0);
    let lo_f = a - hi_f * 4294967296.0;
    var lo = u32(floor(lo_f));
    var hi = u32(hi_f);
    let frac = lo_f - floor(lo_f);
    if (frac > 0.5 || (frac == 0.5 && (lo & 1u) == 1u)) {
        lo = lo + 1u;
        if (lo == 0u) { hi = hi + 1u; }
    }
    if (neg) { // two's complement negate of (hi, lo)
        lo = ~lo + 1u;
        hi = ~hi + select(0u, 1u, lo == 0u);
    }
    return vec2<u32>(lo, hi);
}

fn splat_fixed(index: u32, x: f32) {
    let v = to_fixed_split(x);
    let old = atomicAdd(&film[index].lo, v.x);
    let carry = select(0u, 1u, old + v.x < old);
    atomicAdd(&film[index].hi, v.y + carry);
}
