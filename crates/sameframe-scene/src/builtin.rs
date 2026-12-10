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
        shading_normals: Vec::new(),
        uvs: Vec::new(),
        textures: Vec::new(),
        environment: None,
    }
}

/// The Cornell box with its two boxes replaced by two spheres of the same
/// size: a smooth-shaded one on the left and a flat-shaded one on the
/// right. It exercises smooth vertex normals next to flat geometry.
#[must_use]
pub fn cornell_spheres() -> Scene {
    let mut scene = cornell_box();
    scene.name = "cornell-spheres".into();
    // `boxy` adds five quads (no bottom face), two triangles each, and the
    // box is built last; dropping them must leave the light in place.
    let boxes = 2 * 5 * 2;
    scene.triangles.truncate(scene.triangles.len() - boxes);
    debug_assert!(
        scene.materials[scene.triangles.last().map_or(0, |t| t.material as usize)].is_emissive()
    );
    let place = |(positions, faces): (Vec<Vec3>, Vec<[u32; 3]>), centre: Vec3, r: f32| {
        (
            positions
                .into_iter()
                .map(|p| centre + p * r)
                .collect::<Vec<_>>(),
            faces,
        )
    };
    let (p, f) = place(icosphere(3), Vec3::new(0.3, 0.2, 0.32), 0.2);
    scene.add_smooth_mesh(&p, &f, 0);
    let (p, f) = place(icosphere(2), Vec3::new(0.7, 0.16, 0.66), 0.16);
    scene.add_flat_mesh(&p, &f, 0);
    scene
}

/// A unit sphere approximated by a subdivided icosahedron, as positions and
/// triangle indices. Built with `+ − × ÷ √` only, and midpoints are cached in
/// a `BTreeMap`, so the mesh is the same on every platform. `subdivisions`
/// quadruples the face count each time, from 20.
#[must_use]
pub fn icosphere(subdivisions: u32) -> (Vec<Vec3>, Vec<[u32; 3]>) {
    use std::collections::BTreeMap;
    let phi = (1.0 + 5.0_f32.sqrt()) / 2.0;
    let mut positions: Vec<Vec3> = [
        (-1.0, phi, 0.0),
        (1.0, phi, 0.0),
        (-1.0, -phi, 0.0),
        (1.0, -phi, 0.0),
        (0.0, -1.0, phi),
        (0.0, 1.0, phi),
        (0.0, -1.0, -phi),
        (0.0, 1.0, -phi),
        (phi, 0.0, -1.0),
        (phi, 0.0, 1.0),
        (-phi, 0.0, -1.0),
        (-phi, 0.0, 1.0),
    ]
    .into_iter()
    .map(|(x, y, z)| Vec3::new(x, y, z).normalize())
    .collect();
    let mut faces: Vec<[u32; 3]> = vec![
        [0, 11, 5],
        [0, 5, 1],
        [0, 1, 7],
        [0, 7, 10],
        [0, 10, 11],
        [1, 5, 9],
        [5, 11, 4],
        [11, 10, 2],
        [10, 7, 6],
        [7, 1, 8],
        [3, 9, 4],
        [3, 4, 2],
        [3, 2, 6],
        [3, 6, 8],
        [3, 8, 9],
        [4, 9, 5],
        [2, 4, 11],
        [6, 2, 10],
        [8, 6, 7],
        [9, 8, 1],
    ];
    for _ in 0..subdivisions {
        let mut midpoint: BTreeMap<(u32, u32), u32> = BTreeMap::new();
        let mut mid = |a: u32, b: u32, positions: &mut Vec<Vec3>| -> u32 {
            *midpoint.entry((a.min(b), a.max(b))).or_insert_with(|| {
                let m = ((positions[a as usize] + positions[b as usize]) * 0.5).normalize();
                positions.push(m);
                u32::try_from(positions.len() - 1).unwrap_or(u32::MAX)
            })
        };
        let mut next = Vec::with_capacity(faces.len() * 4);
        for [a, b, c] in faces {
            let ab = mid(a, b, &mut positions);
            let bc = mid(b, c, &mut positions);
            let ca = mid(c, a, &mut positions);
            next.extend([[a, ab, ca], [b, bc, ab], [c, ca, bc], [ab, bc, ca]]);
        }
        faces = next;
    }
    (positions, faces)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_spheres_scene_keeps_the_room_and_its_light() {
        let boxes = cornell_box();
        let spheres = cornell_spheres();
        let room = boxes.triangles.len() - 20;
        assert_eq!(spheres.triangles[..room], boxes.triangles[..room]);
        assert!(!spheres.lights().prims.is_empty());
        assert_eq!(spheres.shading_normals.len(), spheres.triangles.len());
    }

    #[test]
    fn icosphere_vertices_lie_on_the_unit_sphere() {
        let (p, f) = icosphere(3);
        assert_eq!(f.len(), 20 * 4 * 4 * 4);
        assert!(p.iter().all(|v| (v.length() - 1.0).abs() < 1e-6));
    }
}
