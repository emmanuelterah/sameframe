//! Driver for sameframe's own reference tracer (in-process).

use std::path::Path;

use sameframe_core::{Pipeline, SceneRef, Variation};
use sameframe_tracer_cpu::{RenderSettings, render};

use super::{DriverOutput, RenderDriver};
use crate::error::AuditError;
use crate::plan::DriverConfig;

#[derive(Debug)]
pub struct NativeDriver {
    cfg: DriverConfig,
}

impl NativeDriver {
    #[must_use]
    pub fn new(cfg: DriverConfig) -> Self {
        Self { cfg }
    }
}

impl RenderDriver for NativeDriver {
    fn name(&self) -> &str {
        "sameframe-native"
    }

    fn version(&self) -> Result<String, AuditError> {
        Ok(env!("CARGO_PKG_VERSION").to_owned())
    }

    fn pipeline(&self) -> Pipeline {
        Pipeline::native_default()
    }

    fn scene_ref(&self) -> SceneRef {
        let DriverConfig::Native { scene, .. } = &self.cfg else {
            unreachable!("native driver with non-native config")
        };
        SceneRef {
            name: scene.clone(),
            path: scene.clone(),
            sha256: None,
        }
    }

    fn render(&self, v: &Variation, _workdir: &Path) -> Result<DriverOutput, AuditError> {
        let DriverConfig::Native {
            scene,
            width,
            height,
            spp,
            max_depth,
            film,
            sampler,
        } = &self.cfg
        else {
            unreachable!("native driver with non-native config")
        };
        if !v.device.eq_ignore_ascii_case("cpu") {
            return Err(AuditError::InvalidPlan(format!(
                "native driver supports device CPU only, got {}",
                v.device
            )));
        }
        let (scene, warnings) = sameframe_scene::load::load_reporting(scene)?;
        for w in &warnings {
            eprintln!("warning: {w}");
        }
        let settings = RenderSettings {
            width: *width,
            height: *height,
            spp: *spp,
            max_depth: *max_depth,
            seed: v.seed,
            threads: v.threads as usize,
            film: *film,
            sampler: *sampler,
            ..RenderSettings::default()
        };
        let out = render(&scene, &settings);
        Ok(DriverOutput {
            aovs: out.aovs,
            command: vec![format!(
                "sameframe render --scene {} --threads {} --seed {} --film {} --sampler {}",
                scene.name,
                v.threads,
                v.seed,
                format!("{film:?}").to_lowercase(),
                format!("{sampler:?}").to_lowercase()
            )],
            wall_time_ms: out.wall_time_ms,
        })
    }
}
