//! PNG textures, decoded to 8-bit RGBA.
//!
//! PNG is lossless, so decoding is exact and the same everywhere. Every
//! colour type is converted to four 8-bit channels: palettes are expanded,
//! greyscale is copied into red, green and blue, and 16-bit images keep
//! their high byte. Images without an alpha channel get alpha 255, and
//! [`Rgba8::has_alpha`] records whether the file had one.

use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use ::png::{ColorType, Decoder, Transformations};

use crate::error::ImageError;

/// An 8-bit RGBA image, rows from the top.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rgba8 {
    pub width: u32,
    pub height: u32,
    /// `width * height` texels, row-major from the top-left.
    pub texels: Vec<[u8; 4]>,
    /// Whether the file carried alpha (an alpha channel or a transparent
    /// colour), rather than alpha being filled in as 255.
    pub has_alpha: bool,
}

/// Reads a PNG file.
pub fn read_rgba8(path: &Path) -> Result<Rgba8, ImageError> {
    let file = File::open(path).map_err(|source| ImageError::Io {
        path: path.to_owned(),
        source,
    })?;
    decode(BufReader::new(file), path)
}

/// Decodes PNG bytes from any reader; `path` is only used in errors.
pub fn decode(r: impl std::io::BufRead + std::io::Seek, path: &Path) -> Result<Rgba8, ImageError> {
    let png_err = |source| ImageError::Png {
        path: path.to_owned(),
        source,
    };
    let mut decoder = Decoder::new(r);
    decoder.set_transformations(Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().map_err(png_err)?;
    let size = reader
        .output_buffer_size()
        .ok_or_else(|| ImageError::Malformed {
            format: "PNG",
            path: path.to_owned(),
            reason: "image too large".into(),
        })?;
    let mut buf = vec![0u8; size];
    let info = reader.next_frame(&mut buf).map_err(png_err)?;
    let (width, height) = (info.width, info.height);
    let channels: usize = match info.color_type {
        ColorType::Grayscale => 1,
        ColorType::GrayscaleAlpha => 2,
        ColorType::Rgb => 3,
        ColorType::Rgba => 4,
        ColorType::Indexed => {
            return Err(ImageError::Malformed {
                format: "PNG",
                path: path.to_owned(),
                reason: "palette was not expanded".into(),
            });
        }
    };
    let row = info.line_size;
    let mut texels = Vec::with_capacity((width as usize) * (height as usize));
    for y in 0..height as usize {
        let line = &buf[y * row..y * row + width as usize * channels];
        for p in line.chunks_exact(channels) {
            texels.push(match *p {
                [g] => [g, g, g, 255],
                [g, a] => [g, g, g, a],
                [r, g, b] => [r, g, b, 255],
                [r, g, b, a] => [r, g, b, a],
                _ => unreachable!("chunks_exact gives 1 to 4 channels"),
            });
        }
    }
    Ok(Rgba8 {
        width,
        height,
        texels,
        has_alpha: channels == 2 || channels == 4,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encode(
        width: u32,
        height: u32,
        color: ColorType,
        depth: ::png::BitDepth,
        data: &[u8],
    ) -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut e = ::png::Encoder::new(&mut out, width, height);
            e.set_color(color);
            e.set_depth(depth);
            let mut w = e.write_header().expect("header");
            w.write_image_data(data).expect("data");
        }
        out
    }

    fn read(bytes: &[u8]) -> Rgba8 {
        decode(std::io::Cursor::new(bytes), Path::new("test.png")).expect("decodes")
    }

    #[test]
    fn every_colour_type_becomes_rgba() {
        use ::png::BitDepth::Eight;
        let g = read(&encode(2, 1, ColorType::Grayscale, Eight, &[10, 200]));
        assert_eq!(g.texels, [[10, 10, 10, 255], [200, 200, 200, 255]]);
        assert!(!g.has_alpha);
        let ga = read(&encode(1, 1, ColorType::GrayscaleAlpha, Eight, &[7, 8]));
        assert_eq!(ga.texels, [[7, 7, 7, 8]]);
        assert!(ga.has_alpha);
        let rgb = read(&encode(1, 2, ColorType::Rgb, Eight, &[1, 2, 3, 4, 5, 6]));
        assert_eq!(rgb.texels, [[1, 2, 3, 255], [4, 5, 6, 255]]);
        let rgba = read(&encode(1, 1, ColorType::Rgba, Eight, &[1, 2, 3, 4]));
        assert_eq!(rgba.texels, [[1, 2, 3, 4]]);
    }

    #[test]
    fn sixteen_bit_keeps_the_high_byte() {
        let img = read(&encode(
            1,
            1,
            ColorType::Grayscale,
            ::png::BitDepth::Sixteen,
            &[0xAB, 0xCD],
        ));
        assert_eq!(img.texels, [[0xAB, 0xAB, 0xAB, 255]]);
    }

    #[test]
    fn garbage_is_an_error() {
        assert!(decode(std::io::Cursor::new(b"not a png"), Path::new("x.png")).is_err());
    }
}
