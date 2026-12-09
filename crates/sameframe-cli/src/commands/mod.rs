//! One file per subcommand. Shared helpers live here.

pub(crate) mod audit;
pub(crate) mod bisect;
pub(crate) mod hash;
pub(crate) mod render;
pub(crate) mod report;

use sameframe_core::Pipeline;
use sameframe_hash::HashPolicy;

use crate::cli::PolicyArg;

/// Resolves a pipeline by the name recorded in a manifest.
pub(crate) fn pipeline_by_name(name: &str) -> Pipeline {
    match name {
        "blender-cycles" => Pipeline::cycles_default(),
        _ => Pipeline::native_default(),
    }
}

pub(crate) fn policy(p: PolicyArg) -> HashPolicy {
    match p {
        PolicyArg::BitExact => HashPolicy::BitExact,
        PolicyArg::Canonical => HashPolicy::Canonical,
    }
}

/// `git rev-parse HEAD` if available, recorded in manifests.
pub(crate) fn tool_commit() -> Option<String> {
    std::process::Command::new("git")
        .args(["rev-parse", "--short=12", "HEAD"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
}
