use serde::{Deserialize, Serialize};

use crate::math::Vec3;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Material {
    /// Diffuse reflectance.
    pub albedo: Vec3,
    /// Emitted radiance (zero for non-lights).
    #[serde(default)]
    pub emission: Vec3,
}

impl Material {
    #[must_use]
    pub const fn diffuse(r: f32, g: f32, b: f32) -> Self {
        Self {
            albedo: Vec3::new(r, g, b),
            emission: Vec3::ZERO,
        }
    }

    #[must_use]
    pub const fn light(r: f32, g: f32, b: f32) -> Self {
        Self {
            albedo: Vec3::ZERO,
            emission: Vec3::new(r, g, b),
        }
    }

    #[must_use]
    pub fn is_emissive(&self) -> bool {
        self.emission.max_component() > 0.0
    }
}
