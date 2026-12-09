use std::collections::BTreeMap;

use sameframe_core::{Digest, PassName};
use sameframe_hash::{HashPolicy, PixelView, TileDigests, hash_pixels, tile_digests};

use crate::error::ImageError;

/// One render pass: interleaved row-major `f32`, top-left origin.
#[derive(Debug, Clone, PartialEq)]
pub struct Aov {
    pub width: u32,
    pub height: u32,
    pub channels: u32,
    pub data: Vec<f32>,
}

impl Aov {
    #[must_use]
    pub fn zeros(width: u32, height: u32, channels: u32) -> Self {
        Self {
            width,
            height,
            channels,
            data: vec![0.0; (width * height * channels) as usize],
        }
    }

    pub fn new(width: u32, height: u32, channels: u32, data: Vec<f32>) -> Result<Self, ImageError> {
        let want = width as usize * height as usize * channels as usize;
        if data.len() != want {
            return Err(ImageError::Dimensions(format!(
                "{width}x{height}x{channels} needs {want} samples, got {}",
                data.len()
            )));
        }
        Ok(Self {
            width,
            height,
            channels,
            data,
        })
    }

    #[must_use]
    pub fn view(&self) -> PixelView<'_> {
        PixelView {
            width: self.width,
            height: self.height,
            channels: self.channels,
            data: &self.data,
        }
    }

    #[must_use]
    pub fn digest(&self, policy: HashPolicy) -> Digest {
        hash_pixels(self.view(), policy)
    }

    #[must_use]
    pub fn tile_digests(&self, tile: u32, policy: HashPolicy) -> TileDigests {
        tile_digests(self.view(), tile, policy)
    }

    #[inline]
    #[must_use]
    pub fn pixel(&self, x: u32, y: u32) -> &[f32] {
        let c = self.channels as usize;
        let i = (y as usize * self.width as usize + x as usize) * c;
        &self.data[i..i + c]
    }

    #[inline]
    pub fn pixel_mut(&mut self, x: u32, y: u32) -> &mut [f32] {
        let c = self.channels as usize;
        let i = (y as usize * self.width as usize + x as usize) * c;
        &mut self.data[i..i + c]
    }

    #[must_use]
    pub fn same_shape(&self, other: &Self) -> bool {
        self.width == other.width && self.height == other.height && self.channels == other.channels
    }
}

/// A frame's passes, keyed by canonical name (sorted, so iteration is stable).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AovSet(pub BTreeMap<PassName, Aov>);

impl AovSet {
    pub fn insert(&mut self, name: impl Into<PassName>, aov: Aov) {
        self.0.insert(name.into(), aov);
    }

    #[must_use]
    pub fn get(&self, name: &PassName) -> Option<&Aov> {
        self.0.get(name)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&PassName, &Aov)> {
        self.0.iter()
    }
}
