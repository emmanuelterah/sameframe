//! Materials: what a surface does with light that reaches it.
//!
//! Every material has a colour, `albedo`, and one of three surfaces:
//!
//! - **diffuse**: Lambertian reflection, with `albedo` as the reflectance;
//! - **glossy**: a metal-like mirror, smooth or rough, whose colour at
//!   normal incidence is `albedo`;
//! - **glass**: a dielectric that reflects and refracts, smooth or rough,
//!   with an index of refraction; `albedo` tints the light it lets through.
//!
//! Rough surfaces use the GGX microfacet distribution. `roughness` runs from
//! 0 (a perfect mirror) to 1, and GGX's α is its square, as in Blender.

use serde::{Deserialize, Serialize};

use crate::math::Vec3;

/// How a surface scatters light. See the module documentation.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase", deny_unknown_fields)]
pub enum Surface {
    #[default]
    Diffuse,
    Glossy {
        roughness: f32,
    },
    Glass {
        roughness: f32,
        ior: f32,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Material {
    /// Diffuse reflectance, glossy colour or glass tint; see [`Surface`].
    pub albedo: Vec3,
    #[serde(default, skip_serializing_if = "Surface::is_diffuse")]
    pub surface: Surface,
    /// Emitted radiance (zero for non-lights).
    #[serde(default)]
    pub emission: Vec3,
    /// Index into the scene's textures of a colour texture; the diffuse
    /// reflectance is `albedo` times its colour.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub albedo_texture: Option<u32>,
    /// Index into the scene's textures of a cut-out mask: where it is below
    /// `cutout_threshold`, the surface isn't there and rays pass through.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cutout_texture: Option<u32>,
    /// The mask value below which the surface is cut away; one half unless
    /// a model says otherwise (glTF's `alphaCutoff`).
    #[serde(default = "half", skip_serializing_if = "is_half")]
    pub cutout_threshold: f32,
}

const fn half() -> f32 {
    0.5
}

#[allow(clippy::trivially_copy_pass_by_ref, clippy::float_cmp)]
fn is_half(x: &f32) -> bool {
    *x == 0.5
}

impl Material {
    #[must_use]
    pub const fn diffuse(r: f32, g: f32, b: f32) -> Self {
        Self {
            albedo: Vec3::new(r, g, b),
            emission: Vec3::ZERO,
            albedo_texture: None,
            cutout_texture: None,
            cutout_threshold: 0.5,
            surface: Surface::Diffuse,
        }
    }

    #[must_use]
    pub const fn light(r: f32, g: f32, b: f32) -> Self {
        Self {
            albedo: Vec3::ZERO,
            emission: Vec3::new(r, g, b),
            albedo_texture: None,
            cutout_texture: None,
            cutout_threshold: 0.5,
            surface: Surface::Diffuse,
        }
    }

    /// A metal-like mirror with colour `(r, g, b)` at normal incidence.
    #[must_use]
    pub const fn glossy(r: f32, g: f32, b: f32, roughness: f32) -> Self {
        let mut m = Self::diffuse(r, g, b);
        m.surface = Surface::Glossy { roughness };
        m
    }

    /// Clear glass with index of refraction `ior`.
    #[must_use]
    pub const fn glass(ior: f32, roughness: f32) -> Self {
        let mut m = Self::diffuse(1.0, 1.0, 1.0);
        m.surface = Surface::Glass { roughness, ior };
        m
    }

    #[must_use]
    pub fn is_emissive(&self) -> bool {
        self.emission.max_component() > 0.0
    }
}

impl Surface {
    #[must_use]
    pub fn is_diffuse(&self) -> bool {
        matches!(self, Self::Diffuse)
    }

    /// Checks the parameters: roughness in `[0, 1]`, and an index of
    /// refraction that is finite and positive.
    pub fn check(&self) -> Result<(), String> {
        let rough = |r: f32| {
            if (0.0..=1.0).contains(&r) {
                Ok(())
            } else {
                Err(format!("roughness must be between 0 and 1, not {r}"))
            }
        };
        match *self {
            Self::Diffuse => Ok(()),
            Self::Glossy { roughness } => rough(roughness),
            Self::Glass { roughness, ior } => {
                rough(roughness)?;
                if ior.is_finite() && ior > 0.0 {
                    Ok(())
                } else {
                    Err(format!(
                        "the index of refraction must be positive, not {ior}"
                    ))
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn surfaces_read_from_json_and_diffuse_is_the_default() {
        let m: Material =
            serde_json::from_str(r#"{ "albedo": {"x":1,"y":1,"z":1} }"#).expect("json");
        assert_eq!(m.surface, Surface::Diffuse);
        let m: Material = serde_json::from_str(
            r#"{ "albedo": {"x":1,"y":1,"z":1}, "surface": { "glass": { "roughness": 0, "ior": 1.5 } } }"#,
        )
        .expect("json");
        assert_eq!(m, Material::glass(1.5, 0.0));
        let back: Material =
            serde_json::from_str(&serde_json::to_string(&m).expect("ser")).expect("de");
        assert_eq!(back, m);
        assert!(Surface::Glossy { roughness: 1.5 }.check().is_err());
        assert!(
            Surface::Glass {
                roughness: 0.1,
                ior: 0.0
            }
            .check()
            .is_err()
        );
        assert!(Material::glossy(1.0, 0.8, 0.4, 0.3).surface.check().is_ok());
    }
}
