use sameframe_audit::driver::blender::BlenderDriver;
use sameframe_audit::{AuditPlan, DriverConfig, run_plan};

use crate::cli::AuditArgs;

pub(crate) fn run(a: &AuditArgs) -> anyhow::Result<()> {
    let plan = AuditPlan::load(&a.plan)?;

    if a.dry_run {
        let variations = plan.matrix.expand();
        println!(
            "plan {:?}: {} runs → {}",
            plan.name,
            variations.len(),
            plan.output_dir.join(&plan.name).display()
        );
        for v in variations {
            match &plan.renderer {
                DriverConfig::Blender { .. } => {
                    let d = BlenderDriver::new(plan.renderer.clone());
                    let prefix = plan
                        .output_dir
                        .join(&plan.name)
                        .join(v.label())
                        .join("scratch/frame_");
                    println!("  {}", d.command(&v, &prefix).join(" "));
                }
                DriverConfig::Native { .. } => println!("  native {}", v.label()),
            }
        }
        return Ok(());
    }

    let summary = run_plan(&plan, super::tool_commit())?;
    println!(
        "{} runs written to {}",
        summary.runs.len(),
        summary.plan_dir.display()
    );
    super::report::write_report(&summary.plan_dir, Some(&summary.plan_dir.join("report.md")))?;
    println!("report: {}", summary.plan_dir.join("report.md").display());
    Ok(())
}
