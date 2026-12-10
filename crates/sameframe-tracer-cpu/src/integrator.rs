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
//! match for a sky that varies smoothly.
//!
//! Diffuse and rough glossy surfaces sample lights directly. Perfect
//! mirrors and glass cannot (a light sample almost never lies in the one
//! direction they scatter into), so after them a ray that hits a light
//! counts what it finds instead. The sun, having no size, is never found
//! that way: it does not appear in perfect mirrors or through smooth glass.
//!
//! Light is split into passes as Cycles splits it: by the kind of
//! scattering at the first surface (diffuse, glossy, or transmission for
//! light refracted by glass), and by whether it arrived after that one
//! surface (`direct`) or after more (`indirect`). Sky seen straight from the
//! camera goes to `environment`.

use std::f32::consts::FRAC_1_PI;

use sameframe_bvh::Bvh;
use sameframe_rng::Sampler;
use sameframe_scene::scene::LightList;
use sameframe_scene::{Hit, Ray, Scene, Surface, Vec3};

use crate::bsdf::{self, Frame, Lobe, Scatter};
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
    /// Light after one surface, by the kind of scattering there
    /// (indexed by [`Lobe`]).
    pub direct: [Vec3; 3],
    /// Light after more than one surface, by the kind of scattering at the
    /// first.
    pub indirect: [Vec3; 3],
    pub primary: Option<Primary>,
}

impl SampleResult {
    #[must_use]
    pub fn beauty(&self) -> Vec3 {
        let [dd, gd, td] = self.direct;
        let [di, gi, ti] = self.indirect;
        // Diffuse first, in the order used before other surfaces existed,
        // so scenes without them add up exactly as they did.
        (((((self.emission + self.environment) + dd) + di) + gd) + gi + td) + ti
    }

    /// Adds light found after the surface at path depth `depth`, whose
    /// first surface scattered as `first`.
    fn add(&mut self, first: Lobe, depth: u32, c: Vec3) {
        let bucket = if depth == 0 {
            &mut self.direct
        } else {
            &mut self.indirect
        };
        bucket[first as usize] = bucket[first as usize] + c;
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

    #[allow(clippy::too_many_lines)]
    pub fn trace(&self, mut ray: Ray, s: &mut Sampler) -> SampleResult {
        let tris = &self.scene.triangles;
        let mut out = SampleResult::default();
        let mut throughput = Vec3::ONE;
        // How the first surface scattered; set at depth 0.
        let mut first = Lobe::Diffuse;
        // Whether lights were sampled directly at the previous surface. If
        // not, a light or the sun found by the next ray is counted.
        let mut sampled_lights = true;

        for depth in 0..self.max_depth {
            let Some(hit) = self.closest_hit(&ray) else {
                if let Some(env) = &self.scene.environment {
                    // The sun has no size, so a ray scattered by a mirror
                    // or by smooth glass never meets it: its reflections and
                    // refractions are missing, as in any path tracer that
                    // only finds such lights by sampling them.
                    let sky = throughput.mul_elem(env.sky.radiance(ray.dir));
                    if depth == 0 {
                        out.environment = sky;
                    } else {
                        out.add(first, depth - 1, sky);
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
            let entering = ng.dot(ray.dir) < 0.0;
            if !entering {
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
                if depth > 0 && !sampled_lights {
                    out.add(first, depth - 1, throughput.mul_elem(mat.emission));
                }
                break; // lights are pure emitters
            }

            let wo = -ray.dir;
            let frame = Frame::new(n);
            // How this surface reflects light arriving from `wi`, times the
            // cosine; `None` if it can't be lit by light sampling.
            let lit = match mat.surface {
                Surface::Diffuse => Some(Lobe::Diffuse),
                Surface::Glossy { roughness } if bsdf::alpha(roughness) >= bsdf::MIN_ALPHA => {
                    Some(Lobe::Glossy)
                }
                Surface::Glossy { .. } | Surface::Glass { .. } => None,
            };
            let f_cos = |wi: Vec3, cos_s: f32| match mat.surface {
                Surface::Glossy { roughness } => {
                    bsdf::glossy_eval(&frame, wo, wi, albedo, roughness)
                }
                _ => albedo * (FRAC_1_PI * cos_s),
            };
            if depth == 0 {
                if let Some(lobe) = lit {
                    first = lobe;
                }
            }

            if let Some(lobe) = lit {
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
                            let c = if lobe == Lobe::Diffuse {
                                // Written as before glossy surfaces existed,
                                // so diffuse scenes keep their exact bits.
                                let g = (cos_s * cos_l) / dist2;
                                throughput.mul_elem(albedo * FRAC_1_PI).mul_elem(le)
                                    * (g * self.lights.total_area)
                            } else {
                                throughput.mul_elem(f_cos(wi, cos_s)).mul_elem(le)
                                    * ((cos_l / dist2) * self.lights.total_area)
                            };
                            out.add(first, depth, c);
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
                            let c = if lobe == Lobe::Diffuse {
                                throughput
                                    .mul_elem(albedo * FRAC_1_PI)
                                    .mul_elem(sun.irradiance)
                                    * cos_s
                            } else {
                                throughput
                                    .mul_elem(f_cos(wi, cos_s))
                                    .mul_elem(sun.irradiance)
                            };
                            out.add(first, depth, c);
                        }
                    }
                }
            }
            sampled_lights = lit.is_some();

            // --- continue the path ---
            let scatter = match mat.surface {
                Surface::Diffuse => {
                    // The cosine pdf cancels the cos/π of Lambert.
                    let wi = cosine_hemisphere(n, s);
                    if smooth && wi.dot(ng) <= 0.0 {
                        break; // a smooth normal can point a sample below the actual surface
                    }
                    Scatter {
                        wi,
                        weight: albedo,
                        lobe: Lobe::Diffuse,
                    }
                }
                Surface::Glossy { roughness } => {
                    let Some(sc) = bsdf::glossy_sample(&frame, wo, albedo, roughness, s) else {
                        break;
                    };
                    if sc.wi.dot(ng) <= 0.0 {
                        break;
                    }
                    sc
                }
                Surface::Glass { roughness, ior } => {
                    let Some(sc) =
                        bsdf::glass_sample(&frame, wo, albedo, roughness, ior, entering, s)
                    else {
                        break;
                    };
                    // Reflections must leave on the near side of the actual
                    // triangle, refractions on the far side.
                    if (sc.wi.dot(ng) > 0.0) != (sc.lobe == Lobe::Glossy) {
                        break;
                    }
                    sc
                }
            };
            if depth == 0 && lit.is_none() {
                first = scatter.lobe;
            }
            throughput = throughput.mul_elem(scatter.weight);
            if depth >= 3 {
                let q = throughput.max_component().min(0.95);
                if s.next_f32() >= q {
                    break;
                }
                throughput = throughput / q;
            }
            let side = if scatter.wi.dot(ng) > 0.0 { ng } else { -ng };
            ray = Ray {
                origin: p + side * EPS,
                dir: scatter.wi,
            };
        }
        out
    }
}
