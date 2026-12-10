//! glTF 2.0 import, from `.gltf` (with external or embedded buffers) and
//! `.glb` files.
//!
//! The importer walks the default scene's node tree in file order and
//! emits every triangle of every mesh instance, placed by the product of
//! the node transforms. It is written so that a file always gives the same
//! scene, bit for bit, on every platform:
//!
//! - Node transforms are combined with this module's own matrix code, which
//!   uses only `+ −` and `×` in a fixed order. Rotations are quaternions,
//!   which turn into matrices without trigonometry.
//! - Normals are transformed with the cofactor matrix, which needs no
//!   division, then normalised.
//! - Textures are PNG or JPEG, decoded by [`sameframe_image`] the same way
//!   on every platform.
//!
//! ## What is read
//!
//! Triangle meshes with positions, normals (if present; otherwise flat
//! shading, as the specification says) and the first set of texture
//! coordinates; node transforms, as matrices or as translation, rotation
//! and scale; and materials, as described in [`materials`].
//!
//! Files that need what the importer cannot do are refused with a message:
//! points, lines, triangle strips and fans, materials using a second set of
//! texture coordinates, and required extensions it does not implement, such
//! as Draco or meshopt compression. Things it can leave out and still give
//! a fair picture, such as normal maps, skins and the file's own cameras,
//! are left out with a warning in [`GltfModel::warnings`]. A camera can be
//! given in a JSON scene file instead (see [`crate::load`]).

mod materials;
mod transform;

use std::path::{Path, PathBuf};

use base64::Engine as _;
use gltf::mesh::Mode;
use thiserror::Error;

use crate::camera::Camera;
use crate::geometry::Triangle;
use crate::material::Material;
use crate::math::Vec3;
use crate::scene::Scene;
use crate::texture::Texture;
use transform::Mat4;

#[derive(Debug, Error)]
pub enum GltfError {
    #[error("reading {0}: {1}")]
    Io(PathBuf, std::io::Error),
    #[error("{0}: {1}")]
    Parse(PathBuf, gltf::Error),
    #[error("{file}: {msg}")]
    Unsupported { file: PathBuf, msg: String },
    #[error("{file}: {msg}")]
    Invalid { file: PathBuf, msg: String },
    #[error("texture {0}: {1}")]
    Texture(String, sameframe_image::ImageError),
}

/// The geometry and materials of a glTF file, before a camera is chosen.
#[derive(Debug, Clone, PartialEq)]
pub struct GltfModel {
    pub triangles: Vec<Triangle>,
    pub materials: Vec<Material>,
    /// Material names, in the same order as `materials`.
    pub material_names: Vec<String>,
    /// Empty if every triangle is flat; otherwise one entry per triangle.
    pub shading_normals: Vec<[Vec3; 3]>,
    /// Empty if no triangle has texture coordinates; otherwise one entry
    /// per triangle, in OBJ's convention (`v = 0` at the bottom).
    pub uvs: Vec<[[f32; 2]; 3]>,
    pub textures: Vec<Texture>,
    /// What was left out or approximated, one line each.
    pub warnings: Vec<String>,
}

/// Extensions whose absence would not change what the importer does, or
/// that it implements.
const UNDERSTOOD: [&str; 3] = [
    "KHR_materials_transmission",
    "KHR_materials_ior",
    "KHR_materials_emissive_strength",
];

impl GltfModel {
    /// Reads a `.gltf` or `.glb` file, with the buffers and images it
    /// names relative to its folder.
    pub fn load(path: &Path) -> Result<Self, GltfError> {
        let bytes = std::fs::read(path).map_err(|e| GltfError::Io(path.into(), e))?;
        let dir = path.parent().unwrap_or_else(|| Path::new("."));
        Self::from_bytes(&bytes, path, |uri| {
            let p = dir.join(percent_decode(uri));
            std::fs::read(&p).map_err(|e| GltfError::Io(p, e))
        })
    }

    /// Parses glTF or GLB bytes. `file` is used in messages; `read` returns
    /// the bytes of a file named by a relative URI.
    pub fn from_bytes(
        bytes: &[u8],
        file: &Path,
        mut read: impl FnMut(&str) -> Result<Vec<u8>, GltfError>,
    ) -> Result<Self, GltfError> {
        let doc = gltf::Gltf::from_slice(bytes).map_err(|e| GltfError::Parse(file.into(), e))?;
        let unsupported = |msg: String| GltfError::Unsupported {
            file: file.into(),
            msg,
        };
        let invalid = |msg: String| GltfError::Invalid {
            file: file.into(),
            msg,
        };
        let mut warnings = Vec::new();

        let required: Vec<&str> = doc
            .extensions_required()
            .filter(|e| !UNDERSTOOD.contains(e))
            .collect();
        if !required.is_empty() {
            return Err(unsupported(format!(
                "it requires extensions this importer does not implement: {}",
                required.join(", ")
            )));
        }
        let ignored: Vec<&str> = doc
            .extensions_used()
            .filter(|e| !UNDERSTOOD.contains(e))
            .collect();
        if !ignored.is_empty() {
            warnings.push(format!("extensions not applied: {}", ignored.join(", ")));
        }
        if doc.cameras().len() > 0 {
            warnings
                .push("the file's cameras are not used; give a camera in a JSON scene file".into());
        }

        // Buffers, in file order.
        let mut buffers: Vec<Vec<u8>> = Vec::with_capacity(doc.buffers().len());
        for b in doc.buffers() {
            let data = match b.source() {
                gltf::buffer::Source::Bin => doc.blob.clone().ok_or_else(|| {
                    invalid("a buffer refers to a GLB chunk that is missing".into())
                })?,
                gltf::buffer::Source::Uri(uri) => match data_uri(uri) {
                    Some(d) => d.map_err(|e| invalid(format!("buffer {}: {e}", b.index())))?,
                    None => read(uri)?,
                },
            };
            if data.len() < b.length() {
                return Err(invalid(format!(
                    "buffer {} has {} bytes but should have {}",
                    b.index(),
                    data.len(),
                    b.length()
                )));
            }
            buffers.push(data);
        }

        let mats = materials::convert(&doc, &buffers, file, &mut read, &mut warnings)?;

        let scene = doc
            .default_scene()
            .or_else(|| doc.scenes().next())
            .ok_or_else(|| invalid("there is no scene".into()))?;
        let mut out = Geometry::default();
        let mut skins = false;
        // Depth first, in file order: a stack holding children reversed.
        let mut stack: Vec<(gltf::Node, Mat4, usize)> =
            scene.nodes().map(|n| (n, Mat4::IDENTITY, 0)).collect();
        stack.reverse();
        let node_count = doc.nodes().len();
        while let Some((node, parent, depth)) = stack.pop() {
            if depth > node_count {
                return Err(invalid("the node hierarchy has a cycle".into()));
            }
            let world = parent.mul(&transform::local(&node));
            skins |= node.skin().is_some();
            if let Some(mesh) = node.mesh() {
                for prim in mesh.primitives() {
                    out.add_primitive(&prim, &world, &buffers, &mats, &mesh, file)?;
                }
            }
            let mut children: Vec<_> = node.children().map(|c| (c, world, depth + 1)).collect();
            children.reverse();
            stack.extend(children);
        }
        if skins {
            warnings.push("skins are not applied; meshes are posed as stored".into());
        }
        if out.morph_targets {
            warnings.push("morph targets are not applied".into());
        }

        let Geometry {
            triangles,
            normals,
            uvs,
            any_normals,
            any_uvs,
            ..
        } = out;
        Ok(Self {
            triangles,
            materials: mats.materials,
            material_names: mats.names,
            shading_normals: if any_normals { normals } else { Vec::new() },
            uvs: if any_uvs { uvs } else { Vec::new() },
            textures: mats.textures,
            warnings,
        })
    }

    /// The model as a scene, with a camera that frames it from the front.
    #[must_use]
    pub fn into_scene(self, name: &str) -> Scene {
        let camera = Camera::framing(&self.triangles);
        self.into_scene_with_camera(name, camera)
    }

    #[must_use]
    pub fn into_scene_with_camera(self, name: &str, camera: Camera) -> Scene {
        Scene {
            name: name.to_owned(),
            camera,
            triangles: self.triangles,
            materials: self.materials,
            shading_normals: self.shading_normals,
            uvs: self.uvs,
            textures: self.textures,
            environment: None,
        }
    }
}

/// Triangles gathered from the scene graph.
#[derive(Default)]
struct Geometry {
    triangles: Vec<Triangle>,
    normals: Vec<[Vec3; 3]>,
    uvs: Vec<[[f32; 2]; 3]>,
    any_normals: bool,
    any_uvs: bool,
    morph_targets: bool,
}

impl Geometry {
    fn add_primitive(
        &mut self,
        prim: &gltf::Primitive,
        world: &Mat4,
        buffers: &[Vec<u8>],
        mats: &materials::Converted,
        mesh: &gltf::Mesh,
        file: &Path,
    ) -> Result<(), GltfError> {
        let place = || {
            format!(
                "mesh {} ({}) primitive {}",
                mesh.index(),
                mesh.name().unwrap_or("unnamed"),
                prim.index()
            )
        };
        if prim.mode() != Mode::Triangles {
            return Err(GltfError::Unsupported {
                file: file.into(),
                msg: format!(
                    "{}: mode {:?} is not supported, only triangles",
                    place(),
                    prim.mode()
                ),
            });
        }
        self.morph_targets |= prim.morph_targets().len() > 0;
        let reader = prim.reader(|b| buffers.get(b.index()).map(Vec::as_slice));
        let invalid = |msg: String| GltfError::Invalid {
            file: file.into(),
            msg: format!("{}: {msg}", place()),
        };
        let positions: Vec<[f32; 3]> = reader
            .read_positions()
            .ok_or_else(|| invalid("it has no positions".into()))?
            .collect();
        let normals: Option<Vec<[f32; 3]>> = reader.read_normals().map(Iterator::collect);
        let uvs: Option<Vec<[f32; 2]>> = reader.read_tex_coords(0).map(|t| t.into_f32().collect());
        let indices: Vec<u32> = match reader.read_indices() {
            Some(i) => i.into_u32().collect(),
            None => (0..u32::try_from(positions.len()).unwrap_or(u32::MAX)).collect(),
        };
        if indices.len() % 3 != 0 {
            return Err(invalid(format!(
                "{} indices is not a whole number of triangles",
                indices.len()
            )));
        }
        if let Some(&bad) = indices.iter().find(|&&i| i as usize >= positions.len()) {
            return Err(invalid(format!(
                "index {bad} is out of range ({} vertices)",
                positions.len()
            )));
        }
        for (what, len) in [
            ("normals", normals.as_ref().map(Vec::len)),
            ("texture coordinates", uvs.as_ref().map(Vec::len)),
        ] {
            if let Some(len) = len.filter(|&l| l != positions.len()) {
                return Err(invalid(format!(
                    "{len} {what} for {} positions",
                    positions.len()
                )));
            }
        }
        let material = mats.index_for(prim.material().index());
        if mats.needs_uvs(material) && uvs.is_none() {
            return Err(invalid(
                "its material has a texture but it has no texture coordinates".into(),
            ));
        }

        let flip = world.determinant3() < 0.0;
        let normal_matrix = world.normal_matrix();
        let p: Vec<Vec3> = positions.iter().map(|&q| world.point(q)).collect();
        for tri in indices.chunks_exact(3) {
            // A mirroring transform turns triangles inside out; swap two
            // corners to keep them facing the way the file meant.
            let idx = if flip {
                [tri[0], tri[2], tri[1]]
            } else {
                [tri[0], tri[1], tri[2]]
            }
            .map(|i| i as usize);
            let t = Triangle {
                v0: p[idx[0]],
                v1: p[idx[1]],
                v2: p[idx[2]],
                material,
            };
            let face = t.normal();
            self.normals.push(match &normals {
                Some(n) => idx.map(|i| {
                    let m = normal_matrix.vector(n[i]);
                    let len = m.length();
                    if len > 0.0 && len.is_finite() {
                        m / len
                    } else {
                        face
                    }
                }),
                None => [face; 3],
            });
            self.any_normals |= normals.is_some();
            self.uvs.push(match &uvs {
                // glTF puts v = 0 at the top of an image, OBJ at the bottom.
                Some(uv) => idx.map(|i| [uv[i][0], 1.0 - uv[i][1]]),
                None => [[0.0; 2]; 3],
            });
            self.any_uvs |= uvs.is_some();
            self.triangles.push(t);
        }
        Ok(())
    }
}

/// The bytes of a `data:` URI, or `None` if `uri` is not one.
fn data_uri(uri: &str) -> Option<Result<Vec<u8>, String>> {
    let rest = uri.strip_prefix("data:")?;
    Some(match rest.split_once(";base64,") {
        Some((_, b64)) => base64::engine::general_purpose::STANDARD
            .decode(b64)
            .map_err(|e| format!("bad base64 in a data URI: {e}")),
        None => Err("only base64 data URIs are supported".into()),
    })
}

/// Decodes `%XX` escapes in a relative URI, as glTF allows.
fn percent_decode(uri: &str) -> PathBuf {
    let bytes = uri.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = |b: u8| (b as char).to_digit(16);
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(h), Some(l)) = (hex(bytes[i + 1]), hex(bytes[i + 2])) {
                out.push(u8::try_from(h * 16 + l).unwrap_or(b'?'));
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    PathBuf::from(String::from_utf8_lossy(&out).into_owned())
}

#[cfg(test)]
mod tests;
