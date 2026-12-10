//! glTF materials, turned into this renderer's surfaces.
//!
//! glTF describes a surface by its metallic-roughness model: a base colour,
//! and how metallic and how rough it is, each a factor that a texture may
//! vary across the surface. This renderer has one surface per material
//! (diffuse, glossy or glass; see [`crate::material`]), so a material is
//! mapped like this:
//!
//! - With `KHR_materials_transmission` at 0.5 or more, it is **glass**, with
//!   the index of refraction from `KHR_materials_ior` (1.5 if absent).
//! - Otherwise, metallic at 0.5 or more makes it **glossy**, and less makes
//!   it **diffuse**. glTF's non-metals also have a thin specular layer,
//!   which a diffuse surface leaves out.
//! - Where a texture varies metallic, roughness or transmission, the
//!   material uses the texture's average, computed exactly from its bytes.
//!
//! The base colour factor and texture become the albedo and its texture.
//! `MASK` materials become cut-outs at their `alphaCutoff`; `BLEND`
//! materials, which would need partial transparency, become cut-outs at
//! one half. Emission is the emissive factor times
//! `KHR_materials_emissive_strength`, and times the average of the emissive
//! texture, if there is one. Normal and occlusion textures are left out.
//! Every approximation is listed in the model's warnings.

use std::collections::BTreeMap;
use std::path::Path;

use gltf::material::AlphaMode;
use gltf::texture::WrappingMode;
use rayon::prelude::*;

use super::{GltfError, data_uri};
use crate::material::{Material, Surface};
use crate::math::Vec3;
use crate::texture::{Rgba8, SRGB_TO_LINEAR, Texture};

/// The materials of a model, and the textures they use.
#[derive(Debug, Default)]
pub(super) struct Converted {
    pub(super) materials: Vec<Material>,
    pub(super) names: Vec<String>,
    pub(super) textures: Vec<Texture>,
    /// The material for primitives that name none, if any do.
    default: Option<u32>,
}

impl Converted {
    /// This model's material index for a glTF material index.
    pub(super) fn index_for(&self, gltf: Option<usize>) -> u32 {
        match gltf {
            Some(i) => u32::try_from(i).unwrap_or(u32::MAX),
            None => self.default.unwrap_or(0),
        }
    }

    /// Whether a material samples a texture, so its triangles need
    /// texture coordinates.
    pub(super) fn needs_uvs(&self, material: u32) -> bool {
        let m = &self.materials[material as usize];
        m.albedo_texture.is_some() || m.cutout_texture.is_some()
    }
}

/// Things left out or approximated, by kind, with the materials affected.
#[derive(Default)]
struct Notes(BTreeMap<&'static str, Vec<String>>);

impl Notes {
    fn add(&mut self, what: &'static str, material: &str) {
        self.0.entry(what).or_default().push(material.to_owned());
    }

    fn into_warnings(self, warnings: &mut Vec<String>) {
        for (what, names) in self.0 {
            warnings.push(format!("{what}: {}", names.join(", ")));
        }
    }
}

pub(super) fn convert(
    doc: &gltf::Gltf,
    buffers: &[Vec<u8>],
    file: &Path,
    read: &mut impl FnMut(&str) -> Result<Vec<u8>, GltfError>,
    warnings: &mut Vec<String>,
) -> Result<Converted, GltfError> {
    let images = decode_images(doc, buffers, file, read)?;
    let mut out = Converted::default();
    let mut notes = Notes::default();
    // glTF image index → index in `out.textures`, in order of first use.
    let mut scene_texture: BTreeMap<usize, u32> = BTreeMap::new();

    for m in doc.materials() {
        let name = m.name().map_or_else(
            || format!("material {}", m.index().unwrap_or(0)),
            str::to_owned,
        );
        let pbr = m.pbr_metallic_roughness();
        let [r, g, b, alpha] = pbr.base_color_factor();
        let mut mat = Material::diffuse(r, g, b);

        if let Some(info) = pbr.base_color_texture() {
            let image = texture_image(&info, &name, file, &mut notes)?;
            let next = u32::try_from(scene_texture.len()).unwrap_or(u32::MAX);
            let t = *scene_texture.entry(image).or_insert_with(|| {
                out.textures.push(Texture {
                    source: format!("{} image {image}", file.display()),
                    image: images[&image].clone(),
                });
                next
            });
            mat.albedo_texture = Some(t);
            let has_alpha = images[&image].has_alpha;
            match m.alpha_mode() {
                AlphaMode::Opaque => {}
                mode if has_alpha => {
                    let cutoff = match mode {
                        AlphaMode::Mask => m.alpha_cutoff().unwrap_or(0.5),
                        _ => {
                            notes.add(
                                "blended transparency rendered as a cut-out at alpha 0.5",
                                &name,
                            );
                            0.5
                        }
                    };
                    // The texture's alpha times the factor's, against the
                    // cutoff: the same as the texture's alpha against
                    // cutoff ÷ factor.
                    mat.cutout_texture = Some(t);
                    mat.cutout_threshold = if alpha > 0.0 {
                        cutoff / alpha
                    } else {
                        f32::MAX
                    };
                }
                _ if alpha < m.alpha_cutoff().unwrap_or(0.5) => {
                    notes.add("alpha below the cutoff everywhere, but drawn anyway", &name);
                }
                _ => {}
            }
        } else if m.alpha_mode() != AlphaMode::Opaque && alpha < m.alpha_cutoff().unwrap_or(0.5) {
            notes.add("alpha below the cutoff everywhere, but drawn anyway", &name);
        }

        let mut metallic = pbr.metallic_factor();
        let mut roughness = pbr.roughness_factor();
        if let Some(info) = pbr.metallic_roughness_texture() {
            let image = texture_image(&info, &name, file, &mut notes)?;
            // glTF keeps roughness in green and metallic in blue.
            roughness *= mean_channel(&images[&image], 1);
            metallic *= mean_channel(&images[&image], 2);
            notes.add("metallic-roughness texture replaced by its average", &name);
        }
        let roughness = roughness.clamp(0.0, 1.0);
        let mut transmission = m.transmission().map_or(0.0, |t| t.transmission_factor());
        if let Some(info) = m.transmission().and_then(|t| t.transmission_texture()) {
            let image = texture_image(&info, &name, file, &mut notes)?;
            transmission *= mean_channel(&images[&image], 0);
            notes.add("transmission texture replaced by its average", &name);
        }
        mat.surface = if transmission >= 0.5 {
            if pbr.base_color_texture().is_some() {
                notes.add("glass tinted by its base colour factor only", &name);
                mat.albedo_texture = None;
            }
            Surface::Glass {
                roughness,
                ior: m.ior().unwrap_or(1.5),
            }
        } else if metallic >= 0.5 {
            Surface::Glossy { roughness }
        } else {
            Surface::Diffuse
        };
        if (0.1..0.9).contains(&transmission) {
            notes.add("partial transmission rounded to all or nothing", &name);
        }
        // Rounding a value near 0 or 1 changes little; say so only when
        // it moves the surface by more than a tenth.
        if (0.1..0.9).contains(&metallic) && transmission < 0.5 {
            notes.add("partly metallic surface rounded to metal or not", &name);
        }

        let strength = m.emissive_strength().unwrap_or(1.0);
        let [er, eg, eb] = m.emissive_factor();
        let mut emission = Vec3::new(er, eg, eb) * strength;
        if let Some(info) = m.emissive_texture() {
            let image = texture_image(&info, &name, file, &mut notes)?;
            emission = emission.mul_elem(mean_srgb(&images[&image]));
            notes.add("emissive texture replaced by its average", &name);
        }
        mat.emission = emission;
        if m.normal_texture().is_some() {
            notes.add("normal map not applied", &name);
        }
        if m.occlusion_texture().is_some() {
            notes.add("occlusion texture not applied", &name);
        }
        mat.surface.check().map_err(|msg| GltfError::Invalid {
            file: file.into(),
            msg: format!("material {name}: {msg}"),
        })?;
        out.materials.push(mat);
        out.names.push(name);
    }

    let unnamed = doc
        .meshes()
        .flat_map(|mesh| mesh.primitives())
        .any(|p| p.material().index().is_none());
    if unnamed {
        // The specification's default: white, fully metallic, fully rough.
        out.default = Some(u32::try_from(out.materials.len()).unwrap_or(u32::MAX));
        out.materials.push(Material::glossy(1.0, 1.0, 1.0, 1.0));
        out.names.push("(default)".into());
    }
    if out.materials.iter().any(|m| m.surface.is_diffuse()) {
        warnings.push(
            "non-metals are diffuse: glTF's thin specular layer over them is not rendered yet"
                .into(),
        );
    }
    notes.into_warnings(warnings);
    Ok(out)
}

/// The glTF image a texture reference uses, after checking what this
/// importer can honour.
fn texture_image(
    info: &gltf::texture::Info,
    material: &str,
    file: &Path,
    notes: &mut Notes,
) -> Result<usize, GltfError> {
    if info.tex_coord() != 0 {
        return Err(GltfError::Unsupported {
            file: file.into(),
            msg: format!(
                "material {material} uses texture coordinate set {}; only set 0 is supported",
                info.tex_coord()
            ),
        });
    }
    if info.texture_transform().is_some() {
        notes.add("texture transform not applied", material);
    }
    let sampler = info.texture().sampler();
    if sampler.wrap_s() != WrappingMode::Repeat || sampler.wrap_t() != WrappingMode::Repeat {
        notes.add(
            "texture wrapping other than repeat treated as repeat",
            material,
        );
    }
    Ok(info.texture().source().index())
}

/// Decodes every image that a material uses, in parallel, keyed by glTF
/// image index.
fn decode_images(
    doc: &gltf::Gltf,
    buffers: &[Vec<u8>],
    file: &Path,
    read: &mut impl FnMut(&str) -> Result<Vec<u8>, GltfError>,
) -> Result<BTreeMap<usize, Rgba8>, GltfError> {
    let mut used = std::collections::BTreeSet::new();
    for m in doc.materials() {
        let pbr = m.pbr_metallic_roughness();
        let infos = [
            pbr.base_color_texture(),
            pbr.metallic_roughness_texture(),
            m.emissive_texture(),
            m.transmission().and_then(|t| t.transmission_texture()),
        ];
        used.extend(infos.iter().flatten().map(|i| i.texture().source().index()));
    }
    let mut encoded: Vec<(usize, String, Vec<u8>)> = Vec::with_capacity(used.len());
    for image in doc.images().filter(|i| used.contains(&i.index())) {
        let (label, bytes) = match image.source() {
            gltf::image::Source::Uri { uri, .. } => match data_uri(uri) {
                Some(d) => (
                    format!("{} image {}", file.display(), image.index()),
                    d.map_err(|msg| GltfError::Invalid {
                        file: file.into(),
                        msg: format!("image {}: {msg}", image.index()),
                    })?,
                ),
                None => (uri.to_owned(), read(uri)?),
            },
            gltf::image::Source::View { view, .. } => {
                let data = &buffers[view.buffer().index()];
                let range = view.offset()..view.offset() + view.length();
                let bytes = data.get(range).ok_or_else(|| GltfError::Invalid {
                    file: file.into(),
                    msg: format!("image {} lies outside its buffer", image.index()),
                })?;
                (
                    format!("{} image {}", file.display(), image.index()),
                    bytes.to_vec(),
                )
            }
        };
        encoded.push((image.index(), label, bytes));
    }
    encoded
        .par_iter()
        .map(|(i, label, bytes)| {
            sameframe_image::io::texture::decode_texture(bytes, Path::new(label))
                .map(|img| (*i, img))
                .map_err(|e| GltfError::Texture(label.clone(), e))
        })
        .collect::<Result<Vec<_>, _>>()
        .map(|v| v.into_iter().collect())
}

/// The average of one channel, as a fraction, computed exactly in integers.
#[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
fn mean_channel(image: &Rgba8, channel: usize) -> f32 {
    let sum: u64 = image.texels.iter().map(|t| u64::from(t[channel])).sum();
    let n = image.texels.len().max(1) as u64;
    (sum as f64 / (n as f64 * 255.0)) as f32
}

/// The average linear colour of an sRGB image, summed in a fixed order.
#[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
fn mean_srgb(image: &Rgba8) -> Vec3 {
    let mut sum = [0.0f64; 3];
    for t in &image.texels {
        for c in 0..3 {
            sum[c] += f64::from(SRGB_TO_LINEAR[t[c] as usize]);
        }
    }
    let n = image.texels.len().max(1) as f64;
    Vec3::new(
        (sum[0] / n) as f32,
        (sum[1] / n) as f32,
        (sum[2] / n) as f32,
    )
}
