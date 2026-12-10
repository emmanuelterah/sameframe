//! The ordered stage graph of a renderer.
//!
//! The bisector's core question is "which stage *first* diverged?". That
//! only has an answer if we know which passes are upstream of which. A
//! [`Pipeline`] is a topologically ordered list of [`Stage`]s; each stage
//! owns a set of passes and lists the stages it reads from.
//!
//! The ordering encodes causality: if `normal` differs, every lighting pass
//! after it is *expected* to differ too, so it is not reported as a separate
//! root cause.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::error::CoreError;
use crate::pass::{PassName, well_known as wk};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stage {
    pub name: String,
    pub passes: Vec<PassName>,
    #[serde(default)]
    pub depends_on: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pipeline {
    pub name: String,
    /// Topologically ordered: a stage only depends on stages before it.
    pub stages: Vec<Stage>,
}

impl Pipeline {
    /// Validates ordering and pass uniqueness.
    pub fn validate(&self) -> Result<(), CoreError> {
        let mut seen_stages = BTreeSet::new();
        let mut seen_passes = BTreeSet::new();
        for stage in &self.stages {
            for dep in &stage.depends_on {
                if !seen_stages.contains(dep.as_str()) {
                    return Err(CoreError::UnknownStage(dep.clone()));
                }
            }
            for p in &stage.passes {
                if !seen_passes.insert(p.clone()) {
                    return Err(CoreError::DuplicatePass(p.to_string()));
                }
            }
            seen_stages.insert(stage.name.as_str());
        }
        Ok(())
    }

    /// The stage that owns `pass`, if any.
    #[must_use]
    pub fn stage_of(&self, pass: &PassName) -> Option<&Stage> {
        self.stages.iter().find(|s| s.passes.contains(pass))
    }

    /// Index of a stage in topological order.
    #[must_use]
    pub fn stage_index(&self, stage: &str) -> Option<usize> {
        self.stages.iter().position(|s| s.name == stage)
    }

    /// All stages transitively upstream of `stage` (exclusive).
    #[must_use]
    pub fn ancestors(&self, stage: &str) -> BTreeSet<String> {
        let by_name: BTreeMap<&str, &Stage> =
            self.stages.iter().map(|s| (s.name.as_str(), s)).collect();
        let mut out = BTreeSet::new();
        let mut stack: Vec<&str> = by_name
            .get(stage)
            .map(|s| s.depends_on.iter().map(String::as_str).collect())
            .unwrap_or_default();
        while let Some(n) = stack.pop() {
            if out.insert(n.to_owned()) {
                if let Some(s) = by_name.get(n) {
                    stack.extend(s.depends_on.iter().map(String::as_str));
                }
            }
        }
        out
    }

    /// Stages for sameframe's own reference tracer.
    #[must_use]
    pub fn native_default() -> Self {
        let p = |n: &str| PassName::new(n);
        Self {
            name: "sameframe-native".into(),
            stages: vec![
                Stage {
                    name: "primary".into(),
                    passes: vec![p(wk::DEPTH), p(wk::NORMAL), p(wk::ALBEDO)],
                    depends_on: vec![],
                },
                Stage {
                    name: "lighting".into(),
                    passes: vec![
                        p(wk::DIFFUSE_DIRECT),
                        p(wk::DIFFUSE_INDIRECT),
                        p(wk::GLOSSY_DIRECT),
                        p(wk::GLOSSY_INDIRECT),
                        p(wk::TRANSMISSION_DIRECT),
                        p(wk::TRANSMISSION_INDIRECT),
                        p(wk::EMISSION),
                        p(wk::ENVIRONMENT),
                    ],
                    depends_on: vec!["primary".into()],
                },
                Stage {
                    name: "film".into(),
                    passes: vec![p(wk::BEAUTY)],
                    depends_on: vec!["lighting".into()],
                },
            ],
        }
    }

    /// Stages for Blender Cycles AOVs as exported by
    /// `scripts/blender/sameframe_setup.py`. Mirrors Cycles' kernel order:
    /// camera/intersection → surface data → light transport → film → denoise.
    #[must_use]
    pub fn cycles_default() -> Self {
        let p = |n: &str| PassName::new(n);
        Self {
            name: "blender-cycles".into(),
            stages: vec![
                Stage {
                    name: "primary".into(),
                    passes: vec![
                        p(wk::DEPTH),
                        p(wk::NORMAL),
                        p("object_index"),
                        p("diffuse_color"),
                        p("glossy_color"),
                        p("transmission_color"),
                    ],
                    depends_on: vec![],
                },
                Stage {
                    name: "direct".into(),
                    passes: vec![
                        p(wk::DIFFUSE_DIRECT),
                        p(wk::GLOSSY_DIRECT),
                        p(wk::TRANSMISSION_DIRECT),
                        p(wk::EMISSION),
                        p(wk::ENVIRONMENT),
                        p("ambient_occlusion"),
                    ],
                    depends_on: vec!["primary".into()],
                },
                Stage {
                    name: "indirect".into(),
                    passes: vec![
                        p(wk::DIFFUSE_INDIRECT),
                        p(wk::GLOSSY_INDIRECT),
                        p(wk::TRANSMISSION_INDIRECT),
                    ],
                    depends_on: vec!["direct".into()],
                },
                Stage {
                    name: "film".into(),
                    passes: vec![p(wk::BEAUTY), p(wk::SAMPLE_COUNT)],
                    depends_on: vec!["indirect".into()],
                },
                Stage {
                    name: "denoise".into(),
                    passes: vec![p(wk::DENOISED)],
                    depends_on: vec!["film".into()],
                },
            ],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn built_ins_are_valid() {
        Pipeline::native_default().validate().expect("native valid");
        Pipeline::cycles_default().validate().expect("cycles valid");
    }

    #[test]
    fn ancestors_are_transitive() {
        let p = Pipeline::cycles_default();
        let a = p.ancestors("film");
        assert!(a.contains("primary") && a.contains("direct") && a.contains("indirect"));
        assert!(!a.contains("denoise"));
    }

    #[test]
    fn rejects_forward_reference() {
        let p = Pipeline {
            name: "bad".into(),
            stages: vec![Stage {
                name: "a".into(),
                passes: vec![],
                depends_on: vec!["b".into()],
            }],
        };
        assert!(p.validate().is_err());
    }
}
