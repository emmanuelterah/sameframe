//! Equivalence classes across many runs, and which axis explains them.

use std::collections::{BTreeMap, BTreeSet};

use sameframe_core::{Digest, PassName, RunManifest};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AxisExplanation {
    pub axis: String,
    /// True if every run sharing a value on this axis lands in the same class
    /// (i.e. the class is a function of this axis).
    pub determines_class: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PassClasses {
    pub pass: PassName,
    /// Class letter per run id (`A`, `B`, …), assigned in order of first appearance.
    pub class_of: BTreeMap<String, String>,
    pub n_classes: usize,
    /// Fraction of runs outside the majority class.
    pub divergence_rate: f64,
    /// True if two runs with identical (threads, seed, device) disagree —
    /// genuine run-to-run nondeterminism.
    pub nondeterministic_repeats: bool,
    pub axes: Vec<AxisExplanation>,
}

fn class_letter(i: usize) -> String {
    let mut s = String::new();
    let mut n = i;
    loop {
        s.insert(0, char::from(b'A' + u8::try_from(n % 26).unwrap_or(0)));
        if n < 26 {
            break;
        }
        n = n / 26 - 1;
    }
    s
}

/// Classifies every pass that appears in any manifest. Runs are processed in
/// the given order (callers should sort for stable letters).
#[must_use]
#[allow(clippy::cast_precision_loss)]
pub fn classify(runs: &[RunManifest]) -> Vec<PassClasses> {
    let passes: BTreeSet<&PassName> = runs.iter().flat_map(|m| m.passes.keys()).collect();
    let mut out = Vec::new();
    for pass in passes {
        let mut letters: BTreeMap<Digest, String> = BTreeMap::new();
        let mut order: Vec<Digest> = Vec::new();
        let mut class_of = BTreeMap::new();
        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        for m in runs {
            let Some(rec) = m.passes.get(pass) else {
                continue;
            };
            let letter = letters
                .entry(rec.digest)
                .or_insert_with(|| {
                    order.push(rec.digest);
                    class_letter(order.len() - 1)
                })
                .clone();
            *counts.entry(letter.clone()).or_default() += 1;
            class_of.insert(m.run_id.clone(), letter);
        }
        let total: usize = counts.values().sum();
        let majority = counts.values().copied().max().unwrap_or(0);

        let key_of = |m: &RunManifest, axis: &str| -> String {
            let v = &m.variation;
            match axis {
                "threads" => v.threads.to_string(),
                "seed" => v.seed.to_string(),
                "device" => v.device.clone(),
                "repeat" => v.repeat.to_string(),
                "config" => format!("{}|{}|{}|{:?}", v.threads, v.seed, v.device, v.extra),
                "host" => format!("{}-{}", m.host.os, m.host.arch),
                _ => String::new(),
            }
        };
        let determines = |axis: &str| -> bool {
            let mut seen: BTreeMap<String, &String> = BTreeMap::new();
            for m in runs {
                let Some(c) = class_of.get(&m.run_id) else {
                    continue;
                };
                if let Some(prev) = seen.insert(key_of(m, axis), c) {
                    if prev != c {
                        return false;
                    }
                }
            }
            true
        };
        let axes = ["threads", "seed", "device", "host", "repeat"]
            .iter()
            .map(|a| AxisExplanation {
                axis: (*a).to_owned(),
                determines_class: letters.len() > 1 && determines(a),
            })
            .collect();
        out.push(PassClasses {
            pass: pass.clone(),
            n_classes: letters.len(),
            divergence_rate: if total > 0 {
                (total - majority) as f64 / total as f64
            } else {
                0.0
            },
            nondeterministic_repeats: !determines("config"),
            class_of,
            axes,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters() {
        assert_eq!(class_letter(0), "A");
        assert_eq!(class_letter(25), "Z");
        assert_eq!(class_letter(26), "AA");
    }
}
