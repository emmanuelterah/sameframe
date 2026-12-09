use thiserror::Error;

/// Errors raised by the domain layer. Kept deliberately small: anything
/// involving files, processes or GPUs belongs to the crate that does the I/O.
#[derive(Debug, Error)]
pub enum CoreError {
    #[error("invalid digest: {0:?} (expected 64 hex characters)")]
    InvalidDigest(String),

    #[error("pipeline references unknown stage {0:?}")]
    UnknownStage(String),

    #[error("pass {0:?} appears in more than one pipeline stage")]
    DuplicatePass(String),

    #[error("manifest JSON: {0}")]
    Json(#[from] serde_json::Error),
}
