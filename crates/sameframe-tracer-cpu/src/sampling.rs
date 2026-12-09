//! Trig-free sampling routines (see `sameframe-scene` docs for why).

use sameframe_rng::Sampler;
use sameframe_scene::Vec3;

/// Orthonormal basis around `n` (Duff et al. 2017, branchless).
#[must_use]
pub fn onb(n: Vec3) -> (Vec3, Vec3) {
    let sign = 1.0_f32.copysign(n.z);
    let a = -1.0 / (sign + n.z);
    let b = n.x * n.y * a;
    (
        Vec3::new(1.0 + sign * n.x * n.x * a, sign * b, -sign * n.x),
        Vec3::new(b, sign + n.y * n.y * a, -n.y),
    )
}

/// Cosine-weighted hemisphere direction via Malley's method with a
/// rejection-sampled disk. Always consumes exactly 2 dimensions per attempt;
/// bounded to 16 attempts so the dimension count stays bounded.
pub fn cosine_hemisphere(n: Vec3, s: &mut Sampler) -> Vec3 {
    let (mut dx, mut dy) = (0.0_f32, 0.0_f32);
    for _ in 0..16 {
        let (u, v) = s.next_2d();
        let (x, y) = (2.0 * u - 1.0, 2.0 * v - 1.0);
        if x * x + y * y < 1.0 {
            dx = x;
            dy = y;
            break;
        }
    }
    let dz = (1.0 - dx * dx - dy * dy).max(0.0).sqrt();
    let (t, b) = onb(n);
    (t * dx + b * dy + n * dz).normalize()
}

/// Uniform barycentrics on a triangle.
#[must_use]
pub fn triangle_barycentric(u: f32, v: f32) -> (f32, f32) {
    let su = u.sqrt();
    (1.0 - su, v * su)
}
