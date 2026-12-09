//! Headerless little-endian `f32` dump. Shape lives in the run manifest.
//! Lossless for any channel count; the default pixel store of run directories.

use std::fs;
use std::path::Path;

use crate::aov::Aov;
use crate::error::ImageError;

pub fn write(path: &Path, aov: &Aov) -> Result<(), ImageError> {
    let mut out = Vec::with_capacity(aov.data.len() * 4);
    for &v in &aov.data {
        out.extend_from_slice(&v.to_le_bytes());
    }
    fs::write(path, out).map_err(|source| ImageError::Io {
        path: path.to_owned(),
        source,
    })
}

pub fn read(path: &Path, width: u32, height: u32, channels: u32) -> Result<Aov, ImageError> {
    let bytes = fs::read(path).map_err(|source| ImageError::Io {
        path: path.to_owned(),
        source,
    })?;
    if bytes.len() % 4 != 0 {
        return Err(ImageError::Malformed {
            format: "raw f32",
            path: path.to_owned(),
            reason: "length not a multiple of 4".into(),
        });
    }
    let data = bytes
        .chunks_exact(4)
        .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .collect();
    Aov::new(width, height, channels, data)
}
