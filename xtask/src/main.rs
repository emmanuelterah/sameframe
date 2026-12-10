//! `cargo xtask <task>` — repository automation in Rust (no shell scripts).
//!
//! | task | what it does |
//! |---|---|
//! | `determinism [--scene s] [--out f.json]` | renders a scene (default `builtin:cornell`) with each sampler at 1, 2, 4 and 8 threads, twice each; fails if any digest differs; writes the digests |
//! | `compare-digests a.json b.json …` | fails unless all digest files (e.g. from different OSes) are for the same scene and agree |
//! | `bench [--spp N]` | measures the cost of reproducible mode vs fast mode |

use std::collections::BTreeMap;
use std::time::Instant;

use anyhow::{Context, bail};
use sameframe_hash::HashPolicy;
use sameframe_scene::Scene;
use sameframe_scene::builtin::cornell_box;
use sameframe_tracer_cpu::{FilmMode, RenderSettings, SamplerKind, render};

type Digests = BTreeMap<String, String>;

fn digests(scene: &Scene, settings: &RenderSettings) -> Digests {
    render(scene, settings)
        .aovs
        .iter()
        .map(|(k, v)| (k.to_string(), v.digest(HashPolicy::BitExact).to_hex()))
        .collect()
}

fn flag(args: &[String], name: &str) -> Option<String> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1).cloned())
}

fn determinism(args: &[String]) -> anyhow::Result<()> {
    let spec = flag(args, "--scene").unwrap_or_else(|| "builtin:cornell".into());
    let (scene, warnings) =
        sameframe_scene::load::load_reporting(&spec).with_context(|| format!("loading {spec}"))?;
    for w in &warnings {
        println!("warning: {w}");
    }
    println!("scene {spec} ({} triangles)", scene.triangles.len());
    let mut all = Digests::new();
    for (name, sampler) in [
        ("independent", SamplerKind::Independent),
        ("sobol", SamplerKind::Sobol),
    ] {
        let base = RenderSettings {
            width: 96,
            height: 96,
            spp: 8,
            sampler,
            ..Default::default()
        };
        let reference = digests(
            &scene,
            &RenderSettings {
                threads: 1,
                ..base.clone()
            },
        );
        for threads in [1, 2, 4, 8] {
            for repeat in 0..2 {
                let d = digests(
                    &scene,
                    &RenderSettings {
                        threads,
                        ..base.clone()
                    },
                );
                if d != reference {
                    bail!(
                        "{name}: reproducible mode diverged at threads={threads} repeat={repeat}"
                    );
                }
                println!("ok  {name} threads={threads} repeat={repeat}");
            }
        }
        // The independent sampler's digests keep their plain pass names.
        let prefix = if sampler == SamplerKind::Independent {
            String::new()
        } else {
            format!("{name}/")
        };
        all.extend(
            reference
                .into_iter()
                .map(|(k, v)| (format!("{prefix}{k}"), v)),
        );
    }
    let mut doc = serde_json::Map::new();
    doc.insert("scene".into(), spec.clone().into());
    doc.insert("os".into(), std::env::consts::OS.into());
    doc.insert("arch".into(), std::env::consts::ARCH.into());
    doc.insert("digests".into(), serde_json::to_value(&all)?);
    let out = flag(args, "--out").unwrap_or_else(|| "determinism.json".into());
    std::fs::write(&out, serde_json::to_string_pretty(&doc)?)?;
    println!("digests written to {out}");
    Ok(())
}

fn compare(files: &[String]) -> anyhow::Result<()> {
    if files.len() < 2 {
        bail!("need at least two digest files");
    }
    let load = |f: &String| -> anyhow::Result<(String, String, Digests)> {
        let v: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(f).with_context(|| f.clone())?)?;
        let label = format!(
            "{}-{}",
            v["os"].as_str().unwrap_or("?"),
            v["arch"].as_str().unwrap_or("?")
        );
        let scene = v["scene"].as_str().unwrap_or("builtin:cornell").to_owned();
        Ok((scene, label, serde_json::from_value(v["digests"].clone())?))
    };
    let (ref_scene, ref_label, reference) = load(&files[0])?;
    let mut failed = false;
    for f in &files[1..] {
        let (scene, label, d) = load(f)?;
        if scene != ref_scene {
            bail!("{f} is for {scene}, but {} is for {ref_scene}", files[0]);
        }
        if d.len() != reference.len() {
            println!("DIFF the set of passes: {ref_label} vs {label}");
            failed = true;
        }
        for (pass, digest) in &reference {
            if d.get(pass) != Some(digest) {
                println!("DIFF {pass}: {ref_label} vs {label}");
                failed = true;
            }
        }
    }
    if failed {
        bail!("cross-platform digests differ");
    }
    println!("all {} platforms agree on {ref_scene}", files.len());
    Ok(())
}

#[allow(clippy::cast_precision_loss)]
fn bench(args: &[String]) -> anyhow::Result<()> {
    let spp: u32 = flag(args, "--spp").map_or(Ok(32), |s| s.parse())?;
    let scene = cornell_box();
    let time = |film| {
        let s = RenderSettings {
            width: 256,
            height: 256,
            spp,
            film,
            ..Default::default()
        };
        let _ = render(&scene, &s); // warm-up
        let t = Instant::now();
        for _ in 0..3 {
            let _ = render(&scene, &s);
        }
        t.elapsed().as_secs_f64() / 3.0
    };
    let fast = time(FilmMode::Fast);
    let repro = time(FilmMode::Reproducible);
    println!("fast         {:.3} s/frame", fast);
    println!("reproducible {:.3} s/frame", repro);
    println!("cost of determinism: {:+.1}%", (repro / fast - 1.0) * 100.0);
    Ok(())
}

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("determinism") => determinism(&args[1..]),
        Some("compare-digests") => compare(&args[1..]),
        Some("bench") => bench(&args[1..]),
        _ => bail!("usage: cargo xtask <determinism|compare-digests|bench>"),
    }
}
