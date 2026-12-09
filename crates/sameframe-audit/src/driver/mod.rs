//! Renderer drivers. One file per renderer; the rest of the system only sees
//! the [`RenderDriver`] trait.

pub mod blender;
pub mod native;

use std::path::Path;

use sameframe_core::{Pipeline, Variation};
use sameframe_image::AovSet;

use crate::error::AuditError;
use crate::plan::DriverConfig;

/// What a driver hands back for one variation.
#[derive(Debug)]
pub struct DriverOutput {
    /// Passes keyed by *canonical* pass name.
    pub aovs: AovSet,
    /// Exact command (or equivalent) used, recorded for reproduction.
    pub command: Vec<String>,
    pub wall_time_ms: u64,
}

pub trait RenderDriver {
    /// Short renderer name for manifests (`blender-cycles`, `sameframe-native`).
    fn name(&self) -> &str;
    /// Renderer version string; queried once per plan.
    fn version(&self) -> Result<String, AuditError>;
    /// The stage graph the canonical pass names belong to.
    fn pipeline(&self) -> Pipeline;
    /// Scene identity recorded in manifests.
    fn scene_ref(&self) -> sameframe_core::SceneRef;
    /// Render one variation; scratch files may go in `workdir`.
    fn render(&self, variation: &Variation, workdir: &Path) -> Result<DriverOutput, AuditError>;
}

/// Factory: plan config → boxed driver.
#[must_use]
pub fn from_config(cfg: &DriverConfig) -> Box<dyn RenderDriver> {
    match cfg {
        DriverConfig::Blender { .. } => Box::new(blender::BlenderDriver::new(cfg.clone())),
        DriverConfig::Native { .. } => Box::new(native::NativeDriver::new(cfg.clone())),
    }
}
