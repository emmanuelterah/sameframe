//! Scene loading: built-in scenes, JSON scene files, and OBJ and glTF
//! models.
//!
//! A scene can be named in four ways:
//!
//! - `builtin:<name>`, one of the scenes in [`builtin`];
//! - a path to a `.obj` file, imported with [`crate::obj`];
//! - a path to a `.gltf` or `.glb` file, imported with [`crate::gltf`];
//! - a path to a `.json` file. The JSON either describes the whole scene
//!   (camera, triangles and materials), or names an OBJ or glTF model and
//!   supplies the camera:
//!
//!   ```json
//!   { "name": "sponza", "obj": "cache/sponza/sponza.obj",
//!     "camera": { "position": { "x": 0, "y": 1, "z": 8 },
//!                 "look_at":  { "x": 0, "y": 1, "z": 0 },
//!                 "up":       { "x": 0, "y": 1, "z": 0 },
//!                 "tan_half_fov": 0.41421357 } }
//!   ```
//!
//!   with `"gltf"` in place of `"obj"` for a glTF model. The path is
//!   resolved relative to the JSON file's folder.
//!
//! Models loaded directly get a camera that frames the whole model from the
//! front.
//!
//! Either kind of JSON file may add an `environment`, a sky and optionally
//! a sun (see [`crate::environment`]):
//!
//!   ```json
//!   "environment": {
//!     "sky": { "zenith":  { "x": 0.3, "y": 0.5, "z": 1.0 },
//!              "horizon": { "x": 1.0, "y": 1.0, "z": 1.0 },
//!              "ground":  { "x": 0.2, "y": 0.2, "z": 0.2 } },
//!     "sun": { "direction":  { "x": 0.2, "y": 1.0, "z": 0.3 },
//!              "irradiance": { "x": 8.0, "y": 7.6, "z": 7.0 } } }
//!   ```
//!
//! glTF import can leave things out or approximate them (see
//! [`crate::gltf`]); [`load_reporting`] returns what it did, one line each.

use std::path::Path;

use serde::Deserialize;
use thiserror::Error;

use crate::builtin;
use crate::camera::Camera;
use crate::environment::Environment;
use crate::gltf::{GltfError, GltfModel};
use crate::obj::{ObjError, ObjModel};
use crate::scene::Scene;

#[derive(Debug, Error)]
pub enum LoadError {
    #[error("reading {0}: {1}")]
    Io(String, std::io::Error),
    #[error("parsing {0}: {1}")]
    Json(String, serde_json::Error),
    #[error("unknown built-in scene {0:?} (available: cornell, cornell-spheres)")]
    UnknownBuiltin(String),
    #[error(transparent)]
    Obj(#[from] ObjError),
    #[error(transparent)]
    Gltf(#[from] GltfError),
    #[error("{0}: environment: {1}")]
    Environment(String, String),
    #[error("{0}: material {1}: {2}")]
    Material(String, usize, String),
    #[error("{0}: name either \"obj\" or \"gltf\", not both")]
    TwoModels(String),
}

/// A JSON scene file that names a model instead of listing triangles.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ModelSceneFile {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    obj: Option<String>,
    #[serde(default)]
    gltf: Option<String>,
    camera: Camera,
    #[serde(default)]
    environment: Option<Environment>,
}

/// Loads `builtin:<name>`, a model file, or a `.json` scene file.
pub fn load(spec: &str) -> Result<Scene, LoadError> {
    load_reporting(spec).map(|(scene, _)| scene)
}

/// Like [`load`], but also returns what the import left out or
/// approximated, one line each, for the caller to show.
pub fn load_reporting(spec: &str) -> Result<(Scene, Vec<String>), LoadError> {
    if let Some(name) = spec.strip_prefix("builtin:") {
        return match name {
            "cornell" => Ok((builtin::cornell_box(), Vec::new())),
            "cornell-spheres" => Ok((builtin::cornell_spheres(), Vec::new())),
            other => Err(LoadError::UnknownBuiltin(other.to_owned())),
        };
    }
    let p = Path::new(spec);
    let stem = p
        .file_stem()
        .map_or_else(|| "scene".to_owned(), |s| s.to_string_lossy().into_owned());
    let ext = |e: &str| p.extension().is_some_and(|x| x.eq_ignore_ascii_case(e));
    if ext("obj") {
        return Ok((ObjModel::load(p)?.into_scene(&stem), Vec::new()));
    }
    if ext("gltf") || ext("glb") {
        let mut model = GltfModel::load(p)?;
        let warnings = std::mem::take(&mut model.warnings);
        return Ok((model.into_scene(&stem), warnings));
    }
    let text = std::fs::read_to_string(p).map_err(|e| LoadError::Io(spec.to_owned(), e))?;
    let value: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| LoadError::Json(spec.to_owned(), e))?;
    if value.get("obj").is_some() || value.get("gltf").is_some() {
        let file: ModelSceneFile =
            serde_json::from_value(value).map_err(|e| LoadError::Json(spec.to_owned(), e))?;
        let dir = p.parent().unwrap_or_else(|| Path::new("."));
        let name = file.name.as_deref().unwrap_or(&stem);
        let (mut scene, warnings) = match (&file.obj, &file.gltf) {
            (Some(obj), None) => (
                ObjModel::load(&dir.join(obj))?.into_scene_with_camera(name, file.camera),
                Vec::new(),
            ),
            (None, Some(gltf)) => {
                let mut model = GltfModel::load(&dir.join(gltf))?;
                let warnings = std::mem::take(&mut model.warnings);
                (model.into_scene_with_camera(name, file.camera), warnings)
            }
            _ => return Err(LoadError::TwoModels(spec.to_owned())),
        };
        scene.environment = file.environment;
        return Ok((checked(scene, spec)?, warnings));
    }
    let scene = serde_json::from_value(value).map_err(|e| LoadError::Json(spec.to_owned(), e))?;
    Ok((checked(scene, spec)?, Vec::new()))
}

/// The scene with its materials and environment checked, and the sun's
/// direction made unit length.
fn checked(mut scene: Scene, spec: &str) -> Result<Scene, LoadError> {
    for (i, m) in scene.materials.iter().enumerate() {
        m.surface
            .check()
            .map_err(|e| LoadError::Material(spec.to_owned(), i, e))?;
    }
    if let Some(env) = scene.environment {
        scene.environment = Some(
            env.checked()
                .map_err(|e| LoadError::Environment(spec.to_owned(), e))?,
        );
    }
    Ok(scene)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::Vec3;

    /// The example in `scenes/examples/cornell-spheres/` is the built-in
    /// scene written out as OBJ, MTL and JSON; loading it must give the
    /// built-in scene back exactly, normals included.
    #[test]
    fn the_example_obj_scene_is_the_built_in_scene() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../scenes/examples/cornell-spheres/scene.json"
        );
        assert_eq!(
            load(path).expect("example loads"),
            builtin::cornell_spheres()
        );
    }

    #[test]
    fn obj_files_and_json_wrappers_load() {
        let dir = std::env::temp_dir().join(format!("sameframe-load-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("models")).expect("temp dir");
        std::fs::write(
            dir.join("models/tri.obj"),
            "mtllib tri.mtl\nv 0 0 0\nv 1 0 0\nv 0 1 0\nusemtl white\nf 1 2 3\n",
        )
        .expect("write obj");
        std::fs::write(dir.join("models/tri.mtl"), "newmtl white\nKd 0.7 0.7 0.7\n")
            .expect("write mtl");
        std::fs::write(
            dir.join("scene.json"),
            r#"{ "obj": "models/tri.obj", "camera": { "position": {"x":0,"y":0,"z":3},
                 "look_at": {"x":0,"y":0,"z":0}, "up": {"x":0,"y":1,"z":0},
                 "tan_half_fov": 0.5 } }"#,
        )
        .expect("write json");

        let direct = load(dir.join("models/tri.obj").to_str().expect("utf-8")).expect("obj");
        assert_eq!(direct.name, "tri");
        assert_eq!(direct.triangles.len(), 1);
        assert_eq!(direct.materials[0].albedo, Vec3::new(0.7, 0.7, 0.7));

        let wrapped = load(dir.join("scene.json").to_str().expect("utf-8")).expect("json");
        assert_eq!(wrapped.name, "scene");
        assert_eq!(wrapped.triangles, direct.triangles);
        assert_eq!(wrapped.camera.position, Vec3::new(0.0, 0.0, 3.0));
        assert_eq!(wrapped.environment, None);

        std::fs::write(
            dir.join("lit.json"),
            r#"{ "obj": "models/tri.obj", "camera": { "position": {"x":0,"y":0,"z":3},
                 "look_at": {"x":0,"y":0,"z":0}, "up": {"x":0,"y":1,"z":0},
                 "tan_half_fov": 0.5 },
                 "environment": { "sky": { "zenith": {"x":1,"y":1,"z":1} },
                                  "sun": { "direction": {"x":0,"y":2,"z":0},
                                           "irradiance": {"x":3,"y":3,"z":3} } } }"#,
        )
        .expect("write json");
        let lit = load(dir.join("lit.json").to_str().expect("utf-8")).expect("lit");
        let env = lit.environment.expect("environment");
        assert_eq!(env.sky.zenith, Vec3::ONE);
        assert_eq!(env.sun.expect("sun").direction, Vec3::new(0.0, 1.0, 0.0));

        std::fs::write(
            dir.join("bad.json"),
            r#"{ "obj": "models/tri.obj", "camera": { "position": {"x":0,"y":0,"z":3},
                 "look_at": {"x":0,"y":0,"z":0}, "up": {"x":0,"y":1,"z":0},
                 "tan_half_fov": 0.5 },
                 "environment": { "sun": { "direction": {"x":0,"y":0,"z":0},
                                           "irradiance": {"x":3,"y":3,"z":3} } } }"#,
        )
        .expect("write json");
        let e = load(dir.join("bad.json").to_str().expect("utf-8")).expect_err("no direction");
        assert!(e.to_string().contains("sun's direction"), "{e}");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn gltf_files_and_json_wrappers_load() {
        use base64::Engine as _;
        let dir = tempfile::tempdir().expect("temp dir");
        let bin: Vec<u8> = [0.0f32, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0]
            .iter()
            .flat_map(|x| x.to_le_bytes())
            .collect();
        let gltf = serde_json::json!({
            "asset": { "version": "2.0" },
            "scenes": [{ "nodes": [0] }],
            "nodes": [{ "mesh": 0 }],
            "meshes": [{ "primitives": [{ "attributes": { "POSITION": 0 } }] }],
            "buffers": [{ "byteLength": 36, "uri": format!(
                "data:application/octet-stream;base64,{}",
                base64::engine::general_purpose::STANDARD.encode(&bin)) }],
            "bufferViews": [{ "buffer": 0, "byteLength": 36 }],
            "accessors": [{ "bufferView": 0, "componentType": 5126, "count": 3,
                            "type": "VEC3", "min": [0, 0, 0], "max": [1, 1, 0] }]
        });
        std::fs::write(dir.path().join("tri.gltf"), gltf.to_string()).expect("write");
        let direct = load(dir.path().join("tri.gltf").to_str().expect("utf-8")).expect("gltf");
        assert_eq!(direct.name, "tri");
        assert_eq!(direct.triangles.len(), 1);

        let camera = r#""camera": { "position": {"x":0,"y":0,"z":3},
            "look_at": {"x":0,"y":0,"z":0}, "up": {"x":0,"y":1,"z":0}, "tan_half_fov": 0.5 }"#;
        std::fs::write(
            dir.path().join("scene.json"),
            format!(r#"{{ "gltf": "tri.gltf", {camera} }}"#),
        )
        .expect("write");
        let (wrapped, warnings) =
            load_reporting(dir.path().join("scene.json").to_str().expect("utf-8")).expect("json");
        assert_eq!(wrapped.triangles, direct.triangles);
        assert_eq!(wrapped.camera.position, Vec3::new(0.0, 0.0, 3.0));
        // A bare triangle with the default material: nothing to approximate.
        assert!(warnings.is_empty(), "{warnings:?}");

        std::fs::write(
            dir.path().join("both.json"),
            format!(r#"{{ "gltf": "tri.gltf", "obj": "tri.obj", {camera} }}"#),
        )
        .expect("write");
        let e = load(dir.path().join("both.json").to_str().expect("utf-8")).expect_err("both");
        assert!(e.to_string().contains("not both"), "{e}");
    }
}
