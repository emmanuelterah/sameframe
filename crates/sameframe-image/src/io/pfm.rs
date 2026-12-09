//! Portable Float Map (`Pf` = 1 channel, `PF` = 3 channels).
//!
//! PFM stores rows bottom-to-top; we flip on read/write so the in-memory
//! layout is always top-left origin. Little-endian (negative scale) on write.
//! Used as the lossless pixel store inside run directories.

use std::fs;
use std::path::Path;

use crate::aov::Aov;
use crate::error::ImageError;

pub fn write(path: &Path, aov: &Aov) -> Result<(), ImageError> {
    let (tag, ch) = match aov.channels {
        1 => ("Pf", 1),
        3 => ("PF", 3),
        n => {
            return Err(ImageError::Dimensions(format!(
                "PFM supports 1 or 3 channels, got {n}; store as multiple passes or EXR"
            )));
        }
    };
    let mut out = format!("{tag}\n{} {}\n-1.0\n", aov.width, aov.height).into_bytes();
    let row = aov.width as usize * ch;
    for y in (0..aov.height as usize).rev() {
        for &v in &aov.data[y * row..(y + 1) * row] {
            out.extend_from_slice(&v.to_le_bytes());
        }
    }
    fs::write(path, out).map_err(|source| ImageError::Io {
        path: path.to_owned(),
        source,
    })
}

pub fn read(path: &Path) -> Result<Aov, ImageError> {
    let bytes = fs::read(path).map_err(|source| ImageError::Io {
        path: path.to_owned(),
        source,
    })?;
    let bad = |reason: &str| ImageError::Malformed {
        format: "PFM",
        path: path.to_owned(),
        reason: reason.to_owned(),
    };

    // Header: three whitespace-separated tokens (+ width/height), then one whitespace byte.
    let mut tokens = Vec::new();
    let mut i = 0;
    while tokens.len() < 4 {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let start = i;
        while i < bytes.len() && !bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if start == i {
            return Err(bad("truncated header"));
        }
        tokens.push(std::str::from_utf8(&bytes[start..i]).map_err(|_| bad("non-UTF8 header"))?);
    }
    i += 1; // single whitespace after scale
    let channels = match tokens[0] {
        "Pf" => 1u32,
        "PF" => 3,
        _ => return Err(bad("magic must be Pf or PF")),
    };
    let width: u32 = tokens[1].parse().map_err(|_| bad("width"))?;
    let height: u32 = tokens[2].parse().map_err(|_| bad("height"))?;
    let scale: f32 = tokens[3].parse().map_err(|_| bad("scale"))?;
    let little = scale < 0.0;

    let n = width as usize * height as usize * channels as usize;
    let body = bytes
        .get(i..i + n * 4)
        .ok_or_else(|| bad("truncated pixel data"))?;
    let mut data = vec![0.0f32; n];
    let row = width as usize * channels as usize;
    for (file_row, chunk) in body.chunks_exact(row * 4).enumerate() {
        let y = height as usize - 1 - file_row;
        for (x, b) in chunk.chunks_exact(4).enumerate() {
            let arr = [b[0], b[1], b[2], b[3]];
            data[y * row + x] = if little {
                f32::from_le_bytes(arr)
            } else {
                f32::from_be_bytes(arr)
            };
        }
    }
    Aov::new(width, height, channels, data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_is_bit_exact() {
        let dir = tempfile::tempdir().expect("tempdir");
        let p = dir.path().join("x.pfm");
        let data: Vec<f32> = (0..2 * 3 * 3).map(|i| i as f32 * 0.1 - 0.25).collect();
        let a = Aov::new(2, 3, 3, data).expect("aov");
        write(&p, &a).expect("write");
        let b = read(&p).expect("read");
        assert_eq!(
            a.data.iter().map(|x| x.to_bits()).collect::<Vec<_>>(),
            b.data.iter().map(|x| x.to_bits()).collect::<Vec<_>>()
        );
        assert!(a.same_shape(&b));
    }
}
