//! # sameframe-core
//!
//! The shared vocabulary of the project. Every other crate speaks in these
//! types, so this crate is intentionally small, dependency-light and free of
//! I/O, rendering or hashing logic.
//!
//! | Module       | Owns                                                        |
//! |--------------|-------------------------------------------------------------|
//! | [`digest`]   | the 32-byte content digest value type                       |
//! | [`pass`]     | names of render passes / AOVs                               |
//! | [`pipeline`] | the ordered stage graph that the bisector walks             |
//! | [`variation`]| one point in an audit matrix (threads, seed, device, …)     |
//! | [`manifest`] | the on-disk record of one render run                        |
//! | [`error`]    | the crate's error type                                      |

pub mod digest;
pub mod error;
pub mod manifest;
pub mod pass;
pub mod pipeline;
pub mod variation;

pub use digest::Digest;
pub use error::CoreError;
pub use manifest::{HostInfo, PassRecord, RendererInfo, RunManifest, SceneRef};
pub use pass::PassName;
pub use pipeline::{Pipeline, Stage};
pub use variation::Variation;
