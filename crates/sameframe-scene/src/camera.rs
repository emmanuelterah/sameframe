use serde::{Deserialize, Serialize};

use crate::geometry::Triangle;
use crate::math::{Aabb, Ray, Vec3};

/// Pinhole camera. `tan_half_fov` is stored as data rather than computed
/// from degrees, because `tan` is not bit-reproducible across platforms.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Camera {
    pub position: Vec3,
    pub look_at: Vec3,
    pub up: Vec3,
    pub tan_half_fov: f32,
}

impl Camera {
    /// A camera that looks at `triangles` from the front (along −z, y up)
    /// and fits their bounding box in view.
    #[must_use]
    pub fn framing(triangles: &[Triangle]) -> Self {
        let bounds = triangles
            .iter()
            .fold(Aabb::EMPTY, |b, t| b.union(t.bounds()));
        let centre = bounds.centroid();
        let radius = ((bounds.max - bounds.min) * 0.5).length().max(1e-3);
        // tan(22.5°), stored as data because `tan` is not reproducible.
        let tan_half_fov = 0.414_213_57_f32;
        let distance = radius / tan_half_fov * 1.1;
        Self {
            position: centre + Vec3::new(0.0, 0.0, distance),
            look_at: centre,
            up: Vec3::new(0.0, 1.0, 0.0),
            tan_half_fov,
        }
    }

    /// Ray through normalised image coordinates `(sx, sy) ∈ [0,1)²`,
    /// `(0,0)` = top-left.
    #[must_use]
    pub fn ray(&self, sx: f32, sy: f32, aspect: f32) -> Ray {
        let forward = (self.look_at - self.position).normalize();
        let right = forward.cross(self.up).normalize();
        let up = right.cross(forward);
        let px = (2.0 * sx - 1.0) * self.tan_half_fov * aspect;
        let py = (1.0 - 2.0 * sy) * self.tan_half_fov;
        let dir = (forward + right * px + up * py).normalize();
        Ray {
            origin: self.position,
            dir,
        }
    }
}
