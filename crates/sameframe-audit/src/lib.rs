//! # sameframe-audit (`render-audit`)
//!
//! Renders the same scene under a matrix of variations (threads, seeds,
//! devices, repeats) and fingerprints every render pass, so that divergence
//! can be traced to a pass *without touching the renderer's internals*.
//!
//! | Module        | Owns |
//! |---------------|------|
//! | [`plan`]      | the TOML audit plan and matrix expansion |
//! | [`driver`]    | the [`driver::RenderDriver`] trait + one module per renderer |
//! | [`host`]      | what a run records about the machine and the scene file |
//! | [`store`]     | on-disk run directory layout (`runs/<plan>/<variation>/…`) |
//! | [`runner`]    | executes a plan: render → hash → persist → manifest |
//! | [`error`]     | the crate's error type |
//!
//! Adding a renderer = adding one file under `driver/` and one enum arm in
//! [`plan::DriverConfig`]. Nothing else changes.

pub mod driver;
pub mod error;
pub mod host;
pub mod plan;
pub mod runner;
pub mod store;

pub use error::AuditError;
pub use plan::{AuditPlan, DriverConfig, Matrix};
pub use runner::{AuditSummary, run_plan};
