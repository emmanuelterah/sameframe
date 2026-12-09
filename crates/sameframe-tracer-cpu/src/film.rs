//! Splatting film.
//!
//! Each sample is spread over every pixel within `radius` using a separable
//! tent filter. Neighbouring tiles therefore write the same pixels
//! concurrently, which is exactly the situation where GPU and CPU renderers
//! use float atomics — and lose determinism.

use std::sync::atomic::{AtomicU32, Ordering};

use sameframe_image::Aov;
use sameframe_numeric::AtomicFixed;

use crate::settings::FilmMode;

const CH: usize = 4; // r, g, b, weight

#[derive(Debug)]
pub struct Film {
    width: u32,
    height: u32,
    radius: f32,
    storage: Storage,
}

#[derive(Debug)]
enum Storage {
    Fixed(Vec<AtomicFixed>),
    Float(Vec<AtomicU32>),
}

#[inline]
fn atomic_add_f32(a: &AtomicU32, v: f32) {
    let mut cur = a.load(Ordering::Relaxed);
    loop {
        let new = (f32::from_bits(cur) + v).to_bits();
        match a.compare_exchange_weak(cur, new, Ordering::Relaxed, Ordering::Relaxed) {
            Ok(_) => return,
            Err(x) => cur = x,
        }
    }
}

impl Film {
    #[must_use]
    pub fn new(width: u32, height: u32, radius: f32, mode: FilmMode) -> Self {
        let n = width as usize * height as usize * CH;
        let storage = match mode {
            FilmMode::Reproducible => Storage::Fixed((0..n).map(|_| AtomicFixed::new()).collect()),
            FilmMode::Fast => Storage::Float((0..n).map(|_| AtomicU32::new(0)).collect()),
        };
        Self {
            width,
            height,
            radius: radius.max(0.5),
            storage,
        }
    }

    #[inline]
    fn add(&self, i: usize, v: f32) {
        match &self.storage {
            Storage::Fixed(s) => s[i].add(v),
            Storage::Float(s) => atomic_add_f32(&s[i], v),
        }
    }

    /// Splat `rgb` at continuous film position `(fx, fy)` (pixel units, top-left origin).
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_possible_wrap
    )]
    pub fn splat(&self, fx: f32, fy: f32, rgb: [f32; 3]) {
        let r = self.radius;
        let x0 = ((fx - r - 0.5).ceil() as i64).max(0);
        let x1 = ((fx + r - 0.5).floor() as i64).min(i64::from(self.width) - 1);
        let y0 = ((fy - r - 0.5).ceil() as i64).max(0);
        let y1 = ((fy + r - 0.5).floor() as i64).min(i64::from(self.height) - 1);
        for y in y0..=y1 {
            let wy = 1.0 - ((y as f32 + 0.5) - fy).abs() / r;
            if wy <= 0.0 {
                continue;
            }
            for x in x0..=x1 {
                let wx = 1.0 - ((x as f32 + 0.5) - fx).abs() / r;
                if wx <= 0.0 {
                    continue;
                }
                let w = wx * wy;
                let base = (y as usize * self.width as usize + x as usize) * CH;
                self.add(base, rgb[0] * w);
                self.add(base + 1, rgb[1] * w);
                self.add(base + 2, rgb[2] * w);
                self.add(base + 3, w);
            }
        }
    }

    /// Normalise by accumulated filter weight → RGB AOV.
    #[must_use]
    #[allow(clippy::cast_possible_truncation)]
    pub fn resolve(&self) -> Aov {
        let n = self.width as usize * self.height as usize;
        let mut out = Aov::zeros(self.width, self.height, 3);
        for p in 0..n {
            let get = |c: usize| -> f64 {
                match &self.storage {
                    Storage::Fixed(s) => s[p * CH + c].load(),
                    Storage::Float(s) => {
                        f64::from(f32::from_bits(s[p * CH + c].load(Ordering::Relaxed)))
                    }
                }
            };
            let w = get(3);
            for c in 0..3 {
                out.data[p * 3 + c] = if w > 0.0 { (get(c) / w) as f32 } else { 0.0 };
            }
        }
        out
    }
}
