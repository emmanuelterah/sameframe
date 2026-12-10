//! Blender / Cycles driver.
//!
//! Runs, per variation:
//! ```text
//! blender -b <file.blend> -t <threads> --python-exit-code 1 \
//!         --python scripts/blender/sameframe_setup.py -f <frame> -- \
//!         --cycles-device <DEVICE> --seed <S> --samples <N> --denoise <0|1> --out <dir>/frame_
//! ```
//! The setup script enables every light-path AOV, fixes the seed (and turns
//! off the animated seed), disables adaptive sampling's time limit, and writes
//! a 32-bit-float multilayer EXR. This module then maps Cycles' native pass
//! names onto canonical [`PassName`]s.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use sameframe_core::{PassName, Pipeline, SceneRef, Variation};
use sameframe_image::{AovSet, io::exr};

use super::{DriverOutput, RenderDriver};
use crate::error::AuditError;
use crate::plan::DriverConfig;

#[derive(Debug)]
pub struct BlenderDriver {
    cfg: DriverConfig,
}

impl BlenderDriver {
    #[must_use]
    pub fn new(cfg: DriverConfig) -> Self {
        Self { cfg }
    }

    fn exe(&self) -> &str {
        match &self.cfg {
            DriverConfig::Blender { executable, .. } => executable,
            DriverConfig::Native { .. } => unreachable!("blender driver with native config"),
        }
    }

    /// Builds the exact command line for a variation (also used by `--dry-run`).
    #[must_use]
    pub fn command(&self, v: &Variation, out_prefix: &Path) -> Vec<String> {
        let DriverConfig::Blender {
            executable,
            blend_file,
            frame,
            samples,
            denoise,
            setup_script,
            resolution_percentage,
        } = &self.cfg
        else {
            unreachable!("blender driver with native config")
        };
        let mut c = vec![
            executable.clone(),
            "-b".into(),
            blend_file.display().to_string(),
            "-t".into(),
            v.threads.to_string(),
            "--python-exit-code".into(),
            "1".into(),
            "--python".into(),
            setup_script.display().to_string(),
            "-f".into(),
            frame.to_string(),
            "--".into(),
            "--cycles-device".into(),
            v.device.clone(),
            "--seed".into(),
            v.seed.to_string(),
            "--samples".into(),
            samples.to_string(),
            "--denoise".into(),
            u8::from(*denoise).to_string(),
            "--out".into(),
            out_prefix.display().to_string(),
        ];
        if let Some(p) = resolution_percentage {
            c.extend(["--resolution-percentage".into(), p.to_string()]);
        }
        c
    }
}

/// Maps a Cycles multilayer-EXR group (`ViewLayer.DiffDir`) to a canonical pass.
/// Returns `None` for groups we deliberately ignore (cryptomatte, etc.).
#[must_use]
pub fn canonical_pass(group: &str, denoise: bool) -> Option<PassName> {
    let pass = group.rsplit('.').next().unwrap_or(group);
    let name = match pass {
        "Combined" if denoise => "denoised",
        "Combined" => "beauty",
        "Noisy Image" => "beauty",
        "Depth" => "depth",
        "Normal" => "normal",
        "DiffDir" => "diffuse_direct",
        "DiffInd" => "diffuse_indirect",
        "DiffCol" => "diffuse_color",
        "GlossDir" => "glossy_direct",
        "GlossInd" => "glossy_indirect",
        "GlossCol" => "glossy_color",
        "TransDir" => "transmission_direct",
        "TransCol" => "transmission_color",
        "IndexOB" => "object_index",
        "IndexMA" => "material_index",
        "TransInd" => "transmission_indirect",
        "VolumeDir" => "volume_direct",
        "VolumeInd" => "volume_indirect",
        "Emit" => "emission",
        "Env" => "environment",
        "AO" => "ambient_occlusion",
        "Debug Sample Count" => "sample_count",
        "Denoising Albedo" => "denoising_albedo",
        "Denoising Normal" => "denoising_normal",
        p if p.starts_with("Crypto") => return None,
        other => return Some(PassName::new(other)),
    };
    Some(PassName::new(name))
}

impl RenderDriver for BlenderDriver {
    fn name(&self) -> &str {
        "blender-cycles"
    }

    fn version(&self) -> Result<String, AuditError> {
        let out = Command::new(self.exe())
            .arg("--version")
            .output()
            .map_err(|source| AuditError::Spawn {
                program: self.exe().to_owned(),
                source,
            })?;
        Ok(String::from_utf8_lossy(&out.stdout)
            .lines()
            .next()
            .unwrap_or("unknown")
            .trim()
            .to_owned())
    }

    fn pipeline(&self) -> Pipeline {
        Pipeline::cycles_default()
    }

    fn scene_ref(&self) -> SceneRef {
        let DriverConfig::Blender { blend_file, .. } = &self.cfg else {
            unreachable!()
        };
        SceneRef {
            name: blend_file
                .file_stem()
                .map_or_else(|| "scene".into(), |s| s.to_string_lossy().into_owned()),
            path: blend_file.display().to_string(),
            sha256: None,
        }
    }

    fn render(&self, v: &Variation, workdir: &Path) -> Result<DriverOutput, AuditError> {
        let DriverConfig::Blender { frame, denoise, .. } = &self.cfg else {
            unreachable!()
        };
        let prefix = workdir.join("frame_");
        let cmd = self.command(v, &prefix);
        let t0 = Instant::now();
        let out = Command::new(&cmd[0])
            .args(&cmd[1..])
            .output()
            .map_err(|source| AuditError::Spawn {
                program: cmd[0].clone(),
                source,
            })?;
        let wall_time_ms = u64::try_from(t0.elapsed().as_millis()).unwrap_or(u64::MAX);
        if !out.status.success() {
            let stderr = String::from_utf8_lossy(&out.stderr);
            let tail: Vec<&str> = stderr.lines().rev().take(20).collect();
            return Err(AuditError::RendererFailed {
                status: out.status.to_string(),
                stderr_tail: tail.into_iter().rev().collect::<Vec<_>>().join("\n"),
            });
        }
        let exr_path: PathBuf = workdir.join(format!("frame_{frame:04}.exr"));
        if !exr_path.exists() {
            return Err(AuditError::MissingOutput(exr_path));
        }
        let groups = exr::read_groups(&exr_path)?;
        let mut aovs = AovSet::default();
        for (group, aov) in groups {
            if let Some(name) = canonical_pass(&group, *denoise) {
                aovs.insert(name, aov);
            }
        }
        Ok(DriverOutput {
            aovs,
            command: cmd,
            wall_time_ms,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_cycles_names() {
        assert_eq!(
            canonical_pass("ViewLayer.DiffDir", false)
                .map(|p| p.to_string())
                .as_deref(),
            Some("diffuse_direct")
        );
        assert_eq!(
            canonical_pass("ViewLayer.Combined", true)
                .map(|p| p.to_string())
                .as_deref(),
            Some("denoised")
        );
        assert_eq!(canonical_pass("ViewLayer.CryptoObject00", false), None);
    }

    #[test]
    fn command_is_reproducible() {
        let d = BlenderDriver::new(DriverConfig::Blender {
            executable: "blender".into(),
            blend_file: "x.blend".into(),
            frame: 1,
            samples: 16,
            denoise: false,
            setup_script: "s.py".into(),
            resolution_percentage: None,
        });
        let v = Variation {
            threads: 4,
            seed: 7,
            device: "CPU".into(),
            repeat: 0,
            extra: Default::default(),
        };
        let c = d.command(&v, Path::new("out/frame_"));
        assert_eq!(c[..5], ["blender", "-b", "x.blend", "-t", "4"]);
        assert!(c.windows(2).any(|w| w[0] == "--seed" && w[1] == "7"));
    }
}
