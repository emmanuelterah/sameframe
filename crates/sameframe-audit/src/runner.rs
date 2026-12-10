//! Executes an [`AuditPlan`]: for each variation, render → hash → persist.

use std::collections::BTreeMap;
use std::path::PathBuf;

use sameframe_core::{PassRecord, RendererInfo, RunManifest};
use serde::{Deserialize, Serialize};
use tracing::info;

use crate::driver::{self, RenderDriver};
use crate::error::AuditError;
use crate::plan::AuditPlan;
use crate::store::{RunDir, SUMMARY};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditSummary {
    pub plan: String,
    pub renderer: String,
    pub renderer_version: String,
    pub pipeline: String,
    pub runs: Vec<String>,
    pub plan_dir: PathBuf,
}

/// Runs every variation in `plan`. `tool_commit` is recorded in manifests.
pub fn run_plan(plan: &AuditPlan, tool_commit: Option<String>) -> Result<AuditSummary, AuditError> {
    plan.validate()?;
    let driver = driver::from_config(&plan.renderer);
    run_with_driver(plan, driver.as_ref(), tool_commit)
}

pub fn run_with_driver(
    plan: &AuditPlan,
    driver: &dyn RenderDriver,
    tool_commit: Option<String>,
) -> Result<AuditSummary, AuditError> {
    let plan_dir = plan.output_dir.join(&plan.name);
    std::fs::create_dir_all(&plan_dir).map_err(AuditError::io(&plan_dir))?;
    let plan_copy = plan_dir.join("plan.toml");
    let plan_text =
        toml::to_string_pretty(plan).map_err(|e| AuditError::InvalidPlan(e.to_string()))?;
    std::fs::write(&plan_copy, plan_text).map_err(AuditError::io(&plan_copy))?;

    let version = driver.version()?;
    let pipeline = driver.pipeline();
    // Once per plan: the scene file does not change between variations, and
    // reading a large .blend for every run would be wasted time.
    let mut scene = driver.scene_ref();
    if scene.sha256.is_none() {
        scene.sha256 = crate::host::file_sha256(std::path::Path::new(&scene.path));
    }
    let host = crate::host::current();
    let variations = plan.matrix.expand();
    let mut labels = Vec::with_capacity(variations.len());

    for (i, v) in variations.iter().enumerate() {
        let label = v.label();
        info!(run = %label, progress = format!("{}/{}", i + 1, variations.len()), "rendering");
        let dir = RunDir(plan_dir.join(&label));
        dir.create()?;
        let out = driver.render(v, &dir.scratch())?;

        let mut passes = BTreeMap::new();
        let mut tiles = BTreeMap::new();
        for (name, aov) in out.aovs.iter() {
            let file = dir.write_pass(name, aov)?;
            passes.insert(
                name.clone(),
                PassRecord {
                    digest: aov.digest(plan.hash_policy),
                    width: aov.width,
                    height: aov.height,
                    channels: aov.channels,
                    file,
                },
            );
            tiles.insert(
                name.clone(),
                aov.tile_digests(plan.tile_size, plan.hash_policy),
            );
        }
        let manifest = RunManifest {
            schema_version: RunManifest::SCHEMA_VERSION,
            run_id: format!("{}/{}", plan.name, label),
            renderer: RendererInfo {
                name: driver.name().to_owned(),
                version: version.clone(),
                command: out.command,
            },
            scene: scene.clone(),
            variation: v.clone(),
            host: host.clone(),
            pipeline: pipeline.name.clone(),
            passes,
            wall_time_ms: out.wall_time_ms,
            tool_commit: tool_commit.clone(),
        };
        dir.write_manifest(&manifest)?;
        dir.write_tiles(&tiles)?;
        labels.push(label);
    }

    let summary = AuditSummary {
        plan: plan.name.clone(),
        renderer: driver.name().to_owned(),
        renderer_version: version,
        pipeline: pipeline.name,
        runs: labels,
        plan_dir: plan_dir.clone(),
    };
    let p = plan_dir.join(SUMMARY);
    std::fs::write(
        &p,
        serde_json::to_string_pretty(&summary).map_err(sameframe_core::CoreError::from)?,
    )
    .map_err(AuditError::io(&p))?;
    Ok(summary)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::{DriverConfig, Matrix};
    use crate::store::list_runs;

    #[test]
    fn native_plan_end_to_end() {
        let tmp = tempfile::tempdir().expect("tmp");
        let plan = AuditPlan {
            name: "e2e".into(),
            output_dir: tmp.path().to_owned(),
            tile_size: 8,
            hash_policy: Default::default(),
            renderer: DriverConfig::Native {
                scene: "builtin:cornell".into(),
                width: 16,
                height: 16,
                spp: 2,
                max_depth: 3,
                film: Default::default(),
                sampler: Default::default(),
            },
            matrix: Matrix {
                threads: vec![1, 3],
                seeds: vec![0],
                devices: vec!["CPU".into()],
                repeats: 2,
            },
        };
        let s = run_plan(&plan, None).expect("run");
        assert_eq!(s.runs.len(), 4);
        let runs = list_runs(&s.plan_dir).expect("list");
        assert_eq!(runs.len(), 4);
        let manifests: Vec<_> = runs
            .iter()
            .map(|r| r.read_manifest().expect("manifest"))
            .collect();
        let beauty = |m: &RunManifest| m.passes[&"beauty".into()].digest;
        assert!(
            manifests.iter().all(|m| beauty(m) == beauty(&manifests[0])),
            "reproducible mode must agree"
        );
        let px = runs[0]
            .read_pass(&manifests[0], &"beauty".into())
            .expect("read")
            .expect("present");
        assert_eq!(px.digest(Default::default()), beauty(&manifests[0]));
    }
}
