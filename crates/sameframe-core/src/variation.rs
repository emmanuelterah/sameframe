//! One cell of an audit matrix: the knobs that were turned for a run.

use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Variation {
    /// Worker thread count (CPU) — `0` means "renderer default".
    pub threads: u32,
    /// Integrator seed passed to the renderer.
    pub seed: u64,
    /// Device string as the renderer understands it (`CPU`, `CUDA`, `OPTIX`, `METAL`, …).
    pub device: String,
    /// Repetition index: identical settings, rendered again.
    pub repeat: u32,
    /// Anything else (driver version, denoiser on/off, …). Sorted for stable hashing.
    #[serde(default)]
    pub extra: BTreeMap<String, String>,
}

impl Variation {
    /// A filesystem-safe, stable label, e.g. `cpu-t8-s0-r1`.
    #[must_use]
    pub fn label(&self) -> String {
        let mut s = format!(
            "{}-t{}-s{}-r{}",
            self.device.to_ascii_lowercase(),
            self.threads,
            self.seed,
            self.repeat
        );
        for (k, v) in &self.extra {
            s.push('-');
            s.push_str(&sanitize(k));
            s.push('=');
            s.push_str(&sanitize(v));
        }
        s
    }
}

impl fmt::Display for Variation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.label())
    }
}

fn sanitize(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn label_is_stable_and_safe() {
        let mut v = Variation {
            threads: 8,
            seed: 0,
            device: "CPU".into(),
            repeat: 1,
            extra: BTreeMap::new(),
        };
        v.extra.insert("driver".into(), "550.54/x".into());
        assert_eq!(v.label(), "cpu-t8-s0-r1-driver=550.54_x");
    }
}
