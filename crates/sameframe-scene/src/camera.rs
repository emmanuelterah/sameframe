use serde::{Deserialize, Serialize};

use crate::math::{Ray, Vec3};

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
