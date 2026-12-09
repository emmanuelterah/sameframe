//! `manifest.json`: the durable record of one render run.
//!
//! Every number in the final report must trace back to a manifest, and every
//! manifest records enough to reproduce the run (scene, renderer version,
//! variation, host). Schema changes bump [`RunManifest::SCHEMA_VERSION`].

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::digest::Digest;
use crate::error::CoreError;
use crate::pass::PassName;
use crate::variation::Variation;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RendererInfo {
    pub name: String,
    pub version: String,
    /// Exact command line used, so a table row can be re-run by copy-paste.
    #[serde(default)]
    pub command: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostInfo {
    pub os: String,
    pub arch: String,
    #[serde(default)]
    pub cpu: Option<String>,
    #[serde(default)]
    pub gpu: Option<String>,
    #[serde(default)]
    pub gpu_driver: Option<String>,
}

impl HostInfo {
    /// Best-effort description of the current machine.
    #[must_use]
    pub fn current() -> Self {
        Self {
            os: std::env::consts::OS.to_owned(),
            arch: std::env::consts::ARCH.to_owned(),
            cpu: None,
            gpu: None,
            gpu_driver: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SceneRef {
    pub name: String,
    pub path: String,
    /// Content hash of the scene file, so "same scene" is a checked claim.
    #[serde(default)]
    pub sha256: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PassRecord {
    /// Canonical digest of the pass pixels (see `sameframe-hash`).
    pub digest: Digest,
    pub width: u32,
    pub height: u32,
    pub channels: u32,
    /// Relative path of the stored pixels inside the run directory.
    pub file: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RunManifest {
    pub schema_version: u32,
    pub run_id: String,
    pub renderer: RendererInfo,
    pub scene: SceneRef,
    pub variation: Variation,
    pub host: HostInfo,
    /// Name of the [`crate::Pipeline`] the passes belong to.
    pub pipeline: String,
    pub passes: BTreeMap<PassName, PassRecord>,
    pub wall_time_ms: u64,
    /// Git SHA of the sameframe build that produced the run.
    #[serde(default)]
    pub tool_commit: Option<String>,
}

impl RunManifest {
    pub const SCHEMA_VERSION: u32 = 1;

    pub fn to_json(&self) -> Result<String, CoreError> {
        Ok(serde_json::to_string_pretty(self)?)
    }

    pub fn from_json(s: &str) -> Result<Self, CoreError> {
        Ok(serde_json::from_str(s)?)
    }
}
