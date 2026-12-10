//! Scene loading. JSON today; glTF/OBJ importers belong here as sibling modules.

use std::path::Path;

use thiserror::Error;

use crate::builtin;
use crate::scene::Scene;

#[derive(Debug, Error)]
pub enum LoadError {
    #[error("reading {0}: {1}")]
    Io(String, std::io::Error),
    #[error("parsing {0}: {1}")]
    Json(String, serde_json::Error),
    #[error("unknown built-in scene {0:?} (available: cornell, cornell-spheres)")]
    UnknownBuiltin(String),
}

/// `builtin:cornell` or a path to a `.json` scene.
pub fn load(spec: &str) -> Result<Scene, LoadError> {
    if let Some(name) = spec.strip_prefix("builtin:") {
        return match name {
            "cornell" => Ok(builtin::cornell_box()),
            "cornell-spheres" => Ok(builtin::cornell_spheres()),
            other => Err(LoadError::UnknownBuiltin(other.to_owned())),
        };
    }
    let p = Path::new(spec);
    let text = std::fs::read_to_string(p).map_err(|e| LoadError::Io(spec.to_owned(), e))?;
    serde_json::from_str(&text).map_err(|e| LoadError::Json(spec.to_owned(), e))
}
