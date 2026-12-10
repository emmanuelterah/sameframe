//! The Sobol sampler: as reproducible as the independent one, and less
//! noisy for the same number of samples.

use sameframe_hash::HashPolicy;
use sameframe_scene::builtin::cornell_spheres;
use sameframe_tracer_cpu::{RenderSettings, SamplerKind, render};

fn settings(spp: u32, threads: usize, sampler: SamplerKind, seed: u64) -> RenderSettings {
    RenderSettings {
        width: 32,
        height: 32,
        spp,
        max_depth: 4,
        threads,
        sampler,
        seed,
        ..Default::default()
    }
}

#[test]
fn sobol_renders_are_thread_count_invariant() {
    let scene = cornell_spheres();
    let digests = |threads| {
        render(&scene, &settings(8, threads, SamplerKind::Sobol, 0))
            .aovs
            .iter()
            .map(|(k, v)| (k.to_string(), v.digest(HashPolicy::BitExact).to_hex()))
            .collect::<Vec<_>>()
    };
    let reference = digests(1);
    for threads in [2, 3, 8] {
        assert_eq!(digests(threads), reference, "threads={threads}");
    }
}

#[test]
fn sobol_is_less_noisy_than_independent_sampling() {
    // Error of 16-sample images against a 512-sample reference, in the
    // directly lit pass, averaged over four seeds.
    let scene = cornell_spheres();
    let pass = |st: &RenderSettings| -> Vec<f32> {
        let out = render(&scene, st);
        let aov = out.aovs.get(&"diffuse_direct".into()).expect("pass");
        let mut v = Vec::new();
        for y in 0..aov.height {
            for x in 0..aov.width {
                v.extend_from_slice(&aov.pixel(x, y)[..3]);
            }
        }
        v
    };
    let reference = pass(&settings(512, 0, SamplerKind::Sobol, 99));
    let error = |sampler| {
        let mut total = 0.0f64;
        for seed in 0..4 {
            let img = pass(&settings(16, 0, sampler, seed));
            total += img
                .iter()
                .zip(&reference)
                .map(|(a, b)| f64::from(a - b).powi(2))
                .sum::<f64>();
        }
        total
    };
    let (independent, sobol) = (error(SamplerKind::Independent), error(SamplerKind::Sobol));
    assert!(
        sobol < 0.8 * independent,
        "squared error: sobol {sobol}, independent {independent}"
    );
}
