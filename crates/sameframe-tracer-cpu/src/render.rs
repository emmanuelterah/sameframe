//! Frame orchestration: thread pool, tiles, films, AOV assembly.

use std::time::Instant;

use rayon::prelude::*;
use sameframe_bvh::{BuildOptions, Bvh};
use sameframe_core::pass::well_known as wk;
use sameframe_image::{Aov, AovSet};
use sameframe_rng::Sampler;
use sameframe_scene::{Scene, Vec3};

use crate::film::Film;
use crate::integrator::{Integrator, Primary};
use crate::settings::RenderSettings;

#[derive(Debug)]
pub struct RenderOutput {
    pub aovs: AovSet,
    /// Digest of the BVH layout, so tree divergence is visible in manifests.
    pub bvh_digest: [u8; 32],
    pub wall_time_ms: u64,
}

struct TilePrimary {
    x0: u32,
    y0: u32,
    w: u32,
    h: u32,
    px: Vec<Primary>,
}

/// Renders `scene` with `settings`. The thread count only changes speed —
/// in reproducible mode it never changes a single output bit.
///
/// # Panics
/// If the rayon thread pool cannot be created.
#[must_use]
pub fn render(scene: &Scene, settings: &RenderSettings) -> RenderOutput {
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(settings.threads)
        .build()
        .expect("failed to build rayon thread pool");
    pool.install(|| render_in_pool(scene, settings))
}

#[allow(clippy::cast_precision_loss)]
fn render_in_pool(scene: &Scene, st: &RenderSettings) -> RenderOutput {
    let t0 = Instant::now();
    let bvh = Bvh::build(&scene.triangles, BuildOptions::default());
    let lights = scene.lights();
    let integ = Integrator {
        scene,
        bvh: &bvh,
        lights: &lights,
        max_depth: st.max_depth,
        cutouts: scene.has_cutouts(),
    };

    // beauty, emission, environment, then direct and indirect for each of
    // diffuse, glossy and transmission.
    let films: Vec<Film> = (0..9)
        .map(|_| Film::new(st.width, st.height, st.filter_radius, st.film))
        .collect();
    let aspect = st.width as f32 / st.height as f32;
    let ts = st.tile_size.max(1);
    let tiles_x = st.width.div_ceil(ts);
    let tiles_y = st.height.div_ceil(ts);

    let primaries: Vec<TilePrimary> = (0..tiles_x * tiles_y)
        .into_par_iter()
        .map(|ti| {
            let (x0, y0) = ((ti % tiles_x) * ts, (ti / tiles_x) * ts);
            let (w, h) = (ts.min(st.width - x0), ts.min(st.height - y0));
            let mut px = Vec::with_capacity((w * h) as usize);
            for y in y0..y0 + h {
                for x in x0..x0 + w {
                    let pixel = y * st.width + x;
                    let (mut alb, mut nrm, mut dep, mut hits) =
                        (Vec3::ZERO, Vec3::ZERO, 0.0f32, 0u32);
                    for sample in 0..st.spp {
                        let mut s =
                            Sampler::with_sequence(st.sampler.sequence(), st.seed, pixel, sample);
                        let (jx, jy) = s.next_2d();
                        let fx = x as f32 + jx;
                        let fy = y as f32 + jy;
                        let ray =
                            scene
                                .camera
                                .ray(fx / st.width as f32, fy / st.height as f32, aspect);
                        let r = integ.trace(ray, &mut s);
                        if let Some(p) = r.primary {
                            alb = alb + p.albedo;
                            nrm = nrm + p.normal;
                            dep += p.depth;
                            hits += 1;
                        }
                        films[0].splat(fx, fy, r.beauty().to_array());
                        films[1].splat(fx, fy, r.emission.to_array());
                        films[2].splat(fx, fy, r.environment.to_array());
                        for lobe in 0..3 {
                            films[3 + 2 * lobe].splat(fx, fy, r.direct[lobe].to_array());
                            films[4 + 2 * lobe].splat(fx, fy, r.indirect[lobe].to_array());
                        }
                    }
                    let k = if hits > 0 { 1.0 / hits as f32 } else { 0.0 };
                    px.push(Primary {
                        albedo: alb * k,
                        normal: nrm * k,
                        depth: dep * k,
                    });
                }
            }
            TilePrimary { x0, y0, w, h, px }
        })
        .collect(); // ordered collect: tile order is fixed

    let mut albedo = Aov::zeros(st.width, st.height, 3);
    let mut normal = Aov::zeros(st.width, st.height, 3);
    let mut depth = Aov::zeros(st.width, st.height, 1);
    for t in &primaries {
        for j in 0..t.h {
            for i in 0..t.w {
                let p = t.px[(j * t.w + i) as usize];
                let (x, y) = (t.x0 + i, t.y0 + j);
                albedo.pixel_mut(x, y).copy_from_slice(&p.albedo.to_array());
                normal.pixel_mut(x, y).copy_from_slice(&p.normal.to_array());
                depth.pixel_mut(x, y)[0] = p.depth;
            }
        }
    }

    let mut aovs = AovSet::default();
    aovs.insert(wk::ALBEDO, albedo);
    aovs.insert(wk::NORMAL, normal);
    aovs.insert(wk::DEPTH, depth);
    let names = [
        wk::BEAUTY,
        wk::EMISSION,
        wk::ENVIRONMENT,
        wk::DIFFUSE_DIRECT,
        wk::DIFFUSE_INDIRECT,
        wk::GLOSSY_DIRECT,
        wk::GLOSSY_INDIRECT,
        wk::TRANSMISSION_DIRECT,
        wk::TRANSMISSION_INDIRECT,
    ];
    for (name, film) in names.into_iter().zip(&films) {
        aovs.insert(name, film.resolve());
    }

    RenderOutput {
        aovs,
        bvh_digest: bvh.structure_digest(),
        wall_time_ms: u64::try_from(t0.elapsed().as_millis()).unwrap_or(u64::MAX),
    }
}
