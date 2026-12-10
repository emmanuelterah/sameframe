//! Unidirectional path tracing with next-event estimation (NEE).
//!
//! Each camera sample is decomposed into the same light-path-expression
//! buckets Cycles exposes as AOVs, so the bisector can attribute a divergence
//! to direct vs. indirect transport.
//!
//! Light comes from emissive triangles, sampled by next-event estimation,
//! and from the scene's environment. The sun is sampled the same way, with
//! one shadow ray and no random numbers. The sky is found only by rays that
//! bounce out of the scene; with cosine-weighted bounces that is a good
//! match for a sky that varies smoothly. Light that reaches the camera
//! after one surface goes to `direct`, after more to `indirect`, and sky
//! seen straight from the camera to `environment`.

use std::f32::consts::FRAC_1_PI;

use sameframe_bvh::Bvh;
use sameframe_rng::Sampler;
use sameframe_scene::scene::LightList;
use sameframe_scene::{Hit, Ray, Scene, Vec3};

use crate::sampling::{cosine_hemisphere, triangle_barycentric};

const EPS: f32 = 1e-4;

#[derive(Debug, Clone, Copy, Default)]
pub struct Primary {
    pub albedo: Vec3,
    pub normal: Vec3,
    pub depth: f32,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct SampleResult {
    pub emission: Vec3,
    /// The sky, seen directly from the camera.
    pub environment: Vec3,
    pub direct: Vec3,
    pub indirect: Vec3,
    pub primary: Option<Primary>,
}

impl SampleResult {
    #[must_use]
    pub fn beauty(&self) -> Vec3 {
        ((self.emission + self.environment) + self.direct) + self.indirect
    }
}

#[derive(Debug)]
pub struct Integrator<'a> {
    pub scene: &'a Scene,
    pub bvh: &'a Bvh,
    pub lights: &'a LightList,
    pub max_depth: u32,
    /// Whether any material has a cut-out mask; if not, hits need no test.
    pub cutouts: bool,
}

impl Integrator<'_> {
    /// Whether a hit is solid, rather than in a hole of a cut-out texture.
    fn solid(&self, h: &Hit) -> bool {
        !self.scene.is_cut_out(h.prim, h.u, h.v)
    }

    fn closest_hit(&self, ray: &Ray) -> Option<Hit> {
        let tris = &self.scene.triangles;
        if self.cutouts {
            self.bvh
                .intersect_where(tris, ray, EPS, f32::INFINITY, |h| self.solid(h))
        } else {
            self.bvh.intersect(tris, ray, EPS, f32::INFINITY)
        }
    }

    fn occluded(&self, ray: &Ray, t_max: f32) -> bool {
        let tris = &self.scene.triangles;
        if self.cutouts {
            self.bvh
                .occluded_where(tris, ray, EPS, t_max, |h| self.solid(h))
        } else {
            self.bvh.occluded(tris, ray, EPS, t_max)
        }
    }

    pub fn trace(&self, mut ray: Ray, s: &mut Sampler) -> SampleResult {
        let tris = &self.scene.triangles;
        let mut out = SampleResult::default();
        let mut throughput = Vec3::ONE;

        for depth in 0..self.max_depth {
            let Some(hit) = self.closest_hit(&ray) else {
                if let Some(env) = &self.scene.environment {
                    let sky = throughput.mul_elem(env.sky.radiance(ray.dir));
                    match depth {
                        0 => out.environment = sky,
                        1 => out.direct = out.direct + sky,
                        _ => out.indirect = out.indirect + sky,
                    }
                }
                break;
            };
            let tri = &tris[hit.prim as usize];
            let mat = self.scene.material_of(hit.prim);
            let albedo = self.scene.albedo_at(hit.prim, hit.u, hit.v);
            let p = ray.at(hit.t);
            // `ng` is the geometric normal, facing the incoming ray; it decides
            // which side of the surface new rays start from. `n` is the shading
            // normal: the interpolated vertex normal on smooth meshes, turned to
            // the same side as `ng`, or `ng` itself on flat ones.
            let mut ng = tri.normal();
            if ng.dot(ray.dir) > 0.0 {
                ng = -ng;
            }
            let shading = self.scene.shading_normal(hit.prim, hit.u, hit.v);
            let smooth = shading.is_some();
            let n = match shading {
                Some(s) if s.dot(ng) < 0.0 => -s,
                Some(s) => s,
                None => ng,
            };

            if depth == 0 {
                out.primary = Some(Primary {
                    albedo,
                    normal: n,
                    depth: hit.t,
                });
                out.emission = mat.emission;
            }
            if mat.is_emissive() {
                break; // lights are pure emitters; NEE accounts for their contribution
            }

            // --- next-event estimation ---
            let u_light = s.next_f32();
            let (ua, ub) = s.next_2d();
            if let Some(lp) = self.lights.pick(u_light) {
                let lt = &tris[lp as usize];
                let (b1, b2) = triangle_barycentric(ua, ub);
                let q = lt.point(b1, b2);
                let d = q - p;
                let dist2 = d.dot(d);
                let dist = dist2.sqrt();
                let wi = d / dist;
                let cos_s = n.dot(wi);
                let cos_l = lt.normal().dot(wi).abs();
                // On a smooth surface, light can be in front of the shading
                // normal yet behind the actual triangle; it can't reach it.
                let above = !smooth || wi.dot(ng) > 0.0;
                if cos_s > 0.0 && cos_l > 0.0 && above {
                    let shadow = Ray {
                        origin: p + ng * EPS,
                        dir: wi,
                    };
                    if !self.occluded(&shadow, dist - 2.0 * EPS) {
                        let le = self.scene.material_of(lp).emission;
                        let g = (cos_s * cos_l) / dist2;
                        let c = throughput.mul_elem(albedo * FRAC_1_PI).mul_elem(le)
                            * (g * self.lights.total_area);
                        if depth == 0 {
                            out.direct = out.direct + c;
                        } else {
                            out.indirect = out.indirect + c;
                        }
                    }
                }
            }

            // --- the sun: one fixed direction, so one shadow ray ---
            if let Some(sun) = self.scene.environment.and_then(|e| e.sun) {
                let wi = sun.direction;
                let cos_s = n.dot(wi);
                let above = !smooth || wi.dot(ng) > 0.0;
                if cos_s > 0.0 && above {
                    let shadow = Ray {
                        origin: p + ng * EPS,
                        dir: wi,
                    };
                    if !self.occluded(&shadow, f32::INFINITY) {
                        let c = throughput
                            .mul_elem(albedo * FRAC_1_PI)
                            .mul_elem(sun.irradiance)
                            * cos_s;
                        if depth == 0 {
                            out.direct = out.direct + c;
                        } else {
                            out.indirect = out.indirect + c;
                        }
                    }
                }
            }

            // --- continue path (cosine pdf cancels the cos/π of Lambert) ---
            let wi = cosine_hemisphere(n, s);
            if smooth && wi.dot(ng) <= 0.0 {
                break; // a smooth normal can point a sample below the actual surface
            }
            throughput = throughput.mul_elem(albedo);
            if depth >= 3 {
                let q = throughput.max_component().min(0.95);
                if s.next_f32() >= q {
                    break;
                }
                throughput = throughput / q;
            }
            ray = Ray {
                origin: p + ng * EPS,
                dir: wi,
            };
        }
        out
    }
}
