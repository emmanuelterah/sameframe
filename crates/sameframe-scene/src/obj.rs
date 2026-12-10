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
//! `s` (smoothing groups), `usemtl` and `mtllib`. Texture coordinates (`vt`)
//! are accepted but not yet used. `o`, `g`, `l`, `p` and comments are
//! skipped.
//!
//! From MTL: `newmtl`, `Kd` (diffuse colour) and `Ke` (emission). Other
//! statements are skipped for now; the textures and glossy materials they
//! describe arrive in later steps.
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
}

/// Diffuse grey for faces that come before any `usemtl`.
const DEFAULT_MATERIAL: &str = "(default)";

impl ObjModel {
    /// Reads an OBJ file and the material libraries it names, resolved
    /// relative to the OBJ file's folder.
    pub fn load(path: &Path) -> Result<Self, ObjError> {
        let text = std::fs::read_to_string(path).map_err(|e| ObjError::Io(path.into(), e))?;
        let dir = path.parent().unwrap_or_else(|| Path::new("."));
        Self::parse(&text, path, |name| {
            let p = dir.join(name);
            std::fs::read_to_string(&p)
                .map(|t| (p.clone(), t))
                .map_err(|e| ObjError::Io(p, e))
        })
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
        let mut uv_count = 0usize;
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
                "vt" => uv_count += 1,
                "f" => {
                    if rest.len() < 3 {
                        return Err(err(line_no, "a face needs at least three corners".into()));
                    }
                    let corners = rest
                        .iter()
                        .map(|c| corner(c, positions.len(), uv_count, normals.len(), line_no, &err))
                        .collect::<Result<Vec<_>, _>>()?;
                    let with_normals = corners.iter().filter(|c| c.normal.is_some()).count();
                    if with_normals != 0 && with_normals != corners.len() {
                        return Err(err(
                            line_no,
                            "some corners of this face have normals and some don't".into(),
                        ));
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
        Ok(Self {
            triangles,
            materials: lib.materials,
            material_names: lib.names,
            shading_normals,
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
    normal: Option<usize>,
}

#[derive(Debug, Clone, Copy)]
struct Face {
    corners: [Corner; 3],
    material: u32,
    smoothing: u32,
}

fn vec3<E>(words: &[&str], line: usize, err: &impl Fn(usize, String) -> E) -> Result<Vec3, E> {
    if words.len() < 3 {
        return Err(err(
            line,
            format!("expected three numbers, found {}", words.len()),
        ));
    }
    let n = |w: &str| {
        w.parse::<f32>()
            .ok()
            .filter(|x| x.is_finite())
            .ok_or_else(|| err(line, format!("{w:?} is not a finite number")))
    };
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
    let uv = parts.next().filter(|s| !s.is_empty());
    if let Some(t) = uv {
        resolve(t, uvs, "texture")?;
    }
    let normal = match parts.next().filter(|s| !s.is_empty()) {
        Some(n) => Some(resolve(n, normals, "normal")?),
        None => None,
    };
    if parts.next().is_some() {
        return Err(err(line, format!("{text:?} has too many '/' parts")));
    }
    Ok(Corner { position, normal })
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

/// Materials from one or more MTL files, numbered in definition order.
#[derive(Debug, Default)]
struct MaterialLibrary {
    materials: Vec<Material>,
    names: Vec<String>,
}

impl MaterialLibrary {
    fn index_of(&self, name: &str) -> Option<u32> {
        self.names
            .iter()
            .position(|n| n == name)
            .and_then(|i| u32::try_from(i).ok())
    }

    fn default_material(&mut self) -> u32 {
        if let Some(i) = self.index_of(DEFAULT_MATERIAL) {
            return i;
        }
        self.materials.push(Material::diffuse(0.8, 0.8, 0.8));
        self.names.push(DEFAULT_MATERIAL.to_owned());
        u32::try_from(self.materials.len() - 1).unwrap_or(u32::MAX)
    }

    fn parse(&mut self, text: &str, file: &Path) -> Result<(), ObjError> {
        let err = |line: usize, msg: String| ObjError::Parse {
            file: file.into(),
            line,
            msg,
        };
        let mut current: Option<usize> = None;
        for (i, raw) in text.lines().enumerate() {
            let line_no = i + 1;
            let line = raw.split('#').next().unwrap_or("").trim();
            let mut words = line.split_whitespace();
            let Some(keyword) = words.next() else {
                continue;
            };
            let rest: Vec<&str> = words.collect();
            if keyword == "newmtl" {
                let name = rest.join(" ");
                if self.index_of(&name).is_some() {
                    return Err(err(line_no, format!("material {name:?} is defined twice")));
                }
                self.materials.push(Material::diffuse(0.8, 0.8, 0.8));
                self.names.push(name);
                current = Some(self.materials.len() - 1);
                continue;
            }
            let target = |c: Option<usize>| {
                c.ok_or_else(|| err(line_no, format!("{keyword:?} comes before any newmtl")))
            };
            match keyword {
                "Kd" => {
                    let m = target(current)?;
                    self.materials[m].albedo = vec3(&rest, line_no, &err)?;
                }
                "Ke" => {
                    let m = target(current)?;
                    self.materials[m].emission = vec3(&rest, line_no, &err)?;
                }
                _ => {
                    target(current)?;
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(obj: &str, mtl: &str) -> Result<ObjModel, ObjError> {
        let mtl = mtl.to_owned();
        ObjModel::parse(obj, Path::new("test.obj"), move |name| {
            Ok((PathBuf::from(name), mtl.clone()))
        })
    }

    fn parse_ok(obj: &str) -> ObjModel {
        parse(obj, "").expect("valid OBJ")
    }

    const QUAD: &str = "v 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\n";

    #[test]
    fn a_quad_becomes_a_fan_of_two_triangles() {
        let m = parse_ok(&format!("{QUAD}f 1 2 3 4\n"));
        assert_eq!(m.triangles.len(), 2);
        assert_eq!(m.triangles[0].v2, Vec3::new(1.0, 1.0, 0.0));
        assert_eq!(m.triangles[1].v1, Vec3::new(1.0, 1.0, 0.0));
        assert!(
            m.shading_normals.is_empty(),
            "no normals and no smoothing: flat"
        );
        assert_eq!(m.material_names, ["(default)"]);
    }

    #[test]
    fn every_corner_form_and_negative_indices() {
        let obj = format!("{QUAD}vt 0 0\nvn 0 0 1\nf 1 2/1 3//1\nf -4/1/1 -3/-1/-1 -2\n");
        let err = parse(&obj, "").expect_err("the second face mixes normals");
        assert!(err.to_string().contains("test.obj:7"), "{err}");
        let m = parse_ok(&format!(
            "{QUAD}vt 0 0\nvn 0 0 1\nf -4/1/1 -3/-1/-1 -2//1\n"
        ));
        assert_eq!(m.triangles[0].v0, Vec3::new(0.0, 0.0, 0.0));
        assert_eq!(m.shading_normals[0], [Vec3::new(0.0, 0.0, 1.0); 3]);
    }

    #[test]
    fn numbers_parse_exactly() {
        let m = parse_ok("v 0.1 1e-3 -2.5\nv 1 0 0\nv 0 1 0\nf 1 2 3\n");
        assert_eq!(m.triangles[0].v0, Vec3::new(0.1, 0.001, -2.5));
    }

    #[test]
    fn smoothing_groups_share_normals_only_within_a_group() {
        // Two equal triangles meeting at a ridge along x (vertices 3 and 4),
        // sloping down on either side. In one group, the ridge normal is
        // their average: straight along y.
        let roof = "v 0 0 0\nv 1 0 0\nv 0 1 1\nv 1 1 1\nv 0 0 2\nv 1 0 2\n";
        let m = parse_ok(&format!("{roof}s 1\nf 1 4 3\nf 3 4 6\n"));
        let ridge = m.shading_normals[0][1]; // vertex 4
        assert!(
            ridge.y.abs() > 0.999_999 && ridge.x.abs() < 1e-6 && ridge.z.abs() < 1e-6,
            "{ridge:?}"
        );
        // Each face in its own group: no sharing, so face normals.
        let m = parse_ok(&format!("{roof}s 1\nf 1 4 3\ns 2\nf 3 4 6\n"));
        assert_eq!(m.shading_normals[0][1], m.triangles[0].normal());
        // Smoothing off: flat, so no per-triangle normals at all.
        let flat = parse_ok(&format!("{roof}s off\nf 1 4 3\nf 3 4 6\n"));
        assert!(flat.shading_normals.is_empty());
    }

    #[test]
    fn materials_come_from_mtl_in_definition_order() {
        let mtl = "newmtl red\nKd 0.8 0.1 0.1\nKs 1 1 1\nnewmtl lamp\nKd 0 0 0\nKe 5 5 4\n";
        let obj = format!("mtllib a.mtl\n{QUAD}usemtl lamp\nf 1 2 3\nusemtl red\nf 1 3 4\n");
        let m = parse(&obj, mtl).expect("valid");
        assert_eq!(m.material_names, ["red", "lamp"]);
        assert_eq!(m.triangles[0].material, 1);
        assert_eq!(m.triangles[1].material, 0);
        assert!(m.materials[1].is_emissive());
        assert_eq!(m.materials[0].albedo, Vec3::new(0.8, 0.1, 0.1));
    }

    #[test]
    fn mistakes_are_errors_with_a_line_number() {
        let cases = [
            (format!("{QUAD}f 1 2 9\n"), "out of range"),
            (format!("{QUAD}f 1 2\n"), "three corners"),
            (format!("{QUAD}usemtl missing\nf 1 2 3\n"), "not defined"),
            ("v 1 two 3\n".to_owned(), "not a finite number"),
            (format!("{QUAD}f 1 2 0\n"), "out of range"),
            ("bogus 1 2 3\n".to_owned(), "unknown statement"),
        ];
        for (obj, needle) in cases {
            let e = parse(&obj, "").expect_err(&obj).to_string();
            assert!(e.contains(needle) && e.contains("test.obj:"), "{e}");
        }
        let e = parse(&format!("mtllib m.mtl\n{QUAD}"), "Kd 1 1 1\n").expect_err("Kd first");
        assert!(e.to_string().contains("before any newmtl"), "{e}");
    }

    #[test]
    fn loaded_normals_do_not_depend_on_thread_count() {
        use crate::builtin::icosphere;
        use std::fmt::Write as _;
        let (p, f) = icosphere(3);
        let mut obj = String::from("s 1\n");
        for v in &p {
            let _ = writeln!(obj, "v {} {} {}", v.x, v.y, v.z);
        }
        for t in &f {
            let _ = writeln!(obj, "f {} {} {}", t[0] + 1, t[1] + 1, t[2] + 1);
        }
        let at = |threads: usize| {
            rayon::ThreadPoolBuilder::new()
                .num_threads(threads)
                .build()
                .expect("pool")
                .install(|| parse_ok(&obj))
        };
        let reference = at(1);
        for threads in [2, 8] {
            assert_eq!(at(threads), reference, "threads={threads}");
        }
    }

    #[test]
    fn the_built_in_scenes_survive_a_round_trip_through_obj() {
        use crate::builtin::{cornell_box, cornell_spheres};
        for scene in [cornell_box(), cornell_spheres()] {
            let (obj, mtl) = write_obj(&scene, "scene.mtl");
            let back = parse(&obj, &mtl).expect("our own OBJ parses");
            assert_eq!(back.triangles, scene.triangles, "{}", scene.name);
            assert_eq!(back.materials, scene.materials, "{}", scene.name);
            assert_eq!(
                back.shading_normals, scene.shading_normals,
                "{}",
                scene.name
            );
        }
    }

    #[test]
    fn into_scene_frames_the_model() {
        let s = parse_ok(&format!("{QUAD}f 1 2 3 4\n")).into_scene("quad");
        assert_eq!(s.camera.look_at, Vec3::new(0.5, 0.5, 0.0));
        assert!(s.camera.position.z > 1.0);
    }
}
