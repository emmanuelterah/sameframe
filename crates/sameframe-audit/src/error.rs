use std::path::PathBuf;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum AuditError {
    #[error("reading plan {path}: {source}")]
    PlanIo {
        path: PathBuf,
        source: std::io::Error,
    },

    #[error("parsing plan {path}: {source}")]
    PlanParse {
        path: PathBuf,
        source: toml::de::Error,
    },

    #[error("invalid plan: {0}")]
    InvalidPlan(String),

    #[error("renderer process {program:?} failed to start: {source}")]
    Spawn {
        program: String,
        source: std::io::Error,
    },

    #[error("renderer exited with {status}; last stderr lines:\n{stderr_tail}")]
    RendererFailed { status: String, stderr_tail: String },

    #[error("renderer produced no output at {0}")]
    MissingOutput(PathBuf),

    #[error(transparent)]
    Image(#[from] sameframe_image::ImageError),

    #[error(transparent)]
    Core(#[from] sameframe_core::CoreError),

    #[error(transparent)]
    Scene(#[from] sameframe_scene::load::LoadError),

    #[error("I/O on {path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
}

impl AuditError {
    pub(crate) fn io(path: impl Into<PathBuf>) -> impl FnOnce(std::io::Error) -> Self {
        let path = path.into();
        move |source| Self::Io { path, source }
    }
}
