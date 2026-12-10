//! Reading a texture that may be PNG or JPEG.

use std::io::Cursor;
use std::path::Path;

use super::jpeg;
use super::png::{self, Rgba8};
use crate::error::ImageError;

/// Decodes a PNG or JPEG texture, recognising the format by its first
/// bytes rather than by a file extension.
pub fn decode_texture(bytes: &[u8], path: &Path) -> Result<Rgba8, ImageError> {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        png::decode(Cursor::new(bytes), path)
    } else if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        jpeg::decode(bytes, path)
    } else {
        Err(ImageError::Malformed {
            format: "texture",
            path: path.to_owned(),
            reason: "not a PNG or JPEG file".into(),
        })
    }
}

/// Reads a PNG or JPEG texture file.
pub fn read_texture(path: &Path) -> Result<Rgba8, ImageError> {
    let bytes = std::fs::read(path).map_err(|source| ImageError::Io {
        path: path.to_owned(),
        source,
    })?;
    decode_texture(&bytes, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_format_is_recognised_by_its_first_bytes() {
        let jpeg = include_bytes!("testdata/ramp.jpg");
        assert_eq!(
            decode_texture(jpeg, Path::new("no-extension"))
                .expect("jpeg")
                .width,
            16
        );
        let e = decode_texture(b"GIF89a", Path::new("x.gif")).expect_err("not supported");
        assert!(e.to_string().contains("not a PNG or JPEG"), "{e}");
    }
}
