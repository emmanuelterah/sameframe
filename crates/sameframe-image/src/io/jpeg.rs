//! JPEG textures, decoded to 8-bit RGBA.
//!
//! JPEG is lossy: the bytes in the file describe the image only through an
//! inverse cosine transform and a colour conversion, which decoders are free
//! to compute differently. This one uses `jpeg-decoder` with its
//! `platform_independent` feature, which leaves out the SIMD versions of
//! those steps: the scalar code that remains works in integer and plain
//! `f32` arithmetic, so a file decodes to the same bytes on every platform.
//! The bytes may still differ from what another decoder gives.

use std::io::Cursor;
use std::path::Path;

use jpeg_decoder::{Decoder, PixelFormat};

use super::png::Rgba8;
use crate::error::ImageError;

/// Decodes JPEG bytes; `path` is only used in errors.
pub fn decode(bytes: &[u8], path: &Path) -> Result<Rgba8, ImageError> {
    let mut decoder = Decoder::new(Cursor::new(bytes));
    let pixels = decoder.decode().map_err(|source| ImageError::Jpeg {
        path: path.to_owned(),
        source,
    })?;
    let malformed = |reason: &str| ImageError::Malformed {
        format: "JPEG",
        path: path.to_owned(),
        reason: reason.into(),
    };
    let info = decoder
        .info()
        .ok_or_else(|| malformed("no image information"))?;
    let texels: Vec<[u8; 4]> = match info.pixel_format {
        PixelFormat::L8 => pixels.iter().map(|&g| [g, g, g, 255]).collect(),
        PixelFormat::RGB24 => pixels
            .chunks_exact(3)
            .map(|p| [p[0], p[1], p[2], 255])
            .collect(),
        PixelFormat::L16 | PixelFormat::CMYK32 => {
            return Err(malformed("only greyscale and colour JPEGs are supported"));
        }
    };
    if texels.len() != usize::from(info.width) * usize::from(info.height) {
        return Err(malformed("pixel count does not match the size"));
    }
    Ok(Rgba8 {
        width: u32::from(info.width),
        height: u32::from(info.height),
        texels,
        has_alpha: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 16×8 baseline JPEG with 4:2:0 chroma subsampling, made with Pillow
    /// at quality 75: red rises to the right, green downwards, and blue
    /// falls to the right.
    const RAMP: &[u8] = include_bytes!("testdata/ramp.jpg");

    #[test]
    fn a_colour_ramp_decodes_close_to_its_source_and_always_the_same() {
        let img = decode(RAMP, Path::new("ramp.jpg")).expect("decodes");
        assert_eq!((img.width, img.height), (16, 8));
        assert!(!img.has_alpha);
        for (i, t) in img.texels.iter().enumerate() {
            let (x, y) = ((i % 16) as i32, (i / 16) as i32);
            let want = [x * 17, y * 36, 255 - x * 12];
            for c in 0..3 {
                assert!((i32::from(t[c]) - want[c]).abs() <= 32, "texel {i}: {t:?}");
            }
            assert_eq!(t[3], 255);
        }
        // Pinned FNV-1a hash of the decoded bytes: CI runs this on every
        // operating system, so a decoder that rounds differently anywhere
        // fails here.
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for b in img.texels.iter().flat_map(|t| t.iter()) {
            h = (h ^ u64::from(*b)).wrapping_mul(0x0000_0100_0000_01b3);
        }
        assert_eq!(h, RAMP_HASH, "{h:#x}");
    }

    const RAMP_HASH: u64 = 0x50ff_b1ca_9784_ffb2;
}
