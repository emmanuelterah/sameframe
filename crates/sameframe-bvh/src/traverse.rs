use sameframe_scene::{Hit, Ray, Triangle, Vec3};

use crate::build::Bvh;

impl Bvh {
    /// Closest hit in `(t_min, t_max)`. Equal-distance hits resolve to the
    /// lowest primitive index, so the result never depends on visit order.
    #[must_use]
    pub fn intersect(
        &self,
        tris: &[Triangle],
        ray: &Ray,
        t_min: f32,
        mut t_max: f32,
    ) -> Option<Hit> {
        let inv = Vec3::new(1.0 / ray.dir.x, 1.0 / ray.dir.y, 1.0 / ray.dir.z);
        let mut best: Option<Hit> = None;
        let mut stack = [0u32; 64];
        let mut sp = 1usize;
        while sp > 0 {
            sp -= 1;
            let node = &self.nodes[stack[sp] as usize];
            if node.bounds.hit(ray, inv, t_max).is_none() {
                continue;
            }
            if node.count > 0 {
                let first = node.left_or_first as usize;
                for &pi in &self.prim_indices[first..first + node.count as usize] {
                    if let Some((t, u, v)) =
                        tris[pi as usize].intersect(ray, t_min, t_max + f32::EPSILON * t_max)
                    {
                        let better = match best {
                            None => true,
                            Some(b) => t < b.t || (t == b.t && pi < b.prim),
                        };
                        if better {
                            best = Some(Hit { t, prim: pi, u, v });
                            t_max = t;
                        }
                    }
                }
            } else if sp + 2 <= stack.len() {
                // Visit the child nearer along the dominant direction first (pure function of ray).
                let (l, r) = (node.left_or_first, node.right);
                let axis = dominant_axis(ray.dir);
                let (near, far) = if ray.dir[axis] >= 0.0 { (l, r) } else { (r, l) };
                stack[sp] = far;
                stack[sp + 1] = near;
                sp += 2;
            }
        }
        best
    }

    /// Any hit in `(t_min, t_max)` — shadow rays.
    #[must_use]
    pub fn occluded(&self, tris: &[Triangle], ray: &Ray, t_min: f32, t_max: f32) -> bool {
        let inv = Vec3::new(1.0 / ray.dir.x, 1.0 / ray.dir.y, 1.0 / ray.dir.z);
        let mut stack = [0u32; 64];
        let mut sp = 1usize;
        while sp > 0 {
            sp -= 1;
            let node = &self.nodes[stack[sp] as usize];
            if node.bounds.hit(ray, inv, t_max).is_none() {
                continue;
            }
            if node.count > 0 {
                let first = node.left_or_first as usize;
                if self.prim_indices[first..first + node.count as usize]
                    .iter()
                    .any(|&pi| tris[pi as usize].intersect(ray, t_min, t_max).is_some())
                {
                    return true;
                }
            } else if sp + 2 <= stack.len() {
                stack[sp] = node.right;
                stack[sp + 1] = node.left_or_first;
                sp += 2;
            }
        }
        false
    }
}

fn dominant_axis(d: Vec3) -> usize {
    let (ax, ay, az) = (d.x.abs(), d.y.abs(), d.z.abs());
    if ax >= ay && ax >= az {
        0
    } else if ay >= az {
        1
    } else {
        2
    }
}

#[cfg(test)]
mod tests {
    use sameframe_scene::builtin::cornell_box;
    use sameframe_scene::{Ray, Triangle, Vec3};

    use crate::{BuildOptions, Bvh};

    fn soup(n: u32) -> Vec<Triangle> {
        (0..n)
            .map(|i| {
                let f = |k: u32| {
                    ((i.wrapping_mul(2_654_435_761).wrapping_add(k * 40_503) >> 9) & 0xffff) as f32
                        / 65_536.0
                };
                let c = Vec3::new(f(1), f(2), f(3)) * 10.0;
                Triangle {
                    v0: c,
                    v1: c + Vec3::new(0.1, 0.0, 0.0),
                    v2: c + Vec3::new(0.0, 0.1, 0.05),
                    material: 0,
                }
            })
            .collect()
    }

    #[test]
    fn structure_identical_across_thread_counts() {
        let tris = soup(20_000);
        let opts = BuildOptions {
            max_leaf_size: 4,
            parallel_threshold: 256,
        };
        let reference = rayon::ThreadPoolBuilder::new()
            .num_threads(1)
            .build()
            .expect("pool")
            .install(|| Bvh::build(&tris, opts))
            .structure_digest();
        for threads in [2, 4, 8] {
            let pool = rayon::ThreadPoolBuilder::new()
                .num_threads(threads)
                .build()
                .expect("pool");
            let d = pool.install(|| Bvh::build(&tris, opts)).structure_digest();
            assert_eq!(d, reference, "threads={threads}");
        }
    }

    #[test]
    fn matches_brute_force() {
        let scene = cornell_box();
        let bvh = Bvh::build(&scene.triangles, BuildOptions::default());
        for i in 0..500u32 {
            let s = |k: u32| ((i * 7 + k * 13) % 97) as f32 / 97.0;
            let ray = Ray {
                origin: Vec3::new(0.5, 0.5, 2.0),
                dir: Vec3::new(s(1) - 0.5, s(2) - 0.5, -1.0).normalize(),
            };
            let brute = scene
                .triangles
                .iter()
                .enumerate()
                .filter_map(|(k, t)| {
                    t.intersect(&ray, 1e-4, f32::INFINITY)
                        .map(|(t, _, _)| (t, k))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            let got = bvh.intersect(&scene.triangles, &ray, 1e-4, f32::INFINITY);
            assert_eq!(brute.map(|b| b.0), got.map(|h| h.t), "ray {i}");
        }
    }
}
