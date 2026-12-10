//! Audit plans: *what* to render under *which* variations.
//!
//! ```toml
//! name = "cycles-threads-001"
//! output_dir = "runs"
//! tile_size = 32
//!
//! [renderer]
//! kind = "blender"
//! executable = "blender"
//! blend_file = "scenes/cache/classroom/classroom.blend"
//! frame = 1
//! samples = 64
//! denoise = false
//!
//! [matrix]
//! threads = [1, 2, 4, 8, 16]
//! seeds = [0]
//! devices = ["CPU"]
//! repeats = 3
//! ```

use std::path::{Path, PathBuf};

use sameframe_core::Variation;
use sameframe_hash::HashPolicy;
use sameframe_tracer_cpu::{FilmMode, SamplerKind};
use serde::{Deserialize, Serialize};

use crate::error::AuditError;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditPlan {
    pub name: String,
    #[serde(default = "default_output_dir")]
    pub output_dir: PathBuf,
    #[serde(default = "default_tile")]
    pub tile_size: u32,
    #[serde(default)]
    pub hash_policy: HashPolicy,
    pub renderer: DriverConfig,
    pub matrix: Matrix,
}

fn default_output_dir() -> PathBuf {
    PathBuf::from("runs")
}
const fn default_tile() -> u32 {
    32
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DriverConfig {
    /// Blender / Cycles via the command line. See `driver::blender`.
    Blender {
        #[serde(default = "default_blender")]
        executable: String,
        blend_file: PathBuf,
        #[serde(default = "one")]
        frame: u32,
        #[serde(default = "default_samples")]
        samples: u32,
        #[serde(default)]
        denoise: bool,
        /// Path to `scripts/blender/sameframe_setup.py`.
        #[serde(default = "default_setup_script")]
        setup_script: PathBuf,
        /// Optional resolution override (percentage of the file's resolution).
        #[serde(default)]
        resolution_percentage: Option<u32>,
    },
    /// sameframe's own reference tracer.
    Native {
        #[serde(default = "default_native_scene")]
        scene: String,
        width: u32,
        height: u32,
        spp: u32,
        #[serde(default = "default_depth")]
        max_depth: u32,
        #[serde(default)]
        film: FilmMode,
        #[serde(default)]
        sampler: SamplerKind,
    },
}

fn default_blender() -> String {
    "blender".into()
}
const fn one() -> u32 {
    1
}
const fn default_samples() -> u32 {
    64
}
fn default_setup_script() -> PathBuf {
    PathBuf::from("scripts/blender/sameframe_setup.py")
}
fn default_native_scene() -> String {
    "builtin:cornell".into()
}
const fn default_depth() -> u32 {
    6
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Matrix {
    #[serde(default = "default_threads")]
    pub threads: Vec<u32>,
    #[serde(default = "default_seeds")]
    pub seeds: Vec<u64>,
    #[serde(default = "default_devices")]
    pub devices: Vec<String>,
    #[serde(default = "default_repeats")]
    pub repeats: u32,
}

fn default_threads() -> Vec<u32> {
    vec![0]
}
fn default_seeds() -> Vec<u64> {
    vec![0]
}
fn default_devices() -> Vec<String> {
    vec!["CPU".into()]
}
const fn default_repeats() -> u32 {
    2
}

impl Matrix {
    /// Cartesian product in a fixed nesting order: device → threads → seed → repeat.
    #[must_use]
    pub fn expand(&self) -> Vec<Variation> {
        let mut out = Vec::new();
        for device in &self.devices {
            for &threads in &self.threads {
                for &seed in &self.seeds {
                    for repeat in 0..self.repeats {
                        out.push(Variation {
                            threads,
                            seed,
                            device: device.clone(),
                            repeat,
                            extra: Default::default(),
                        });
                    }
                }
            }
        }
        out
    }
}

impl AuditPlan {
    pub fn load(path: &Path) -> Result<Self, AuditError> {
        let text = std::fs::read_to_string(path).map_err(|source| AuditError::PlanIo {
            path: path.to_owned(),
            source,
        })?;
        let plan: Self = toml::from_str(&text).map_err(|source| AuditError::PlanParse {
            path: path.to_owned(),
            source,
        })?;
        plan.validate()?;
        Ok(plan)
    }

    pub fn validate(&self) -> Result<(), AuditError> {
        if self.name.trim().is_empty() || self.name.contains(['/', '\\']) {
            return Err(AuditError::InvalidPlan(
                "`name` must be a non-empty single path component".into(),
            ));
        }
        if self.matrix.repeats == 0 {
            return Err(AuditError::InvalidPlan(
                "`matrix.repeats` must be ≥ 1 (≥ 2 to detect run-to-run divergence)".into(),
            ));
        }
        if self.matrix.threads.is_empty()
            || self.matrix.seeds.is_empty()
            || self.matrix.devices.is_empty()
        {
            return Err(AuditError::InvalidPlan(
                "matrix axes must not be empty".into(),
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_example_and_expands() {
        let plan: AuditPlan = toml::from_str(
            r#"
            name = "t"
            [renderer]
            kind = "native"
            width = 8
            height = 8
            spp = 1
            [matrix]
            threads = [1, 4]
            repeats = 3
            "#,
        )
        .expect("parse");
        plan.validate().expect("valid");
        let v = plan.matrix.expand();
        assert_eq!(v.len(), 6);
        assert_eq!(v[0].label(), "cpu-t1-s0-r0");
        assert_eq!(v[5].label(), "cpu-t4-s0-r2");
    }
}
