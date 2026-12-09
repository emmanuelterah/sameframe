use serde::{Deserialize, Serialize};

use crate::camera::Camera;
use crate::geometry::Triangle;
use crate::material::Material;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Scene {
    pub name: String,
    pub camera: Camera,
    pub triangles: Vec<Triangle>,
    pub materials: Vec<Material>,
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
