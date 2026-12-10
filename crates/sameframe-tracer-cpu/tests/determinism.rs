//! The project's core promise, as a test: in reproducible mode every AOV is
//! bit-identical across thread counts and repeated runs.

use sameframe_hash::HashPolicy;
use sameframe_scene::builtin::cornell_box;
use sameframe_tracer_cpu::{FilmMode, RenderSettings, render};

fn digests(threads: usize, film: FilmMode) -> Vec<(String, String)> {
    let settings = RenderSettings {
        width: 48,
        height: 48,
        spp: 4,
        max_depth: 5,
        threads,
        film,
        ..Default::default()
    };
    let out = render(&cornell_box(), &settings);
    out.aovs
        .iter()
        .map(|(k, v)| (k.to_string(), v.digest(HashPolicy::BitExact).to_hex()))
        .collect()
}

#[test]
fn reproducible_mode_is_thread_count_invariant() {
    let reference = digests(1, FilmMode::Reproducible);
    for threads in [2, 3, 4, 8] {
        assert_eq!(
            digests(threads, FilmMode::Reproducible),
            reference,
            "threads={threads}"
        );
    }
    assert_eq!(
        digests(4, FilmMode::Reproducible),
        digests(4, FilmMode::Reproducible),
        "repeat"
    );
}

#[test]
fn single_threaded_fast_mode_is_repeatable() {
    // With one thread the float atomics are applied in program order.
    assert_eq!(digests(1, FilmMode::Fast), digests(1, FilmMode::Fast));
}

#[test]
fn image_is_not_black() {
    let out = render(
        &cornell_box(),
        &RenderSettings {
            width: 32,
            height: 32,
            spp: 4,
            threads: 1,
            ..Default::default()
        },
    );
    let beauty = out.aovs.get(&"beauty".into()).expect("beauty");
    let mean: f32 = beauty.data.iter().sum::<f32>() / beauty.data.len() as f32;
    assert!(mean > 0.05, "mean radiance {mean}");
}

/// The same promise with smooth shading: the scene's vertex normals are
/// computed in parallel, and must not change the image either.
#[test]
fn smooth_shading_is_thread_count_invariant() {
    use sameframe_scene::builtin::cornell_spheres;
    let digests = |threads: usize| {
        let settings = RenderSettings {
            width: 48,
            height: 48,
            spp: 4,
            max_depth: 5,
            threads,
            film: FilmMode::Reproducible,
            ..Default::default()
        };
        let scene = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .expect("thread pool")
            .install(cornell_spheres);
        render(&scene, &settings)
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
