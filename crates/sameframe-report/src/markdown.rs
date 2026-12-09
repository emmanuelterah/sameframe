//! Markdown renderers. Output is deterministic (sorted keys) so reports diff cleanly in git.

use std::fmt::Write as _;

use sameframe_bisect::{BisectReport, PassClasses, PassDiffLine};
use sameframe_core::RunManifest;

/// Hash matrix: one row per run, one column per pass, cells are class letters.
#[must_use]
pub fn hash_matrix(runs: &[RunManifest], classes: &[PassClasses]) -> String {
    let mut s = String::new();
    let _ = write!(s, "| run | host | ms |");
    for c in classes {
        let _ = write!(s, " {} |", c.pass);
    }
    s.push('\n');
    s.push_str("|---|---|---:|");
    for _ in classes {
        s.push_str(":-:|");
    }
    s.push('\n');
    for m in runs {
        let _ = write!(
            s,
            "| `{}` | {}-{} | {} |",
            m.variation.label(),
            m.host.os,
            m.host.arch,
            m.wall_time_ms
        );
        for c in classes {
            let cell = c.class_of.get(&m.run_id).map_or("–", String::as_str);
            let _ = write!(s, " {cell} |");
        }
        s.push('\n');
    }
    s.push_str("\n### Per-pass summary\n\n| pass | classes | divergence rate | run-to-run nondeterministic | explained by |\n|---|--:|--:|:-:|---|\n");
    for c in classes {
        let axes: Vec<&str> = c
            .axes
            .iter()
            .filter(|a| a.determines_class)
            .map(|a| a.axis.as_str())
            .collect();
        let _ = writeln!(
            s,
            "| {} | {} | {:.1}% | {} | {} |",
            c.pass,
            c.n_classes,
            c.divergence_rate * 100.0,
            if c.nondeterministic_repeats {
                "**yes**"
            } else {
                "no"
            },
            if c.n_classes <= 1 {
                "—".to_owned()
            } else if axes.is_empty() {
                "none (mixed)".to_owned()
            } else {
                axes.join(", ")
            }
        );
    }
    if let Some(cmd) = runs.first().map(|m| m.renderer.command.join(" ")) {
        let _ = write!(
            s,
            "\nReproduce a row (first run shown):\n\n```sh\n{cmd}\n```\n"
        );
    }
    s
}

/// Human-readable bisect summary.
#[must_use]
pub fn bisect_summary(r: &BisectReport, pixel_lines: &[PassDiffLine]) -> String {
    let mut s = format!("## bisect `{}` ↔ `{}`\n\n", r.run_a, r.run_b);
    if r.identical {
        s.push_str("**Identical**: every pass matches.\n");
        return s;
    }
    let _ = writeln!(
        s,
        "**First divergent stage:** `{}`\n",
        r.first_divergent_stage
            .as_deref()
            .unwrap_or("(unstaged pass)")
    );
    let list = |v: &[sameframe_core::PassName]| {
        v.iter()
            .map(|p| format!("`{p}`"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let _ = writeln!(s, "- root passes: {}", list(&r.root_passes));
    let _ = writeln!(
        s,
        "- downstream (expected fallout): {}\n",
        list(&r.downstream_passes)
    );
    s.push_str("| stage | root? | pass | status |\n|---|:-:|---|---|\n");
    for st in &r.stages {
        for p in &st.passes {
            let _ = writeln!(
                s,
                "| {} | {} | {} | {:?} |",
                st.stage,
                if st.is_root { "●" } else { "" },
                p.pass,
                p.status
            );
        }
    }
    if !pixel_lines.is_empty() {
        s.push_str("\n| pass | differing px | % px | max ULP | max abs | bbox |\n|---|--:|--:|--:|--:|---|\n");
        for l in pixel_lines {
            let d = &l.diff;
            let _ = writeln!(
                s,
                "| {} | {} | {:.3}% | {} | {:.3e} | {:?} |",
                l.pass,
                d.differing_pixels,
                d.fraction_pixels * 100.0,
                d.max_ulp,
                d.max_abs,
                d.bbox
            );
        }
    }
    s
}
