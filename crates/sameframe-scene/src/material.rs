use serde::{Deserialize, Serialize};

use crate::math::Vec3;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Material {
    /// Diffuse reflectance.
    pub albedo: Vec3,
    /// Emitted radiance (zero for non-lights).
    #[serde(default)]
    pub emission: Vec3,
    /// Index into the scene's textures of a colour texture; the diffuse
    /// reflectance is `albedo` times its colour.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub albedo_texture: Option<u32>,
    /// Index into the scene's textures of a cut-out mask: where it is below
    /// one half, the surface isn't there and rays pass through.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cutout_texture: Option<u32>,
}

impl Material {
    #[must_use]
    pub const fn diffuse(r: f32, g: f32, b: f32) -> Self {
        Self {
            albedo: Vec3::new(r, g, b),
            emission: Vec3::ZERO,
            albedo_texture: None,
            cutout_texture: None,
        }
    }

    #[must_use]
    pub const fn light(r: f32, g: f32, b: f32) -> Self {
        Self {
            albedo: Vec3::ZERO,
            emission: Vec3::new(r, g, b),
            albedo_texture: None,
            cutout_texture: None,
        }
    }

    #[must_use]
    pub fn is_emissive(&self) -> bool {
        self.emission.max_component() > 0.0
    }
}
