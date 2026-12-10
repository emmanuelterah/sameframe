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

mod textures {
    use sameframe_hash::HashPolicy;
    use sameframe_scene::builtin::cornell_box;
    use sameframe_scene::texture::{Rgba8, Texture};
    use sameframe_scene::{Material, Scene, Triangle, Vec3};
    use sameframe_tracer_cpu::{RenderSettings, render};

    fn digests(scene: &Scene, threads: usize) -> Vec<(String, String)> {
        let settings = RenderSettings {
            width: 40,
            height: 40,
            spp: 4,
            max_depth: 5,
            threads,
            ..Default::default()
        };
        render(scene, &settings)
            .aovs
            .iter()
            .map(|(k, v)| (k.to_string(), v.digest(HashPolicy::BitExact).to_hex()))
            .collect()
    }

    fn texture(width: u32, height: u32, texels: Vec<[u8; 4]>) -> Texture {
        Texture {
            source: "test".into(),
            image: Rgba8 {
                width,
                height,
                texels,
                has_alpha: true,
            },
        }
    }

    /// The Cornell box with texture coordinates on every triangle.
    fn mapped_box() -> Scene {
        let mut s = cornell_box();
        s.uvs = vec![[[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]]; s.triangles.len()];
        s
    }

    /// Adds a quad across the whole view, between the camera and the box.
    fn add_screen(s: &mut Scene, material: Material) {
        let m = u32::try_from(s.materials.len()).expect("few materials");
        s.materials.push(material);
        let v = |x: f32, y: f32| Vec3::new(x, y, 1.5);
        for (a, b, c) in [
            (v(-1.0, -1.0), v(2.0, -1.0), v(2.0, 2.0)),
            (v(-1.0, -1.0), v(2.0, 2.0), v(-1.0, 2.0)),
        ] {
            s.triangles.push(Triangle {
                v0: a,
                v1: b,
                v2: c,
                material: m,
            });
            s.uvs.push([[0.0, 0.0], [3.0, 0.0], [3.0, 3.0]]);
        }
    }

    #[test]
    fn a_fully_cut_out_surface_changes_nothing() {
        let mut s = mapped_box();
        s.textures.push(texture(1, 1, vec![[255, 255, 255, 0]]));
        add_screen(
            &mut s,
            Material {
                cutout_texture: Some(0),
                ..Material::diffuse(0.5, 0.5, 0.5)
            },
        );
        assert_eq!(digests(&s, 2), digests(&cornell_box(), 2));
    }

    #[test]
    fn a_white_texture_changes_nothing() {
        let mut s = mapped_box();
        s.textures
            .push(texture(2, 2, vec![[255, 255, 255, 255]; 4]));
        for m in &mut s.materials {
            m.albedo_texture = Some(0);
        }
        assert_eq!(digests(&s, 2), digests(&cornell_box(), 2));
    }

    #[test]
    fn textured_cut_out_scenes_are_thread_count_invariant() {
        let mut s = mapped_box();
        // A colour checker, and a mask that is half holes.
        s.textures.push(texture(
            2,
            2,
            vec![
                [230, 40, 40, 255],
                [40, 40, 230, 255],
                [40, 230, 40, 255],
                [230, 230, 230, 255],
            ],
        ));
        s.textures
            .push(texture(2, 1, vec![[0, 0, 0, 255], [0, 0, 0, 0]]));
        for m in &mut s.materials {
            if !m.is_emissive() {
                m.albedo_texture = Some(0);
            }
        }
        add_screen(
            &mut s,
            Material {
                albedo_texture: Some(0),
                cutout_texture: Some(1),
                ..Material::diffuse(0.8, 0.8, 0.8)
            },
        );
        let reference = digests(&s, 1);
        assert_ne!(reference, digests(&cornell_box(), 1), "the textures show");
        for threads in [2, 3, 8] {
            assert_eq!(digests(&s, threads), reference, "threads={threads}");
        }
    }
}
