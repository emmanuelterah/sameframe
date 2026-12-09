use anyhow::Context;
use sameframe_audit::store::RunDir;
use sameframe_bisect::{PassDiffLine, bisect_manifests, pixel_diff, tile_mask};
use sameframe_core::PassName;
use sameframe_hash::HashPolicy;
use sameframe_image::io::ppm;
use sameframe_report::{markdown, mosaic};

use crate::cli::BisectArgs;

pub(crate) fn run(a: &BisectArgs) -> anyhow::Result<()> {
    let (da, db) = (RunDir(a.run_a.clone()), RunDir(a.run_b.clone()));
    let (ma, mb) = (
        da.read_manifest().context("run A")?,
        db.read_manifest().context("run B")?,
    );
    let pipeline = super::pipeline_by_name(&ma.pipeline);
    let report = bisect_manifests(&ma, &mb, &pipeline);

    let mut lines = Vec::new();
    if a.pixels {
        for pass in &report.root_passes {
            if let (Some(x), Some(y)) = (da.read_pass(&ma, pass)?, db.read_pass(&mb, pass)?) {
                if let Some(diff) = pixel_diff(&x, &y, HashPolicy::Canonical) {
                    lines.push(PassDiffLine {
                        pass: pass.clone(),
                        diff,
                    });
                }
            }
        }
    }

    if a.json {
        let v = serde_json::json!({ "report": report, "pixels": lines });
        println!("{}", serde_json::to_string_pretty(&v)?);
    } else {
        print!("{}", markdown::bisect_summary(&report, &lines));
        if let (Ok(ta), Ok(tb)) = (da.read_tiles(), db.read_tiles()) {
            for pass in &report.root_passes {
                if let (Some(x), Some(y)) = (ta.get(pass), tb.get(pass)) {
                    if let Some(mask) = tile_mask(x, y) {
                        println!(
                            "\ntile mask for `{pass}` (# = differs, {}px tiles):\n```\n{mask}\n```",
                            x.tile_size
                        );
                    }
                }
            }
        }
    }

    if let Some(p) = &a.mosaic_pass {
        let pass = PassName::new(p);
        let x = da
            .read_pass(&ma, &pass)?
            .with_context(|| format!("pass {pass} missing in A"))?;
        let y = db
            .read_pass(&mb, &pass)?
            .with_context(|| format!("pass {pass} missing in B"))?;
        let (w, h, rgb) =
            mosaic::diff_mosaic(&x, &y, HashPolicy::Canonical).context("pass shapes differ")?;
        ppm::write_rgb8(&a.mosaic_out, w, h, &rgb)?;
        eprintln!("mosaic written to {}", a.mosaic_out.display());
    }
    Ok(())
}
