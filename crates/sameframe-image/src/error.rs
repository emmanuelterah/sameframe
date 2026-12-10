use std::path::PathBuf;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum ImageError {
    #[error("I/O error on {path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },

    #[error("OpenEXR error on {path}: {source}")]
    Exr {
        path: PathBuf,
        source: exr::error::Error,
    },

    #[error("malformed {format} file {path}: {reason}")]
    Malformed {
        format: &'static str,
        path: PathBuf,
        reason: String,
    },

    #[error("PNG error on {path}: {source}")]
    Png {
        path: PathBuf,
        source: ::png::DecodingError,
    },

    #[error("JPEG error on {path}: {source}")]
    Jpeg {
        path: PathBuf,
        source: jpeg_decoder::Error,
    },

    #[error("dimension mismatch: {0}")]
    Dimensions(String),
}
