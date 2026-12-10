use serde::{Deserialize, Serialize};

use crate::camera::Camera;
use crate::geometry::Triangle;
use crate::material::Material;
use crate::math::Vec3;
use crate::normals::smooth_vertex_normals;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Scene {
    pub name: String,
    pub camera: Camera,
    pub triangles: Vec<Triangle>,
    pub materials: Vec<Material>,
    /// Per-triangle vertex normals for smooth shading, in the same order as
    /// `triangles`. Empty means every triangle is flat-shaded; otherwise it
    /// has one entry per triangle (flat triangles repeat their face normal).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub shading_normals: Vec<[Vec3; 3]>,
}

/// Emissive triangles with an area CDF for light sampling.
/// Built with a sequential, fixed-order prefix sum — deterministic by construction.
#[derive(Debug, Clone)]
pub struct LightList {
    pub prims: Vec<u32>,
    pub cdf: Vec<f32>,
    pub total_area: f32,
}

impl Scene {
    /// Adds an indexed triangle mesh with smooth shading. Vertex normals are
    /// computed with [`smooth_vertex_normals`], so they are the same at any
    /// thread count.
    pub fn add_smooth_mesh(&mut self, positions: &[Vec3], faces: &[[u32; 3]], material: u32) {
        if self.shading_normals.is_empty() {
            self.shading_normals = self.triangles.iter().map(|t| [t.normal(); 3]).collect();
        }
        let normals = smooth_vertex_normals(positions, faces);
        for f in faces {
            let [a, b, c] = f.map(|i| positions[i as usize]);
            let tri = Triangle {
                v0: a,
                v1: b,
                v2: c,
                material,
            };
            let face = tri.normal();
            let n = f.map(|i| {
                let n = normals[i as usize];
                if n == Vec3::ZERO { face } else { n }
            });
            self.triangles.push(tri);
            self.shading_normals.push(n);
        }
    }

    /// Adds an indexed triangle mesh with flat shading.
    pub fn add_flat_mesh(&mut self, positions: &[Vec3], faces: &[[u32; 3]], material: u32) {
        for f in faces {
            let [a, b, c] = f.map(|i| positions[i as usize]);
            let tri = Triangle {
                v0: a,
                v1: b,
                v2: c,
                material,
            };
            if !self.shading_normals.is_empty() {
                self.shading_normals.push([tri.normal(); 3]);
            }
            self.triangles.push(tri);
        }
    }

    /// The shading normal at barycentrics `(u, v)` of triangle `prim`, or
    /// `None` if the scene is flat-shaded. Interpolated in a fixed order and
    /// normalised; not yet oriented towards the viewer.
    #[must_use]
    pub fn shading_normal(&self, prim: u32, u: f32, v: f32) -> Option<Vec3> {
        let [n0, n1, n2] = self.shading_normals.get(prim as usize)?;
        let n = (*n0 * (1.0 - u - v) + *n1 * u) + *n2 * v;
        let len = n.length();
        (len > 0.0).then(|| n / len)
    }

    #[must_use]
    pub fn material_of(&self, prim: u32) -> &Material {
        &self.materials[self.triangles[prim as usize].material as usize]
    }

    #[must_use]
    pub fn lights(&self) -> LightList {
        let mut prims = Vec::new();
        let mut cdf = Vec::new();
        let mut total = 0.0_f32;
        for (i, t) in self.triangles.iter().enumerate() {
            if self.materials[t.material as usize].is_emissive() {
                total += t.area();
                prims.push(u32::try_from(i).unwrap_or(u32::MAX));
                cdf.push(total);
            }
        }
        LightList {
            prims,
            cdf,
            total_area: total,
        }
    }
}

impl LightList {
    /// Picks a light triangle proportionally to area. `u ∈ [0,1)`.
    #[must_use]
    pub fn pick(&self, u: f32) -> Option<u32> {
        if self.prims.is_empty() {
            return None;
        }
        let target = u * self.total_area;
        let idx = self
            .cdf
            .partition_point(|&c| c <= target)
            .min(self.prims.len() - 1);
        Some(self.prims[idx])
    }
}
