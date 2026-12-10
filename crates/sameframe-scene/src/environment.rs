//! Light from outside the scene: a sky, and optionally a sun.
//!
//! The sky is a gradient in the height of the direction a ray escapes in:
//! the zenith colour straight up, the horizon colour level with the ground,
//! blending linearly between them, and a single ground colour for every
//! direction below the horizon. "Up" is +y, as it is for the camera and for
//! OBJ files. A linear blend needs only `+ −` and `×`, so the sky is the same
//! on every platform; a physical sky model would need `exp` and `pow`.
//!
//! The sun is a distant light from one direction, with no size: it gives
//! hard shadows and is sampled exactly, with one shadow ray and no random
//! numbers. Its strength is the irradiance it delivers to a surface facing
//! it, in the same units as emitted radiance times area.

use serde::{Deserialize, Serialize};

use crate::math::Vec3;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Environment {
    #[serde(default)]
    pub sky: Sky,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sun: Option<Sun>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct Sky {
    #[serde(default)]
    pub zenith: Vec3,
    #[serde(default)]
    pub horizon: Vec3,
    #[serde(default)]
    pub ground: Vec3,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sun {
    /// The direction towards the sun. Scene loading scales it to unit
    /// length (see [`Environment::checked`]).
    pub direction: Vec3,
    /// Irradiance on a surface facing the sun.
    pub irradiance: Vec3,
}

impl Sky {
    /// A sky of one colour in every direction.
    #[must_use]
    pub const fn uniform(radiance: Vec3) -> Self {
        Self {
            zenith: radiance,
            horizon: radiance,
            ground: radiance,
        }
    }

    /// Radiance arriving from direction `dir`, which must be unit length.
    #[must_use]
    pub fn radiance(&self, dir: Vec3) -> Vec3 {
        if dir.y < 0.0 {
            self.ground
        } else {
            self.horizon + (self.zenith - self.horizon) * dir.y
        }
    }
}

impl Environment {
    /// The environment with the sun's direction scaled to unit length,
    /// or a message saying what is wrong with it: a sun with no direction,
    /// or a colour that is negative or not finite.
    pub fn checked(mut self) -> Result<Self, String> {
        let colours = [
            ("sky zenith", self.sky.zenith),
            ("sky horizon", self.sky.horizon),
            ("sky ground", self.sky.ground),
        ]
        .into_iter()
        .chain(self.sun.map(|s| ("sun irradiance", s.irradiance)));
        for (what, c) in colours {
            if c.to_array().iter().any(|x| !x.is_finite() || *x < 0.0) {
                return Err(format!("{what} must be finite and not negative, not {c:?}"));
            }
        }
        if let Some(sun) = &mut self.sun {
            let len = sun.direction.length();
            if !(len.is_finite() && len > 0.0) {
                return Err(format!(
                    "the sun's direction must be a non-zero vector, not {:?}",
                    sun.direction
                ));
            }
            sun.direction = sun.direction / len;
        }
        Ok(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sky_blends_from_horizon_to_zenith_and_is_flat_below() {
        let sky = Sky {
            zenith: Vec3::new(0.25, 0.5, 1.0),
            horizon: Vec3::new(1.0, 1.0, 1.0),
            ground: Vec3::new(0.1, 0.1, 0.1),
        };
        assert_eq!(sky.radiance(Vec3::new(0.0, 1.0, 0.0)), sky.zenith);
        assert_eq!(sky.radiance(Vec3::new(1.0, 0.0, 0.0)), sky.horizon);
        assert_eq!(
            sky.radiance(Vec3::new(0.0, 0.5, 0.8)),
            Vec3::new(0.625, 0.75, 1.0)
        );
        assert_eq!(sky.radiance(Vec3::new(0.0, -0.1, 1.0)), sky.ground);
        let one = Sky::uniform(Vec3::ONE);
        assert_eq!(one.radiance(Vec3::new(0.0, 0.3, 0.9)), Vec3::ONE);
    }

    #[test]
    fn checking_normalises_the_sun_and_refuses_nonsense() {
        let env = Environment {
            sky: Sky::default(),
            sun: Some(Sun {
                direction: Vec3::new(0.0, 3.0, 4.0),
                irradiance: Vec3::ONE,
            }),
        };
        let ok = env.checked().expect("valid");
        assert_eq!(ok.sun.expect("sun").direction, Vec3::new(0.0, 0.6, 0.8));

        let mut no_direction = env;
        no_direction.sun = Some(Sun {
            direction: Vec3::ZERO,
            irradiance: Vec3::ONE,
        });
        assert!(no_direction.checked().is_err());
        let mut negative = env;
        negative.sky.ground = Vec3::new(0.0, -1.0, 0.0);
        assert!(
            negative
                .checked()
                .expect_err("negative")
                .contains("sky ground")
        );
    }

    #[test]
    fn json_names_every_field() {
        let env: Environment = serde_json::from_str(
            r#"{ "sky": { "zenith": {"x":0,"y":0,"z":1}, "horizon": {"x":1,"y":1,"z":1},
                          "ground": {"x":0,"y":0,"z":0} },
                 "sun": { "direction": {"x":0,"y":1,"z":0}, "irradiance": {"x":5,"y":5,"z":5} } }"#,
        )
        .expect("parses");
        assert_eq!(env.sun.expect("sun").irradiance, Vec3::new(5.0, 5.0, 5.0));
        assert!(serde_json::from_str::<Environment>(r#"{ "sky": {}, "moon": 1 }"#).is_err());
    }
}
