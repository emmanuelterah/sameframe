//! # sameframe-image
//!
//! In-memory AOVs and the file formats they travel in. Every reader converts
//! into the canonical layout that `sameframe-hash` defines (row-major,
//! top-left origin, interleaved `f32`), so a digest never depends on the
//! container format.
//!
//! | Module      | Owns |
//! |-------------|------|
//! | [`aov`]     | [`Aov`] and [`AovSet`] buffers |
//! | [`io::exr`] | multilayer OpenEXR (Blender, Arnold, RenderMan output) |
//! | [`io::pfm`] | Portable Float Map — trivial lossless float storage for run directories |
//! | [`io::ppm`] | 8-bit previews (diff mosaics) |
//! | [`io::png`] | 8-bit PNG textures, decoded to RGBA |
//! | [`io::jpeg`] | JPEG textures, decoded the same on every platform |
//! | [`io::texture`] | reading a texture that may be either |

pub mod aov;
pub mod error;
pub mod io;

pub use aov::{Aov, AovSet};
pub use error::ImageError;
