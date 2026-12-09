//! Per-tile digests: spatial localisation from hashes alone.
//!
//! Comparing two `TileDigests` tells the bisector *where* in the frame two
//! runs differ (e.g. "only tiles touching the glass", "only the bottom-right
//! render bucket") before any pixels are loaded.

use sameframe_core::Digest;
use serde::{Deserialize, Serialize};

use crate::{HashPolicy, PixelView};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TileDigests {
    pub tile_size: u32,
    pub tiles_x: u32,
    pub tiles_y: u32,
    /// Row-major, `tiles_x * tiles_y` entries.
    pub digests: Vec<Digest>,
}

impl TileDigests {
    /// Indices `(tx, ty)` of tiles whose digests differ.
    #[must_use]
    pub fn diff(&self, other: &Self) -> Option<Vec<(u32, u32)>> {
        if self.tile_size != other.tile_size
            || self.tiles_x != other.tiles_x
            || self.tiles_y != other.tiles_y
        {
            return None;
        }
        Some(
            self.digests
                .iter()
                .zip(&other.digests)
                .enumerate()
                .filter(|(_, (a, b))| a != b)
                .map(|(i, _)| {
                    let i = u32::try_from(i).unwrap_or(u32::MAX);
                    (i % self.tiles_x, i / self.tiles_x)
                })
                .collect(),
        )
    }
}

#[must_use]
pub fn tile_digests(view: PixelView<'_>, tile_size: u32, policy: HashPolicy) -> TileDigests {
    let ts = tile_size.max(1);
    let tiles_x = view.width.div_ceil(ts);
    let tiles_y = view.height.div_ceil(ts);
    let ch = view.channels as usize;
    let w = view.width as usize;
    let mut digests = Vec::with_capacity((tiles_x * tiles_y) as usize);
    for ty in 0..tiles_y {
        for tx in 0..tiles_x {
            let mut h = blake3::Hasher::new();
            h.update(b"sameframe/tile/v1");
            h.update(policy.tag().as_bytes());
            for v in [ts, tx, ty, view.channels] {
                h.update(&v.to_le_bytes());
            }
            let y0 = (ty * ts) as usize;
            let y1 = ((ty + 1) * ts).min(view.height) as usize;
            let x0 = (tx * ts) as usize;
            let x1 = ((tx + 1) * ts).min(view.width) as usize;
            for y in y0..y1 {
                let row = &view.data[(y * w + x0) * ch..(y * w + x1) * ch];
                for &x in row {
                    h.update(&policy.canonicalise(x).to_le_bytes());
                }
            }
            digests.push(Digest(*h.finalize().as_bytes()));
        }
    }
    TileDigests {
        tile_size: ts,
        tiles_x,
        tiles_y,
        digests,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn localises_single_pixel_change() {
        let (w, h) = (70u32, 40u32);
        let a = vec![0.5_f32; (w * h) as usize];
        let mut b = a.clone();
        b[(35 * w + 66) as usize] = 0.75; // pixel (66, 35)
        let va = PixelView {
            width: w,
            height: h,
            channels: 1,
            data: &a,
        };
        let vb = PixelView {
            width: w,
            height: h,
            channels: 1,
            data: &b,
        };
        let ta = tile_digests(va, 32, HashPolicy::Canonical);
        let tb = tile_digests(vb, 32, HashPolicy::Canonical);
        assert_eq!(ta.diff(&tb), Some(vec![(2, 1)]));
    }
}
