//! Render-pass (AOV) names.
//!
//! Renderers name their passes differently (Cycles: `DiffDir`, `Combined`;
//! Arnold: `diffuse_direct`, `RGBA`). Inside sameframe every pass is referred
//! to by a canonical lowercase snake_case [`PassName`]; driver crates map the
//! renderer's native names onto these.

use std::fmt;

use serde::{Deserialize, Serialize};

#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PassName(String);

impl PassName {
    /// Canonicalises `raw` (trim, lowercase, spaces/dots/dashes → `_`).
    #[must_use]
    pub fn new(raw: &str) -> Self {
        let s: String = raw
            .trim()
            .chars()
            .map(|c| match c {
                ' ' | '.' | '-' => '_',
                c => c.to_ascii_lowercase(),
            })
            .collect();
        Self(s)
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for PassName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "PassName({})", self.0)
    }
}

impl fmt::Display for PassName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl From<&str> for PassName {
    fn from(s: &str) -> Self {
        Self::new(s)
    }
}

/// Canonical names used by the built-in pipelines.
pub mod well_known {
    pub const BEAUTY: &str = "beauty";
    pub const ALBEDO: &str = "albedo";
    pub const NORMAL: &str = "normal";
    pub const DEPTH: &str = "depth";
    pub const DIFFUSE_DIRECT: &str = "diffuse_direct";
    pub const DIFFUSE_INDIRECT: &str = "diffuse_indirect";
    pub const GLOSSY_DIRECT: &str = "glossy_direct";
    pub const GLOSSY_INDIRECT: &str = "glossy_indirect";
    pub const TRANSMISSION_DIRECT: &str = "transmission_direct";
    pub const TRANSMISSION_INDIRECT: &str = "transmission_indirect";
    pub const EMISSION: &str = "emission";
    pub const ENVIRONMENT: &str = "environment";
    pub const SAMPLE_COUNT: &str = "sample_count";
    pub const DENOISED: &str = "denoised";
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonicalises() {
        assert_eq!(PassName::new(" Diffuse-Direct ").as_str(), "diffuse_direct");
        assert_eq!(
            PassName::new("ViewLayer.Combined").as_str(),
            "viewlayer_combined"
        );
    }
}
