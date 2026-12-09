//! Built-in scenes. They live in code (not files) so tests and CI have zero
//! external dependencies and the scene bytes are part of the commit SHA.

use crate::camera::Camera;
use crate::geometry::Triangle;
use crate::material::Material;
use crate::math::Vec3;
use crate::scene::Scene;

fn quad(out: &mut Vec<Triangle>, a: Vec3, b: Vec3, c: Vec3, d: Vec3, material: u32) {
    out.push(Triangle {
        v0: a,
        v1: b,
        v2: c,
        material,
    });
    out.push(Triangle {
        v0: a,
        v1: c,
        v2: d,
        material,
    });
}

#[allow(clippy::too_many_arguments)]
fn boxy(out: &mut Vec<Triangle>, x0: f32, x1: f32, y1: f32, z0: f32, z1: f32, m: u32) {
    let v = Vec3::new;
    let y0 = 0.0;
    quad(
        out,
        v(x0, y1, z0),
        v(x1, y1, z0),
        v(x1, y1, z1),
        v(x0, y1, z1),
        m,
    ); // top
    quad(
        out,
        v(x0, y0, z1),
        v(x1, y0, z1),
        v(x1, y1, z1),
        v(x0, y1, z1),
        m,
    ); // front
    quad(
        out,
        v(x0, y0, z0),
        v(x0, y1, z0),
        v(x1, y1, z0),
        v(x1, y0, z0),
        m,
    ); // back
    quad(
        out,
        v(x0, y0, z0),
        v(x0, y0, z1),
        v(x0, y1, z1),
        v(x0, y1, z0),
        m,
    ); // left
    quad(
        out,
        v(x1, y0, z0),
        v(x1, y1, z0),
        v(x1, y1, z1),
        v(x1, y0, z1),
        m,
    ); // right
}

/// A Cornell-box variant in a unit cube (y up, camera looking down −z).
#[must_use]
pub fn cornell_box() -> Scene {
    let v = Vec3::new;
    let materials = vec![
        Material::diffuse(0.73, 0.73, 0.73), // 0 white
        Material::diffuse(0.65, 0.05, 0.05), // 1 red
        Material::diffuse(0.12, 0.45, 0.15), // 2 green
        Material::light(17.0, 12.0, 4.0),    // 3 light
    ];
    let mut t = Vec::new();
    quad(
        &mut t,
        v(0.0, 0.0, 0.0),
        v(1.0, 0.0, 0.0),
        v(1.0, 0.0, 1.0),
        v(0.0, 0.0, 1.0),
        0,
    ); // floor
    quad(
        &mut t,
        v(0.0, 1.0, 0.0),
        v(0.0, 1.0, 1.0),
        v(1.0, 1.0, 1.0),
        v(1.0, 1.0, 0.0),
        0,
    ); // ceiling
    quad(
        &mut t,
        v(0.0, 0.0, 0.0),
        v(0.0, 1.0, 0.0),
        v(1.0, 1.0, 0.0),
        v(1.0, 0.0, 0.0),
        0,
    ); // back
    quad(
        &mut t,
        v(0.0, 0.0, 0.0),
        v(0.0, 0.0, 1.0),
        v(0.0, 1.0, 1.0),
        v(0.0, 1.0, 0.0),
        1,
    ); // left red
    quad(
        &mut t,
        v(1.0, 0.0, 0.0),
        v(1.0, 1.0, 0.0),
        v(1.0, 1.0, 1.0),
        v(1.0, 0.0, 1.0),
        2,
    ); // right green
    quad(
        &mut t,
        v(0.38, 0.999, 0.38),
        v(0.62, 0.999, 0.38),
        v(0.62, 0.999, 0.62),
        v(0.38, 0.999, 0.62),
        3,
    ); // light
    boxy(&mut t, 0.13, 0.43, 0.6, 0.15, 0.45, 0); // tall box
    boxy(&mut t, 0.55, 0.85, 0.3, 0.55, 0.85, 0); // short box
    Scene {
        name: "cornell".into(),
        camera: Camera {
            position: v(0.5, 0.5, 2.2),
            look_at: v(0.5, 0.5, 0.0),
            up: v(0.0, 1.0, 0.0),
            tan_half_fov: 0.267_949_2, // tan(15°), stored as data on purpose
        },
        triangles: t,
        materials,
    }
}
