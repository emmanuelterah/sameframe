//! Node transforms, in this crate's own arithmetic.
//!
//! Matrices are column-major, as glTF stores them: `m[c][r]` is column `c`,
//! row `r`. Every product sums its terms in the same order, so a transform
//! gives the same bits on every platform.

use crate::math::Vec3;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Mat4(pub(super) [[f32; 4]; 4]);

impl Mat4 {
    pub(super) const IDENTITY: Self = Self([
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]);

    /// `self × other`.
    pub(super) fn mul(&self, other: &Self) -> Self {
        let (a, b) = (&self.0, &other.0);
        let mut m = [[0.0f32; 4]; 4];
        for (c, col) in m.iter_mut().enumerate() {
            for (r, x) in col.iter_mut().enumerate() {
                *x = ((a[0][r] * b[c][0] + a[1][r] * b[c][1]) + a[2][r] * b[c][2])
                    + a[3][r] * b[c][3];
            }
        }
        Self(m)
    }

    /// Translation × rotation (a unit quaternion `[x, y, z, w]`) × scale.
    pub(super) fn trs(t: [f32; 3], q: [f32; 4], s: [f32; 3]) -> Self {
        let [x, y, z, w] = q;
        let r = [
            [
                1.0 - 2.0 * (y * y + z * z),
                2.0 * (x * y + z * w),
                2.0 * (x * z - y * w),
            ],
            [
                2.0 * (x * y - z * w),
                1.0 - 2.0 * (x * x + z * z),
                2.0 * (y * z + x * w),
            ],
            [
                2.0 * (x * z + y * w),
                2.0 * (y * z - x * w),
                1.0 - 2.0 * (x * x + y * y),
            ],
        ];
        let col = |c: usize| [r[c][0] * s[c], r[c][1] * s[c], r[c][2] * s[c], 0.0];
        Self([col(0), col(1), col(2), [t[0], t[1], t[2], 1.0]])
    }

    pub(super) fn point(&self, p: [f32; 3]) -> Vec3 {
        let m = &self.0;
        let at = |r: usize| ((m[0][r] * p[0] + m[1][r] * p[1]) + m[2][r] * p[2]) + m[3][r];
        Vec3::new(at(0), at(1), at(2))
    }

    /// Determinant of the upper-left 3×3 part.
    pub(super) fn determinant3(&self) -> f32 {
        let m = &self.0;
        m[0][0] * (m[1][1] * m[2][2] - m[2][1] * m[1][2])
            - m[1][0] * (m[0][1] * m[2][2] - m[2][1] * m[0][2])
            + m[2][0] * (m[0][1] * m[1][2] - m[1][1] * m[0][2])
    }

    /// The matrix that carries normals: the cofactor matrix of the
    /// upper-left 3×3 part, which is the determinant times the inverse
    /// transpose, negated when the determinant is negative. It points
    /// normals as the inverse transpose does, up to length, with no
    /// division.
    pub(super) fn normal_matrix(&self) -> Mat3 {
        let c = self.cofactor3();
        if self.determinant3() < 0.0 {
            Mat3(c.0.map(|col| col.map(|x| -x)))
        } else {
            c
        }
    }

    fn cofactor3(&self) -> Mat3 {
        let m = &self.0;
        let a = |c: usize, r: usize| m[c][r];
        // Columns of the cofactor matrix are cross products of columns of m.
        let col = |i: usize, j: usize| {
            [
                a(i, 1) * a(j, 2) - a(i, 2) * a(j, 1),
                a(i, 2) * a(j, 0) - a(i, 0) * a(j, 2),
                a(i, 0) * a(j, 1) - a(i, 1) * a(j, 0),
            ]
        };
        Mat3([col(1, 2), col(2, 0), col(0, 1)])
    }
}

/// A 3×3 matrix, column-major.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Mat3(pub(super) [[f32; 3]; 3]);

impl Mat3 {
    pub(super) fn vector(&self, v: [f32; 3]) -> Vec3 {
        let m = &self.0;
        let at = |r: usize| (m[0][r] * v[0] + m[1][r] * v[1]) + m[2][r] * v[2];
        Vec3::new(at(0), at(1), at(2))
    }
}

/// A node's local transform.
pub(super) fn local(node: &gltf::Node) -> Mat4 {
    match node.transform() {
        gltf::scene::Transform::Matrix { matrix } => Mat4(matrix),
        gltf::scene::Transform::Decomposed {
            translation,
            rotation,
            scale,
        } => Mat4::trs(translation, rotation, scale),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quarter_turn_about_y_takes_x_to_minus_z() {
        // (0, sin 45°, 0, cos 45°), written as data.
        let h = std::f32::consts::FRAC_1_SQRT_2;
        let m = Mat4::trs([1.0, 2.0, 3.0], [0.0, h, 0.0, h], [2.0, 2.0, 2.0]);
        let p = m.point([1.0, 0.0, 0.0]);
        assert!(
            (p.x - 1.0).abs() < 1e-6 && (p.y - 2.0).abs() < 1e-6 && (p.z - 1.0).abs() < 1e-6,
            "{p:?}"
        );
        assert_eq!(Mat4::IDENTITY.mul(&m), m);
        assert_eq!(m.mul(&Mat4::IDENTITY), m);
    }

    #[test]
    fn normals_stay_perpendicular_under_non_uniform_scale() {
        let m = Mat4::trs([0.0; 3], [0.0, 0.0, 0.0, 1.0], [1.0, 4.0, 1.0]);
        // The plane x + y = 0 has normal (1, 1, 0); scaled, it is x + y/4 = 0.
        let n = m.normal_matrix().vector([1.0, 1.0, 0.0]).normalize();
        let along = m.point([1.0, -1.0, 0.0]);
        assert!(n.dot(along).abs() < 1e-6, "{n:?}");
    }

    #[test]
    fn a_mirror_has_a_negative_determinant_and_keeps_normals_outward() {
        // Mirrored in x, the outward normal at +x of a shape points to −x.
        let m = Mat4::trs([0.0; 3], [0.0, 0.0, 0.0, 1.0], [-1.0, 1.0, 1.0]);
        assert!(m.determinant3() < 0.0);
        assert_eq!(
            m.normal_matrix().vector([1.0, 0.0, 0.0]),
            Vec3::new(-1.0, 0.0, 0.0)
        );
        assert_eq!(
            m.normal_matrix().vector([0.0, 1.0, 0.0]),
            Vec3::new(0.0, 1.0, 0.0)
        );
    }
}
