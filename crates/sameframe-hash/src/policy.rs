//! What counts as "the same value".

use serde::{Deserialize, Serialize};

/// The equivalence a digest encodes. The policy is mixed into the digest, so
/// digests made under different policies never compare equal by accident.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind")]
pub enum HashPolicy {
    /// Raw IEEE-754 bits. Distinguishes `-0.0`/`+0.0` and NaN payloads.
    BitExact,
    /// Default. All NaNs → one quiet NaN, `-0.0` → `+0.0`. Any remaining
    /// difference is a real numeric difference.
    #[default]
    Canonical,
    /// Canonical, then zero the lowest `drop_mantissa_bits` of the mantissa.
    /// For "near-identical" equivalence classes only — never for the
    /// determinism claim itself. Note: values straddling a quantisation
    /// boundary can still differ, so this is a coarse filter, not a metric.
    Quantised { drop_mantissa_bits: u8 },
}

const CANONICAL_NAN: u32 = 0x7fc0_0000;

impl HashPolicy {
    #[must_use]
    pub fn tag(&self) -> String {
        match self {
            Self::BitExact => "bit-exact".into(),
            Self::Canonical => "canonical".into(),
            Self::Quantised { drop_mantissa_bits } => format!("quantised-{drop_mantissa_bits}"),
        }
    }

    #[inline]
    #[must_use]
    pub fn canonicalise(&self, x: f32) -> u32 {
        match self {
            Self::BitExact => x.to_bits(),
            Self::Canonical => canonical_bits(x),
            Self::Quantised { drop_mantissa_bits } => {
                let b = canonical_bits(x);
                if x.is_nan() {
                    return b;
                }
                let k = u32::from((*drop_mantissa_bits).min(23));
                b & !((1u32 << k) - 1)
            }
        }
    }
}

#[inline]
fn canonical_bits(x: f32) -> u32 {
    if x.is_nan() {
        CANONICAL_NAN
    } else if x == 0.0 {
        0
    } else {
        x.to_bits()
    }
}
