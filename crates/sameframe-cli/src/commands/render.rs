use anyhow::Context;
use sameframe_hash::HashPolicy;
use sameframe_image::io::pfm;
use sameframe_tracer_cpu::{FilmMode, RenderSettings, SamplerKind, render};

use crate::cli::{FilmArg, RenderArgs, SamplerArg};

pub(crate) fn run(a: &RenderArgs) -> anyhow::Result<()> {
    let (scene, warnings) = sameframe_scene::load::load_reporting(&a.scene)?;
    for w in &warnings {
        eprintln!("warning: {w}");
    }
    let settings = RenderSettings {
        width: a.width,
        height: a.height,
        spp: a.spp,
        max_depth: a.max_depth,
        seed: a.seed,
        threads: a.threads,
        film: match a.film {
            FilmArg::Reproducible => FilmMode::Reproducible,
            FilmArg::Fast => FilmMode::Fast,
        },
        sampler: match a.sampler {
            SamplerArg::Independent => SamplerKind::Independent,
            SamplerArg::Sobol => SamplerKind::Sobol,
        },
        ..RenderSettings::default()
    };
    let out = render(&scene, &settings);

    if let Some(dir) = &a.out {
        std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
        for (name, aov) in out.aovs.iter() {
            pfm::write(&dir.join(format!("{name}.pfm")), aov)?;
        }
    }

    let digests: Vec<(String, String)> = out
        .aovs
        .iter()
        .map(|(n, a)| (n.to_string(), a.digest(HashPolicy::Canonical).to_hex()))
        .collect();
    if a.json {
        let obj: serde_json::Map<String, serde_json::Value> = digests
            .into_iter()
            .map(|(k, v)| (k, serde_json::Value::String(v)))
            .collect();
        println!("{}", serde_json::to_string_pretty(&obj)?);
    } else {
        println!(
            "rendered {} in {} ms (threads={}, film={:?})",
            scene.name, out.wall_time_ms, a.threads, settings.film
        );
        for (n, d) in digests {
            println!("  {n:<18} {}", &d[..16]);
        }
    }
    Ok(())
}
