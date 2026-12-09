//! 8-bit binary PPM writer for previews and diff mosaics. Not used for data.

use std::fs;
use std::path::Path;

use crate::error::ImageError;

/// Writes `rgb` (`width*height*3` bytes, top-left origin) as P6.
pub fn write_rgb8(path: &Path, width: u32, height: u32, rgb: &[u8]) -> Result<(), ImageError> {
    if rgb.len() != (width * height * 3) as usize {
        return Err(ImageError::Dimensions("PPM buffer length".into()));
    }
    let mut out = format!("P6\n{width} {height}\n255\n").into_bytes();
    out.extend_from_slice(rgb);
    fs::write(path, out).map_err(|source| ImageError::Io {
        path: path.to_owned(),
        source,
    })
}
