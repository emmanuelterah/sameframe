use sameframe_scene::{Aabb, Triangle, Vec3};

const BINS: usize = 16;

#[derive(Debug, Clone, Copy)]
pub struct BuildOptions {
    pub max_leaf_size: usize,
    /// Below this many primitives a subtree is built on the current thread.
    pub parallel_threshold: usize,
}

impl Default for BuildOptions {
    fn default() -> Self {
        Self {
            max_leaf_size: 4,
            parallel_threshold: 4096,
        }
    }
}

/// Flattened node. Interior: `left_or_first` = left child, right child = `index + 1 + left subtree size` stored in `right`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Node {
    pub bounds: Aabb,
    /// Interior: index of left child. Leaf: first primitive in `Bvh::prim_indices`.
    pub left_or_first: u32,
    /// Interior: index of right child. Leaf: unused (0).
    pub right: u32,
    /// 0 for interior nodes.
    pub count: u32,
}

#[derive(Debug, Clone)]
pub struct Bvh {
    pub nodes: Vec<Node>,
    pub prim_indices: Vec<u32>,
}

struct Prim {
    index: u32,
    bounds: Aabb,
    centroid: Vec3,
}

impl Bvh {
    #[must_use]
    pub fn build(tris: &[Triangle], opts: BuildOptions) -> Self {
        let mut prims: Vec<Prim> = tris
            .iter()
            .enumerate()
            .map(|(i, t)| Prim {
                index: u32::try_from(i).unwrap_or(u32::MAX),
                bounds: t.bounds(),
                centroid: t.centroid(),
            })
            .collect();
        if prims.is_empty() {
            return Self {
                nodes: vec![Node {
                    bounds: Aabb::EMPTY,
                    left_or_first: 0,
                    right: 0,
                    count: 0,
                }],
                prim_indices: vec![],
            };
        }
        let mut nodes = Vec::with_capacity(2 * prims.len());
        let mut order = Vec::with_capacity(prims.len());
        build_rec(&mut prims, opts, 0, &mut nodes, &mut order);
        Self {
            nodes,
            prim_indices: order,
        }
    }

    /// Hash of the full tree layout (node bounds, links, leaf order).
    #[must_use]
    pub fn structure_digest(&self) -> [u8; 32] {
        let mut h = blake3::Hasher::new();
        for n in &self.nodes {
            for v in [n.bounds.min, n.bounds.max] {
                for c in v.to_array() {
                    h.update(&c.to_bits().to_le_bytes());
                }
            }
            h.update(&n.left_or_first.to_le_bytes());
            h.update(&n.right.to_le_bytes());
            h.update(&n.count.to_le_bytes());
        }
        for i in &self.prim_indices {
            h.update(&i.to_le_bytes());
        }
        *h.finalize().as_bytes()
    }
}

/// Builds the subtree for `prims` into `nodes` (local indices offset by `base`)
/// and appends leaf primitive indices to `order`.
fn build_rec(
    prims: &mut [Prim],
    opts: BuildOptions,
    base: u32,
    nodes: &mut Vec<Node>,
    order: &mut Vec<u32>,
) {
    let bounds = prims.iter().fold(Aabb::EMPTY, |b, p| b.union(p.bounds));
    let me = nodes.len();
    let first = u32::try_from(order.len()).unwrap_or(u32::MAX);

    let make_leaf = |prims: &[Prim], nodes: &mut Vec<Node>, order: &mut Vec<u32>| {
        order.extend(prims.iter().map(|p| p.index));
        nodes.push(Node {
            bounds,
            left_or_first: first,
            right: 0,
            count: u32::try_from(prims.len()).unwrap_or(u32::MAX),
        });
    };

    if prims.len() <= opts.max_leaf_size {
        make_leaf(prims, nodes, order);
        return;
    }
    let Some(mid) = split(prims) else {
        make_leaf(prims, nodes, order);
        return;
    };

    nodes.push(Node {
        bounds,
        left_or_first: 0,
        right: 0,
        count: 0,
    }); // placeholder
    let (lp, rp) = prims.split_at_mut(mid);

    if lp.len() + rp.len() >= opts.parallel_threshold {
        // Build both sides into private buffers, then splice left-then-right.
        let ((mut ln, lo), (mut rn, ro)) = rayon::join(
            || {
                let (mut n, mut o) = (Vec::new(), Vec::new());
                build_rec(lp, opts, 0, &mut n, &mut o);
                (n, o)
            },
            || {
                let (mut n, mut o) = (Vec::new(), Vec::new());
                build_rec(rp, opts, 0, &mut n, &mut o);
                (n, o)
            },
        );
        let left_idx = u32::try_from(nodes.len()).unwrap_or(u32::MAX) + base;
        relocate(
            &mut ln,
            left_idx,
            u32::try_from(order.len()).unwrap_or(u32::MAX),
        );
        nodes.extend(ln);
        order.extend(lo);
        let right_idx = u32::try_from(nodes.len()).unwrap_or(u32::MAX) + base;
        relocate(
            &mut rn,
            right_idx,
            u32::try_from(order.len()).unwrap_or(u32::MAX),
        );
        nodes.extend(rn);
        order.extend(ro);
        nodes[me].left_or_first = left_idx;
        nodes[me].right = right_idx;
    } else {
        let left_idx = u32::try_from(nodes.len()).unwrap_or(u32::MAX) + base;
        build_rec(lp, opts, base, nodes, order);
        let right_idx = u32::try_from(nodes.len()).unwrap_or(u32::MAX) + base;
        build_rec(rp, opts, base, nodes, order);
        nodes[me].left_or_first = left_idx;
        nodes[me].right = right_idx;
    }
}

/// Shifts a subtree built with local indices so it can be appended at `node_off` / `prim_off`.
fn relocate(nodes: &mut [Node], node_off: u32, prim_off: u32) {
    for n in nodes {
        if n.count == 0 {
            n.left_or_first += node_off;
            n.right += node_off;
        } else {
            n.left_or_first += prim_off;
        }
    }
}

/// Binned SAH. Returns the partition point after a *stable* partition, or
/// `None` if no split beats a leaf.
fn split(prims: &mut [Prim]) -> Option<usize> {
    let cb = prims.iter().fold(Aabb::EMPTY, |b, p| b.grow(p.centroid));
    let parent_cost = prims.len() as f32;
    // best = (cost, axis, bin) — compared lexicographically → unique winner.
    let mut best: Option<(f32, usize, usize)> = None;
    for axis in 0..3 {
        let (lo, hi) = (cb.min[axis], cb.max[axis]);
        if hi <= lo {
            continue;
        }
        let scale = BINS as f32 / (hi - lo);
        let mut bin_b = [Aabb::EMPTY; BINS];
        let mut bin_n = [0usize; BINS];
        for p in prims.iter() {
            let b = bin_of(p.centroid[axis], lo, scale);
            bin_b[b] = bin_b[b].union(p.bounds);
            bin_n[b] += 1;
        }
        // Sweep: left prefix and right suffix, fixed order.
        let mut right_area = [0.0f32; BINS];
        let mut right_n = [0usize; BINS];
        let (mut rb, mut rn) = (Aabb::EMPTY, 0);
        for i in (1..BINS).rev() {
            rb = rb.union(bin_b[i]);
            rn += bin_n[i];
            right_area[i] = rb.surface_area();
            right_n[i] = rn;
        }
        let (mut lb, mut ln) = (Aabb::EMPTY, 0);
        for i in 0..BINS - 1 {
            lb = lb.union(bin_b[i]);
            ln += bin_n[i];
            let rn = right_n[i + 1];
            if ln == 0 || rn == 0 {
                continue;
            }
            let cost = lb.surface_area() * ln as f32 + right_area[i + 1] * rn as f32;
            let cand = (cost, axis, i);
            let better = match best {
                None => true,
                Some(b) => cand.0 < b.0 || (cand.0 == b.0 && (cand.1, cand.2) < (b.1, b.2)),
            };
            if better {
                best = Some(cand);
            }
        }
    }
    let (cost, axis, bin) = best?;
    let total_area = prims
        .iter()
        .fold(Aabb::EMPTY, |b, p| b.union(p.bounds))
        .surface_area();
    if total_area > 0.0 && cost / total_area >= parent_cost {
        return None;
    }
    let (lo, hi) = (cb.min[axis], cb.max[axis]);
    let scale = BINS as f32 / (hi - lo);
    // Stable partition: preserves relative order on both sides.
    let copied: Vec<Prim> = prims
        .iter()
        .map(|p| Prim {
            index: p.index,
            bounds: p.bounds,
            centroid: p.centroid,
        })
        .collect();
    let (mut left, mut right): (Vec<Prim>, Vec<Prim>) = copied
        .into_iter()
        .partition(|p| bin_of(p.centroid[axis], lo, scale) <= bin);
    let mid = left.len();
    left.append(&mut right);
    for (dst, src) in prims.iter_mut().zip(left) {
        *dst = src;
    }
    Some(mid)
}

#[inline]
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn bin_of(c: f32, lo: f32, scale: f32) -> usize {
    (((c - lo) * scale) as usize).min(BINS - 1)
}
