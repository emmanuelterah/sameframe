//! Scattering at glossy and glass surfaces, with the GGX microfacet model.
//!
//! Everything here uses only `+ − × ÷` and `√`, so it gives the same bits on
//! every platform:
//!
//! - Directions are sampled from GGX's distribution of *visible* normals
//!   (Heitz 2018, "Sampling the GGX Distribution of Visible Normals"). The
//!   published method picks a point on a disk with a sine and a cosine; here
//!   the point comes from [`unit_disk`], which samples the same disk by
//!   rejection, so no trigonometry is needed.
//! - Masking and shadowing use Smith's height-correlated form, whose Λ needs
//!   only a square root.
//! - Glossy surfaces use Schlick's Fresnel approximation, a fifth power
//!   written as multiplications. Glass uses the exact Fresnel equations for
//!   unpolarised light, which need only a square root.
//!
//! Vectors in the local frame have the shading normal along +z. Outgoing
//! directions (`wo`) point away from the surface, towards where the light
//! goes next on its way to the camera.

use std::f32::consts::PI;

use sameframe_rng::Sampler;
use sameframe_scene::Vec3;

use crate::sampling::{onb, unit_disk};

/// Below this α, a rough surface is treated as a perfect mirror: GGX
/// becomes too sharp for its density to be evaluated in `f32`.
pub const MIN_ALPHA: f32 = 1e-4;

/// Which kind of scattering a light path took at a surface; it decides the
/// render pass the light is counted in, as in Cycles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lobe {
    Diffuse = 0,
    Glossy = 1,
    Transmission = 2,
}

/// A sampled direction and the factor the path's throughput is multiplied
/// by: the BSDF times the cosine, divided by the probability density.
#[derive(Debug, Clone, Copy)]
pub struct Scatter {
    pub wi: Vec3,
    pub weight: Vec3,
    pub lobe: Lobe,
}

/// An orthonormal frame around the shading normal.
#[derive(Debug, Clone, Copy)]
pub struct Frame {
    t: Vec3,
    b: Vec3,
    n: Vec3,
}

impl Frame {
    #[must_use]
    pub fn new(n: Vec3) -> Self {
        let (t, b) = onb(n);
        Self { t, b, n }
    }

    fn to_local(self, v: Vec3) -> Vec3 {
        Vec3::new(v.dot(self.t), v.dot(self.b), v.dot(self.n))
    }

    fn to_world(self, v: Vec3) -> Vec3 {
        (self.t * v.x + self.b * v.y) + self.n * v.z
    }
}

/// GGX's α for a roughness in `[0, 1]`.
#[must_use]
pub fn alpha(roughness: f32) -> f32 {
    roughness * roughness
}

/// Smith's Λ for GGX, for a local direction on either side.
fn lambda(v: Vec3, a: f32) -> f32 {
    let z2 = v.z * v.z;
    if z2 == 0.0 {
        return f32::INFINITY;
    }
    let t = (a * a) * (v.x * v.x + v.y * v.y);
    ((1.0 + t / z2).sqrt() - 1.0) * 0.5
}

/// The GGX normal distribution, for a local microfacet normal.
fn ggx_d(m: Vec3, a: f32) -> f32 {
    let a2 = a * a;
    let x = (m.x * m.x + m.y * m.y) / a2 + m.z * m.z;
    1.0 / (((PI * a2) * x) * x)
}

/// A microfacet normal from the distribution of normals visible from `wo`
/// (local, `wo.z > 0`).
fn sample_visible_normal(wo: Vec3, a: f32, s: &mut Sampler) -> Vec3 {
    // Stretch the view direction into the frame where GGX is a hemisphere.
    let vh = Vec3::new(a * wo.x, a * wo.y, wo.z).normalize();
    let len2 = vh.x * vh.x + vh.y * vh.y;
    let t1 = if len2 > 0.0 {
        Vec3::new(-vh.y, vh.x, 0.0) / len2.sqrt()
    } else {
        Vec3::new(1.0, 0.0, 0.0)
    };
    let t2 = vh.cross(t1);
    // A point on the disk, squashed onto the part of the hemisphere seen.
    let (p1, p2) = unit_disk(s);
    let h = 0.5 * (1.0 + vh.z);
    let p2 = (1.0 - h) * (1.0 - p1 * p1).max(0.0).sqrt() + h * p2;
    let pz = (1.0 - p1 * p1 - p2 * p2).max(0.0).sqrt();
    let nh = (t1 * p1 + t2 * p2) + vh * pz;
    // Unstretch.
    Vec3::new(a * nh.x, a * nh.y, nh.z.max(0.0)).normalize()
}

fn reflect(wo: Vec3, m: Vec3) -> Vec3 {
    m * (2.0 * wo.dot(m)) - wo
}

/// Schlick's Fresnel approximation for a colour `f0` at normal incidence.
fn schlick(f0: Vec3, cos: f32) -> Vec3 {
    let m = (1.0 - cos).clamp(0.0, 1.0);
    let m2 = m * m;
    f0 + (Vec3::ONE - f0) * ((m2 * m2) * m)
}

/// Fresnel reflectance of a dielectric boundary for unpolarised light, and
/// the cosine of the refracted direction; `eta` is the ratio of indices,
/// incident over transmitted. Total internal reflection gives `(1, 0)`.
#[must_use]
pub fn fresnel_dielectric(cos_i: f32, eta: f32) -> (f32, f32) {
    let sin2_t = (eta * eta) * (1.0 - cos_i * cos_i);
    if sin2_t >= 1.0 {
        return (1.0, 0.0);
    }
    let cos_t = (1.0 - sin2_t).sqrt();
    let rs = (eta * cos_i - cos_t) / (eta * cos_i + cos_t);
    let rp = (cos_i - eta * cos_t) / (cos_i + eta * cos_t);
    (0.5 * (rs * rs + rp * rp), cos_t)
}

/// Glossy reflection times the cosine of `wi`, for light sampling.
/// Zero for a perfect mirror, which light sampling can never hit.
#[must_use]
pub fn glossy_eval(frame: &Frame, wo: Vec3, wi: Vec3, colour: Vec3, roughness: f32) -> Vec3 {
    let a = alpha(roughness);
    let (lo, li) = (frame.to_local(wo), frame.to_local(wi));
    if a < MIN_ALPHA || lo.z <= 0.0 || li.z <= 0.0 {
        return Vec3::ZERO;
    }
    let h = (lo + li).normalize();
    let g2 = 1.0 / ((1.0 + lambda(lo, a)) + lambda(li, a));
    schlick(colour, lo.dot(h)) * ((ggx_d(h, a) * g2) / (4.0 * lo.z))
}

/// Samples glossy reflection. `None` if the sampled direction would go
/// below the surface.
pub fn glossy_sample(
    frame: &Frame,
    wo: Vec3,
    colour: Vec3,
    roughness: f32,
    s: &mut Sampler,
) -> Option<Scatter> {
    let a = alpha(roughness);
    let lo = frame.to_local(wo);
    if lo.z <= 0.0 {
        return None;
    }
    let (li, weight) = if a < MIN_ALPHA {
        (Vec3::new(-lo.x, -lo.y, lo.z), schlick(colour, lo.z))
    } else {
        let m = sample_visible_normal(lo, a, s);
        let li = reflect(lo, m);
        if li.z <= 0.0 {
            return None;
        }
        let g1 = 1.0 + lambda(lo, a);
        let g2 = (1.0 + lambda(lo, a)) + lambda(li, a);
        (li, schlick(colour, lo.dot(m)) * (g1 / g2))
    };
    Some(Scatter {
        wi: frame.to_world(li),
        weight,
        lobe: Lobe::Glossy,
    })
}

/// Samples glass: reflection with the Fresnel probability, refraction
/// otherwise. `entering` says whether `wo` is outside the object (on the
/// side its triangles face). `tint` colours the light let through.
pub fn glass_sample(
    frame: &Frame,
    wo: Vec3,
    tint: Vec3,
    roughness: f32,
    ior: f32,
    entering: bool,
    s: &mut Sampler,
) -> Option<Scatter> {
    let a = alpha(roughness);
    let lo = frame.to_local(wo);
    if lo.z <= 0.0 {
        return None;
    }
    let smooth = a < MIN_ALPHA;
    let m = if smooth {
        Vec3::new(0.0, 0.0, 1.0)
    } else {
        sample_visible_normal(lo, a, s)
    };
    let cos_i = lo.dot(m);
    if cos_i <= 0.0 {
        return None;
    }
    let eta = if entering { 1.0 / ior } else { ior };
    let (f, cos_t) = fresnel_dielectric(cos_i, eta);
    let reflected = s.next_f32() < f;
    let li = if reflected {
        reflect(lo, m)
    } else {
        m * (eta * cos_i - cos_t) - lo * eta
    };
    if reflected != (li.z > 0.0) {
        return None;
    }
    // With visible-normal sampling the weight is G2 / G1(wo); the Fresnel
    // factor is spent choosing between the two directions.
    let shadowing = if smooth {
        1.0
    } else {
        (1.0 + lambda(lo, a)) / ((1.0 + lambda(lo, a)) + lambda(li, a))
    };
    let (weight, lobe) = if reflected {
        (Vec3::ONE * shadowing, Lobe::Glossy)
    } else {
        (tint * shadowing, Lobe::Transmission)
    };
    Some(Scatter {
        wi: frame.to_world(li),
        weight,
        lobe,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sampler(i: u32) -> Sampler {
        Sampler::new(7, i, 0)
    }

    #[test]
    fn fresnel_at_normal_incidence_and_beyond_the_critical_angle() {
        // ((1 − 1.5) / (1 + 1.5))² = 0.04
        let (f, cos_t) = fresnel_dielectric(1.0, 1.0 / 1.5);
        assert!((f - 0.04).abs() < 1e-6 && cos_t == 1.0, "{f} {cos_t}");
        // From glass at 60° off the normal, past the critical angle (41.8°).
        assert_eq!(fresnel_dielectric(0.5, 1.5), (1.0, 0.0));
        // Grazing light is reflected completely.
        assert!(fresnel_dielectric(0.0, 1.0 / 1.5).0 > 0.999_99);
    }

    #[test]
    fn visible_normals_face_the_viewer_and_ggx_integrates_to_one() {
        let a = 0.3;
        let wo = Vec3::new(0.6, 0.0, 0.8);
        for i in 0..2000 {
            let m = sample_visible_normal(wo, a, &mut sampler(i));
            assert!((m.length() - 1.0).abs() < 1e-5 && m.z >= 0.0);
            assert!(wo.dot(m) >= -1e-6, "a back-facing microfacet: {m:?}");
        }
        // ∫ D(m) cos θ dω = 1. D depends only on θ, so this is 2π times a
        // midpoint sum over cos θ.
        let n = 400;
        let mut sum = 0.0f64;
        for j in 0..n {
            let c = (j as f32 + 0.5) / n as f32;
            let sn = (1.0 - c * c).sqrt();
            let d = ggx_d(Vec3::new(sn, 0.0, c), a);
            sum += f64::from(d * c) / f64::from(n as f32);
        }
        let total = sum * 2.0 * std::f64::consts::PI;
        assert!((total - 1.0).abs() < 2e-3, "{total}");
    }

    #[test]
    fn a_rough_white_mirror_loses_only_what_shadowing_takes() {
        // The mean sampling weight is the directional albedo: at most one,
        // and close to one for a moderately rough white metal.
        let frame = Frame::new(Vec3::new(0.0, 0.0, 1.0));
        let wo = Vec3::new(0.0, 0.6, 0.8);
        let (mut sum, n) = (0.0f64, 20_000u32);
        for i in 0..n {
            if let Some(sc) = glossy_sample(&frame, wo, Vec3::ONE, 0.5, &mut sampler(i)) {
                assert!(sc.wi.z > 0.0);
                sum += f64::from(sc.weight.x);
            }
        }
        let albedo = sum / f64::from(n);
        assert!(albedo > 0.85 && albedo <= 1.0, "{albedo}");
    }

    #[test]
    fn sampling_and_evaluating_glossy_agree() {
        // E[f·cos / pdf] over samples equals ∫ f·cos, which a direct
        // quadrature of glossy_eval also estimates.
        let frame = Frame::new(Vec3::new(0.0, 0.0, 1.0));
        let wo = Vec3::new(0.0, 0.6, 0.8);
        let colour = Vec3::new(0.9, 0.6, 0.3);
        let n = 40_000u32;
        let mut sampled = 0.0f64;
        for i in 0..n {
            if let Some(sc) = glossy_sample(&frame, wo, colour, 0.6, &mut sampler(i)) {
                sampled += f64::from(sc.weight.y);
            }
        }
        sampled /= f64::from(n);
        // Uniform hemisphere quadrature, using cosine-weighted directions
        // from a grid on the disk: ∫ f·cos dω = π · E[f·cos / cos].
        let g = 300;
        let mut quad = 0.0f64;
        let mut count = 0u32;
        for i in 0..g {
            for j in 0..g {
                let x = (i as f32 + 0.5) / g as f32 * 2.0 - 1.0;
                let y = (j as f32 + 0.5) / g as f32 * 2.0 - 1.0;
                if x * x + y * y >= 1.0 {
                    continue;
                }
                let wi = Vec3::new(x, y, (1.0 - x * x - y * y).sqrt());
                let f_cos = glossy_eval(&frame, wo, wi, colour, 0.6).y;
                quad += f64::from(f_cos / wi.z);
                count += 1;
            }
        }
        let quad = quad / f64::from(count) * std::f64::consts::PI;
        assert!(
            (sampled - quad).abs() < 0.02 * quad,
            "sampled {sampled}, quadrature {quad}"
        );
    }

    #[test]
    fn smooth_glass_splits_light_by_fresnel_and_bends_it_by_snell() {
        let frame = Frame::new(Vec3::new(0.0, 0.0, 1.0));
        let wo = Vec3::new(0.0, 0.6, 0.8); // 36.87° off the normal
        let (f, _) = fresnel_dielectric(0.8, 1.0 / 1.5);
        let n = 20_000u32;
        let mut reflected = 0u32;
        for i in 0..n {
            let sc = glass_sample(&frame, wo, Vec3::ONE, 0.0, 1.5, true, &mut sampler(i))
                .expect("smooth glass always scatters");
            match sc.lobe {
                Lobe::Glossy => {
                    reflected += 1;
                    assert!((sc.wi.y + 0.6).abs() < 1e-6 && (sc.wi.z - 0.8).abs() < 1e-6);
                }
                Lobe::Transmission => {
                    // Snell: sin θt = sin θi / 1.5 = 0.4, on the far side.
                    assert!((sc.wi.y + 0.4).abs() < 1e-6 && sc.wi.z < 0.0, "{:?}", sc.wi);
                }
                Lobe::Diffuse => unreachable!(),
            }
        }
        let share = f64::from(reflected) / f64::from(n);
        assert!((share - f64::from(f)).abs() < 0.01, "{share} vs {f}");
    }
}
