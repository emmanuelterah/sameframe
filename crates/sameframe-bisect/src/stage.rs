//! Stage-level bisection from manifests alone.

use std::collections::BTreeSet;

use sameframe_core::{PassName, Pipeline, RunManifest};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PassStatus {
    Same,
    Differs,
    OnlyInA,
    OnlyInB,
    ShapeMismatch,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PassVerdict {
    pub pass: PassName,
    pub status: PassStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StageVerdict {
    pub stage: String,
    pub passes: Vec<PassVerdict>,
    /// True if this stage diverges although all of its upstream stages agree.
    pub is_root: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BisectReport {
    pub run_a: String,
    pub run_b: String,
    pub identical: bool,
    /// The earliest stage (topological order) with a differing pass.
    pub first_divergent_stage: Option<String>,
    /// Differing passes in root stages — the places to look first.
    pub root_passes: Vec<PassName>,
    /// Differing passes explained by an upstream divergence.
    pub downstream_passes: Vec<PassName>,
    /// Passes present in a manifest but not in the pipeline definition.
    pub unstaged: Vec<PassVerdict>,
    pub stages: Vec<StageVerdict>,
}

fn verdict(a: &RunManifest, b: &RunManifest, p: &PassName) -> PassStatus {
    match (a.passes.get(p), b.passes.get(p)) {
        (Some(x), Some(y))
            if (x.width, x.height, x.channels) != (y.width, y.height, y.channels) =>
        {
            PassStatus::ShapeMismatch
        }
        (Some(x), Some(y)) if x.digest == y.digest => PassStatus::Same,
        (Some(_), Some(_)) => PassStatus::Differs,
        (Some(_), None) => PassStatus::OnlyInA,
        (None, Some(_)) => PassStatus::OnlyInB,
        (None, None) => PassStatus::Same,
    }
}

/// Compares two runs stage by stage.
#[must_use]
pub fn bisect_manifests(a: &RunManifest, b: &RunManifest, pipeline: &Pipeline) -> BisectReport {
    let mut diverged_stages: BTreeSet<String> = BTreeSet::new();
    let mut stages = Vec::new();
    let mut root_passes = Vec::new();
    let mut downstream_passes = Vec::new();
    let mut staged: BTreeSet<PassName> = BTreeSet::new();

    for st in &pipeline.stages {
        let passes: Vec<PassVerdict> = st
            .passes
            .iter()
            .filter(|p| a.passes.contains_key(*p) || b.passes.contains_key(*p))
            .map(|p| PassVerdict {
                pass: p.clone(),
                status: verdict(a, b, p),
            })
            .collect();
        staged.extend(st.passes.iter().cloned());
        let differs = passes.iter().any(|v| v.status != PassStatus::Same);
        let upstream_diverged = pipeline
            .ancestors(&st.name)
            .iter()
            .any(|s| diverged_stages.contains(s));
        let is_root = differs && !upstream_diverged;
        for v in passes.iter().filter(|v| v.status != PassStatus::Same) {
            if is_root {
                root_passes.push(v.pass.clone())
            } else {
                downstream_passes.push(v.pass.clone())
            }
        }
        if differs {
            diverged_stages.insert(st.name.clone());
        }
        stages.push(StageVerdict {
            stage: st.name.clone(),
            passes,
            is_root,
        });
    }

    let all: BTreeSet<&PassName> = a.passes.keys().chain(b.passes.keys()).collect();
    let unstaged: Vec<PassVerdict> = all
        .into_iter()
        .filter(|p| !staged.contains(*p))
        .map(|p| PassVerdict {
            pass: p.clone(),
            status: verdict(a, b, p),
        })
        .collect();

    let first = stages
        .iter()
        .find(|s| s.passes.iter().any(|v| v.status != PassStatus::Same))
        .map(|s| s.stage.clone());
    let identical = first.is_none() && unstaged.iter().all(|v| v.status == PassStatus::Same);
    BisectReport {
        run_a: a.run_id.clone(),
        run_b: b.run_id.clone(),
        identical,
        first_divergent_stage: first,
        root_passes,
        downstream_passes,
        unstaged,
        stages,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use sameframe_core::*;

    use super::*;

    fn manifest(id: &str, digests: &[(&str, u8)]) -> RunManifest {
        let passes = digests
            .iter()
            .map(|(n, d)| {
                (
                    PassName::new(n),
                    PassRecord {
                        digest: Digest([*d; 32]),
                        width: 1,
                        height: 1,
                        channels: 1,
                        file: String::new(),
                    },
                )
            })
            .collect::<BTreeMap<_, _>>();
        RunManifest {
            schema_version: 1,
            run_id: id.into(),
            renderer: RendererInfo {
                name: "t".into(),
                version: "0".into(),
                command: vec![],
            },
            scene: SceneRef {
                name: "s".into(),
                path: "s".into(),
                sha256: None,
            },
            variation: Variation {
                threads: 1,
                seed: 0,
                device: "CPU".into(),
                repeat: 0,
                extra: Default::default(),
            },
            host: HostInfo::current(),
            pipeline: "sameframe-native".into(),
            passes,
            wall_time_ms: 0,
            tool_commit: None,
        }
    }

    #[test]
    fn finds_lighting_as_root_and_beauty_as_downstream() {
        let p = Pipeline::native_default();
        let a = manifest(
            "a",
            &[
                ("depth", 1),
                ("normal", 1),
                ("albedo", 1),
                ("diffuse_indirect", 1),
                ("beauty", 1),
            ],
        );
        let b = manifest(
            "b",
            &[
                ("depth", 1),
                ("normal", 1),
                ("albedo", 1),
                ("diffuse_indirect", 2),
                ("beauty", 2),
            ],
        );
        let r = bisect_manifests(&a, &b, &p);
        assert!(!r.identical);
        assert_eq!(r.first_divergent_stage.as_deref(), Some("lighting"));
        assert_eq!(r.root_passes, vec![PassName::new("diffuse_indirect")]);
        assert_eq!(r.downstream_passes, vec![PassName::new("beauty")]);
    }

    #[test]
    fn identical_runs() {
        let p = Pipeline::native_default();
        let a = manifest("a", &[("beauty", 3)]);
        assert!(bisect_manifests(&a, &a, &p).identical);
    }
}
