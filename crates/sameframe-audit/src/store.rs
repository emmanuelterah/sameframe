//! Run-directory layout. One place defines every path, so tools never guess.
//!
//! ```text
//! <output_dir>/<plan>/
//! ├── plan.toml                 # copy of the plan that produced the runs
//! ├── summary.json              # list of run labels + plan metadata
//! └── <variation-label>/
//!     ├── manifest.json         # RunManifest
//!     ├── tiles.json            # per-pass TileDigests
//!     ├── passes/<pass>.f32     # raw little-endian pixels (shape in manifest)
//!     └── scratch/              # renderer output before normalisation
//! ```

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use sameframe_core::{PassName, RunManifest};
use sameframe_hash::TileDigests;
use sameframe_image::{Aov, io::raw};

use crate::error::AuditError;

pub const MANIFEST: &str = "manifest.json";
pub const TILES: &str = "tiles.json";
pub const PASSES_DIR: &str = "passes";
pub const SCRATCH_DIR: &str = "scratch";
pub const SUMMARY: &str = "summary.json";

#[derive(Debug, Clone)]
pub struct RunDir(pub PathBuf);

impl RunDir {
    #[must_use]
    pub fn manifest_path(&self) -> PathBuf {
        self.0.join(MANIFEST)
    }
    #[must_use]
    pub fn tiles_path(&self) -> PathBuf {
        self.0.join(TILES)
    }
    #[must_use]
    pub fn scratch(&self) -> PathBuf {
        self.0.join(SCRATCH_DIR)
    }
    #[must_use]
    pub fn pass_rel(pass: &PassName) -> String {
        format!("{PASSES_DIR}/{pass}.f32")
    }

    pub fn create(&self) -> Result<(), AuditError> {
        for d in [self.0.join(PASSES_DIR), self.scratch()] {
            std::fs::create_dir_all(&d).map_err(AuditError::io(&d))?;
        }
        Ok(())
    }

    pub fn write_pass(&self, pass: &PassName, aov: &Aov) -> Result<String, AuditError> {
        let rel = Self::pass_rel(pass);
        raw::write(&self.0.join(&rel), aov)?;
        Ok(rel)
    }

    pub fn write_manifest(&self, m: &RunManifest) -> Result<(), AuditError> {
        let p = self.manifest_path();
        std::fs::write(&p, m.to_json()?).map_err(AuditError::io(&p))
    }

    pub fn write_tiles(&self, tiles: &BTreeMap<PassName, TileDigests>) -> Result<(), AuditError> {
        let p = self.tiles_path();
        let json = serde_json::to_string(tiles).map_err(sameframe_core::CoreError::from)?;
        std::fs::write(&p, json).map_err(AuditError::io(&p))
    }

    pub fn read_manifest(&self) -> Result<RunManifest, AuditError> {
        let p = self.manifest_path();
        let s = std::fs::read_to_string(&p).map_err(AuditError::io(&p))?;
        Ok(RunManifest::from_json(&s)?)
    }

    pub fn read_tiles(&self) -> Result<BTreeMap<PassName, TileDigests>, AuditError> {
        let p = self.tiles_path();
        let s = std::fs::read_to_string(&p).map_err(AuditError::io(&p))?;
        Ok(serde_json::from_str(&s).map_err(sameframe_core::CoreError::from)?)
    }

    /// Loads one pass's pixels using the shape recorded in `manifest`.
    pub fn read_pass(
        &self,
        manifest: &RunManifest,
        pass: &PassName,
    ) -> Result<Option<Aov>, AuditError> {
        let Some(rec) = manifest.passes.get(pass) else {
            return Ok(None);
        };
        Ok(Some(raw::read(
            &self.0.join(&rec.file),
            rec.width,
            rec.height,
            rec.channels,
        )?))
    }
}

/// Lists run directories (those containing a manifest) under a plan directory, sorted.
pub fn list_runs(plan_dir: &Path) -> Result<Vec<RunDir>, AuditError> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(plan_dir).map_err(AuditError::io(plan_dir))? {
        let e = e.map_err(AuditError::io(plan_dir))?;
        if e.path().join(MANIFEST).is_file() {
            out.push(RunDir(e.path()));
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(out)
}
