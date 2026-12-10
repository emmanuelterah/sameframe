//! Smooth vertex normals that come out the same for any number of threads.
//!
//! A smooth-shaded mesh needs a normal at each vertex: the sum of the
//! normals of the faces around it, normalised. The obvious parallel way to
//! compute it loops over faces and adds each face's normal into its three
//! vertices with atomic floating-point adds. Those adds happen in whatever
//! order the threads get there, floating-point addition is not associative,
//! and so every run produces slightly different normals. That is exactly how
//! Blender's Cycles varies from run to run (see
//! `docs/report/cycles-threads/`).
//!
//! This module turns the loop around. It first lists, for every vertex, the
//! faces that touch it, in increasing face order. Each vertex then adds up
//! its own faces' normals in that fixed order. Vertices are independent of
//! one another, so they can be computed in parallel, and the order of every
//! sum is fixed by the mesh alone: the result is identical at any thread
//! count. This is the "vertex-to-face map" remedy proposed in Blender issue
//! #101726.

use rayon::prelude::*;

use crate::math::Vec3;

/// Area-weighted smooth normal for every vertex of an indexed triangle mesh.
///
/// Each face contributes its unnormalised cross product, so larger faces
/// count for more. A vertex whose faces cancel out, or that no face uses,
/// gets [`Vec3::ZERO`]; renderers should fall back to the face normal there.
#[must_use]
pub fn smooth_vertex_normals(positions: &[Vec3], faces: &[[u32; 3]]) -> Vec<Vec3> {
    let face_normals: Vec<Vec3> = faces
        .par_iter()
        .map(|f| {
            let [a, b, c] = f.map(|i| positions[i as usize]);
            (b - a).cross(c - a)
        })
        .collect();
    let (start, adjacent) = vertex_to_faces(positions.len(), faces);
    (0..positions.len())
        .into_par_iter()
        .map(|v| {
            let mut sum = Vec3::ZERO;
            for &f in &adjacent[start[v]..start[v + 1]] {
                sum = sum + face_normals[f as usize];
            }
            let len = sum.length();
            if len > 0.0 { sum / len } else { Vec3::ZERO }
        })
        .collect()
}

/// For each vertex, the faces that use it, in increasing face order
/// (compressed: `adjacent[start[v]..start[v + 1]]`). A face that uses the
/// same vertex twice is listed twice, matching what a per-face loop would add.
fn vertex_to_faces(vertex_count: usize, faces: &[[u32; 3]]) -> (Vec<usize>, Vec<u32>) {
    let mut start = vec![0usize; vertex_count + 1];
    for f in faces {
        for &v in f {
            start[v as usize + 1] += 1;
        }
    }
    for v in 0..vertex_count {
        start[v + 1] += start[v];
    }
    let mut next = start.clone();
    let mut adjacent = vec![0u32; start[vertex_count]];
    for (fi, f) in faces.iter().enumerate() {
        let fi = u32::try_from(fi).unwrap_or(u32::MAX);
        for &v in f {
            adjacent[next[v as usize]] = fi;
            next[v as usize] += 1;
        }
    }
    (start, adjacent)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::builtin::icosphere;

    fn bits(v: &[Vec3]) -> Vec<[u32; 3]> {
        v.iter().map(|n| n.to_array().map(f32::to_bits)).collect()
    }

    fn in_pool(threads: usize, positions: &[Vec3], faces: &[[u32; 3]]) -> Vec<Vec3> {
        rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .expect("thread pool")
            .install(|| smooth_vertex_normals(positions, faces))
    }

    #[test]
    fn identical_for_any_thread_count() {
        let (positions, faces) = icosphere(4);
        let reference = bits(&in_pool(1, &positions, &faces));
        for threads in [2, 3, 8, 16] {
            assert_eq!(
                bits(&in_pool(threads, &positions, &faces)),
                reference,
                "threads={threads}"
            );
        }
    }

    #[test]
    fn same_as_a_plain_sequential_loop_over_faces() {
        // The order a single-threaded face loop adds in is also increasing
        // face order, so the two must agree bit for bit.
        let (positions, faces) = icosphere(3);
        let mut sums = vec![Vec3::ZERO; positions.len()];
        for f in &faces {
            let [a, b, c] = f.map(|i| positions[i as usize]);
            let n = (b - a).cross(c - a);
            for &v in f {
                sums[v as usize] = sums[v as usize] + n;
            }
        }
        let expected: Vec<Vec3> = sums.into_iter().map(Vec3::normalize).collect();
        assert_eq!(
            bits(&smooth_vertex_normals(&positions, &faces)),
            bits(&expected)
        );
    }

    #[test]
    fn a_flat_quad_gets_its_face_normal() {
        let p = [
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(1.0, 1.0, 0.0),
            Vec3::new(0.0, 1.0, 0.0),
        ];
        let n = smooth_vertex_normals(&p, &[[0, 1, 2], [0, 2, 3]]);
        assert!(n.iter().all(|n| *n == Vec3::new(0.0, 0.0, 1.0)));
    }

    #[test]
    fn unused_vertices_get_zero() {
        let p = [Vec3::new(0.0, 0.0, 0.0); 4];
        assert_eq!(smooth_vertex_normals(&p, &[])[3], Vec3::ZERO);
    }
}
