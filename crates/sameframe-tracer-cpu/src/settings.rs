use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FilmMode {
    /// Fixed-point integer atomics: bit-identical for any thread count.
    #[default]
    Reproducible,
    /// `f32` compare-and-swap atomics: faster, scheduling-dependent bits.
    Fast,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RenderSettings {
    pub width: u32,
    pub height: u32,
    pub spp: u32,
    pub max_depth: u32,
    pub seed: u64,
    /// `0` = rayon default (all cores).
    pub threads: usize,
    pub film: FilmMode,
    /// Tent-filter radius in pixels. > 0.5 makes samples land in neighbouring
    /// pixels (and tiles), which is what exposes accumulation-order effects.
    pub filter_radius: f32,
    pub tile_size: u32,
}

impl Default for RenderSettings {
    fn default() -> Self {
        Self {
            width: 256,
            height: 256,
            spp: 16,
            max_depth: 6,
            seed: 0,
            threads: 0,
            film: FilmMode::Reproducible,
            filter_radius: 1.5,
            tile_size: 16,
        }
    }
}
