//! # sameframe-audit (`render-audit`)
//!
//! Phase 1 of the project and its decision gate: render the same scene under
//! a matrix of variations and hash every AOV. Divergence is localised to a
//! pass *without touching renderer internals*.
//!
//! | Module        | Owns |
//! |---------------|------|
//! | [`plan`]      | the TOML audit plan and matrix expansion |
//! | [`driver`]    | the [`driver::RenderDriver`] trait + one module per renderer |
//! | [`store`]     | on-disk run directory layout (`runs/<plan>/<variation>/…`) |
//! | [`runner`]    | executes a plan: render → hash → persist → manifest |
//! | [`error`]     | the crate's error type |
//!
//! Adding a renderer = adding one file under `driver/` and one enum arm in
//! [`plan::DriverConfig`]. Nothing else changes.

pub mod driver;
pub mod error;
pub mod plan;
pub mod runner;
pub mod store;

pub use error::AuditError;
pub use plan::{AuditPlan, DriverConfig, Matrix};
pub use runner::{AuditSummary, run_plan};
