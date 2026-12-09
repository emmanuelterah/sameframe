//! Multilayer OpenEXR reader.
//!
//! Renderers write one EXR with channels named `<layer>.<pass>.<component>`
//! (Blender: `ViewLayer.DiffDir.R`). We group channels by everything before
//! the final `.`, order components canonically (R,G,B,A / X,Y,Z / U,V,W /
//! single-letter others alphabetically), convert f16/u32 to f32, and return
//! one [`Aov`] per group keyed by the raw group name. Mapping raw names to
//! canonical pass names is the *driver's* job (see `sameframe-audit`).

use std::collections::BTreeMap;
use std::path::Path;

use exr::prelude::*;

use crate::aov::Aov;
use crate::error::ImageError;

fn component_rank(c: &str) -> (u8, String) {
    let order = ["R", "G", "B", "A", "X", "Y", "Z", "U", "V", "W"];
    match order.iter().position(|o| o.eq_ignore_ascii_case(c)) {
        Some(i) => (u8::try_from(i).unwrap_or(u8::MAX), String::new()),
        None => (u8::MAX, c.to_owned()),
    }
}

/// Reads every layer and channel group of an EXR file.
pub fn read_groups(path: &Path) -> std::result::Result<BTreeMap<String, Aov>, ImageError> {
    let err = |source| ImageError::Exr {
        path: path.to_owned(),
        source,
    };
    let image = read()
        .no_deep_data()
        .largest_resolution_level()
        .all_channels()
        .all_layers()
        .all_attributes()
        .from_file(path)
        .map_err(err)?;

    let mut out = BTreeMap::new();
    for layer in &image.layer_data {
        let size = layer.size;
        let width = u32::try_from(size.width()).unwrap_or(0);
        let height = u32::try_from(size.height()).unwrap_or(0);
        let layer_prefix = layer
            .attributes
            .layer_name
            .as_ref()
            .map(|n| format!("{n}."));

        // group name -> [(component, samples)]
        let mut groups: BTreeMap<String, Vec<(String, Vec<f32>)>> = BTreeMap::new();
        for ch in &layer.channel_data.list {
            let full = format!("{}{}", layer_prefix.clone().unwrap_or_default(), ch.name);
            let (group, comp) = match full.rfind('.') {
                Some(i) => (full[..i].to_owned(), full[i + 1..].to_owned()),
                None => (String::new(), full.clone()),
            };
            let samples: Vec<f32> = ch.sample_data.values_as_f32().collect();
            groups.entry(group).or_default().push((comp, samples));
        }

        for (group, mut comps) in groups {
            comps.sort_by_key(|(c, _)| component_rank(c));
            let channels = u32::try_from(comps.len()).unwrap_or(0);
            let n = (width * height) as usize;
            let mut data = vec![0.0f32; n * comps.len()];
            for (ci, (_, samples)) in comps.iter().enumerate() {
                if samples.len() != n {
                    return Err(ImageError::Malformed {
                        format: "EXR",
                        path: path.to_owned(),
                        reason: format!("channel group {group:?} has subsampled channels"),
                    });
                }
                for (p, &v) in samples.iter().enumerate() {
                    data[p * comps.len() + ci] = v;
                }
            }
            let name = if group.is_empty() {
                "default".to_owned()
            } else {
                group
            };
            out.insert(name, Aov::new(width, height, channels, data)?);
        }
    }
    Ok(out)
}
