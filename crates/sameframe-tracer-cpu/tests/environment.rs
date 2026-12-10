//! The sky and the sun: exact answers where the physics gives one, and the
//! same image at any thread count.

use std::f32::consts::FRAC_1_PI;

use sameframe_hash::HashPolicy;
use sameframe_scene::builtin::cornell_spheres;
use sameframe_scene::{Camera, Environment, Material, Scene, Sky, Sun, Triangle, Vec3};
use sameframe_tracer_cpu::{RenderOutput, RenderSettings, render};

fn settings(threads: usize) -> RenderSettings {
    RenderSettings {
        width: 24,
        height: 24,
        spp: 4,
        max_depth: 4,
        threads,
        ..Default::default()
    }
}

/// A large grey floor at y = 0, seen from above at an angle, and nothing
/// else: every ray that leaves the floor escapes to the sky.
fn floor(albedo: f32, environment: Environment) -> Scene {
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
        materials: vec![Material::diffuse(albedo, albedo, albedo)],
        shading_normals: Vec::new(),
        uvs: Vec::new(),
        textures: Vec::new(),
        environment: Some(environment.checked().expect("valid")),
    }
}

fn every_pixel(out: &RenderOutput, pass: &str, expected: Vec3) {
    let aov = out.aovs.get(&pass.into()).expect(pass);
    for y in 0..aov.height {
        for x in 0..aov.width {
            let p = aov.pixel(x, y);
            for (got, want) in p.iter().zip(expected.to_array()) {
                assert!(
                    (got - want).abs() <= 1e-5 * want.max(1.0),
                    "{pass} ({x}, {y}): {p:?}, expected {expected:?}"
                );
            }
        }
    }
}

#[test]
fn a_floor_under_a_uniform_sky_reflects_albedo_times_sky() {
    // Every bounce off the floor sees the sky, so each sample is exactly
    // albedo × sky: the image has no noise at all.
    let sky = Vec3::new(0.5, 1.0, 2.0);
    let out = render(
        &floor(
            0.75,
            Environment {
                sky: Sky::uniform(sky),
                sun: None,
            },
        ),
        &settings(2),
    );
    every_pixel(&out, "diffuse_direct", sky * 0.75);
    every_pixel(&out, "diffuse_indirect", Vec3::ZERO);
    every_pixel(&out, "environment", Vec3::ZERO);
}

#[test]
fn the_sun_lights_a_floor_by_the_cosine_of_its_height() {
    // Sun at 3-4-5: cos = 0.8 on a level floor.
    let irradiance = Vec3::new(10.0, 8.0, 6.0);
    let out = render(
        &floor(
            0.5,
            Environment {
                sky: Sky::default(),
                sun: Some(Sun {
                    direction: Vec3::new(3.0, 4.0, 0.0),
                    irradiance,
                }),
            },
        ),
        &settings(2),
    );
    every_pixel(&out, "diffuse_direct", irradiance * (0.5 * FRAC_1_PI * 0.8));
}

#[test]
fn sky_seen_from_the_camera_goes_to_the_environment_pass() {
    let mut s = floor(
        0.5,
        Environment {
            sky: Sky::uniform(Vec3::new(1.0, 2.0, 3.0)),
            sun: None,
        },
    );
    s.triangles.clear();
    let out = render(&s, &settings(1));
    every_pixel(&out, "environment", Vec3::new(1.0, 2.0, 3.0));
    every_pixel(&out, "beauty", Vec3::new(1.0, 2.0, 3.0));
}

fn digests(scene: &Scene, threads: usize) -> Vec<(String, String)> {
    render(scene, &settings(threads))
        .aovs
        .iter()
        .map(|(k, v)| (k.to_string(), v.digest(HashPolicy::BitExact).to_hex()))
        .collect()
}

#[test]
fn sky_and_sun_are_thread_count_invariant() {
    let mut s = cornell_spheres();
    // The box is open at the front, towards the camera; light both ways in.
    s.environment = Some(
        Environment {
            sky: Sky {
                zenith: Vec3::new(0.3, 0.5, 1.0),
                horizon: Vec3::new(1.0, 1.0, 1.0),
                ground: Vec3::new(0.2, 0.15, 0.1),
            },
            sun: Some(Sun {
                direction: Vec3::new(0.3, 0.4, 1.0),
                irradiance: Vec3::new(4.0, 3.8, 3.5),
            }),
        }
        .checked()
        .expect("valid"),
    );
    let reference = digests(&s, 1);
    assert_ne!(reference, digests(&cornell_spheres(), 1), "the light shows");
    for threads in [2, 3, 8] {
        assert_eq!(digests(&s, threads), reference, "threads={threads}");
    }
}
