//! # sameframe-scene
//!
//! | Module       | Owns |
//! |--------------|------|
//! | [`math`]     | `Vec3`, `Ray`, `Aabb` — **only** IEEE correctly-rounded ops (`+ − × ÷ √`) |
//! | [`geometry`] | triangles and ray–triangle intersection |
//! | [`material`] | diffuse, glossy and glass surfaces, emission, textures |
//! | [`normals`]  | smooth vertex normals, identical for any thread count |
//! | [`texture`]  | image textures and cut-out masks, sampled without `pow` |
//! | [`environment`] | sky and sun: light from outside the scene |
//! | [`camera`]   | pinhole camera with a precomputed image-plane extent |
//! | [`scene`]    | the [`Scene`] container and light list |
//! | [`builtin`]  | reproducible test scenes (Cornell box, with and without smooth spheres) |
//! | [`obj`]      | Wavefront OBJ and MTL import |
//! | [`gltf`]     | glTF 2.0 import (`.gltf`, `.glb`) |
//! | [`load`]     | loading a scene by name: built-in, `.obj` or `.json` |
//!
//! ## Why "only correctly-rounded ops"?
//! IEEE-754 requires `+ − × ÷ √` to be correctly rounded, so they give the
//! same bits on every conforming CPU and GPU. `sin`, `cos`, `pow`, `exp`, `tan`
//! come from the platform's libm (glibc, MSVC CRT, Apple libm) or the GPU's
//! approximate intrinsics and **are not** bit-identical across platforms. The
//! reproducible path therefore avoids them entirely (e.g. the camera stores
//! `tan(fov/2)` as data; hemisphere sampling uses a trig-free mapping).

pub mod builtin;
pub mod camera;
pub mod environment;
pub mod geometry;
pub mod gltf;
pub mod load;
pub mod material;
pub mod math;
pub mod normals;
pub mod obj;
pub mod scene;
pub mod texture;

pub use camera::Camera;
pub use environment::{Environment, Sky, Sun};
pub use geometry::{Hit, Triangle};
pub use material::{Material, Surface};
pub use math::{Aabb, Ray, Vec3};
pub use scene::Scene;
