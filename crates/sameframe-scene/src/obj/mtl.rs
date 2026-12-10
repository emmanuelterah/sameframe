//! MTL material libraries.

use std::path::{Path, PathBuf};

use super::{ObjError, vec3};
use crate::material::Material;

/// Diffuse grey for faces that come before any `usemtl`.
pub(super) const DEFAULT_MATERIAL: &str = "(default)";

/// Materials from one or more MTL files, numbered in definition order, and
/// the image files they name, numbered in order of first mention.
#[derive(Debug, Default)]
pub(super) struct MaterialLibrary {
    pub(super) materials: Vec<Material>,
    pub(super) names: Vec<String>,
    pub(super) textures: Vec<PathBuf>,
}

impl MaterialLibrary {
    pub(super) fn index_of(&self, name: &str) -> Option<u32> {
        self.names
            .iter()
            .position(|n| n == name)
            .and_then(|i| u32::try_from(i).ok())
    }

    pub(super) fn default_material(&mut self) -> u32 {
        if let Some(i) = self.index_of(DEFAULT_MATERIAL) {
            return i;
        }
        self.materials.push(Material::diffuse(0.8, 0.8, 0.8));
        self.names.push(DEFAULT_MATERIAL.to_owned());
        u32::try_from(self.materials.len() - 1).unwrap_or(u32::MAX)
    }

    /// The index of an image file, adding it if this is its first mention.
    fn texture(&mut self, path: PathBuf) -> u32 {
        let i = match self.textures.iter().position(|p| *p == path) {
            Some(i) => i,
            None => {
                self.textures.push(path);
                self.textures.len() - 1
            }
        };
        u32::try_from(i).unwrap_or(u32::MAX)
    }

    /// Reads one MTL file. Image paths are resolved relative to its folder.
    pub(super) fn parse(&mut self, text: &str, file: &Path) -> Result<(), ObjError> {
        let err = |line: usize, msg: String| ObjError::Parse {
            file: file.into(),
            line,
            msg,
        };
        let dir = file.parent().unwrap_or_else(|| Path::new(""));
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
            let m = current
                .ok_or_else(|| err(line_no, format!("{keyword:?} comes before any newmtl")))?;
            match keyword {
                "Kd" => self.materials[m].albedo = vec3(&rest, line_no, &err)?,
                "Ke" => self.materials[m].emission = vec3(&rest, line_no, &err)?,
                "map_Kd" | "map_d" => {
                    let path = dir.join(image_path(&rest).map_err(|msg| err(line_no, msg))?);
                    let t = Some(self.texture(path));
                    if keyword == "map_Kd" {
                        self.materials[m].albedo_texture = t;
                    } else {
                        self.materials[m].cutout_texture = t;
                    }
                }
                // Specular, bump and other maps belong to later steps.
                _ => {}
            }
        }
        Ok(())
    }
}

/// The file named by a texture statement. Options such as `-s` or `-clamp`
/// change how the image is applied, and are refused rather than ignored.
/// Backslashes, which tools on Windows write, are read as folder separators.
fn image_path(words: &[&str]) -> Result<PathBuf, String> {
    if let Some(option) = words.iter().find(|w| w.starts_with('-')) {
        return Err(format!("texture option {option} is not supported"));
    }
    if words.is_empty() {
        return Err("a texture statement needs a file name".into());
    }
    Ok(words.join(" ").split(['\\', '/']).collect())
}
