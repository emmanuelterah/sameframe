use std::path::Path;

use sameframe_audit::store::list_runs;
use sameframe_bisect::classify;
use sameframe_report::markdown;

use crate::cli::ReportArgs;

pub(crate) fn run(a: &ReportArgs) -> anyhow::Result<()> {
    write_report(&a.plan_dir, a.out.as_deref())
}

pub(crate) fn write_report(plan_dir: &Path, out: Option<&Path>) -> anyhow::Result<()> {
    let runs = list_runs(plan_dir)?;
    let manifests = runs
        .iter()
        .map(|r| r.read_manifest())
        .collect::<Result<Vec<_>, _>>()?;
    let classes = classify(&manifests);
    let mut md = format!("# Audit report: `{}`\n\n", plan_dir.display());
    if let Some(m) = manifests.first() {
        md.push_str(&format!(
            "renderer **{} {}** · scene `{}` · pipeline `{}` · sameframe `{}`\n\n",
            m.renderer.name,
            m.renderer.version,
            m.scene.name,
            m.pipeline,
            m.tool_commit.as_deref().unwrap_or("unknown")
        ));
    }
    md.push_str("Cells are equivalence classes: runs sharing a letter produced bit-identical pixels for that pass.\n\n");
    md.push_str(&markdown::hash_matrix(&manifests, &classes));
    match out {
        Some(p) => std::fs::write(p, md)?,
        None => print!("{md}"),
    }
    Ok(())
}
