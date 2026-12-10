//! Wavefront OBJ and MTL import.
//!
//! The importer turns an `.obj` file, and the `.mtl` material libraries it
//! names, into triangles, materials and, where the file asks for smooth
//! shading, vertex normals. It is written so that the same file always gives
//! the same scene, bit for bit, on every platform:
//!
//! - Numbers are parsed with Rust's `str::parse::<f32>`, which rounds the
//!   decimal text correctly, so `0.1` becomes the same `f32` everywhere.
//! - Polygons with more than three corners are split into a fan of triangles
//!   from their first corner, in file order.
//! - Materials are numbered in the order the material libraries define them.
//! - Smooth normals the file doesn't provide are computed with
//!   [`smooth_vertex_normals`], which gives the same result at any thread
//!   count.
//!
//! ## What is read
//!
//! From OBJ: `v`, `vn`, `f` (with any of the `v`, `v/vt`, `v//vn` and
//! `v/vt/vn` forms, and negative indices counting back from the end),
//! `vt`, `s` (smoothing groups), `usemtl` and `mtllib`. `o`, `g`, `l`, `p`
//! and comments are skipped.
//!
//! From MTL: `newmtl`, `Kd` (diffuse colour), `Ke` (emission), `map_Kd` (a
//! colour texture, multiplied by `Kd`) and `map_d` (a cut-out mask). Image
//! paths are relative to the MTL file, and backslashes count as folder
//! separators. Texture options (`-s`, `-clamp` and so on) are refused. Other
//! statements, such as specular and bump maps, are skipped for now; glossy
//! materials arrive in a later step.
//!
//! Every face that uses a textured material must have texture coordinates;
//! the importer will not guess them.
//!
//! Shading follows the file. Faces whose corners carry normals (`vn`) use
//! them. Other faces in a smoothing group (`s 1`, `s 2`, …) get smooth
//! normals computed across that group; faces with smoothing off (`s off` or
//! `s 0`, the default) are flat.
//!
//! Anything the importer cannot interpret exactly, such as an index out of
//! range or a material that was never defined, is an error naming the file
//! and line, never a silent guess.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use thiserror::Error;

use crate::camera::Camera;
use crate::geometry::Triangle;
use crate::material::Material;
use crate::math::{Aabb, Vec3};
use crate::normals::smooth_vertex_normals;
use crate::scene::Scene;
use crate::texture::Texture;

mod mtl;
use mtl::MaterialLibrary;

#[derive(Debug, Error)]
pub enum ObjError {
    #[error("reading {0}: {1}")]
    Io(PathBuf, std::io::Error),
    #[error("{file}:{line}: {msg}")]
    Parse {
        file: PathBuf,
        line: usize,
        msg: String,
    },
    #[error("texture {0}: {1}")]
    Texture(PathBuf, sameframe_image::ImageError),
}

/// The geometry and materials of an OBJ file, before a camera is chosen.
#[derive(Debug, Clone, PartialEq)]
pub struct ObjModel {
    pub triangles: Vec<Triangle>,
    pub materials: Vec<Material>,
    /// Material names, in the same order as `materials`.
    pub material_names: Vec<String>,
    /// Empty if every face is flat; otherwise one entry per triangle.
    pub shading_normals: Vec<[Vec3; 3]>,
    /// Empty if no face has texture coordinates; otherwise one entry per
    /// triangle, zero for faces without them.
    pub uvs: Vec<[[f32; 2]; 3]>,
    /// The image files that materials' texture indices refer to.
    pub texture_files: Vec<PathBuf>,
    /// The decoded images, in the same order. [`ObjModel::parse`] leaves
    /// this empty; [`ObjModel::load`] fills it.
    pub textures: Vec<Texture>,
}

impl ObjModel {
    /// Reads an OBJ file, the material libraries it names (relative to the
    /// OBJ file's folder) and the textures they name. Textures are decoded
    /// in parallel and kept in their fixed order.
    pub fn load(path: &Path) -> Result<Self, ObjError> {
        use rayon::prelude::*;
        let text = std::fs::read_to_string(path).map_err(|e| ObjError::Io(path.into(), e))?;
        let dir = path.parent().unwrap_or_else(|| Path::new("."));
        let mut model = Self::parse(&text, path, |name| {
            let p = dir.join(name);
            std::fs::read_to_string(&p)
                .map(|t| (p.clone(), t))
                .map_err(|e| ObjError::Io(p, e))
        })?;
        model.textures = model
            .texture_files
            .par_iter()
            .map(|p| {
                sameframe_image::io::png::read_rgba8(p)
                    .map(|image| Texture {
                        source: p.display().to_string(),
                        image,
                    })
                    .map_err(|e| ObjError::Texture(p.clone(), e))
            })
            .collect::<Result<_, _>>()?;
        Ok(model)
    }

    /// Parses OBJ text. `file` is only used in error messages; `read_mtl`
    /// returns the path and text of a material library named by `mtllib`.
    pub fn parse(
        text: &str,
        file: &Path,
        mut read_mtl: impl FnMut(&str) -> Result<(PathBuf, String), ObjError>,
    ) -> Result<Self, ObjError> {
        let err = |line: usize, msg: String| ObjError::Parse {
            file: file.into(),
            line,
            msg,
        };
        let mut positions: Vec<Vec3> = Vec::new();
        let mut normals: Vec<Vec3> = Vec::new();
        let mut uvs: Vec<[f32; 2]> = Vec::new();
        let mut lib = MaterialLibrary::default();
        let mut current: Option<u32> = None;
        let mut smoothing: u32 = 0;
        let mut faces: Vec<Face> = Vec::new();

        for (i, raw) in text.lines().enumerate() {
            let line_no = i + 1;
            let line = raw.split('#').next().unwrap_or("").trim();
            let mut words = line.split_whitespace();
            let Some(keyword) = words.next() else {
                continue;
            };
            let rest: Vec<&str> = words.collect();
            match keyword {
                "v" => positions.push(vec3(&rest, line_no, &err)?),
                "vn" => normals.push(vec3(&rest, line_no, &err)?),
                "vt" => uvs.push(vec2(&rest, line_no, &err)?),
                "f" => {
                    if rest.len() < 3 {
                        return Err(err(line_no, "a face needs at least three corners".into()));
                    }
                    let corners = rest
                        .iter()
                        .map(|c| {
                            corner(c, positions.len(), uvs.len(), normals.len(), line_no, &err)
                        })
                        .collect::<Result<Vec<_>, _>>()?;
                    for (what, count) in [
                        (
                            "normals",
                            corners.iter().filter(|c| c.normal.is_some()).count(),
                        ),
                        (
                            "texture coordinates",
                            corners.iter().filter(|c| c.uv.is_some()).count(),
                        ),
                    ] {
                        if count != 0 && count != corners.len() {
                            return Err(err(
                                line_no,
                                format!("some corners of this face have {what} and some don't"),
                            ));
                        }
                    }
                    let material = match current {
                        Some(m) => m,
                        None => lib.default_material(),
                    };
                    for k in 1..corners.len() - 1 {
                        faces.push(Face {
                            corners: [corners[0], corners[k], corners[k + 1]],
                            material,
                            smoothing,
                            line: line_no,
                        });
                    }
                }
                "s" => {
                    smoothing = match rest.first().copied() {
                        Some("off") | None => 0,
                        Some(g) => g.parse().map_err(|_| {
                            err(
                                line_no,
                                format!("smoothing group {g:?} is not a number or \"off\""),
                            )
                        })?,
                    };
                }
                "usemtl" => {
                    let name = rest.join(" ");
                    current = Some(lib.index_of(&name).ok_or_else(|| {
                        err(
                            line_no,
                            format!("material {name:?} is not defined in any mtllib"),
                        )
                    })?);
                }
                "mtllib" => {
                    for name in rest {
                        let (path, text) = read_mtl(name)?;
                        lib.parse(&text, &path)?;
                    }
                }
                "o" | "g" | "l" | "p" => {}
                other => {
                    // Unrecognised statements are skipped, as OBJ readers
                    // conventionally do, but only the harmless ones we know.
                    if !matches!(
                        other,
                        "vp" | "cstype"
                            | "deg"
                            | "bmat"
                            | "step"
                            | "curv"
                            | "curv2"
                            | "surf"
                            | "parm"
                            | "trim"
                            | "hole"
                            | "scrv"
                            | "sp"
                            | "end"
                            | "con"
                            | "mg"
                            | "bevel"
                            | "c_interp"
                            | "d_interp"
                            | "lod"
                            | "shadow_obj"
                            | "trace_obj"
                            | "ctech"
                            | "stech"
                            | "usemap"
                            | "maplib"
                    ) {
                        return Err(err(line_no, format!("unknown statement {other:?}")));
                    }
                }
            }
        }

        let triangles: Vec<Triangle> = faces
            .iter()
            .map(|f| {
                let [a, b, c] = f.corners.map(|k| positions[k.position]);
                Triangle {
                    v0: a,
                    v1: b,
                    v2: c,
                    material: f.material,
                }
            })
            .collect();
        let shading_normals = shading_normals(&positions, &normals, &faces, &triangles);
        for f in &faces {
            let m = &lib.materials[f.material as usize];
            let textured = m.albedo_texture.is_some() || m.cutout_texture.is_some();
            if textured && f.corners[0].uv.is_none() {
                return Err(err(
                    f.line,
                    format!(
                        "material {:?} has a texture but this face has no texture coordinates",
                        lib.names[f.material as usize]
                    ),
                ));
            }
        }
        let face_uvs = if faces.iter().any(|f| f.corners[0].uv.is_some()) {
            faces
                .iter()
                .map(|f| f.corners.map(|c| c.uv.map_or([0.0; 2], |i| uvs[i])))
                .collect()
        } else {
            Vec::new()
        };
        Ok(Self {
            triangles,
            materials: lib.materials,
            material_names: lib.names,
            shading_normals,
            uvs: face_uvs,
            texture_files: lib.textures,
            textures: Vec::new(),
        })
    }

    /// The model as a scene, with a camera that looks at it from the front
    /// (along −z, y up) and fits its bounding box in view.
    #[must_use]
    pub fn into_scene(self, name: &str) -> Scene {
        let bounds = self
            .triangles
            .iter()
            .fold(Aabb::EMPTY, |b, t| b.union(t.bounds()));
        let centre = bounds.centroid();
        let radius = ((bounds.max - bounds.min) * 0.5).length().max(1e-3);
        // tan(22.5°), stored as data because `tan` is not reproducible.
        let tan_half_fov = 0.414_213_57_f32;
        let distance = radius / tan_half_fov * 1.1;
        self.into_scene_with_camera(
            name,
            Camera {
                position: centre + Vec3::new(0.0, 0.0, distance),
                look_at: centre,
                up: Vec3::new(0.0, 1.0, 0.0),
                tan_half_fov,
            },
        )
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

/// Writes a scene's geometry and materials as OBJ and MTL text, such that
/// [`ObjModel::parse`] reads back exactly the same triangles, materials and
/// shading normals. Numbers are written in Rust's shortest form that
/// round-trips, so no bit is lost.
///
/// Triangles whose shading normals all equal their face normal are written
/// flat (`s off`); the rest go in smoothing group 1, with positions shared
/// between triangles wherever they are bit-identical, so that the importer
/// recomputes the same vertex normals. This suits scenes built with
/// [`Scene::add_smooth_mesh`] and [`Scene::add_flat_mesh`]; it does not try
/// to preserve arbitrary hand-made normals. `mtl_file` is the name written
/// in the `mtllib` line.
#[must_use]
pub fn write_obj(scene: &Scene, mtl_file: &str) -> (String, String) {
    use std::fmt::Write as _;
    let mut mtl = String::new();
    let names: Vec<String> = (0..scene.materials.len())
        .map(|i| format!("m{i}"))
        .collect();
    for (name, m) in names.iter().zip(&scene.materials) {
        let a = m.albedo;
        let e = m.emission;
        let _ = writeln!(
            mtl,
            "newmtl {name}\nKd {} {} {}\nKe {} {} {}",
            a.x, a.y, a.z, e.x, e.y, e.z
        );
    }
    let mut obj = format!("mtllib {mtl_file}\n");
    let mut index: BTreeMap<[u32; 3], usize> = BTreeMap::new();
    let mut ids = Vec::with_capacity(scene.triangles.len());
    for t in &scene.triangles {
        ids.push([t.v0, t.v1, t.v2].map(|v| {
            let next = index.len() + 1;
            *index
                .entry(v.to_array().map(f32::to_bits))
                .or_insert_with(|| {
                    let _ = writeln!(obj, "v {} {} {}", v.x, v.y, v.z);
                    next
                })
        }));
    }
    let (mut material, mut smooth) = (None, None);
    for (i, (t, id)) in scene.triangles.iter().zip(&ids).enumerate() {
        let is_smooth = scene
            .shading_normals
            .get(i)
            .is_some_and(|n| n.iter().any(|n| *n != t.normal()));
        if smooth != Some(is_smooth) {
            obj.push_str(if is_smooth { "s 1\n" } else { "s off\n" });
            smooth = Some(is_smooth);
        }
        if material != Some(t.material) {
            let _ = writeln!(obj, "usemtl {}", names[t.material as usize]);
            material = Some(t.material);
        }
        let _ = writeln!(obj, "f {} {} {}", id[0], id[1], id[2]);
    }
    (obj, mtl)
}

#[derive(Debug, Clone, Copy)]
struct Corner {
    position: usize,
    uv: Option<usize>,
    normal: Option<usize>,
}

#[derive(Debug, Clone, Copy)]
struct Face {
    corners: [Corner; 3],
    material: u32,
    smoothing: u32,
    /// The `f` line it came from, for messages.
    line: usize,
}

fn number<E>(w: &str, line: usize, err: &impl Fn(usize, String) -> E) -> Result<f32, E> {
    w.parse::<f32>()
        .ok()
        .filter(|x| x.is_finite())
        .ok_or_else(|| err(line, format!("{w:?} is not a finite number")))
}

/// Texture coordinates: `u` and `v`; a third coordinate, if present, is
/// ignored, as only 2D textures are supported.
fn vec2<E>(words: &[&str], line: usize, err: &impl Fn(usize, String) -> E) -> Result<[f32; 2], E> {
    if words.len() < 2 {
        return Err(err(
            line,
            format!("expected two numbers, found {}", words.len()),
        ));
    }
    if let Some(w) = words.get(2) {
        number(w, line, err)?;
    }
    Ok([number(words[0], line, err)?, number(words[1], line, err)?])
}

pub(super) fn vec3<E>(
    words: &[&str],
    line: usize,
    err: &impl Fn(usize, String) -> E,
) -> Result<Vec3, E> {
    if words.len() < 3 {
        return Err(err(
            line,
            format!("expected three numbers, found {}", words.len()),
        ));
    }
    let n = |w: &str| number(w, line, err);
    Ok(Vec3::new(n(words[0])?, n(words[1])?, n(words[2])?))
}

/// One face corner (`v`, `v/vt`, `v//vn` or `v/vt/vn`) with indices checked
/// and made zero-based. Negative indices count back from the latest element.
fn corner<E>(
    text: &str,
    positions: usize,
    uvs: usize,
    normals: usize,
    line: usize,
    err: &impl Fn(usize, String) -> E,
) -> Result<Corner, E> {
    let resolve = |s: &str, count: usize, what: &str| -> Result<usize, E> {
        let i: i64 = s
            .parse()
            .map_err(|_| err(line, format!("{s:?} is not a {what} index")))?;
        let count = i64::try_from(count).unwrap_or(i64::MAX);
        let zero_based = if i > 0 { i - 1 } else { count + i };
        if i == 0 || zero_based < 0 || zero_based >= count {
            return Err(err(
                line,
                format!("{what} index {i} is out of range (1..={count})"),
            ));
        }
        usize::try_from(zero_based)
            .map_err(|_| err(line, format!("{what} index {i} is out of range")))
    };
    let mut parts = text.split('/');
    let position = resolve(parts.next().unwrap_or(""), positions, "vertex")?;
    let uv = match parts.next().filter(|s| !s.is_empty()) {
        Some(t) => Some(resolve(t, uvs, "texture")?),
        None => None,
    };
    let normal = match parts.next().filter(|s| !s.is_empty()) {
        Some(n) => Some(resolve(n, normals, "normal")?),
        None => None,
    };
    if parts.next().is_some() {
        return Err(err(line, format!("{text:?} has too many '/' parts")));
    }
    Ok(Corner {
        position,
        uv,
        normal,
    })
}

/// Normals for every triangle, or an empty list if the whole file is flat.
fn shading_normals(
    positions: &[Vec3],
    normals: &[Vec3],
    faces: &[Face],
    triangles: &[Triangle],
) -> Vec<[Vec3; 3]> {
    let any_smooth = faces
        .iter()
        .any(|f| f.smoothing != 0 || f.corners[0].normal.is_some());
    if !any_smooth {
        return Vec::new();
    }
    let mut out: Vec<[Vec3; 3]> = triangles.iter().map(|t| [t.normal(); 3]).collect();

    // Faces that bring their own normals.
    for (fi, f) in faces.iter().enumerate() {
        if f.corners[0].normal.is_some() {
            let face = triangles[fi].normal();
            out[fi] = f.corners.map(|c| {
                let n = normals[c.normal.unwrap_or_default()];
                let len = n.length();
                if len > 0.0 { n / len } else { face }
            });
        }
    }

    // Smoothing groups, in increasing group number, for faces without normals.
    let mut groups: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    for (fi, f) in faces.iter().enumerate() {
        if f.smoothing != 0 && f.corners[0].normal.is_none() {
            groups.entry(f.smoothing).or_default().push(fi);
        }
    }
    for members in groups.values() {
        // Renumber the group's vertices densely, in order of first use.
        let mut local: BTreeMap<usize, u32> = BTreeMap::new();
        let mut group_positions: Vec<Vec3> = Vec::new();
        let mut group_faces: Vec<[u32; 3]> = Vec::with_capacity(members.len());
        for &fi in members {
            group_faces.push(faces[fi].corners.map(|c| {
                *local.entry(c.position).or_insert_with(|| {
                    group_positions.push(positions[c.position]);
                    u32::try_from(group_positions.len() - 1).unwrap_or(u32::MAX)
                })
            }));
        }
        let vn = smooth_vertex_normals(&group_positions, &group_faces);
        for (&fi, gf) in members.iter().zip(&group_faces) {
            let face = triangles[fi].normal();
            out[fi] = gf.map(|i| {
                let n = vn[i as usize];
                if n == Vec3::ZERO { face } else { n }
            });
        }
    }
    out
}

#[cfg(test)]
mod tests;
