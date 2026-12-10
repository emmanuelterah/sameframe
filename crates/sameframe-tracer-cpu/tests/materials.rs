//! Glossy and glass surfaces: exact answers where the physics gives one,
//! and the same image at any thread count.

use sameframe_hash::HashPolicy;
use sameframe_scene::builtin::{cornell_box, cornell_spheres};
use sameframe_scene::{Camera, Environment, Material, Scene, Sky, Sun, Triangle, Vec3};
use sameframe_tracer_cpu::{RenderOutput, RenderSettings, render};

fn settings(threads: usize) -> RenderSettings {
    RenderSettings {
        width: 24,
        height: 24,
        spp: 8,
        max_depth: 6,
        threads,
        ..Default::default()
    }
}

/// A large floor of one material at y = 0 under a uniform sky, seen from
/// above at an angle, and nothing else.
fn floor(material: Material, sky: Vec3) -> Scene {
    let v = Vec3::new;
    let (a, b, c, d) = (
        v(-1e4, 0.0, -1e4),
        v(1e4, 0.0, -1e4),
        v(1e4, 0.0, 1e4),
        v(-1e4, 0.0, 1e4),
    );
    let tri = |v0, v1, v2| Triangle {
        v0,
        v1,
        v2,
        material: 0,
    };
    Scene {
        name: "floor".into(),
        camera: Camera {
            position: v(0.0, 2.0, 2.0),
            look_at: v(0.0, 0.0, 0.0),
            up: v(0.0, 1.0, 0.0),
            tan_half_fov: 0.25,
        },
        triangles: vec![tri(a, c, b), tri(a, d, c)],
        materials: vec![material],
        shading_normals: Vec::new(),
        uvs: Vec::new(),
        textures: Vec::new(),
        environment: Some(Environment {
            sky: Sky::uniform(sky),
            sun: None,
        }),
    }
}

fn pixels(out: &RenderOutput, pass: &str) -> Vec<[f32; 3]> {
    let aov = out.aovs.get(&pass.into()).expect(pass);
    let mut px = Vec::new();
    for y in 0..aov.height {
        for x in 0..aov.width {
            let p = aov.pixel(x, y);
            px.push([p[0], p[1], p[2]]);
        }
    }
    px
}

fn close(got: [f32; 3], want: Vec3, tol: f32) -> bool {
    got.iter()
        .zip(want.to_array())
        .all(|(g, w)| (g - w).abs() <= tol * w.max(1.0))
}

#[test]
fn a_white_mirror_shows_the_sky_exactly() {
    let sky = Vec3::new(0.5, 1.0, 2.0);
    let out = render(
        &floor(Material::glossy(1.0, 1.0, 1.0, 0.0), sky),
        &settings(2),
    );
    for p in pixels(&out, "glossy_direct") {
        assert!(close(p, sky, 1e-5), "{p:?}");
    }
    for p in pixels(&out, "diffuse_direct") {
        assert_eq!(p, [0.0; 3]);
    }
}

#[test]
fn a_rough_white_metal_keeps_most_of_the_sky() {
    // Each sample's weight is G2/G1 ≤ 1: what masking and shadowing take.
    let sky = Vec3::ONE;
    let out = render(
        &floor(Material::glossy(1.0, 1.0, 1.0, 0.4), sky),
        &settings(2),
    );
    for p in pixels(&out, "glossy_direct") {
        assert!(p[0] <= 1.0 + 1e-5 && p[0] > 0.8, "{p:?}");
    }
}

#[test]
fn clear_glass_under_a_uniform_sky_passes_it_all_on() {
    // Whether the camera ray reflects or refracts through the single sheet,
    // it ends in the same sky with weight one: the beauty is the sky, split
    // between the glossy and transmission passes by Fresnel's law.
    let sky = Vec3::new(1.0, 2.0, 3.0);
    let out = render(&floor(Material::glass(1.5, 0.0), sky), &settings(2));
    for p in pixels(&out, "beauty") {
        assert!(close(p, sky, 1e-5), "{p:?}");
    }
    let glossy: f32 = pixels(&out, "glossy_direct").iter().map(|p| p[0]).sum();
    let through: f32 = pixels(&out, "transmission_direct")
        .iter()
        .map(|p| p[0])
        .sum();
    assert!(
        glossy > 0.0 && through > glossy,
        "{glossy} reflected, {through} through"
    );
}

fn digests(scene: &Scene, threads: usize) -> Vec<(String, String)> {
    render(scene, &settings(threads))
        .aovs
        .iter()
        .map(|(k, v)| (k.to_string(), v.digest(HashPolicy::BitExact).to_hex()))
        .collect()
}

#[test]
fn glossy_and_glass_scenes_are_thread_count_invariant() {
    let mut s = cornell_spheres();
    let spheres = cornell_box().triangles.len();
    let half = (s.triangles.len() - spheres) / 2;
    let rough_glass = u32::try_from(s.materials.len()).expect("few materials");
    s.materials.push(Material::glass(1.5, 0.15));
    s.materials.push(Material::glossy(0.95, 0.7, 0.3, 0.3));
    s.materials.push(Material::glass(1.45, 0.0));
    for (i, t) in s.triangles[spheres..].iter_mut().enumerate() {
        t.material = if i < half {
            rough_glass
        } else {
            rough_glass + 1
        };
    }
    // A clear pane across the left half of the box's open front.
    let pane = rough_glass + 2;
    let v = |x: f32, y: f32| Vec3::new(x, y, 1.2);
    for (a, b, c) in [
        (v(0.0, 0.0), v(0.5, 0.0), v(0.5, 1.0)),
        (v(0.0, 0.0), v(0.5, 1.0), v(0.0, 1.0)),
    ] {
        let n = (b - a).cross(c - a);
        s.triangles.push(Triangle {
            v0: a,
            v1: b,
            v2: c,
            material: pane,
        });
        s.shading_normals.push([n.normalize(); 3]);
    }
    s.environment = Some(
        Environment {
            sky: Sky::uniform(Vec3::new(0.4, 0.5, 0.7)),
            sun: Some(Sun {
                direction: Vec3::new(0.3, 0.4, 1.0),
                irradiance: Vec3::new(3.0, 3.0, 3.0),
            }),
        }
        .checked()
        .expect("valid"),
    );
    let reference = digests(&s, 1);
    for threads in [2, 3, 8] {
        assert_eq!(digests(&s, threads), reference, "threads={threads}");
    }
    let out = render(&s, &settings(1));
    // Light refracted at the first surface counts as direct only if the
    // next ray finds a light; inside the closed box it nearly always finds a
    // wall, so only the indirect transmission pass is sure to be lit.
    for pass in ["glossy_direct", "glossy_indirect", "transmission_indirect"] {
        let total: f32 = pixels(&out, pass).iter().map(|p| p[0] + p[1] + p[2]).sum();
        assert!(total > 0.0, "{pass} is empty");
    }
}
